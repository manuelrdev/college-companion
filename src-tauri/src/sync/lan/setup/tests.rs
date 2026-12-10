use super::*;
use crate::{
    records::{Accent, ClassInput},
    vault::VaultService,
};
use std::sync::atomic::AtomicUsize;

fn vault(parent: &std::path::Path, name: &str) -> (VaultService, crate::vault::RootSelection) {
    let folder = parent.join(name);
    fs::create_dir_all(&folder).unwrap();
    let mut service = VaultService::new(folder.join("support"), folder.join("cache")).unwrap();
    let selection = service.choose_root(&folder).unwrap();
    (service, selection)
}
fn identity_for(context: &Context, library: Uuid, port: u16) -> PublicIdentity {
    PublicIdentity {
        device_id: context.device,
        library_id: library,
        name: "Test computer".into(),
        certificate: cert(context).unwrap(),
        port,
    }
}
fn session(root: &std::path::Path, identity: PublicIdentity) -> Session {
    Session {
        offer: Some(SetupOffer {
            code: Zeroizing::new("123456".into()),
            root: root.into(),
            identity,
            expires: Instant::now() + OFFER_LIFETIME,
            attempts: 0,
            pending: BTreeMap::new(),
        }),
        grant: None,
    }
}
#[test]
fn setup_codes_allow_only_bounded_local_endpoints_and_six_digits() {
    assert!(parse_code("192.168.1.4:12345/001234").is_ok());
    for input in [
        "",
        "1.1.1.1:12345/123456",
        "https://192.168.1.4:12/123456",
        "192.168.1.4:0/123456",
        "192.168.1.4:1/12345",
        "192.168.1.4:1/123456/extra",
        "host.local:1/123456",
    ] {
        assert!(parse_code(input).is_err(), "{input}");
    }
}
#[test]
fn setup_offer_limits_attempts_expires_binds_device_and_is_single_use() {
    let temp = tempfile::tempdir().unwrap();
    let (mut service, selection) = vault(temp.path(), "source");
    service
        .finish_onboarding(&selection.handle, crate::storage::tests::input())
        .unwrap();
    let context = service.local_context().unwrap();
    let library = context.library().unwrap().id;
    let source = identity_for(&context, library, 12345);
    let (receiver, selected) = vault(temp.path(), "receiver");
    let (unconfigured, _) = receiver.setup_destination(&selected.handle).unwrap();
    let receiver = identity_for(&unconfigured, library, 0);
    let endpoint: SocketAddr = "192.168.1.5:12345".parse().unwrap();
    let mut state = session(&context.root, source.clone());
    let mut correct = None;
    for attempt in 0..5 {
        let (client, message) = Spake2::<Ed25519Group>::start_a(
            &Password::new(b"123456"),
            &Identity::new(receiver.device_id.as_bytes()),
            &Identity::new(source.device_id.as_bytes()),
        );
        let challenge = begin_exchange(
            &mut state,
            endpoint,
            PairStart {
                identity: receiver.clone(),
                message: B64.encode(message),
            },
        )
        .unwrap();
        if attempt == 4 {
            correct = Some((client, challenge));
        }
    }
    assert!(active_offer(&mut state).is_err());
    let (client, challenge) = correct.unwrap();
    let key = client
        .finish(&B64.decode(&challenge.message).unwrap())
        .unwrap();
    let transcript = transcript(&receiver, &source).unwrap();
    let input = || PairFinish {
        id: challenge.id,
        proof: B64.encode(proof(&key, "client", &transcript)),
    };
    // A different LAN address cannot finish even with the correct proof.
    assert!(finish_exchange(&mut state, "192.168.1.6:12".parse().unwrap(), input()).is_err());
    assert!(state.grant.is_none());
    // Generate a fresh code after a failed finish, then complete and reject reuse.
    let mut state = session(&context.root, source.clone());
    let (client, message) = Spake2::<Ed25519Group>::start_a(
        &Password::new(b"123456"),
        &Identity::new(receiver.device_id.as_bytes()),
        &Identity::new(source.device_id.as_bytes()),
    );
    let challenge = begin_exchange(
        &mut state,
        endpoint,
        PairStart {
            identity: receiver.clone(),
            message: B64.encode(message),
        },
    )
    .unwrap();
    let key = client
        .finish(&B64.decode(&challenge.message).unwrap())
        .unwrap();
    let input = || PairFinish {
        id: challenge.id,
        proof: B64.encode(proof(&key, "client", &transcript)),
    };
    finish_exchange(&mut state, endpoint, input()).unwrap();
    assert!(state.offer.is_none());
    assert!(state.grant.is_some());
    assert!(finish_exchange(&mut state, endpoint, input()).is_err());
    let mut expired = session(&context.root, source);
    expired.offer.as_mut().unwrap().expires = Instant::now();
    assert!(active_offer(&mut expired).is_err());
}

