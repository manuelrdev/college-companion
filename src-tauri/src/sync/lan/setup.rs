//! First-run library transfer. The short-lived code authenticates SPAKE2; only
//! then may a certificate-pinned connection carry a single full-library bundle.
//! Credentials remain native and are never included in that bundle or IPC.
use super::*;
use crate::{portability, vault::Bootstrap, AiState, AppState};
use axum::body::Body;
use std::{
    net::Ipv4Addr,
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::Emitter;

const OFFER_LIFETIME: Duration = Duration::from_secs(300);
const TRANSFER_LIFETIME: Duration = Duration::from_secs(2 * 60 * 60);
// The portable importer caps expanded files at 64 GiB; allow ZIP metadata too.
const MAX_ARCHIVE: u64 = 65 * 1024 * 1024 * 1024;

fn setup_error() -> AppError {
    AppError::new("setup_sync_failed", "Sync setup failed or the code expired. Keep both apps open on the same private network, show a new setup code on the other computer, and try again. Existing libraries are preserved.")
}

#[derive(Default)]
struct Session {
    offer: Option<SetupOffer>,
    grant: Option<Grant>,
}
struct SetupOffer {
    code: Zeroizing<String>,
    root: PathBuf,
    identity: PublicIdentity,
    expires: Instant,
    attempts: u8,
    pending: BTreeMap<Uuid, Pending>,
}
struct Grant {
    id: Uuid,
    root: PathBuf,
    peer: Peer,
    key: Zeroizing<Vec<u8>>,
    expires: Instant,
    downloaded: bool,
    completed: bool,
}
#[derive(Clone, Default)]
pub struct Runtime {
    session: Arc<Mutex<Session>>,
    pub receiving: Arc<tokio::sync::Mutex<()>>,
    exporting: Arc<AtomicBool>,
}
impl Runtime {
    pub fn revoke(&self) {
        if let Ok(mut session) = self.session.lock() {
            *session = Session::default();
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupCode {
    pub codes: Vec<String>,
    pub expires_in_seconds: u32,
}

/// Codes contain only a local IPv4 endpoint and a six-digit one-time password.
/// No cloud relay, user account, public address or credentials are involved.
fn parse_code(code: &str) -> Result<(SocketAddr, Zeroizing<String>)> {
    let (endpoint, password) = code.trim().split_once('/').ok_or_else(setup_error)?;
    if password.len() != 6 || !password.bytes().all(|b| b.is_ascii_digit()) {
        return Err(setup_error());
    }
    let endpoint = address(endpoint).map_err(|_| setup_error())?;
    if !endpoint.is_ipv4() {
        return Err(setup_error());
    }
    Ok((endpoint, Zeroizing::new(password.into())))
}
fn local_ips() -> Result<Vec<Ipv4Addr>> {
    let mut values: Vec<_> = if_addrs::get_if_addrs()?
        .into_iter()
        .filter_map(|interface| match interface.ip() {
            IpAddr::V4(ip) if !ip.is_loopback() && local_address(IpAddr::V4(ip)) => Some(ip),
            _ => None,
        })
        .collect();
    values.sort();
    values.dedup();
    // Prefer the default interface. UDP connect selects a route without sending
    // a packet; all transfer traffic is still restricted to local addresses.
    if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("192.0.2.1:9").is_ok() {
            if let Ok(SocketAddr::V4(addr)) = socket.local_addr() {
                if let Some(index) = values.iter().position(|ip| *ip == *addr.ip()) {
                    values.swap(0, index);
                }
            }
        }
    }
    if values.is_empty() {
        return Err(setup_error());
    }
    Ok(values)
}
pub async fn offer(app: &tauri::AppHandle) -> Result<SetupCode> {
    let ips = local_ips()?;
    let context = runtime::context(app)?;
    let mut config = runtime::config(&context)?;
    config.enabled = true;
    config.lan_enabled = true;
    runtime::save_config(&context, config)?;
    start(app.clone()).await?;
    let own = identity(app)?;
    let number = u32::from_be_bytes(Uuid::new_v4().as_bytes()[..4].try_into().unwrap()) % 1_000_000;
    let password = format!("{number:06}");
    let codes = ips
        .into_iter()
        .map(|ip| format!("{ip}:{}/{password}", own.port))
        .collect();
    let setup = app.state::<runtime::Runtime>().lan.setup.clone();
    if setup.exporting.load(Ordering::Acquire) {
        return Err(setup_error());
    }
    *setup.session.lock().map_err(|_| failure())? = Session {
        offer: Some(SetupOffer {
            code: Zeroizing::new(password),
            root: context.root,
            identity: own,
            expires: Instant::now() + OFFER_LIFETIME,
            attempts: 0,
            pending: BTreeMap::new(),
        }),
        grant: None,
    };
    let _ = app.emit("sync://changed", ());
    Ok(SetupCode {
        codes,
        expires_in_seconds: OFFER_LIFETIME.as_secs() as u32,
    })
}
fn active_offer(session: &mut Session) -> Result<&mut SetupOffer> {
    let offer = session.offer.as_mut().ok_or_else(setup_error)?;
    if offer.expires <= Instant::now() || offer.attempts >= 5 {
        return Err(setup_error());
    }
    Ok(offer)
}
fn transcript(own: &PublicIdentity, remote: &PublicIdentity) -> Result<Vec<u8>> {
    // Separate setup from the older same-library pairing protocol.
    Ok(serde_json::to_vec(&(
        "college-companion-first-run-v1",
        own,
        remote,
    ))?)
}
pub(super) async fn hello(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
) -> HttpResult<PublicIdentity> {
    (|| {
        if !local_address(remote.ip()) {
            return Err(setup_error());
        }
        let setup = app.state::<runtime::Runtime>().lan.setup.clone();
        let mut session = setup.session.lock().map_err(|_| failure())?;
        let offer = active_offer(&mut session)?;
        let current = identity(&app)?;
        if current.library_id != offer.identity.library_id
            || runtime::context(&app)?.root != offer.root
        {
            return Err(setup_error());
        }
        Ok(offer.identity.clone())
    })()
    .map(Json)
    .map_err(http_error)
}
fn begin_exchange(
    session: &mut Session,
    remote: SocketAddr,
    input: PairStart,
) -> Result<PairChallenge> {
    if !local_address(remote.ip()) {
        return Err(setup_error());
    }
    let offer = active_offer(session)?;
    let own = &offer.identity;
    if input.identity.device_id == own.device_id
        || input.identity.library_id != own.library_id
        || input.identity.name.is_empty()
        || input.identity.name.len() > 100
        || input.identity.certificate.len() > 10000
        || input.identity.port != 0
        || input.message.len() > 100
    {
        return Err(setup_error());
    }
    reqwest::Certificate::from_pem(input.identity.certificate.as_bytes())
        .map_err(|_| setup_error())?;
    offer.attempts += 1;
    let (spake, message) = Spake2::<Ed25519Group>::start_b(
        &Password::new(offer.code.as_bytes()),
        &Identity::new(input.identity.device_id.as_bytes()),
        &Identity::new(own.device_id.as_bytes()),
    );
    let key = Zeroizing::new(
        spake
            .finish(&B64.decode(&input.message).map_err(|_| setup_error())?)
            .map_err(|_| setup_error())?,
    );
    let transcript = transcript(&input.identity, own)?;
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
                // Port zero marks a receiver that has not opened the library yet.
                endpoint: SocketAddr::new(remote.ip(), 0).to_string(),
            },
        },
    );
    Ok(response)
}
pub(super) async fn begin(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    Json(input): Json<PairStart>,
) -> HttpResult<PairChallenge> {
    let result = (|| {
        let setup = app.state::<runtime::Runtime>().lan.setup.clone();
        let current = identity(&app)?;
        let mut session = setup.session.lock().map_err(|_| failure())?;
        let offer = active_offer(&mut session)?;
        if current.library_id != offer.identity.library_id
            || runtime::context(&app)?.root != offer.root
        {
            return Err(setup_error());
        }
        begin_exchange(&mut session, remote, input)
    })();
    result.map(Json).map_err(http_error)
}
fn finish_exchange(session: &mut Session, remote: SocketAddr, input: PairFinish) -> Result<String> {
    let offer = session.offer.as_mut().ok_or_else(setup_error)?;
    if offer.expires <= Instant::now() {
        return Err(setup_error());
    }
    let pending = offer.pending.remove(&input.id).ok_or_else(setup_error)?;
    let endpoint: SocketAddr = pending.peer.endpoint.parse().map_err(|_| setup_error())?;
    if !local_address(remote.ip()) || endpoint.ip() != remote.ip() {
        return Err(setup_error());
    }
    verify(&pending.key, "client", &pending.transcript, &input.proof)?;
    let confirmation = B64.encode(proof(&pending.key, "complete", &pending.transcript));
    session.grant = Some(Grant {
        id: input.id,
        root: offer.root.clone(),
        peer: pending.peer,
        key: Zeroizing::new(proof(&pending.key, "transport", &pending.transcript)),
        expires: Instant::now() + TRANSFER_LIFETIME,
        downloaded: false,
        completed: false,
    });
    session.offer = None; // A setup code authorizes exactly one computer.
    Ok(confirmation)
}
pub(super) async fn finish(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    Json(input): Json<PairFinish>,
) -> HttpResult<String> {
    let result = (|| {
        let setup = app.state::<runtime::Runtime>().lan.setup.clone();
        let mut session = setup.session.lock().map_err(|_| failure())?;
        finish_exchange(&mut session, remote, input)
    })();
    result.map(Json).map_err(http_error)
}
fn grant<'a>(
    session: &'a mut Session,
    headers: &HeaderMap,
    remote: SocketAddr,
    context: &Context,
) -> Result<&'a mut Grant> {
    let grant = session.grant.as_mut().ok_or_else(setup_error)?;
    let endpoint: SocketAddr = grant.peer.endpoint.parse().map_err(|_| setup_error())?;
    if !local_address(remote.ip())
        || endpoint.ip() != remote.ip()
        || grant.expires <= Instant::now()
        || context.root != grant.root
        || context.library()?.id != grant.peer.library_id
        || headers.get("x-cc-device").and_then(|v| v.to_str().ok())
            != Some(grant.peer.id.to_string().as_str())
        || headers.get("x-cc-setup").and_then(|v| v.to_str().ok())
            != Some(grant.id.to_string().as_str())
    {
        return Err(setup_error());
    }
    let supplied = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or_else(setup_error)?;
    // Constant-time comparison without putting the native bearer in a log.
    let expected = Zeroizing::new(B64.encode(grant.key.as_slice()));
    verify(
        grant.key.as_slice(),
        "bearer",
        supplied.as_bytes(),
        &B64.encode(proof(grant.key.as_slice(), "bearer", expected.as_bytes())),
    )?;
    Ok(grant)
}
struct ExportGuard(Arc<AtomicBool>);
impl Drop for ExportGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
pub(super) async fn download(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let setup = app.state::<runtime::Runtime>().lan.setup.clone();
        let _ = identity(&app)?;
        let context = runtime::context(&app)?;
        {
            let mut session = setup.session.lock().map_err(|_| failure())?;
            let grant = grant(&mut session, &headers, remote, &context)?;
            if grant.downloaded || grant.completed || setup.exporting.swap(true, Ordering::AcqRel) {
                return Err(setup_error());
            }
            grant.downloaded = true;
        }
        let grant_id = headers
            .get("x-cc-setup")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(setup_error)?;
        let guard = ExportGuard(setup.exporting.clone());
        // Use a private temporary directory, with a destination that does not
        // exist. Windows cannot reliably replace an already-open temp file.
        let temp = tempfile::Builder::new()
            .prefix("cc-setup-")
            .tempdir_in(&context.cache)?;
        let expected_library = context.library()?.id;
        let expected_root = context.root;
        let path = temp.path().join("library.ccbundle");
        let jobs = app.state::<crate::study::jobs::Runtime>().inner().clone();
        crate::vault_maintenance(
            &app.state::<AppState>(),
            &app.state::<AiState>(),
            move |service| {
                let context = service.local_context()?;
                if context.root != expected_root || context.library()?.id != expected_library {
                    return Err(setup_error());
                }
                let classes =
                    service.scoped_classes(crate::index::SearchScope::IncludePast, None)?;
                jobs.require_idle(
                    &classes
                        .iter()
                        .map(|(class, _)| class.id)
                        .collect::<Vec<_>>(),
                )?;
                portability::export(&context, portability::Scope::Library, None, &classes, &path)
            },
        )
        .await?;
        stream_archive(temp, setup.session.clone(), grant_id, guard).await
    }
    .await;
    match result {
        Ok(response) => response,
        Err(error) => http_error(error).into_response(),
    }
}
async fn stream_archive(
    temp: tempfile::TempDir,
    session: Arc<Mutex<Session>>,
    grant_id: Uuid,
    guard: ExportGuard,
) -> Result<Response> {
    let path = temp.path().join("library.ccbundle");
    let size = tokio::fs::metadata(&path).await?.len();
    if size > MAX_ARCHIVE {
        return Err(setup_error());
    }
    let file = tokio::fs::File::open(path).await?;
    // Own the temporary file and guard until the streaming response ends or
    // disconnects, on Windows too. No exported copy is left in the vault.
    let stream = tokio_util::io::ReaderStream::new(file).map(move |chunk| {
        let _keep = (&temp, &guard);
        if session.lock().ok().is_none_or(|s| {
            s.grant
                .as_ref()
                .is_none_or(|g| g.id != grant_id || g.expires <= Instant::now())
        }) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Transfer revoked or expired",
            ));
        }
        chunk
    });
    Ok::<_, AppError>(
        (
            [
                ("content-type", "application/octet-stream".to_string()),
                ("content-length", size.to_string()),
            ],
            Body::from_stream(stream),
        )
            .into_response(),
    )
}

