//! TLS data transport. A short-lived SPAKE2 exchange authenticates the six-digit code
//! and binds both device certificates before either side accepts sync credentials.
pub mod setup;
use super::{engine, runtime};
use crate::{
    error::{AppError, Result},
    storage::{atomic_json, read_json},
    workspace::Context,
};
use axum::{
    extract::{ConnectInfo, DefaultBodyLimit, Path as AxumPath, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use futures_util::StreamExt;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::{
    collections::BTreeMap,
    fs,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::Manager;
use uuid::Uuid;
use zeroize::Zeroizing;
#[cfg(target_os = "macos")]
const SERVICE: &str = "dev.manuelr.college-companion.sync";
const DNS: &str = "_collegecompanion._tcp.local.";
type HmacSha256 = Hmac<Sha256>;
fn failure() -> AppError {
    AppError::new("lan_unavailable","The paired computer could not be reached securely. Check its address, sync settings, and local-network permission, then try again.")
}
fn pairing_error() -> AppError {
    AppError::new("pairing_failed","Pairing failed or expired. Generate a new six-digit code on the other computer and try again.")
}
pub fn local_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}
fn address(value: &str) -> Result<SocketAddr> {
    let addr: SocketAddr = value.trim().parse().map_err(|_| failure())?;
    if !local_address(addr.ip()) || addr.port() == 0 {
        return Err(failure());
    }
    Ok(addr)
}
fn put_secret(id: Uuid, value: &str) -> Result<()> {
    #[cfg(any(test, debug_assertions))]
    if cfg!(test) || std::env::var_os("COLLEGE_COMPANION_TEST_HOME").is_some() {
        TEST_KEYS
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| failure())?
            .insert(id, value.into());
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    return security_framework::passwords::set_generic_password(
        SERVICE,
        &id.to_string(),
        value.as_bytes(),
    )
    .map_err(|_| {
        AppError::new(
            "keychain_unavailable",
            "Allow College Companion to store the sync credential in Keychain.",
        )
    });
    #[cfg(target_os = "windows")]
    {
        crate::windows_secrets::put("sync", id, value)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (id, value);
        Err(failure())
    }
}
fn secret(id: Uuid) -> Result<Zeroizing<String>> {
    #[cfg(any(test, debug_assertions))]
    if cfg!(test) || std::env::var_os("COLLEGE_COMPANION_TEST_HOME").is_some() {
        return TEST_KEYS
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| failure())?
            .get(&id)
            .cloned()
            .map(Zeroizing::new)
            .ok_or_else(failure);
    }
    #[cfg(target_os = "macos")]
    {
        use security_framework::passwords::{generic_password, PasswordOptions};
        let bytes = Zeroizing::new(
            generic_password(PasswordOptions::new_generic_password(
                SERVICE,
                &id.to_string(),
            ))
            .map_err(|_| failure())?,
        );
        Ok(Zeroizing::new(
            std::str::from_utf8(&bytes)
                .map_err(|_| failure())?
                .to_string(),
        ))
    }
    #[cfg(target_os = "windows")]
    {
        crate::windows_secrets::get("sync", id)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = id;
        Err(failure())
    }
}
#[cfg(any(test, debug_assertions))]
static TEST_KEYS: std::sync::OnceLock<Mutex<BTreeMap<Uuid, String>>> = std::sync::OnceLock::new();
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Peer {
    pub id: Uuid,
    pub library_id: Uuid,
    pub name: String,
    pub certificate: String,
    pub endpoint: String,
}
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PeerSummary {
    pub id: Uuid,
    pub name: String,
    pub endpoint: String,
}
impl Peer {
    pub fn summary(&self) -> PeerSummary {
        PeerSummary {
            id: self.id,
            name: self.name.clone(),
            endpoint: self.endpoint.clone(),
        }
    }
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovered {
    pub name: String,
    pub address: String,
    pub device_id: Uuid,
}
struct Offer {
    code: Zeroizing<String>,
    expires: Instant,
    attempts: u8,
    pending: BTreeMap<Uuid, Pending>,
}
struct Pending {
    key: Zeroizing<Vec<u8>>,
    transcript: Vec<u8>,
    peer: Peer,
}
#[derive(Clone, Default)]
pub struct Runtime {
    pub setup: setup::Runtime,
    pub port: Arc<Mutex<Option<u16>>>,
    pub discovered: Arc<Mutex<BTreeMap<String, Discovered>>>,
    offer: Arc<Mutex<Option<Offer>>>,
    pub started: Arc<tokio::sync::Mutex<bool>>,
    server: Arc<Mutex<Option<axum_server::Handle<SocketAddr>>>>,
    daemon: Arc<Mutex<Option<mdns_sd::ServiceDaemon>>>,
}
fn peers_path(context: &Context) -> Result<PathBuf> {
    Ok(context
        .support
        .join("libraries")
        .join(context.library()?.id.to_string())
        .join("peers.json"))
}
pub fn peers(context: &Context) -> Result<Vec<Peer>> {
    let path = peers_path(context)?;
    if path.try_exists()? {
        read_json(&path)
    } else {
        Ok(vec![])
    }
}
fn store_peer(context: &Context, peer: Peer, key: &[u8]) -> Result<()> {
    let mut values = peers(context)?;
    values.retain(|p| p.id != peer.id);
    if values.len() >= 32 {
        return Err(pairing_error());
    }
    put_secret(
        Uuid::new_v5(&context.library()?.id, peer.id.as_bytes()),
        &B64.encode(key),
    )?;
    values.push(peer);
    let path = peers_path(context)?;
    fs::create_dir_all(path.parent().unwrap())?;
    atomic_json(&path, &values, true)
}
pub fn forget(context: &Context, id: Uuid) -> Result<()> {
    let mut values = peers(context)?;
    values.retain(|p| p.id != id);
    atomic_json(&peers_path(context)?, &values, true)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PublicIdentity {
    device_id: Uuid,
    library_id: Uuid,
    name: String,
    certificate: String,
    port: u16,
}
fn cert(context: &Context) -> Result<String> {
    let path = context.support.join("sync-certificate.json");
    if path.try_exists()? {
        let value: serde_json::Value = read_json(&path)?;
        return value
            .get("certificate")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(failure);
    }
    let certificate = rcgen::generate_simple_self_signed(vec!["college-companion.local".into()])
        .map_err(|_| failure())?;
    put_secret(context.device, &certificate.signing_key.serialize_pem())?;
    let pem = certificate.cert.pem();
    atomic_json(
        &path,
        &serde_json::json!({"schemaVersion":1,"certificate":pem}),
        false,
    )?;
    Ok(pem)
}
fn identity(app: &tauri::AppHandle) -> Result<PublicIdentity> {
    let context = runtime::context(app)?;
    let config = runtime::config(&context)?;
    if !config.enabled || !config.lan_enabled {
        return Err(failure());
    }
    let runtime = app.state::<runtime::Runtime>();
    let port = runtime
        .lan
        .port
        .lock()
        .map_err(|_| failure())?
        .ok_or_else(failure)?;
    Ok(PublicIdentity {
        device_id: context.device,
        library_id: context.library()?.id,
        name: config.device_name,
        certificate: cert(&context)?,
        port,
    })
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairOffer {
    pub code: String,
    pub expires_in_seconds: u32,
    pub port: u16,
}
pub async fn offer(app: &tauri::AppHandle) -> Result<PairOffer> {
    start(app.clone()).await?;
    let info = identity(app)?;
    let random = Uuid::new_v4();
    let number = u32::from_be_bytes(random.as_bytes()[..4].try_into().unwrap()) % 1_000_000;
    let code = format!("{number:06}");
    *app.state::<runtime::Runtime>()
        .lan
        .offer
        .lock()
        .map_err(|_| failure())? = Some(Offer {
        code: Zeroizing::new(code.clone()),
        expires: Instant::now() + Duration::from_secs(120),
        attempts: 0,
        pending: BTreeMap::new(),
    });
    Ok(PairOffer {
        code,
        expires_in_seconds: 120,
        port: info.port,
    })
}
fn proof(key: &[u8], label: &str, transcript: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts all key lengths");
    mac.update(label.as_bytes());
    mac.update(transcript);
    mac.finalize().into_bytes().to_vec()
}
fn verify(key: &[u8], label: &str, transcript: &[u8], encoded: &str) -> Result<()> {
    let bytes = B64.decode(encoded).map_err(|_| pairing_error())?;
    let mut mac = HmacSha256::new_from_slice(key).map_err(|_| pairing_error())?;
    mac.update(label.as_bytes());
    mac.update(transcript);
    mac.verify_slice(&bytes).map_err(|_| pairing_error())
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PairStart {
    identity: PublicIdentity,
    message: String,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PairChallenge {
    id: Uuid,
    message: String,
    proof: String,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PairFinish {
    id: Uuid,
    proof: String,
}
type HttpResult<T> = std::result::Result<Json<T>, (StatusCode, Json<serde_json::Value>)>;
fn http_error(_: AppError) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::CONFLICT,
        Json(
            serde_json::json!({"error":"Secure transfer is unavailable, busy, or not authorized."}),
        ),
    )
}
async fn hello(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
) -> HttpResult<PublicIdentity> {
    if !local_address(remote.ip()) {
        return Err(http_error(failure()));
    }
    let runtime = app.state::<runtime::Runtime>();
    let offer = runtime
        .lan
        .offer
        .lock()
        .map_err(|_| http_error(failure()))?;
    if offer
        .as_ref()
        .is_none_or(|o| o.expires < Instant::now() || o.attempts >= 5)
    {
        return Err(http_error(pairing_error()));
    }
    identity(&app).map(Json).map_err(http_error)
}
async fn pair_start(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    Json(input): Json<PairStart>,
) -> HttpResult<PairChallenge> {
    (|| -> Result<_> {
        if !local_address(remote.ip()) {
            return Err(pairing_error());
        }
        let own = identity(&app)?;
        if input.identity.device_id == own.device_id
            || input.identity.library_id != own.library_id
            || input.identity.name.len() > 100
            || input.identity.certificate.len() > 10000
            || input.identity.port == 0
            || input.message.len() > 100
        {
            return Err(pairing_error());
        }
        reqwest::Certificate::from_pem(input.identity.certificate.as_bytes())
            .map_err(|_| pairing_error())?;
        let runtime = app.state::<runtime::Runtime>();
        let mut guard = runtime.lan.offer.lock().map_err(|_| failure())?;
        let offer = guard.as_mut().ok_or_else(pairing_error)?;
        if offer.expires < Instant::now() || offer.attempts >= 5 {
            return Err(pairing_error());
        }
        offer.attempts += 1;
        let (spake, message) = Spake2::<Ed25519Group>::start_b(
            &Password::new(offer.code.as_bytes()),
            &Identity::new(input.identity.device_id.as_bytes()),
            &Identity::new(own.device_id.as_bytes()),
        );
        let key = Zeroizing::new(
            spake
                .finish(&B64.decode(&input.message).map_err(|_| pairing_error())?)
                .map_err(|_| pairing_error())?,
        );
        let transcript = serde_json::to_vec(&(&input.identity, &own))?;
        let id = Uuid::new_v4();
        let response = PairChallenge {
            id,
            message: B64.encode(message),
            proof: B64.encode(proof(&key, "server", &transcript)),
        };
        offer.pending.insert(
            id,
            Pending {
                key,
                transcript,
                peer: Peer {
                    id: input.identity.device_id,
                    library_id: own.library_id,
                    name: input.identity.name,
                    certificate: input.identity.certificate,
                    endpoint: SocketAddr::new(remote.ip(), input.identity.port).to_string(),
                },
            },
        );
        Ok(response)
    })()
    .map(Json)
    .map_err(http_error)
}
async fn pair_finish(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    Json(input): Json<PairFinish>,
) -> HttpResult<String> {
    (|| -> Result<_> {
        if !local_address(remote.ip()) {
            return Err(pairing_error());
        }
        let _ = identity(&app)?;
        let runtime = app.state::<runtime::Runtime>();
        let mut guard = runtime.lan.offer.lock().map_err(|_| failure())?;
        let offer = guard.as_mut().ok_or_else(pairing_error)?;
        if offer.expires < Instant::now() {
            return Err(pairing_error());
        }
        let pending = offer.pending.remove(&input.id).ok_or_else(pairing_error)?;
        if address(&pending.peer.endpoint)?.ip() != remote.ip() {
            return Err(pairing_error());
        }
        verify(&pending.key, "client", &pending.transcript, &input.proof)?;
        store_peer(
            &runtime::context(&app)?,
            pending.peer,
            &proof(&pending.key, "transport", &pending.transcript),
        )?;
        let confirmation = B64.encode(proof(&pending.key, "complete", &pending.transcript));
        *guard = None;
        super::wake();
        Ok(confirmation)
    })()
    .map(Json)
    .map_err(http_error)
}
async fn response_json<T: serde::de::DeserializeOwned>(
    response: reqwest::Response,
    limit: usize,
) -> Result<T> {
    if !response.status().is_success()
        || response.content_length().is_some_and(|n| n > limit as u64)
    {
        return Err(failure());
    }
    let mut stream = response.bytes_stream();
    let mut bytes = vec![];
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| failure())?;
        if bytes.len() + chunk.len() > limit {
            return Err(failure());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| failure())
}
pub async fn pair(app: &tauri::AppHandle, endpoint: String, code: String) -> Result<()> {
    if code.len() != 6 || !code.bytes().all(|c| c.is_ascii_digit()) {
        return Err(pairing_error());
    }
    start(app.clone()).await?;
    let endpoint = address(&endpoint)?;
    let own = identity(app)?;
    // This client is used ONLY for PAKE messages. No files or bearer credentials go over unverified TLS.
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| failure())?;
    let url = format!("https://{endpoint}");
    let remote: PublicIdentity = response_json(
        client
            .get(format!("{url}/pair/hello"))
            .send()
            .await
            .map_err(|_| failure())?,
        20000,
    )
    .await?;
    if remote.library_id != own.library_id
        || remote.device_id == own.device_id
        || remote.certificate.len() > 10000
        || remote.name.len() > 100
    {
        return Err(AppError::new("pairing_library","Both computers must first open the same full-library bundle. Pairing never replaces a different working library."));
    }
    let (spake, message) = Spake2::<Ed25519Group>::start_a(
        &Password::new(code.as_bytes()),
        &Identity::new(own.device_id.as_bytes()),
        &Identity::new(remote.device_id.as_bytes()),
    );
    let challenge: PairChallenge = response_json(
        client
            .post(format!("{url}/pair/start"))
            .json(&PairStart {
                identity: own.clone(),
                message: B64.encode(message),
            })
            .send()
            .await
            .map_err(|_| failure())?,
        2000,
    )
    .await?;
    let key = Zeroizing::new(
        spake
            .finish(
                &B64.decode(&challenge.message)
                    .map_err(|_| pairing_error())?,
            )
            .map_err(|_| pairing_error())?,
    );
    let transcript = serde_json::to_vec(&(&own, &remote))?;
    verify(&key, "server", &transcript, &challenge.proof)?;
    let confirmation: String = response_json(
        client
            .post(format!("{url}/pair/finish"))
            .json(&PairFinish {
                id: challenge.id,
                proof: B64.encode(proof(&key, "client", &transcript)),
            })
            .send()
            .await
            .map_err(|_| failure())?,
        2000,
    )
    .await?;
    verify(&key, "complete", &transcript, &confirmation)?;
    store_peer(
        &runtime::context(app)?,
        Peer {
            id: remote.device_id,
            library_id: remote.library_id,
            name: remote.name,
            certificate: remote.certificate,
            endpoint: endpoint.to_string(),
        },
        &proof(&key, "transport", &transcript),
    )?;
    super::wake();
    Ok(())
}
fn authorize(app: &tauri::AppHandle, headers: &HeaderMap, remote: SocketAddr) -> Result<Context> {
    if !local_address(remote.ip()) {
        return Err(failure());
    }
    let _ = identity(app)?;
    let context = runtime::context(app)?;
    let id = headers
        .get("x-cc-device")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(failure)?;
    let peer = peers(&context)?
        .into_iter()
        .find(|p| p.id == id && Some(p.library_id) == context.library().ok().map(|l| l.id))
        .ok_or_else(failure)?;
    let expected = secret(Uuid::new_v5(&peer.library_id, peer.id.as_bytes()))?;
    let actual = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or_else(failure)?;
    // Constant-time MAC comparison without exposing either credential to IPC or logs.
    let check = proof(expected.as_bytes(), "authorize", b"college-companion");
    let mut mac = HmacSha256::new_from_slice(actual.as_bytes()).map_err(|_| failure())?;
    mac.update(b"authorize");
    mac.update(b"college-companion");
    mac.verify_slice(&check).map_err(|_| failure())?;
    Ok(context)
}
async fn manifest(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> HttpResult<engine::Snapshot> {
    authorize(&app, &headers, remote)
        .and_then(|_| runtime::snapshot(&app))
        .map(Json)
        .map_err(http_error)
}
async fn receive_snapshot(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(incoming): Json<engine::Snapshot>,
) -> HttpResult<engine::Applied> {
    let context = authorize(&app, &headers, remote).map_err(http_error)?;
    if headers.get("x-cc-device").and_then(|s| s.to_str().ok())
        != Some(incoming.device_id.to_string().as_str())
    {
        return Err(http_error(failure()));
    }
    let objects = engine::objects(&context).map_err(http_error)?;
    runtime::apply(&app, &incoming, &objects)
        .map(Json)
        .map_err(http_error)
}
async fn object_get(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    AxumPath(hash): AxumPath<String>,
) -> Response {
    let result = (|| -> Result<_> {
        let ctx = authorize(&app, &headers, remote)?;
        let manifest = engine::manifest(&ctx)?;
        if !manifest
            .files
            .values()
            .any(|s| !s.tombstone && s.sha256 == hash)
        {
            return Err(failure());
        }
        engine::object_path(&engine::objects(&ctx)?, &hash)
    })();
    match result {
        Ok(path) => match tokio::fs::File::open(path).await {
            Ok(file) => axum::body::Body::from_stream(tokio_util::io::ReaderStream::new(file))
                .into_response(),
            Err(_) => StatusCode::NOT_FOUND.into_response(),
        },
        Err(error) => http_error(error).into_response(),
    }
}
async fn object_head(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    AxumPath(hash): AxumPath<String>,
) -> StatusCode {
    let result = (|| -> Result<bool> {
        let ctx = authorize(&app, &headers, remote)?;
        let file = engine::object_path(&engine::objects(&ctx)?, &hash)?;
        Ok(file.try_exists()?)
    })();
    match result {
        Ok(true) => StatusCode::OK,
        Ok(false) => StatusCode::NOT_FOUND,
        Err(_) => StatusCode::FORBIDDEN,
    }
}
async fn object_put(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    AxumPath(hash): AxumPath<String>,
    body: axum::body::Body,
) -> Response {
    let result = async {
        use tokio::io::AsyncWriteExt;
        let ctx = authorize(&app, &headers, remote)?;
        let folder = engine::objects(&ctx)?;
        let destination = engine::object_path(&folder, &hash)?;
        let staging = tempfile::NamedTempFile::new_in(&folder)?;
        let mut file = tokio::fs::File::from_std(staging.reopen()?);
        let mut stream = body.into_data_stream();
        let mut size = 0u64;
        let mut digest = Sha256::new();
        while let Some(bytes) = stream.next().await {
            let bytes = bytes.map_err(|_| failure())?;
            size += bytes.len() as u64;
            if size > 8 * 1024 * 1024 * 1024 {
                return Err(failure());
            }
            digest.update(&bytes);
            file.write_all(&bytes).await?;
        }
        file.sync_all().await?;
        drop(file);
        if format!("{:x}", digest.finalize()) != hash {
            return Err(failure());
        }
        staging.persist(destination).map_err(|e| e.error)?;
        Ok::<_, AppError>(())
    }
    .await;
    match result {
        Ok(()) => StatusCode::OK.into_response(),
        Err(e) => http_error(e).into_response(),
    }
}
pub async fn start(app: tauri::AppHandle) -> Result<()> {
    let runtime = app.state::<runtime::Runtime>().lan.clone();
    let mut started = runtime.started.lock().await;
    if *started {
        return Ok(());
    }
    let context = runtime::context(&app)?;
    let configuration = runtime::config(&context)?;
    if !configuration.enabled || !configuration.lan_enabled {
        return Err(failure());
    }
    let certificate = cert(&context)?;
    let key = secret(context.device)?;
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let tls = axum_server::tls_rustls::RustlsConfig::from_pem(
        certificate.as_bytes().to_vec(),
        key.as_bytes().to_vec(),
    )
    .await
    .map_err(|_| failure())?;
    let listener = std::net::TcpListener::bind("0.0.0.0:0")?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    *runtime.port.lock().map_err(|_| failure())? = Some(port);
    let router = Router::new()
        .route("/setup/hello", get(setup::hello))
        .route("/setup/start", post(setup::begin))
        .route("/setup/finish", post(setup::finish))
        .route("/setup/library", get(setup::download))
        .route("/setup/complete", post(setup::complete))
        .route("/pair/hello", get(hello))
        .route("/pair/start", post(pair_start))
        .route("/pair/finish", post(pair_finish))
        .route(
            "/manifest",
            get(manifest)
                .post(receive_snapshot)
                .layer(DefaultBodyLimit::max(32 * 1024 * 1024)),
        )
        .route(
            "/objects/{hash}",
            get(object_get)
                .head(object_head)
                .put(object_put)
                .layer(DefaultBodyLimit::disable()),
        )
        .layer(DefaultBodyLimit::max(32000))
        .with_state(app.clone());
    let handle = axum_server::Handle::new();
    *runtime.server.lock().map_err(|_| failure())? = Some(handle.clone());
    tauri::async_runtime::spawn(async move {
        if let Ok(server) = axum_server::from_tcp_rustls(listener, tls) {
            let _ = server
                .handle(handle)
                .serve(router.into_make_service_with_connect_info::<SocketAddr>())
                .await;
        }
    });
    *started = true;
    // Discovery is advisory; every actual data connection uses the paired certificate and native credential.
    let discovery = runtime.discovered.clone();
    let daemon_slot = runtime.daemon.clone();
    let own = context.device;
    let name = runtime::config(&context)?.device_name;
    tauri::async_runtime::spawn(async move {
        let Ok(daemon) = mdns_sd::ServiceDaemon::new() else {
            return;
        };
        if let Ok(mut slot) = daemon_slot.lock() {
            *slot = Some(daemon.clone());
        }
        let id = own.to_string();
        let properties = [("device", id.as_str()), ("name", name.as_str())];
        if let Ok(service) = mdns_sd::ServiceInfo::new(
            DNS,
            &id,
            &format!("cc-{}.local.", &id[..8]),
            "",
            port,
            &properties[..],
        ) {
            let _ = daemon.register(service.enable_addr_auto());
        }
        let Ok(events) = daemon.browse(DNS) else {
            return;
        };
        while let Ok(event) = events.recv_async().await {
            match event {
                mdns_sd::ServiceEvent::ServiceResolved(info) => {
                    let Some(id) = info
                        .get_property_val_str("device")
                        .and_then(|s| Uuid::parse_str(s).ok())
                    else {
                        continue;
                    };
                    if id == own {
                        continue;
                    }
                    let name = info
                        .get_property_val_str("name")
                        .unwrap_or("Nearby computer")
                        .chars()
                        .take(100)
                        .collect::<String>();
                    let endpoint = info
                        .get_addresses_v4()
                        .into_iter()
                        .find(|ip| local_address(IpAddr::V4(*ip)))
                        .map(|ip| SocketAddr::new(IpAddr::V4(ip), info.port).to_string());
                    if let Some(address) = endpoint {
                        if let Ok(mut values) = discovery.lock() {
                            if values.len() < 64 {
                                values.insert(
                                    info.fullname,
                                    Discovered {
                                        name,
                                        address,
                                        device_id: id,
                                    },
                                );
                            }
                        }
                    }
                }
                mdns_sd::ServiceEvent::ServiceRemoved(_, name) => {
                    if let Ok(mut values) = discovery.lock() {
                        values.remove(&name);
                    }
                }
                _ => {}
            }
        }
    });
    Ok(())
}
pub async fn stop(app: &tauri::AppHandle) {
    let runtime = app.state::<runtime::Runtime>().lan.clone();
    let mut started = runtime.started.lock().await;
    runtime.setup.revoke();
    if let Ok(mut server) = runtime.server.lock() {
        if let Some(handle) = server.take() {
            handle.graceful_shutdown(Some(Duration::from_secs(2)));
        }
    }
    if let Ok(mut daemon) = runtime.daemon.lock() {
        if let Some(daemon) = daemon.take() {
            let _ = daemon.shutdown();
        }
    }
    if let Ok(mut port) = runtime.port.lock() {
        *port = None;
    }
    if let Ok(mut offer) = runtime.offer.lock() {
        *offer = None;
    }
    if let Ok(mut discovered) = runtime.discovered.lock() {
        discovered.clear();
    }
    *started = false;
}
fn client(_context: &Context, peer: &Peer) -> Result<(reqwest::Client, String, Zeroizing<String>)> {
    let endpoint = address(&peer.endpoint)?;
    let cert =
        reqwest::Certificate::from_pem(peer.certificate.as_bytes()).map_err(|_| failure())?;
    let client = reqwest::Client::builder()
        .tls_built_in_root_certs(false)
        .add_root_certificate(cert)
        .resolve("college-companion.local", endpoint)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(180))
        .connect_timeout(Duration::from_secs(3))
        .build()
        .map_err(|_| failure())?;
    Ok((
        client,
        format!("https://college-companion.local:{}", endpoint.port()),
        secret(Uuid::new_v5(&peer.library_id, peer.id.as_bytes()))?,
    ))
}
pub async fn exchange(app: &tauri::AppHandle, context: &Context) -> Result<bool> {
    let mut connected = false;
    let mut last_error = None;
    for mut peer in peers(context)? {
        if peer.library_id != context.library()?.id {
            continue;
        }
        if let Some(found) = app
            .state::<runtime::Runtime>()
            .lan
            .discovered
            .lock()
            .map_err(|_| failure())?
            .values()
            .find(|p| p.device_id == peer.id)
        {
            peer.endpoint = found.address.clone();
        }
        let result = async {
            let (client, url, token) = client(context, &peer)?;
            let request = |method: reqwest::Method, path: String| {
                client
                    .request(method, format!("{url}{path}"))
                    .header("x-cc-device", context.device.to_string())
                    .bearer_auth(token.as_str())
            };
            let remote: engine::Snapshot = response_json(
                request(reqwest::Method::GET, "/manifest".into())
                    .send()
                    .await
                    .map_err(|_| failure())?,
                32 * 1024 * 1024,
            )
            .await?;
            engine::validate(&remote)?;
            if remote.device_id != peer.id || remote.library_id != peer.library_id {
                return Err(failure());
            }
            let folder = engine::objects(context)?;
            if engine::needed(context, &remote)? {
                for state in remote.files.values().filter(|s| !s.tombstone) {
                    let destination = engine::object_path(&folder, &state.sha256)?;
                    if destination.try_exists()?
                        && crate::library::write::hash(&destination)?
                            == (state.sha256.clone(), state.size)
                    {
                        continue;
                    }
                    let response =
                        request(reqwest::Method::GET, format!("/objects/{}", state.sha256))
                            .send()
                            .await
                            .map_err(|_| failure())?;
                    if !response.status().is_success() {
                        return Err(failure());
                    }
                    let mut staged = tempfile::NamedTempFile::new_in(&folder)?;
                    let mut stream = response.bytes_stream();
                    let mut size = 0;
                    let mut hash = Sha256::new();
                    use std::io::Write;
                    while let Some(bytes) = stream.next().await {
                        let bytes = bytes.map_err(|_| failure())?;
                        size += bytes.len() as u64;
                        if size > state.size {
                            return Err(failure());
                        }
                        hash.update(&bytes);
                        staged.write_all(&bytes)?;
                    }
                    if size != state.size || format!("{:x}", hash.finalize()) != state.sha256 {
                        return Err(failure());
                    }
                    staged.as_file().sync_all()?;
                    staged.persist(destination).map_err(|e| e.error)?;
                }
                runtime::apply(app, &remote, &folder)?;
            }
            let own = runtime::snapshot(app)?;
            for state in own.files.values().filter(|s| !s.tombstone) {
                let endpoint = format!("/objects/{}", state.sha256);
                let response = request(reqwest::Method::HEAD, endpoint.clone())
                    .send()
                    .await
                    .map_err(|_| failure())?;
                if response.status() == StatusCode::OK {
                    continue;
                }
                if response.status() != StatusCode::NOT_FOUND {
                    return Err(failure());
                }
                let file =
                    tokio::fs::File::open(engine::object_path(&folder, &state.sha256)?).await?;
                let response = request(reqwest::Method::PUT, endpoint)
                    .body(reqwest::Body::wrap_stream(
                        tokio_util::io::ReaderStream::new(file),
                    ))
                    .send()
                    .await
                    .map_err(|_| failure())?;
                if !response.status().is_success() {
                    return Err(failure());
                }
            }
            let _: engine::Applied = response_json(
                request(reqwest::Method::POST, "/manifest".into())
                    .json(&own)
                    .send()
                    .await
                    .map_err(|_| failure())?,
                32000,
            )
            .await?;
            Ok::<_, AppError>(())
        }
        .await;
        match result {
            Ok(()) => connected = true,
            Err(e) => last_error = Some(e),
        }
    }
    if !connected {
        if let Some(error) = last_error {
            return Err(error);
        }
    }
    Ok(connected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pairing_requires_same_code_and_binds_certificates_and_identities() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        for (left, right, success) in [("123456", "123456", true), ("123456", "123457", false)] {
            let (sa, ma) = Spake2::<Ed25519Group>::start_a(
                &Password::new(left.as_bytes()),
                &Identity::new(a.as_bytes()),
                &Identity::new(b.as_bytes()),
            );
            let (sb, mb) = Spake2::<Ed25519Group>::start_b(
                &Password::new(right.as_bytes()),
                &Identity::new(a.as_bytes()),
                &Identity::new(b.as_bytes()),
            );
            let ka = sa.finish(&mb).unwrap();
            let kb = sb.finish(&ma).unwrap();
            let transcript = b"A-cert:A-id:B-cert:B-id:library-id:ports";
            assert_eq!(
                verify(
                    &ka,
                    "server",
                    transcript,
                    &B64.encode(proof(&kb, "server", transcript))
                )
                .is_ok(),
                success
            );
            assert!(verify(
                &ka,
                "server",
                b"attacker-certificate",
                &B64.encode(proof(&kb, "server", transcript))
            )
            .is_err());
            assert!(verify(
                &ka,
                "client",
                transcript,
                &B64.encode(proof(&kb, "server", transcript))
            )
            .is_err());
        }
    }
    #[tokio::test]
    async fn data_tls_trusts_only_the_paired_certificate() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let certificate =
            rcgen::generate_simple_self_signed(vec!["college-companion.local".into()]).unwrap();
        let pem = certificate.cert.pem();
        let tls = axum_server::tls_rustls::RustlsConfig::from_pem(
            pem.as_bytes().to_vec(),
            certificate.signing_key.serialize_pem().as_bytes().to_vec(),
        )
        .await
        .unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum_server::from_tcp_rustls(listener, tls)
                .unwrap()
                .serve(
                    Router::new()
                        .route("/", get(|| async { "verified" }))
                        .into_make_service(),
                )
                .await
                .unwrap();
        });
        let build = |pem: &str| {
            reqwest::Client::builder()
                .tls_built_in_root_certs(false)
                .add_root_certificate(reqwest::Certificate::from_pem(pem.as_bytes()).unwrap())
                .resolve("college-companion.local", endpoint)
                .no_proxy()
                .timeout(Duration::from_secs(3))
                .build()
                .unwrap()
        };
        let url = format!("https://college-companion.local:{}/", endpoint.port());
        assert_eq!(
            build(&pem)
                .get(&url)
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap(),
            "verified"
        );
        let other =
            rcgen::generate_simple_self_signed(vec!["college-companion.local".into()]).unwrap();
        assert!(build(&other.cert.pem()).get(&url).send().await.is_err());
        server.abort();
    }
}
