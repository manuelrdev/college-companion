//! Subscription and account OAuth. Tokens never cross IPC; loopback callbacks
//! require fresh state/PKCE and OIDC identities are verified against provider JWKS.
use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use futures_util::StreamExt;
use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use zeroize::Zeroize;

const RESOURCE: &str = "https://api.openai.com/v1";
const GOOGLE_SCOPE: &str = "https://www.googleapis.com/auth/generative-language.retriever";
/// Optional public Client ID baked in at build time (GitHub Actions repository
/// variable). A Client ID is not a secret; a saved override always wins.
const BUILT_IN_GITHUB_CLIENT_ID: Option<&str> = option_env!("COLLEGE_COMPANION_GITHUB_CLIENT_ID");
const GITHUB_USER_AGENT: &str = concat!("CollegeCompanion/", env!("CARGO_PKG_VERSION"));
#[derive(Clone, Serialize, Deserialize)]
pub struct Tokens {
    pub kind: AuthMethod,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub id_token: Option<String>,
    pub expires_at: Option<i64>,
    pub subject: String,
    pub account_name: String,
    pub quota_project: Option<String>,
    pub scope: String,
}
impl Drop for Tokens {
    fn drop(&mut self) {
        self.access_token.zeroize();
        self.refresh_token.zeroize();
        self.id_token.zeroize();
        self.client_secret.zeroize();
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    host_id: Option<String>,
    chatgpt: Option<Registration>,
    google: Option<GoogleRegistration>,
    github_client_id: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Registration {
    client_id: String,
    subject: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GoogleRegistration {
    client_id: String,
    secret_id: Uuid,
    project: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub google_configured: bool,
    pub google_project: Option<String>,
    pub github_client_id: Option<String>,
    /// True when the Client ID in use came from this build rather than a saved override.
    pub github_client_id_built_in: bool,
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SignInEvent {
    pub label: String,
    pub device_code: Option<String>,
}
struct FlowGuard(SharedAi);
impl Drop for FlowGuard {
    fn drop(&mut self) {
        if let Ok(mut service) = lock(&self.0) {
            service.sign_in_cancel = None;
            service.end_maintenance();
        }
    }
}
fn auth_error() -> AppError {
    AppError::new("oauth_failed", "Authorization could not be completed. Your existing connections were preserved. Try Connect again.")
}
fn denied() -> AppError {
    AppError::new(
        "oauth_canceled",
        "Sign-in was canceled or permission was not granted. No new connection was saved.",
    )
}
fn client() -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| auth_error())
}
async fn json_response(response: reqwest::Response) -> Result<Value> {
    if !response.status().is_success() {
        return Err(auth_error());
    }
    let mut data = vec![];
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| auth_error())?;
        if data.len() + chunk.len() > 512_000 {
            return Err(auth_error());
        }
        data.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&data).map_err(|_| auth_error())
}
fn read_config(support: &Path) -> Result<Config> {
    let path = support.join("oauth-registration.json");
    if path.try_exists()? {
        read_json(&path)
    } else {
        Ok(Config::default())
    }
}
fn save_config(support: &Path, config: &Config) -> Result<()> {
    atomic_json(&support.join("oauth-registration.json"), config, true)
}
/// Removes surrounding whitespace and accidental quotes from a pasted Client ID.
/// Returns None unless the remainder looks like a GitHub OAuth Client ID.
pub(crate) fn sanitize_client_id(raw: &str) -> Option<String> {
    const QUOTES: &[char] = &[
        '"', '\'', '`', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}',
    ];
    let mut value = raw.trim();
    loop {
        let next = value.trim_matches(QUOTES).trim();
        if next == value {
            break;
        }
        value = next;
    }
    (value.len() >= 8
        && value.len() <= 160
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)))
    .then(|| value.to_owned())
}
/// A valid saved override wins; otherwise the build's default Client ID is used.
fn resolve_github_client_id(saved: Option<&str>, built_in: Option<&str>) -> Option<(String, bool)> {
    saved
        .and_then(sanitize_client_id)
        .map(|id| (id, false))
        .or_else(|| built_in.and_then(sanitize_client_id).map(|id| (id, true)))
}
fn github_client_id(config: &Config) -> Option<(String, bool)> {
    resolve_github_client_id(
        config.github_client_id.as_deref(),
        BUILT_IN_GITHUB_CLIENT_ID,
    )
}
/// Turns GitHub's OAuth error codes into actionable messages instead of a generic failure.
fn github_device_error(code: &str, description: Option<&str>) -> AppError {
    match code {
        "access_denied" => denied(),
        "expired_token" => AppError::new(
            "oauth_github_expired",
            "The GitHub code expired before it was approved. Click Connect to get a new code.",
        ),
        "device_flow_disabled" => AppError::new(
            "oauth_github_device_flow_disabled",
            "Device Flow is turned off for this GitHub OAuth app. On GitHub open Settings → Developer settings → OAuth Apps → your app, check “Enable Device Flow”, save, then click Connect again.",
        ),
        "incorrect_client_credentials" | "Not Found" => AppError::new(
            "oauth_github_client_id",
            "GitHub did not recognize this Client ID. Copy the Client ID (not a client secret) from your OAuth app's settings page, save it here, and connect again.",
        ),
        "unauthorized_client" => AppError::new(
            "oauth_github_unauthorized",
            "GitHub refused this app for Device Flow. Use a GitHub OAuth App (not a GitHub App) with “Enable Device Flow” checked, then connect again.",
        ),
        "unsupported_grant_type" | "incorrect_device_code" => AppError::new(
            "oauth_github_protocol",
            "GitHub rejected the sign-in request. Click Connect to start a fresh authorization.",
        ),
        other => {
            let detail: String = description
                .unwrap_or(other)
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect();
            AppError::new(
                "oauth_github_failed",
                format!("GitHub could not authorize College Companion: {detail}. Your existing connections were preserved."),
            )
        }
    }
}
/// Reads a GitHub OAuth JSON reply. GitHub reports device-flow problems as an
/// `error` field, sometimes with a non-success HTTP status, so read both.
async fn github_json(response: reqwest::Response) -> Result<Value> {
    let status = response.status();
    let mut data = vec![];
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| auth_error())?;
        if data.len() + chunk.len() > 512_000 {
            return Err(auth_error());
        }
        data.extend_from_slice(&chunk);
    }
    let value: Option<Value> = serde_json::from_slice(&data).ok();
    github_reply(status.as_u16(), value)
}
fn github_reply(status: u16, value: Option<Value>) -> Result<Value> {
    let error = value.as_ref().and_then(|v| {
        v["error"]
            .as_str()
            .or_else(|| v["message"].as_str().filter(|_| status >= 400))
            .map(|code| {
                (
                    code.to_owned(),
                    v["error_description"].as_str().map(str::to_owned),
                )
            })
    });
    match (error, value) {
        // Polling codes are handled by the caller, not reported as failures.
        (Some((code, _)), Some(value))
            if code == "authorization_pending" || code == "slow_down" =>
        {
            Ok(value)
        }
        (Some((code, description)), _) => Err(github_device_error(&code, description.as_deref())),
        (None, _) if status == 404 => Err(github_device_error("Not Found", None)),
        (None, Some(value)) if (200..300).contains(&status) => Ok(value),
        _ => Err(auth_error()),
    }
}
pub fn setup(service: &AiService) -> Result<Setup> {
    let c = read_config(&service.support)?;
    let github = github_client_id(&c);
    Ok(Setup {
        google_configured: c.google.is_some(),
        google_project: c.google.map(|g| g.project),
        github_client_id_built_in: github.as_ref().is_some_and(|(_, built_in)| *built_in),
        github_client_id: github.map(|(id, _)| id),
    })
}
pub fn configure_github(service: &mut AiService, client_id: String) -> Result<Setup> {
    service.idle()?;
    let client_id = sanitize_client_id(&client_id).ok_or_else(|| {
        AppError::new(
            "validation",
            "Enter the Client ID from your College Companion GitHub OAuth app. It looks like Ov23li… or Iv1.… and has no spaces.",
        )
    })?;
    let mut config = read_config(&service.support)?;
    config.github_client_id = Some(client_id);
    save_config(&service.support, &config)?;
    setup(service)
}
pub fn import_google(service: &mut AiService, path: &Path) -> Result<Setup> {
    service.idle()?;
    let metadata = fs::metadata(path)?;
    if metadata.len() > 32_768 || !metadata.is_file() {
        return Err(auth_error());
    }
    let bytes = Zeroizing::new(fs::read(path)?);
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| auth_error())?;
    let installed = &value["installed"];
    let id=installed["client_id"].as_str().filter(|v|v.ends_with(".apps.googleusercontent.com")).ok_or_else(||AppError::new("oauth_setup","Import the JSON credentials for a Google Desktop app, not a service account or web app."))?;
    let secret = installed["client_secret"]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or_else(auth_error)?;
    let project = installed["project_id"]
        .as_str()
        .filter(|v| !v.is_empty() && v.len() < 160)
        .ok_or_else(auth_error)?;
    let mut config = read_config(&service.support)?;
    let previous = config.google.as_ref().map(|c| c.secret_id);
    let secret_id = Uuid::new_v4();
    service.secrets.put(secret_id, secret)?;
    config.google = Some(GoogleRegistration {
        client_id: id.into(),
        secret_id,
        project: project.into(),
    });
    if let Err(e) = save_config(&service.support, &config) {
        let _ = service.secrets.delete(secret_id);
        return Err(e);
    }
    if let Some(id) = previous {
        let _ = service.secrets.delete(id);
    }
    setup(service)
}
pub fn cancel(service: &AiService) -> Result<()> {
    if let Some(cancel) = &service.sign_in_cancel {
        cancel.cancel();
    }
    Ok(())
}
fn random() -> String {
    format!(
        "{}{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    )
}
#[derive(Deserialize, Clone)]
struct Identity {
    sub: String,
    nonce: Option<String>,
    email: Option<String>,
}
async fn verify_identity(
    http: &Client,
    kind: AuthMethod,
    token: &str,
    audience: &str,
    nonce: Option<&str>,
) -> Result<Identity> {
    let issuer = if kind == AuthMethod::Chatgpt {
        "https://auth.openai.com"
    } else {
        "https://accounts.google.com"
    };
    let metadata = json_response(
        http.get(format!("{issuer}/.well-known/openid-configuration"))
            .send()
            .await
            .map_err(|_| auth_error())?,
    )
    .await?;
    if metadata["issuer"] != issuer {
        return Err(auth_error());
    }
    let jwks = metadata["jwks_uri"].as_str().ok_or_else(auth_error)?;
    let url = Url::parse(jwks).map_err(|_| auth_error())?;
    if url.scheme() != "https"
        || url.host_str()
            != Some(if kind == AuthMethod::Chatgpt {
                "auth.openai.com"
            } else {
                "www.googleapis.com"
            })
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(auth_error());
    }
    let keys: JwkSet = serde_json::from_value(
        json_response(http.get(url).send().await.map_err(|_| auth_error())?).await?,
    )
    .map_err(|_| auth_error())?;
    let header = decode_header(token).map_err(|_| auth_error())?;
    if header.alg != Algorithm::RS256 {
        return Err(auth_error());
    }
    let key = keys
        .find(header.kid.as_deref().ok_or_else(auth_error)?)
        .ok_or_else(auth_error)?;
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&[issuer]);
    validation.set_audience(&[audience]);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    let identity = decode::<Identity>(
        token,
        &DecodingKey::from_jwk(key).map_err(|_| auth_error())?,
        &validation,
    )
    .map_err(|_| auth_error())?
    .claims;
    if identity.sub.is_empty() || nonce.is_some_and(|n| identity.nonce.as_deref() != Some(n)) {
        return Err(auth_error());
    }
    Ok(identity)
}
fn callback_values(
    request: &str,
    state: &str,
    client_id: Option<&str>,
) -> Result<(String, String)> {
    let target = request
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("GET "))
        .and_then(|l| l.strip_suffix(" HTTP/1.1"))
        .ok_or_else(auth_error)?;
    let url = Url::parse(&format!("http://127.0.0.1{target}")).map_err(|_| auth_error())?;
    if url.path() != "/auth/callback" {
        return Err(auth_error());
    }
    let mut values = HashMap::new();
    for (k, v) in url.query_pairs() {
        if values.insert(k.into_owned(), v.into_owned()).is_some() {
            return Err(auth_error());
        }
    }
    if values.get("state").map(String::as_str) != Some(state) {
        return Err(auth_error());
    }
    if values.contains_key("error") {
        return Err(denied());
    }
    let issued = match (client_id, values.get("client_id")) {
        (Some(saved), Some(received)) if saved != received => return Err(auth_error()),
        (Some(saved), _) => saved.to_string(),
        (None, Some(value))
            if value != "dynamic_agent_client" && !value.is_empty() && value.len() < 256 =>
        {
            value.clone()
        }
        _ => return Err(auth_error()),
    };
    let code = values
        .get("code")
        .filter(|v| !v.is_empty() && v.len() < 8192)
        .ok_or_else(auth_error)?
        .clone();
    Ok((code, issued))
}
async fn callback(
    listener: TcpListener,
    state: &str,
    client_id: Option<&str>,
    cancel: &CancellationToken,
) -> Result<(String, String)> {
    let operation = async {
        loop {
            let (mut socket, _) = listener.accept().await.map_err(|_| auth_error())?;
            let mut data = vec![];
            let mut buffer = [0; 2048];
            let read = tokio::time::timeout(Duration::from_secs(3), async {
                while data.len() < 16_384 {
                    let n = socket.read(&mut buffer).await?;
                    if n == 0 {
                        break;
                    }
                    data.extend_from_slice(&buffer[..n]);
                    if data.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                Ok::<_, std::io::Error>(())
            })
            .await;
            if !matches!(read, Ok(Ok(()))) {
                continue;
            }
            let result = std::str::from_utf8(&data)
                .map_err(|_| auth_error())
                .and_then(|r| callback_values(r, state, client_id));
            let accepted = result.is_ok();
            let text = if accepted {
                "Authorization received. Return to College Companion."
            } else {
                "This authorization could not be verified. Return to College Companion and try again."
            };
            let reply=format!("HTTP/1.1 {}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{text}",if accepted{"200 OK"}else{"400 Bad Request"},text.len());
            let _ = socket.write_all(reply.as_bytes()).await;
            if result.is_ok() || result.as_ref().is_err_and(|e| e.code == "oauth_canceled") {
                return result;
            }
        }
    };
    tokio::select! {_ = cancel.cancelled()=>Err(denied()),result=tokio::time::timeout(Duration::from_secs(300),operation)=>result.map_err(|_|AppError::new("oauth_timeout","Authorization timed out. Click Connect to start again."))?}
}
fn open_browser(url: &Url) -> Result<()> {
    tauri_plugin_opener::open_url(url.as_str(), None::<&str>).map_err(|_| auth_error())
}
async fn browser_sign_in(
    service: &SharedAi,
    kind: AuthMethod,
    cancel: &CancellationToken,
) -> Result<Tokens> {
    let http = client()?;
    let (mut config, support, secrets) = {
        let s = lock(service)?;
        (
            read_config(&s.support)?,
            s.support.clone(),
            s.secrets.clone(),
        )
    };
    if config.host_id.is_none() {
        config.host_id = Some(format!("urn:uuid:{}", Uuid::new_v4()));
        save_config(&support, &config)?;
    }
    let client_id = match kind {
        AuthMethod::Chatgpt => config
            .chatgpt
            .as_ref()
            .map(|r| r.client_id.clone())
            .unwrap_or("dynamic_agent_client".into()),
        AuthMethod::Google => config
            .google
            .as_ref()
            .ok_or_else(|| {
                AppError::new(
                    "oauth_setup",
                    "Register a Google Desktop OAuth app and import its credentials JSON first.",
                )
            })?
            .client_id
            .clone(),
        _ => return Err(auth_error()),
    };
    let client_secret = if kind == AuthMethod::Google {
        Some(
            secrets
                .get(config.google.as_ref().unwrap().secret_id)?
                .to_string(),
        )
    } else {
        None
    };
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|_| auth_error())?;
    let redirect = format!(
        "http://127.0.0.1:{}/auth/callback",
        listener.local_addr()?.port()
    );
    let state = random();
    let nonce = random();
    let verifier = Zeroizing::new(random());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = Url::parse(if kind == AuthMethod::Chatgpt {
        "https://auth.openai.com/api/accounts/authorize"
    } else {
        "https://accounts.google.com/o/oauth2/v2/auth"
    })
    .unwrap();
    {
        let mut query = url.query_pairs_mut();
        query.extend_pairs([
            ("client_id", client_id.as_str()),
            ("redirect_uri", &redirect),
            ("response_type", "code"),
            ("state", &state),
            ("nonce", &nonce),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
        ]);
        if kind == AuthMethod::Chatgpt {
            query
                .append_pair(
                    "scope",
                    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
                )
                .append_pair("resource", RESOURCE)
                .append_pair("ext_agent_host_id", config.host_id.as_deref().unwrap());
            if client_id == "dynamic_agent_client" {
                query.append_pair("agent_name_hint", "College Companion");
            }
        } else {
            query
                .append_pair("scope", &format!("openid profile email {GOOGLE_SCOPE}"))
                .append_pair("access_type", "offline")
                .append_pair("prompt", "consent");
        }
    }
    open_browser(&url)?;
    let (code, issued) = callback(
        listener,
        &state,
        if client_id == "dynamic_agent_client" {
            None
        } else {
            Some(&client_id)
        },
        cancel,
    )
    .await?;
    if kind == AuthMethod::Chatgpt {
        let subject = config.chatgpt.as_ref().and_then(|r| r.subject.clone());
        config.chatgpt = Some(Registration {
            client_id: issued.clone(),
            subject,
        });
        save_config(&support, &config)?;
    }
    let mut form = vec![
        ("grant_type", "authorization_code".to_string()),
        ("client_id", issued.clone()),
        ("code", code),
        ("code_verifier", verifier.to_string()),
        ("redirect_uri", redirect),
    ];
    if kind == AuthMethod::Chatgpt {
        form.push(("resource", RESOURCE.into()));
    } else {
        form.push(("client_secret", client_secret.clone().unwrap()));
    }
    let value = json_response(
        http.post(token_endpoint(kind))
            .form(&form)
            .send()
            .await
            .map_err(|_| auth_error())?,
    )
    .await?;
    let id_token = value["id_token"].as_str().ok_or_else(auth_error)?;
    let identity = verify_identity(&http, kind, id_token, &issued, Some(&nonce)).await?;
    if kind == AuthMethod::Chatgpt
        && config
            .chatgpt
            .as_ref()
            .and_then(|r| r.subject.as_deref())
            .is_some_and(|s| s != identity.sub)
    {
        return Err(auth_error());
    }
    let scope = value["scope"].as_str().ok_or_else(auth_error)?;
    if !scope.split_whitespace().any(|s| {
        s == if kind == AuthMethod::Chatgpt {
            "chatgpt.tokens.use.direct"
        } else {
            GOOGLE_SCOPE
        }
    }) {
        return Err(AppError::new("oauth_permission","Sign-in completed, but model access was not authorized. Connect again and approve model access."));
    }
    if kind == AuthMethod::Chatgpt {
        config.chatgpt.as_mut().unwrap().subject = Some(identity.sub.clone());
        save_config(&support, &config)?;
    }
    if value["token_type"]
        .as_str()
        .is_none_or(|t| !t.eq_ignore_ascii_case("bearer"))
    {
        return Err(auth_error());
    }
    Ok(Tokens {
        kind,
        client_id: issued,
        client_secret,
        access_token: value["access_token"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(auth_error)?
            .into(),
        refresh_token: value["refresh_token"].as_str().map(String::from),
        id_token: Some(id_token.into()),
        expires_at: Some(
            Utc::now().timestamp()
                + value["expires_in"]
                    .as_i64()
                    .filter(|s| *s > 0 && *s < 604_800)
                    .ok_or_else(auth_error)?,
        ),
        subject: identity.sub.clone(),
        account_name: identity.email.unwrap_or(identity.sub),
        quota_project: config
            .google
            .as_ref()
            .filter(|_| kind == AuthMethod::Google)
            .map(|g| g.project.clone()),
        scope: scope.into(),
    })
}
fn token_endpoint(kind: AuthMethod) -> &'static str {
    match kind {
        AuthMethod::Chatgpt => "https://auth.openai.com/api/accounts/oauth/token",
        AuthMethod::Copilot => "https://github.com/login/oauth/access_token",
        _ => "https://oauth2.googleapis.com/token",
    }
}
fn valid_scope(kind: AuthMethod, scope: &str) -> bool {
    let scopes = scope
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .collect::<Vec<_>>();
    match kind {
        AuthMethod::Chatgpt => scopes.contains(&"chatgpt.tokens.use.direct"),
        AuthMethod::Google => scopes.contains(&GOOGLE_SCOPE),
        AuthMethod::Copilot => scopes.contains(&"copilot") && scopes.contains(&"read:user"),
        AuthMethod::ApiKey => false,
    }
}
fn update_tokens(tokens: &mut Tokens, value: &serde_json::Value) -> Result<()> {
    if value["token_type"]
        .as_str()
        .is_none_or(|t| !t.eq_ignore_ascii_case("bearer"))
    {
        return Err(auth_error());
    }
    let scope = value["scope"].as_str().unwrap_or(&tokens.scope);
    if !valid_scope(tokens.kind, scope) {
        return Err(auth_error());
    }
    let expires_at = match value["expires_in"].as_i64() {
        Some(seconds) if seconds > 0 && seconds < 604_800 => Some(Utc::now().timestamp() + seconds),
        None if tokens.kind == AuthMethod::Copilot && value["expires_in"].is_null() => None,
        _ => return Err(auth_error()),
    };
    let access = value["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(auth_error)?;
    tokens.scope = scope.into();
    tokens.access_token = access.into();
    if let Some(refresh) = value["refresh_token"].as_str().filter(|s| !s.is_empty()) {
        tokens.refresh_token = Some(refresh.into());
    }
    tokens.expires_at = expires_at;
    if tokens.expires_at.is_some()
        && tokens.kind == AuthMethod::Copilot
        && tokens.refresh_token.is_none()
    {
        return Err(auth_error());
    }
    Ok(())
}
async fn github_sign_in(
    service: &SharedAi,
    cancel: &CancellationToken,
    events: &Channel<SignInEvent>,
) -> Result<Tokens> {
    let (client_id, _) =
        github_client_id(&read_config(&lock(service)?.support)?).ok_or_else(|| {
            AppError::new(
            "oauth_setup",
            "Register a GitHub OAuth app, enable its Device flow, then save its Client ID here.",
        )
        })?;
    let http = client()?;
    let value = github_json(
        http.post("https://github.com/login/device/code")
            .header("Accept", "application/json")
            .header("User-Agent", GITHUB_USER_AGENT)
            .form(&[
                ("client_id", client_id.as_str()),
                ("scope", "read:user copilot"),
            ])
            .send()
            .await
            .map_err(|_| auth_error())?,
    )
    .await?;
    let device = value["device_code"].as_str().ok_or_else(auth_error)?;
    let user = value["user_code"].as_str().ok_or_else(auth_error)?;
    let verify = value["verification_uri"].as_str().ok_or_else(auth_error)?;
    if verify != "https://github.com/login/device" {
        return Err(auth_error());
    }
    let _ = events.send(SignInEvent {
        label: "Authorize College Companion on GitHub using this code.".into(),
        device_code: Some(user.into()),
    });
    open_browser(&Url::parse(verify).unwrap())?;
    let mut interval = value["interval"].as_u64().unwrap_or(5).clamp(5, 30);
    let start = Instant::now();
    let granted = loop {
        if start.elapsed() > Duration::from_secs(600) {
            return Err(github_device_error("expired_token", None));
        }
        tokio::select! {_=cancel.cancelled()=>return Err(denied()),_=tokio::time::sleep(Duration::from_secs(interval))=>{}}
        let value = github_json(
            http.post("https://github.com/login/oauth/access_token")
                .header("Accept", "application/json")
                .header("User-Agent", GITHUB_USER_AGENT)
                .form(&[
                    ("client_id", client_id.as_str()),
                    ("device_code", device),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ])
                .send()
                .await
                .map_err(|_| auth_error())?,
        )
        .await?;
        match value["error"].as_str() {
            Some("authorization_pending") => continue,
            Some("slow_down") => {
                interval = value["interval"]
                    .as_u64()
                    .unwrap_or(interval + 5)
                    .clamp(interval, 60);
                continue;
            }
            Some(code) => return Err(github_device_error(code, None)),
            None => break value,
        }
    };
    let access = granted["access_token"].as_str().ok_or_else(auth_error)?;
    let identity = json_response(
        http.get("https://api.github.com/user")
            .bearer_auth(access)
            .header("User-Agent", GITHUB_USER_AGENT)
            .send()
            .await
            .map_err(|_| auth_error())?,
    )
    .await?;
    let mut tokens = Tokens {
        kind: AuthMethod::Copilot,
        client_id,
        client_secret: None,
        access_token: access.into(),
        refresh_token: None,
        id_token: None,
        expires_at: None,
        subject: identity["id"].as_u64().ok_or_else(auth_error)?.to_string(),
        account_name: identity["login"].as_str().ok_or_else(auth_error)?.into(),
        quota_project: None,
        scope: granted["scope"].as_str().unwrap_or("").into(),
    };
    update_tokens(&mut tokens, &granted)?;
    Ok(tokens)
}
pub async fn connect(
    service: SharedAi,
    kind: AuthMethod,
    events: Channel<SignInEvent>,
) -> Result<AiStatus> {
    lock(&service)?.check_auth(kind)?;
    if kind == AuthMethod::ApiKey {
        return Err(auth_error());
    }
    let cancel = CancellationToken::new();
    {
        let mut s = lock(&service)?;
        s.begin_maintenance()?;
        s.sign_in_cancel = Some(cancel.clone());
    }
    let _guard = FlowGuard(service.clone());
    let _ = events.send(SignInEvent {
        label: "Continue in your browser to authorize access.".into(),
        device_code: None,
    });
    let authorization = async {
        if kind == AuthMethod::Copilot {
            github_sign_in(&service, &cancel, &events).await
        } else {
            browser_sign_in(&service, kind, &cancel).await
        }
    };
    let tokens = tokio::select! { _ = cancel.cancelled()=>return Err(denied()), result=authorization=>result? };
    if cancel.is_cancelled() {
        return Err(denied());
    }
    let provider = match kind {
        AuthMethod::Chatgpt => Provider::Openai,
        AuthMethod::Google => Provider::Gemini,
        AuthMethod::Copilot => Provider::Copilot,
        _ => return Err(auth_error()),
    };
    let gateway = lock(&service)?.gateway.clone();
    let discovery = async {
        let catalog = if provider == Provider::Copilot {
            Some(super::copilot::catalog(&tokens.access_token).await?)
        } else {
            None
        };
        let ids = match &catalog {
            Some(models) => models.iter().map(|m| m.api_id.clone()).collect(),
            None => {
                gateway
                    .discover_authenticated(
                        provider,
                        &tokens.access_token,
                        kind,
                        tokens.quota_project.as_deref(),
                    )
                    .await?
            }
        };
        Ok::<_, AppError>((catalog, ids))
    };
    let (copilot_catalog, ids) =
        tokio::select! {_=cancel.cancelled()=>return Err(denied()),result=discovery=>result?};
    if cancel.is_cancelled() {
        return Err(denied());
    }
    let encoded = Zeroizing::new(serde_json::to_string(&tokens)?);
    let mut s = lock(&service)?;
    let id = Uuid::new_v4();
    s.secrets.put(id, &encoded)?;
    let previous = s
        .config
        .connections
        .iter()
        .find(|c| c.auth_method == kind)
        .map(|c| c.id);
    let mut config = s.config.clone();
    if let Some(old) = previous {
        config.connections.retain(|c| c.id != old);
        config.models.clear_connection(old);
    }
    config.connections.push(Connection {
        id,
        provider,
        label: match kind {
            AuthMethod::Chatgpt => "ChatGPT plan",
            AuthMethod::Google => "Google account",
            _ => "Copilot subscription",
        }
        .into(),
        model_ids: ids,
        checked_at: Utc::now(),
        auth_method: kind,
        account_name: Some(tokens.account_name.clone()),
    });
    if let Err(e) = s.persist(config) {
        let _ = s.secrets.delete(id);
        return Err(e);
    }
    if let Some(old) = previous {
        let _ = s.secrets.delete(old);
    }
    if let Some(models) = copilot_catalog {
        super::copilot::save_catalog(&mut s, models)?;
    }
    Ok(s.status())
}
pub async fn refresh_selected(service: &SharedAi) -> Result<()> {
    let ids = {
        let s = lock(service)?;
        Tier::ALL
            .iter()
            .filter_map(|t| s.config.models.get(*t).map(|b| b.connection_id))
            .collect::<std::collections::HashSet<_>>()
    };
    for id in ids {
        refresh_one(service, id).await?;
    }
    Ok(())
}
pub async fn refresh_one(service: &SharedAi, id: Uuid) -> Result<()> {
    let (mut tokens, secrets) = {
        let s = lock(service)?;
        let Some(c) = s.config.connections.iter().find(|c| c.id == id) else {
            return Ok(());
        };
        if c.auth_method == AuthMethod::ApiKey {
            return Ok(());
        }
        (
            serde_json::from_str::<Tokens>(&s.secrets.get(id)?).map_err(|_| auth_error())?,
            s.secrets.clone(),
        )
    };
    if tokens
        .expires_at
        .is_none_or(|t| t > Utc::now().timestamp() + 90)
    {
        return Ok(());
    }
    {
        lock(service)?.begin_maintenance()?;
    }
    let _guard = FlowGuard(service.clone());
    let refresh = tokens.refresh_token.as_deref().ok_or_else(|| {
        AppError::new(
            "sign_in_required",
            "This account needs authorization again. Click Connect in Models & providers.",
        )
    })?;
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("client_id", tokens.client_id.as_str()),
        ("refresh_token", refresh),
    ];
    if tokens.kind == AuthMethod::Chatgpt {
        form.push(("resource", RESOURCE));
    } else if let Some(secret) = &tokens.client_secret {
        form.push(("client_secret", secret));
    }
    let http = client()?;
    let value = json_response(
        http.post(token_endpoint(tokens.kind))
            .header("Accept", "application/json")
            .form(&form)
            .send()
            .await
            .map_err(|_| auth_error())?,
    )
    .await?;
    if let Some(token) = value["id_token"].as_str() {
        let identity = verify_identity(&http, tokens.kind, token, &tokens.client_id, None).await?;
        if identity.sub != tokens.subject {
            return Err(auth_error());
        }
        tokens.id_token = Some(token.into());
    }
    update_tokens(&mut tokens, &value)?;
    secrets.put(id, &Zeroizing::new(serde_json::to_string(&tokens)?))
}
pub async fn revoke(service: &SharedAi, id: Uuid) -> Result<()> {
    let tokens = {
        let s = lock(service)?;
        let Some(c) = s.config.connections.iter().find(|c| c.id == id) else {
            return Ok(());
        };
        if c.auth_method == AuthMethod::ApiKey {
            return Ok(());
        }
        serde_json::from_str::<Tokens>(&s.secrets.get(id)?).map_err(|_| auth_error())?
    };
    if tokens.kind == AuthMethod::Chatgpt {
        if let Some(refresh) = &tokens.refresh_token {
            let http = client()?;
            let metadata = json_response(
                http.get("https://auth.openai.com/.well-known/openid-configuration")
                    .send()
                    .await
                    .map_err(|_| auth_error())?,
            )
            .await?;
            let url = Url::parse(
                metadata["revocation_endpoint"]
                    .as_str()
                    .ok_or_else(auth_error)?,
            )
            .map_err(|_| auth_error())?;
            if url.scheme() != "https" || url.host_str() != Some("auth.openai.com") {
                return Err(auth_error());
            }
            let response = http
                .post(url)
                .form(&[
                    ("token", refresh.as_str()),
                    ("token_type_hint", "refresh_token"),
                    ("client_id", tokens.client_id.as_str()),
                ])
                .send()
                .await
                .map_err(|_| auth_error())?;
            if !response.status().is_success() {
                return Err(AppError::new("oauth_revoke","Remote sign-out could not be confirmed. Disconnect the app in ChatGPT settings, then retry."));
            }
        }
    }
    Ok(())
}
pub async fn disconnect(service: SharedAi, id: Uuid) -> Result<AiStatus> {
    lock(&service)?.begin_maintenance()?;
    let _guard = FlowGuard(service.clone());
    revoke(&service, id).await?;
    let mut state = lock(&service)?;
    state.end_maintenance();
    state.disconnect(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn copilot_device_tokens_rotate_and_support_legacy_nonexpiring_grants() {
        let mut tokens = Tokens {
            kind: AuthMethod::Copilot,
            client_id: "fixture-client".into(),
            client_secret: None,
            access_token: "old-access".into(),
            refresh_token: None,
            id_token: None,
            expires_at: None,
            subject: "123".into(),
            account_name: "fixture".into(),
            quota_project: None,
            scope: "read:user copilot".into(),
        };
        assert_eq!(
            token_endpoint(tokens.kind),
            "https://github.com/login/oauth/access_token"
        );
        let initial = serde_json::json!({"access_token":"initial-access","refresh_token":"initial-refresh","expires_in":28800,"token_type":"bearer","scope":"copilot,read:user"});
        update_tokens(&mut tokens, &initial).unwrap();
        assert_eq!(tokens.refresh_token.as_deref(), Some("initial-refresh"));
        assert!(tokens.expires_at.unwrap() > Utc::now().timestamp() + 28_000);
        let rotated = serde_json::json!({"access_token":"new-access","refresh_token":"new-refresh","expires_in":28800,"token_type":"bearer"});
        update_tokens(&mut tokens, &rotated).unwrap();
        assert_eq!(tokens.access_token, "new-access");
        assert_eq!(tokens.refresh_token.as_deref(), Some("new-refresh"));
        assert!(update_tokens(&mut tokens, &serde_json::json!({"access_token":"wrong-scope","expires_in":28800,"token_type":"bearer","scope":"read:user"})).is_err());
        assert_eq!(tokens.access_token, "new-access");
        update_tokens(&mut tokens, &serde_json::json!({"access_token":"legacy-access","token_type":"bearer","scope":"copilot read:user"})).unwrap();
        assert!(tokens.expires_at.is_none());
    }
    #[tokio::test]
    async fn loopback_listener_rejects_wrong_state_then_accepts_one_valid_callback() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let cancel = CancellationToken::new();
        let task = tokio::spawn(async move {
            callback(listener, "expected", Some("registered"), &cancel).await
        });
        for (state, status) in [("wrong", "400 Bad Request"), ("expected", "200 OK")] {
            let mut socket = tokio::net::TcpStream::connect(address).await.unwrap();
            socket.write_all(format!("GET /auth/callback?state={state}&code=fixture-code HTTP/1.1\r\nHost: {address}\r\n\r\n").as_bytes()).await.unwrap();
            let mut response = String::new();
            socket.read_to_string(&mut response).await.unwrap();
            assert!(response.contains(status));
        }
        assert_eq!(
            task.await.unwrap().unwrap(),
            ("fixture-code".into(), "registered".into())
        );
    }
    #[test]
    fn desktop_client_import_keeps_secret_out_of_settings_and_rejects_web_clients() {
        let support = tempfile::tempdir().unwrap();
        let files = tempfile::tempdir().unwrap();
        let mut service =
            AiService::new(support.path().into(), Some("http://127.0.0.1:9".into())).unwrap();
        let file = files.path().join("desktop.json");
        fs::write(&file,serde_json::to_vec(&serde_json::json!({"installed":{"client_id":"fixture.apps.googleusercontent.com","client_secret":"fixture-desktop-secret","project_id":"fixture-college"}})).unwrap()).unwrap();
        assert!(
            import_google(&mut service, &file)
                .unwrap()
                .google_configured
        );
        let text = fs::read_to_string(support.path().join("oauth-registration.json")).unwrap();
        assert!(!text.contains("fixture-desktop-secret"));
        let config = read_config(support.path()).unwrap();
        assert_eq!(
            service
                .secrets
                .get(config.google.unwrap().secret_id)
                .unwrap()
                .as_str(),
            "fixture-desktop-secret"
        );
        fs::write(&file,r#"{"web":{"client_id":"web.apps.googleusercontent.com","client_secret":"not-a-desktop-client"}}"#).unwrap();
        assert!(import_google(&mut service, &file).is_err());
        assert!(setup(&service).unwrap().google_configured);
    }
    #[test]
    fn rejects_cross_attempt_callbacks_duplicate_fields_and_client_swaps() {
        assert_eq!(
            callback_values(
                "GET /auth/callback?state=s&code=c&client_id=oaiapp_1 HTTP/1.1\r\n\r\n",
                "s",
                None
            )
            .unwrap(),
            ("c".into(), "oaiapp_1".into())
        );
        for request in [
            "GET /auth/callback?state=wrong&code=c&client_id=oaiapp_1 HTTP/1.1",
            "GET /auth/callback?state=s&state=s&code=c&client_id=oaiapp_1 HTTP/1.1",
            "GET /auth/callback?state=s&code=c&client_id=dynamic_agent_client HTTP/1.1",
            "GET /other?state=s&code=c&client_id=oaiapp_1 HTTP/1.1",
        ] {
            assert!(callback_values(request, "s", None).is_err());
        }
        assert!(callback_values(
            "GET /auth/callback?state=s&code=c&client_id=other HTTP/1.1",
            "s",
            Some("saved")
        )
        .is_err());
        assert_eq!(
            callback_values(
                "GET /auth/callback?state=s&error=access_denied HTTP/1.1",
                "s",
                Some("saved")
            )
            .unwrap_err()
            .code,
            "oauth_canceled"
        );
    }
    #[test]
    fn github_client_id_is_trimmed_unquoted_and_validated() {
        for raw in [
            "Ov23liAbCdEf123456",
            "  Ov23liAbCdEf123456\n",
            "\"Ov23liAbCdEf123456\"",
            "'Ov23liAbCdEf123456'",
            " \u{201C}Ov23liAbCdEf123456\u{201D} ",
            "`\"Ov23liAbCdEf123456\"`",
        ] {
            assert_eq!(
                sanitize_client_id(raw).as_deref(),
                Some("Ov23liAbCdEf123456"),
                "{raw:?}"
            );
        }
        assert_eq!(
            sanitize_client_id("Iv1.abcdef0123456789").as_deref(),
            Some("Iv1.abcdef0123456789")
        );
        for raw in [
            "",
            "   ",
            "\"\"",
            "short",
            "has space inside",
            "secret=abc12345",
            &"x".repeat(161),
        ] {
            assert!(sanitize_client_id(raw).is_none(), "{raw:?}");
        }
    }
    #[test]
    fn saved_client_id_overrides_the_built_in_default() {
        assert_eq!(resolve_github_client_id(None, None), None);
        assert_eq!(
            resolve_github_client_id(None, Some("Ov23liBuiltIn0001")),
            Some(("Ov23liBuiltIn0001".into(), true))
        );
        assert_eq!(
            resolve_github_client_id(Some(" \"Ov23liSaved00001\" "), Some("Ov23liBuiltIn0001")),
            Some(("Ov23liSaved00001".into(), false))
        );
        // A damaged saved value falls back to the build default instead of blocking sign-in.
        assert_eq!(
            resolve_github_client_id(Some("not valid!"), Some("Ov23liBuiltIn0001")),
            Some(("Ov23liBuiltIn0001".into(), true))
        );
        assert_eq!(
            resolve_github_client_id(Some("not valid!"), Some("  ")),
            None
        );
    }
    #[test]
    fn configure_github_saves_a_sanitized_override() {
        let support = tempfile::tempdir().unwrap();
        let mut service =
            AiService::new(support.path().into(), Some("http://127.0.0.1:9".into())).unwrap();
        let setup = configure_github(&mut service, "  \"Ov23liSaved00001\"\n".into()).unwrap();
        assert_eq!(setup.github_client_id.as_deref(), Some("Ov23liSaved00001"));
        assert!(!setup.github_client_id_built_in);
        assert_eq!(
            read_config(support.path())
                .unwrap()
                .github_client_id
                .as_deref(),
            Some("Ov23liSaved00001")
        );
        assert_eq!(
            configure_github(&mut service, "two words".into())
                .err()
                .unwrap()
                .code,
            "validation"
        );
    }
    #[test]
    fn github_device_flow_errors_are_specific_and_actionable() {
        let code = |status: u16, body: serde_json::Value| {
            github_reply(status, Some(body)).unwrap_err().code
        };
        assert_eq!(
            code(
                200,
                serde_json::json!({"error":"device_flow_disabled","error_description":"Device Flow must be explicitly enabled for this App"})
            ),
            "oauth_github_device_flow_disabled"
        );
        assert_eq!(
            code(
                200,
                serde_json::json!({"error":"incorrect_client_credentials"})
            ),
            "oauth_github_client_id"
        );
        assert_eq!(
            code(400, serde_json::json!({"error":"unauthorized_client"})),
            "oauth_github_unauthorized"
        );
        assert_eq!(
            code(200, serde_json::json!({"error":"access_denied"})),
            "oauth_canceled"
        );
        assert_eq!(
            code(200, serde_json::json!({"error":"expired_token"})),
            "oauth_github_expired"
        );
        assert_eq!(
            code(404, serde_json::json!({"message":"Not Found"})),
            "oauth_github_client_id"
        );
        assert_eq!(
            github_reply(404, None).unwrap_err().code,
            "oauth_github_client_id"
        );
        assert_eq!(github_reply(500, None).unwrap_err().code, "oauth_failed");
        let unknown = github_reply(200, Some(serde_json::json!({"error":"something_new","error_description":"Detail\u{0007} here"}))).unwrap_err();
        assert_eq!(unknown.code, "oauth_github_failed");
        assert!(unknown.message.contains("Detail here"));
        // Polling states pass through to the caller's loop.
        for pending in ["authorization_pending", "slow_down"] {
            assert_eq!(
                github_reply(200, Some(serde_json::json!({"error":pending}))).unwrap()["error"],
                pending
            );
        }
        let granted = serde_json::json!({"access_token":"t","token_type":"bearer","scope":"copilot,read:user"});
        assert_eq!(github_reply(200, Some(granted.clone())).unwrap(), granted);
    }
}