fn complete_exchange(
    session: &mut Session,
    headers: &HeaderMap,
    remote: SocketAddr,
    context: &Context,
    input: PublicIdentity,
) -> Result<bool> {
    let grant = grant(session, headers, remote, context)?;
    if !grant.downloaded
        || input.device_id != grant.peer.id
        || input.library_id != grant.peer.library_id
        || input.certificate != grant.peer.certificate
        || input.port == 0
        || input.name != grant.peer.name
    {
        return Err(setup_error());
    }
    let mut peer = grant.peer.clone();
    peer.endpoint = SocketAddr::new(remote.ip(), input.port).to_string();
    store_peer(context, peer, &grant.key)?;
    grant.completed = true;
    Ok(true)
}

pub(super) async fn complete(
    State(app): State<tauri::AppHandle>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<PublicIdentity>,
) -> HttpResult<bool> {
    let result = (|| {
        let _ = identity(&app)?;
        let context = runtime::context(&app)?;
        let setup = app.state::<runtime::Runtime>().lan.setup.clone();
        let mut session = setup.session.lock().map_err(|_| failure())?;
        complete_exchange(&mut session, &headers, remote, &context, input)?;
        super::super::wake();
        let _ = app.emit("sync://changed", ());
        Ok(true)
    })();
    result.map(Json).map_err(http_error)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    stage: &'static str,
    received: u64,
    total: Option<u64>,
}
fn progress(
    channel: &tauri::ipc::Channel<Progress>,
    stage: &'static str,
    received: u64,
    total: Option<u64>,
) {
    let _ = channel.send(Progress {
        stage,
        received,
        total,
    });
}
fn pinned(endpoint: SocketAddr, certificate: &str) -> Result<(reqwest::Client, String)> {
    let client = reqwest::Client::builder()
        .tls_built_in_root_certs(false)
        .add_root_certificate(
            reqwest::Certificate::from_pem(certificate.as_bytes()).map_err(|_| setup_error())?,
        )
        .resolve("college-companion.local", endpoint)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(TRANSFER_LIFETIME)
        .build()
        .map_err(|_| setup_error())?;
    Ok((
        client,
        format!("https://college-companion.local:{}", endpoint.port()),
    ))
}