#[derive(Clone)]
struct ServerState {
    session: Arc<Mutex<Session>>,
    context: Context,
    classes: Vec<(crate::vault::ClassSummary, PathBuf)>,
    downloads: Arc<AtomicUsize>,
}
async fn test_hello(State(state): State<ServerState>) -> HttpResult<PublicIdentity> {
    let result =
        active_offer(&mut state.session.lock().unwrap()).map(|offer| offer.identity.clone());
    result.map(Json).map_err(http_error)
}
async fn test_begin(
    State(state): State<ServerState>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    Json(input): Json<PairStart>,
) -> HttpResult<PairChallenge> {
    begin_exchange(&mut state.session.lock().unwrap(), remote, input)
        .map(Json)
        .map_err(http_error)
}
async fn test_finish(
    State(state): State<ServerState>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    Json(input): Json<PairFinish>,
) -> HttpResult<String> {
    finish_exchange(&mut state.session.lock().unwrap(), remote, input)
        .map(Json)
        .map_err(http_error)
}
async fn test_complete(
    State(state): State<ServerState>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<PublicIdentity>,
) -> HttpResult<bool> {
    complete_exchange(
        &mut state.session.lock().unwrap(),
        &headers,
        remote,
        &state.context,
        input,
    )
    .map(Json)
    .map_err(http_error)
}
async fn test_download(
    State(state): State<ServerState>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let result = async {
        let id = {
            let mut session = state.session.lock().unwrap();
            let grant = grant(&mut session, &headers, remote, &state.context)?;
            if grant.downloaded {
                return Err(setup_error());
            }
            grant.downloaded = true;
            grant.id
        };
        state.downloads.fetch_add(1, Ordering::Relaxed);
        let temp = tempfile::tempdir_in(&state.context.cache)?;
        portability::export(
            &state.context,
            portability::Scope::Library,
            None,
            &state.classes,
            &temp.path().join("library.ccbundle"),
        )?;
        stream_archive(
            temp,
            state.session.clone(),
            id,
            ExportGuard(Arc::new(AtomicBool::new(true))),
        )
        .await
    }
    .await;
    match result {
        Ok(response) => response,
        Err(error) => {
            eprintln!("Synthetic source transfer failed: {error:?}");
            http_error(error).into_response()
        }
    }
}