async fn receive_archive(
    response: reqwest::Response,
    context: &Context,
    channel: &tauri::ipc::Channel<Progress>,
) -> Result<tempfile::NamedTempFile> {
    let size = response
        .content_length()
        .filter(|n| *n > 0 && *n <= MAX_ARCHIVE)
        .ok_or_else(setup_error)?;
    if !response.status().is_success() {
        return Err(setup_error());
    }
    crate::storage::require_space(&context.cache, size)?;
    let staged = tempfile::NamedTempFile::new_in(&context.cache)?;
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .open(staged.path())
        .await?;
    let mut stream = response.bytes_stream();
    let mut received = 0u64;
    let mut last = Instant::now();
    progress(channel, "downloading", 0, Some(size));
    use tokio::io::AsyncWriteExt;
    while let Some(chunk) = tokio::time::timeout(Duration::from_secs(60), stream.next())
        .await
        .map_err(|_| setup_error())?
    {
        let chunk = chunk.map_err(|_| setup_error())?;
        received += chunk.len() as u64;
        if received > size {
            return Err(setup_error());
        }
        file.write_all(&chunk).await?;
        if last.elapsed() >= Duration::from_millis(200) {
            progress(channel, "downloading", received, Some(size));
            last = Instant::now();
        }
    }
    file.sync_all().await?;
    if received != size {
        return Err(setup_error());
    }
    progress(channel, "downloading", received, Some(size));
    Ok(staged)
}

struct Authenticated {
    client: reqwest::Client,
    url: String,
    own: PublicIdentity,
    remote: PublicIdentity,
    id: Uuid,
    key: Zeroizing<Vec<u8>>,
}
impl Authenticated {
    fn request(&self, path: &str) -> reqwest::RequestBuilder {
        let token = Zeroizing::new(B64.encode(self.key.as_slice()));
        self.client
            .request(
                if path == "/setup/library" {
                    reqwest::Method::GET
                } else {
                    reqwest::Method::POST
                },
                format!("{}{path}", self.url),
            )
            .header("x-cc-device", self.own.device_id.to_string())
            .header("x-cc-setup", self.id.to_string())
            .bearer_auth(token.as_str())
    }
}
async fn authenticate(
    context: &Context,
    endpoint: SocketAddr,
    password: &str,
) -> Result<Authenticated> {
    // First-run receivers have not started a LAN server yet.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    // Unverified TLS carries PAKE messages ONLY, never files or bearer tokens.
    let handshake = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| setup_error())?;
    let url = format!("https://{endpoint}");
    let remote: PublicIdentity = response_json(
        handshake
            .get(format!("{url}/setup/hello"))
            .send()
            .await
            .map_err(|_| setup_error())?,
        20000,
    )
    .await?;
    if remote.device_id == context.device
        || remote.certificate.len() > 10000
        || remote.name.len() > 100
        || remote.port != endpoint.port()
    {
        return Err(setup_error());
    }
    let own = PublicIdentity {
        device_id: context.device,
        library_id: remote.library_id,
        name: if cfg!(target_os = "windows") {
            "My PC"
        } else {
            "My Mac"
        }
        .into(),
        certificate: cert(context)?,
        port: 0,
    };
    let (spake, message) = Spake2::<Ed25519Group>::start_a(
        &Password::new(password.as_bytes()),
        &Identity::new(own.device_id.as_bytes()),
        &Identity::new(remote.device_id.as_bytes()),
    );
    let challenge: PairChallenge = response_json(
        handshake
            .post(format!("{url}/setup/start"))
            .json(&PairStart {
                identity: own.clone(),
                message: B64.encode(message),
            })
            .send()
            .await
            .map_err(|_| setup_error())?,
        2000,
    )
    .await?;
    let key = Zeroizing::new(
        spake
            .finish(&B64.decode(&challenge.message).map_err(|_| setup_error())?)
            .map_err(|_| setup_error())?,
    );
    let transcript = transcript(&own, &remote)?;
    verify(&key, "server", &transcript, &challenge.proof)?;
    let confirmation: String = response_json(
        handshake
            .post(format!("{url}/setup/finish"))
            .json(&PairFinish {
                id: challenge.id,
                proof: B64.encode(proof(&key, "client", &transcript)),
            })
            .send()
            .await
            .map_err(|_| setup_error())?,
        2000,
    )
    .await?;
    verify(&key, "complete", &transcript, &confirmation)?;
    let key = Zeroizing::new(proof(&key, "transport", &transcript));
    let (client, url) = pinned(endpoint, &remote.certificate)?;
    Ok(Authenticated {
        client,
        url,
        own,
        remote,
        id: challenge.id,
        key,
    })
}