#[tokio::test]
async fn first_run_pake_and_pinned_transfer_open_full_library_without_a_placeholder_profile() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let temp = tempfile::tempdir().unwrap();
    let (mut source, selected) = vault(temp.path(), "mac");
    let expected_profile = source
        .finish_onboarding(&selected.handle, crate::storage::tests::input())
        .unwrap()
        .profile
        .unwrap();
    let data = source
        .create_class(
            ClassInput {
                title: "Logic".into(),
                course_code: "EET 245".into(),
                description: String::new(),
                accent: Accent::Indigo,
            },
            None,
        )
        .unwrap();
    let class = data.active_class_id.unwrap();
    let class_root = source.class_path(class).unwrap();
    fs::create_dir_all(class_root.join("notes")).unwrap();
    fs::write(
        class_root.join("notes/source.md"),
        "NAND truth tables and Ω",
    )
    .unwrap();
    fs::create_dir_all(class_root.join("materials")).unwrap();
    let original = vec![0, 1, 127, 255, 13, 10];
    fs::write(class_root.join("materials/original.bin"), &original).unwrap();
    let context = source.local_context().unwrap();
    crate::themes::apply(&context, "midnight-indigo", "light").unwrap();
    let expected_settings = fs::read(context.root.join("settings.json")).unwrap();
    fs::write(context.support.join("ai-settings.json"), "NEVER COPY AUTH").unwrap();
    let classes = source
        .scoped_classes(crate::index::SearchScope::IncludePast, None)
        .unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = listener.local_addr().unwrap();
    let library = context.library().unwrap().id;
    let own = identity_for(&context, library, endpoint.port());
    let tls = axum_server::tls_rustls::RustlsConfig::from_pem(
        own.certificate.as_bytes().to_vec(),
        secret(context.device).unwrap().as_bytes().to_vec(),
    )
    .await
    .unwrap();
    let downloads = Arc::new(AtomicUsize::new(0));
    let state = ServerState {
        session: Arc::new(Mutex::new(session(&context.root, own.clone()))),
        context: context.clone(),
        classes,
        downloads: downloads.clone(),
    };
    let router = Router::new()
        .route("/setup/hello", get(test_hello))
        .route("/setup/start", post(test_begin))
        .route("/setup/finish", post(test_finish))
        .route("/setup/complete", post(test_complete))
        .route("/setup/library", get(test_download))
        .with_state(state.clone());
    let server = tokio::spawn(async move {
        axum_server::from_tcp_rustls(listener, tls)
            .unwrap()
            .serve(router.into_make_service_with_connect_info::<SocketAddr>())
            .await
            .unwrap();
    });
    let (mut receiver, chosen) = vault(temp.path(), "windows");
    let (unconfigured, destination) = receiver.setup_destination(&chosen.handle).unwrap();
    assert!(!destination.exists());
    assert!(receiver.bootstrap().unwrap().profile.is_none());
    let (untrusted, url) = pinned(endpoint, &own.certificate).unwrap();
    assert!(!untrusted
        .get(format!("{url}/setup/library"))
        .send()
        .await
        .unwrap()
        .status()
        .is_success());
    assert!(authenticate(&unconfigured, endpoint, "000000")
        .await
        .is_err());
    assert_eq!(downloads.load(Ordering::Relaxed), 0);
    let authenticated = authenticate(&unconfigured, endpoint, "123456")
        .await
        .unwrap();
    let channel = tauri::ipc::Channel::new(|_| Ok(()));
    let archive = receive_archive(
        authenticated
            .request("/setup/library")
            .send()
            .await
            .unwrap(),
        &unconfigured,
        &channel,
    )
    .await
    .unwrap();
    assert_eq!(downloads.load(Ordering::Relaxed), 1);
    assert!(!authenticated
        .request("/setup/library")
        .send()
        .await
        .unwrap()
        .status()
        .is_success());
    let inspection = portability::inspect(&unconfigured, archive.path()).unwrap();
    let data = open_received(
        &mut receiver,
        &unconfigured,
        &chosen.handle,
        inspection,
        library,
    )
    .unwrap();
    assert_eq!(data.profile.unwrap().id, expected_profile.id);
    assert_eq!(data.library_id, Some(library));
    let copied = receiver.class_path(class).unwrap();
    assert_eq!(
        fs::read(copied.join("materials/original.bin")).unwrap(),
        original
    );
    assert_eq!(
        fs::read(destination.join("settings.json")).unwrap(),
        expected_settings
    );
    assert!(!destination.join("ai-settings.json").exists());
    assert_ne!(receiver.local_context().unwrap().device, context.device);
    assert!(!receiver
        .search_library("NAND".into(), crate::index::SearchScope::IncludePast, None)
        .unwrap()
        .is_empty());
    assert!(receiver.setup_destination(&chosen.handle).is_err());
    let receiving_context = receiver.local_context().unwrap();
    let mut receiving_identity = authenticated.own.clone();
    receiving_identity.port = 12345;
    store_peer(
        &receiving_context,
        Peer {
            id: own.device_id,
            library_id: library,
            name: own.name.clone(),
            certificate: own.certificate.clone(),
            endpoint: endpoint.to_string(),
        },
        &authenticated.key,
    )
    .unwrap();
    let complete: bool = response_json(
        authenticated
            .request("/setup/complete")
            .json(&receiving_identity)
            .send()
            .await
            .unwrap(),
        2000,
    )
    .await
    .unwrap();
    assert!(complete);
    assert_eq!(peers(&context).unwrap()[0].id, receiving_context.device);
    assert_eq!(peers(&receiving_context).unwrap()[0].id, context.device);
    assert_eq!(
        secret(Uuid::new_v5(&library, receiving_context.device.as_bytes()))
            .unwrap()
            .as_str(),
        secret(Uuid::new_v5(&library, context.device.as_bytes()))
            .unwrap()
            .as_str()
    );
    // A valid native grant rejects different device IDs, keys, library roots,
    // expiry, and revocation, even after authentication succeeded.
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-cc-device",
        authenticated.own.device_id.to_string().parse().unwrap(),
    );
    headers.insert("x-cc-setup", authenticated.id.to_string().parse().unwrap());
    headers.insert(
        "authorization",
        format!("Bearer {}", B64.encode(authenticated.key.as_slice()))
            .parse()
            .unwrap(),
    );
    let mut state = state.session.lock().unwrap();
    assert!(grant(&mut state, &headers, endpoint, &context).is_ok());
    headers.insert("authorization", "Bearer wrong".parse().unwrap());
    assert!(grant(&mut state, &headers, endpoint, &context).is_err());
    headers.insert(
        "authorization",
        format!("Bearer {}", B64.encode(authenticated.key.as_slice()))
            .parse()
            .unwrap(),
    );
    headers.insert("x-cc-device", Uuid::new_v4().to_string().parse().unwrap());
    assert!(grant(&mut state, &headers, endpoint, &context).is_err());
    headers.insert(
        "x-cc-device",
        authenticated.own.device_id.to_string().parse().unwrap(),
    );
    let different_root = Context {
        root: temp.path().join("another-library"),
        ..context.clone()
    };
    assert!(grant(&mut state, &headers, endpoint, &different_root).is_err());
    state.grant.as_mut().unwrap().expires = Instant::now();
    assert!(grant(&mut state, &headers, endpoint, &context).is_err());
    state.grant = None;
    assert!(grant(&mut state, &headers, endpoint, &context).is_err());
    server.abort();
}