fn open_received(
    service: &mut crate::vault::VaultService,
    context: &Context,
    handle: &str,
    inspection: portability::Inspection,
    expected_library: Uuid,
) -> Result<Bootstrap> {
    let result = (|| {
        // Recheck first-run eligibility and the folder capability after the
        // potentially long download, before touching machine settings.
        let (context, destination) = service.setup_destination(handle)?;
        if portability::inspected_library_id(&context, inspection.handle)? != expected_library {
            return Err(setup_error());
        }
        let root = portability::open_library(&context, inspection.handle, &destination)?;
        service.adopt_import(root)
    })();
    let _ = portability::discard_inspection(context, inspection.handle);
    result
}

pub async fn receive(
    app: &tauri::AppHandle,
    code: Zeroizing<String>,
    handle: String,
    channel: tauri::ipc::Channel<Progress>,
) -> Result<Bootstrap> {
    let setup = app.state::<runtime::Runtime>().lan.setup.clone();
    let _receiving = setup.receiving.try_lock().map_err(|_| setup_error())?;
    let (endpoint, password) = parse_code(&code)?;
    let selected = handle.clone();
    let (context, _) = crate::with_service(&app.state::<AppState>(), move |service| {
        service.setup_destination(&selected)
    })
    .await?;
    progress(&channel, "connecting", 0, None);
    let authenticated = authenticate(&context, endpoint, &password).await?;
    progress(&channel, "preparing", 0, None);
    let archive = receive_archive(
        authenticated
            .request("/setup/library")
            .send()
            .await
            .map_err(|_| setup_error())?,
        &context,
        &channel,
    )
    .await?;
    progress(&channel, "verifying", 0, None);
    let inspection_context = context.clone();
    let inspection = tauri::async_runtime::spawn_blocking(move || {
        portability::inspect(&inspection_context, archive.path())
    })
    .await
    .map_err(|_| setup_error())??;
    progress(&channel, "opening", 0, None);
    let expected_library = authenticated.remote.library_id;
    let imported = crate::with_service(&app.state::<AppState>(), move |service| {
        open_received(service, &context, &handle, inspection, expected_library)
    })
    .await;
    let mut bootstrap = imported?;
    progress(&channel, "pairing", 0, None);
    // Once the verified library is open, a pairing error must not strand the
    // user back in onboarding or cause an existing library to be overwritten.
    let paired = async {
        let context = runtime::context(app)?;
        let mut configuration = runtime::config(&context)?;
        configuration.enabled = true;
        configuration.lan_enabled = true;
        runtime::save_config(&context, configuration)?;
        start(app.clone()).await?;
        let own = identity(app)?;
        store_peer(
            &context,
            Peer {
                id: authenticated.remote.device_id,
                library_id: authenticated.remote.library_id,
                name: authenticated.remote.name.clone(),
                certificate: authenticated.remote.certificate.clone(),
                endpoint: endpoint.to_string(),
            },
            &authenticated.key,
        )?;
        let response: bool = response_json(
            authenticated
                .request("/setup/complete")
                .json(&own)
                .send()
                .await
                .map_err(|_| setup_error())?,
            2000,
        )
        .await?;
        if !response {
            return Err(setup_error());
        }
        Ok::<_, AppError>(())
    }
    .await;
    if paired.is_err() {
        bootstrap.warnings.push("Your library was copied successfully. Finish pairing in Settings → Sync using a new same-library pairing code to enable automatic updates.".into());
    }
    super::super::wake();
    let _ = app.emit("library://changed", ());
    Ok(bootstrap)
}

#[cfg(test)]
mod tests;