#[tokio::test]
async fn truncated_and_oversized_downloads_leave_first_run_unconfigured() {
    let temp = tempfile::tempdir().unwrap();
    let (mut receiver, selected) = vault(temp.path(), "receiver");
    let (context, destination) = receiver.setup_destination(&selected.handle).unwrap();
    let channel = tauri::ipc::Channel::new(|_| Ok(()));
    for size in [8, MAX_ARCHIVE + 1] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 2048];
            let received = socket.read(&mut request).await.unwrap();
            assert!(received > 0);
            socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n1234").as_bytes()).await.unwrap();
            socket.shutdown().await.unwrap();
        });
        let response = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("http://{endpoint}"))
            .send()
            .await
            .unwrap();
        assert!(receive_archive(response, &context, &channel).await.is_err());
        server.await.unwrap();
        assert!(!destination.exists());
        assert!(receiver.bootstrap().unwrap().profile.is_none());
        assert_eq!(fs::read_dir(&context.cache).unwrap().count(), 0);
    }
}

#[test]
fn first_run_setup_never_replaces_an_existing_destination_or_profile() {
    let temp = tempfile::tempdir().unwrap();
    let (mut service, selected) = vault(temp.path(), "receiver");
    let (_, destination) = service.setup_destination(&selected.handle).unwrap();
    fs::create_dir_all(&destination).unwrap();
    fs::write(destination.join("keep.txt"), "learner content").unwrap();
    assert!(service.setup_destination(&selected.handle).is_err());
    assert_eq!(
        fs::read_to_string(destination.join("keep.txt")).unwrap(),
        "learner content"
    );
    assert!(service.bootstrap().unwrap().profile.is_none());
    fs::remove_file(destination.join("keep.txt")).unwrap();
    fs::remove_dir(&destination).unwrap();
    service
        .finish_onboarding(&selected.handle, crate::storage::tests::input())
        .unwrap();
    let before = fs::read(destination.join("profile.json")).unwrap();
    assert!(service.setup_destination(&selected.handle).is_err());
    assert_eq!(fs::read(destination.join("profile.json")).unwrap(), before);
}
