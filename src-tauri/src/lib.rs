pub mod ai;
mod assist_commands;
mod backup;
mod error;
mod feature_commands;
#[cfg(test)]
mod feature_tests;
mod index;
pub mod library;
mod plugin_commands;
pub mod plugins;
pub mod portability;
pub mod records;
mod storage;
pub mod study;
pub mod sync;
pub mod themes;
mod transfer_commands;
mod updates;
mod vault;
#[cfg(target_os = "windows")]
mod windows_secrets;
mod workspace;

use error::{AppError, Result};
use records::{ClassInput, ProfileInput};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;
use vault::{Bootstrap, FolderSelection, RootSelection, VaultService};

struct AppState(Arc<Mutex<VaultService>>);
struct AiState(ai::SharedAi);

#[tauri::command]
async fn check_update(
    app: AppHandle,
    state: State<'_, updates::UpdateState>,
) -> Result<updates::CheckResult> {
    // Boxed so the command future built on the UI thread stays pointer-sized.
    Box::pin(updates::check(&app, &state)).await
}
#[tauri::command]
async fn install_update(
    app: AppHandle,
    state: State<'_, updates::UpdateState>,
    ai_state: State<'_, AiState>,
    version: String,
    on_event: tauri::ipc::Channel<updates::Progress>,
) -> Result<()> {
    Box::pin(updates::install(
        app,
        &state,
        ai_state.0.clone(),
        version,
        on_event,
    ))
    .await
}

async fn with_ai<T: Send + 'static>(
    state: &AiState,
    action: impl FnOnce(&mut ai::AiService) -> Result<T> + Send + 'static,
) -> Result<T> {
    let service = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = ai::lock(&service)?;
        action(&mut guard)
    })
    .await
    .map_err(|_| {
        AppError::new(
            "ai_unavailable",
            "The AI service could not finish. Reopen the app; your conversation is preserved.",
        )
    })?
}
#[tauri::command]
async fn ai_status(state: State<'_, AiState>) -> Result<ai::AiStatus> {
    with_ai(&state, |service| Ok(service.status())).await
}
#[tauri::command]
async fn ai_connect(input: ai::ConnectInput, state: State<'_, AiState>) -> Result<ai::AiStatus> {
    ai::connect(state.0.clone(), input).await
}
#[tauri::command]
async fn ai_subscription_setup(state: State<'_, AiState>) -> Result<ai::oauth::Setup> {
    with_ai(&state, |service| ai::oauth::setup(service)).await
}
#[tauri::command]
async fn ai_configure_github_oauth(
    client_id: String,
    state: State<'_, AiState>,
) -> Result<ai::oauth::Setup> {
    with_ai(&state, move |service| {
        ai::oauth::configure_github(service, client_id)
    })
    .await
}
#[tauri::command]
async fn ai_import_google_oauth(
    app: AppHandle,
    state: State<'_, AiState>,
) -> Result<Option<ai::oauth::Setup>> {
    let path = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("Desktop OAuth credentials", &["json"])
            .set_title("Choose Google Desktop OAuth credentials JSON")
            .blocking_pick_file()
    })
    .await
    .map_err(|_| {
        AppError::new(
            "picker_unavailable",
            "The credentials picker could not open.",
        )
    })?;
    match path {
        Some(path) => {
            let path = path.into_path().map_err(|_| {
                AppError::new("oauth_setup", "Choose a local JSON credentials file.")
            })?;
            with_ai(&state, move |service| {
                ai::oauth::import_google(service, &path)
            })
            .await
            .map(Some)
        }
        None => Ok(None),
    }
}
#[tauri::command]
async fn ai_connect_subscription(
    method: ai::AuthMethod,
    on_event: tauri::ipc::Channel<ai::oauth::SignInEvent>,
    state: State<'_, AiState>,
) -> Result<ai::AiStatus> {
    ai::oauth::connect(state.0.clone(), method, on_event).await
}
#[tauri::command]
async fn ai_cancel_sign_in(state: State<'_, AiState>) -> Result<()> {
    with_ai(&state, |service| ai::oauth::cancel(service)).await
}
#[tauri::command]
async fn ai_refresh_connection(id: Uuid, state: State<'_, AiState>) -> Result<ai::AiStatus> {
    ai::refresh_connection(state.0.clone(), id).await
}
#[tauri::command]
async fn ai_disconnect(id: Uuid, state: State<'_, AiState>) -> Result<ai::AiStatus> {
    ai::oauth::disconnect(state.0.clone(), id).await
}
#[tauri::command]
async fn ai_save_models(
    models: ai::ModelSettings,
    expected_revision: Uuid,
    state: State<'_, AiState>,
) -> Result<ai::AiStatus> {
    with_ai(&state, move |service| {
        service.save_models(models, expected_revision)
    })
    .await
}
#[tauri::command]
async fn ai_reload_catalog(state: State<'_, AiState>) -> Result<ai::AiStatus> {
    with_ai(&state, |service| service.reload_catalog()).await
}
#[tauri::command]
async fn ai_send(
    input: ai::SendInput,
    on_event: tauri::ipc::Channel<ai::ChatEvent>,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<ai::Session> {
    let (context, citations) =
        feature_commands::grounding(&state, &ai_state.0, &input, false).await?;
    ai::send_grounded(ai_state.0.clone(), context, input, on_event, citations).await
}
#[tauri::command]
async fn ai_cancel(request_id: Uuid, state: State<'_, AiState>) -> Result<()> {
    with_ai(&state, move |service| service.cancel(request_id)).await
}
#[tauri::command]
async fn ai_list_sessions(
    class_id: Uuid,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<ai::SessionList> {
    let path = with_service(&state, move |service| service.class_path(class_id)).await?;
    with_ai(&ai_state, move |service| {
        service.list_sessions(&path, class_id)
    })
    .await
}
#[tauri::command]
async fn ai_load_session(
    class_id: Uuid,
    session_id: Uuid,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<ai::Session> {
    let path = with_service(&state, move |service| service.class_path(class_id)).await?;
    with_ai(&ai_state, move |service| {
        service.load_session(&path, class_id, session_id)
    })
    .await
}
#[tauri::command]
async fn ai_spend(
    class_id: Uuid,
    session_id: Option<Uuid>,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<ai::Spend> {
    with_service(&state, move |service| service.class_path(class_id)).await?;
    with_ai(&ai_state, move |service| {
        service.spend(class_id, session_id)
    })
    .await
}
#[tauri::command]
async fn ai_manage(destination: String, state: State<'_, AiState>) -> Result<()> {
    let (target, text) = match destination.as_str() {
        "openai" => ("https://platform.openai.com/api-keys".to_string(), false),
        "anthropic" => ("https://console.anthropic.com/settings/keys".into(), false),
        "gemini" => ("https://aistudio.google.com/api-keys".into(), false),
        "chatgpt" => ("https://chatgpt.com/".into(), false),
        "copilot" => ("https://github.com/settings/copilot".into(), false),
        "gemini-subscription" => ("https://one.google.com/".into(), false),
        "gemini-app" => ("https://gemini.google.com/app".into(), false),
        "google-account-access" => ("https://myaccount.google.com/connections".into(), false),
        "github-account-access" => ("https://github.com/settings/applications".into(), false),
        "chatgpt-usage" => ("https://chatgpt.com/settings/usage".into(), false),
        "google-oauth-registration" => (
            "https://console.cloud.google.com/auth/clients".into(),
            false,
        ),
        "google-oauth-help" => ("https://ai.google.dev/gemini-api/docs/oauth".into(), false),
        "github-oauth-registration" => {
            ("https://github.com/settings/applications/new".into(), false)
        }
        "catalog" => (
            with_ai(&state, |s| s.catalog_path())
                .await?
                .display()
                .to_string(),
            true,
        ),
        _ => {
            return Err(AppError::new(
                "invalid_destination",
                "Choose a supported provider destination.",
            ))
        }
    };
    let result = if text {
        tauri_plugin_opener::open_path(target, None::<&str>)
    } else {
        tauri_plugin_opener::open_url(target, None::<&str>)
    };
    result.map_err(|_| {
        AppError::new(
            "open_failed",
            "The provider page or catalog could not be opened.",
        )
    })
}
#[tauri::command]
async fn ai_open_link(url: String) -> Result<()> {
    let parsed = reqwest::Url::parse(&url)
        .map_err(|_| AppError::new("invalid_link", "This link is invalid."))?;
    if parsed.scheme() != "https"
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(AppError::new(
            "invalid_link",
            "Only HTTPS web links without embedded credentials can be opened.",
        ));
    }
    tauri_plugin_opener::open_url(parsed.as_str(), None::<&str>)
        .map_err(|_| AppError::new("open_failed", "This link could not be opened."))
}

async fn with_service<T: Send + 'static>(
    state: &AppState,
    action: impl FnOnce(&mut VaultService) -> Result<T> + Send + 'static,
) -> Result<T> {
    let service = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut service = service.lock().map_err(|_| {
            AppError::new(
                "service_unavailable",
                "The local storage service needs to restart. Your saved files are preserved.",
            )
        })?;
        action(&mut service)
    })
    .await
    .map_err(|_| {
        AppError::new(
            "service_unavailable",
            "The local storage operation could not finish. Try reopening the app.",
        )
    })?
}

async fn pick_folder(app: AppHandle, title: &'static str) -> Result<Option<PathBuf>> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(title)
            .blocking_pick_folder()
            .map(|file| {
                file.into_path().map_err(|_| {
                    AppError::new(
                        "invalid_folder",
                        "Choose a local or downloaded iCloud Drive folder.",
                    )
                })
            })
            .transpose()
    })
    .await
    .map_err(|_| {
        AppError::new(
            "picker_unavailable",
            "The folder picker could not open. Please try again.",
        )
    })?
}

#[tauri::command]
async fn get_bootstrap(state: State<'_, AppState>) -> Result<Bootstrap> {
    with_service(&state, |service| service.bootstrap()).await
}

async fn vault_maintenance<T: Send + 'static>(
    state: &AppState,
    ai_state: &AiState,
    action: impl FnOnce(&mut VaultService) -> Result<T> + Send + 'static,
) -> Result<T> {
    with_ai(ai_state, |service| service.begin_maintenance()).await?;
    let result = with_service(state, action).await;
    let unlock = with_ai(ai_state, |service| {
        service.end_maintenance();
        Ok(())
    })
    .await;
    unlock?;
    result
}
#[tauri::command]
async fn library_migration_preview(
    input: library::records::SemesterInput,
    restart: bool,
    destination_handle: Option<String>,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<library::migration::MigrationPreview> {
    vault_maintenance(&state, &ai_state, move |s| {
        s.migration_preview(input, restart, destination_handle)
    })
    .await
}
#[tauri::command]
async fn library_migrate(
    token: Uuid,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
    jobs: State<'_, study::jobs::Runtime>,
) -> Result<Bootstrap> {
    let jobs = jobs.inner().clone();
    vault_maintenance(&state, &ai_state, move |s| {
        jobs.require_idle(&s.class_members()?.iter().map(|c| c.id).collect::<Vec<_>>())?;
        s.migrate(token)
    })
    .await
}
#[tauri::command]
async fn semester_list(state: State<'_, AppState>) -> Result<Vec<vault::SemesterSummary>> {
    with_service(&state, |s| s.semester_list()).await
}
#[tauri::command]
async fn semester_create(
    input: library::records::SemesterInput,
    state: State<'_, AppState>,
) -> Result<Bootstrap> {
    with_service(&state, move |s| s.semester_create(input)).await
}
#[tauri::command]
async fn semester_select(id: Uuid, state: State<'_, AppState>) -> Result<Bootstrap> {
    with_service(&state, move |s| s.workspace_select(Some(id))).await
}
#[tauri::command]
async fn workspace_select(
    semester_id: Option<Uuid>,
    state: State<'_, AppState>,
) -> Result<Bootstrap> {
    with_service(&state, move |s| s.workspace_select(semester_id)).await
}
#[tauri::command]
async fn semester_set_status(
    id: Uuid,
    status: library::records::SemesterStatus,
    expected_revision: Uuid,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
    jobs: State<'_, study::jobs::Runtime>,
) -> Result<Bootstrap> {
    let jobs = jobs.inner().clone();
    vault_maintenance(&state, &ai_state, move |s| {
        jobs.require_idle(
            &s.class_members()?
                .iter()
                .filter(|c| c.semester_id == Some(id))
                .map(|c| c.id)
                .collect::<Vec<_>>(),
        )?;
        s.semester_set_status(id, status, expected_revision)
    })
    .await
}
#[tauri::command]
async fn search_library(
    query: String,
    scope: index::SearchScope,
    class_id: Option<Uuid>,
    state: State<'_, AppState>,
) -> Result<Vec<index::SearchHit>> {
    with_service(&state, move |s| s.search_library(query, scope, class_id)).await
}
#[tauri::command]
async fn reveal_source(
    class_id: Uuid,
    relative_path: String,
    state: State<'_, AppState>,
) -> Result<()> {
    let path = with_service(&state, move |s| {
        storage::safe_join(&s.class_path(class_id)?, &relative_path)
    })
    .await?;
    reveal_native(path)
}

#[tauri::command]
async fn choose_storage_root(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<RootSelection>> {
    match pick_folder(app, "Choose a home for your College Companion library").await? {
        Some(path) => with_service(&state, move |service| service.choose_root(&path))
            .await
            .map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
async fn finish_onboarding(
    root_handle: String,
    input: ProfileInput,
    state: State<'_, AppState>,
) -> Result<Bootstrap> {
    with_service(&state, move |service| {
        service.finish_onboarding(&root_handle, input)
    })
    .await
}
#[tauri::command]
async fn open_library(root_handle: String, state: State<'_, AppState>) -> Result<Bootstrap> {
    with_service(&state, move |service| service.open_library(&root_handle)).await
}
#[tauri::command]
async fn create_class(
    input: ClassInput,
    parent_handle: Option<String>,
    state: State<'_, AppState>,
) -> Result<Bootstrap> {
    with_service(&state, move |service| {
        service.create_class(input, parent_handle.as_deref())
    })
    .await
}
#[tauri::command]
async fn delete_class(id: Uuid, state: State<'_, AppState>) -> Result<Bootstrap> {
    with_service(&state, move |service| service.delete_class(id)).await
}
#[tauri::command]
async fn choose_class_parent(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<FolderSelection>> {
    match pick_folder(app, "Choose where to save this class").await? {
        Some(path) => with_service(&state, move |service| service.choose_class_parent(&path))
            .await
            .map(Some),
        None => Ok(None),
    }
}
#[tauri::command]
async fn open_class_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<Bootstrap>> {
    match pick_folder(app, "Open a class folder containing class.json").await? {
        Some(path) => with_service(&state, move |service| service.open_class(&path))
            .await
            .map(Some),
        None => Ok(None),
    }
}
#[tauri::command]
async fn select_class(id: Uuid, state: State<'_, AppState>) -> Result<Bootstrap> {
    with_service(&state, move |service| service.select_class(id)).await
}
#[tauri::command]
async fn update_profile(
    input: ProfileInput,
    expected_revision: Uuid,
    state: State<'_, AppState>,
) -> Result<Bootstrap> {
    with_service(&state, move |service| {
        service.update_profile(input, expected_revision)
    })
    .await
}
#[tauri::command]
async fn reveal_folder(
    class_id: Option<Uuid>,
    semester_id: Option<Uuid>,
    state: State<'_, AppState>,
) -> Result<()> {
    let path = with_service(&state, move |service| match semester_id {
        Some(id) => service.semester_path(id),
        None => service.reveal_path(class_id),
    })
    .await?;
    reveal_native(path)
}
fn reveal_native(path: PathBuf) -> Result<()> {
    // Only validated library/class paths reach the file manager. No shell IPC.
    tauri_plugin_opener::reveal_item_in_dir(path).map_err(|_| {
        AppError::new(
            "folder_unavailable",
            "The file manager could not reveal this folder.",
        )
    })
}

fn fs_recover(support: &std::path::Path) {
    if std::fs::create_dir_all(support).is_ok() {
        let _ = backup::recover_missing(support);
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::UpdateState::default())
        .manage(study::jobs::Runtime::new())
        .manage(sync::runtime::Runtime::default())
        .setup(|app| {
            // Debug smoke tests can isolate settings/cache from the learner's real data.
            // Production builds always use the OS-provided application directories.
            #[cfg(debug_assertions)]
            let test_home = std::env::var_os("COLLEGE_COMPANION_TEST_HOME").map(PathBuf::from);
            #[cfg(not(debug_assertions))]
            let test_home: Option<PathBuf> = None;
            let (support, cache) = match test_home {
                Some(home) => (home.join("support"), home.join("cache")),
                None => (app.path().app_data_dir()?, app.path().app_cache_dir()?),
            };
            #[cfg(debug_assertions)]
            let test_base = if test_home_enabled() {
                std::env::var("COLLEGE_COMPANION_TEST_API").ok()
            } else {
                None
            };
            #[cfg(not(debug_assertions))]
            let test_base: Option<String> = None;
            // An update must never send the learner back to onboarding: restore any
            // support pointer that disappeared since the last pre-update snapshot.
            fs_recover(&support);
            let ai_service = ai::AiService::new(support.clone(), test_base)?;
            app.manage(AiState(Arc::new(Mutex::new(ai_service))));
            let service = VaultService::new(support.clone(), cache)?;
            app.manage(AppState(Arc::new(Mutex::new(service))));
            study::jobs::resume(app.handle(), &support);
            sync::runtime::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            transfer_commands::bundle_export,
            transfer_commands::bundle_inspect,
            transfer_commands::bundle_import,
            transfer_commands::sync_status,
            transfer_commands::sync_configure,
            transfer_commands::sync_choose_bridge,
            transfer_commands::sync_now,
            transfer_commands::sync_pair_offer,
            transfer_commands::sync_setup_offer,
            transfer_commands::sync_setup_revoke,
            transfer_commands::sync_setup_receive,
            transfer_commands::sync_pair,
            transfer_commands::sync_forget_peer,
            transfer_commands::sync_resolve,
            transfer_commands::sync_restore,
            transfer_commands::sync_compare,
            transfer_commands::resume_save,
            transfer_commands::resume_latest,
            feature_commands::theme_status,
            feature_commands::theme_preview,
            feature_commands::theme_apply,
            feature_commands::theme_save_custom,
            feature_commands::theme_delete_custom,
            feature_commands::school_palette_extract,
            feature_commands::theme_apply_school,
            feature_commands::study_status,
            feature_commands::chapter_upsert,
            feature_commands::material_import,
            feature_commands::material_add_text,
            feature_commands::material_set_transcript,
            feature_commands::ingestion_status,
            feature_commands::ingestion_cancel,
            feature_commands::ingestion_retry,
            feature_commands::syllabus_preview,
            feature_commands::syllabus_apply,
            feature_commands::memory_search,
            feature_commands::memory_ask,
            feature_commands::proposition_save,
            feature_commands::proposition_links_save,
            feature_commands::reasoning_chain_save,
            feature_commands::review_save,
            assist_commands::review_check,
            assist_commands::concepts_extract,
            assist_commands::chains_suggest,
            assist_commands::chat_image_add,
            assist_commands::chat_image_read,
            feature_commands::graph_layout_save,
            feature_commands::source_open,
            feature_commands::session_set_study,
            feature_commands::session_milestone_set,
            plugin_commands::plugins_status,
            plugin_commands::plugins_save,
            plugin_commands::code_runs_set,
            plugin_commands::code_run,
            plugin_commands::session_notes_load,
            plugin_commands::session_notes_save,
            plugin_commands::flashcards_generate,
            feature_commands::session_start_from_chapter,
            get_bootstrap,
            choose_storage_root,
            finish_onboarding,
            open_library,
            create_class,
            delete_class,
            choose_class_parent,
            open_class_folder,
            select_class,
            update_profile,
            reveal_folder,
            library_migration_preview,
            library_migrate,
            semester_list,
            semester_create,
            semester_select,
            semester_set_status,
            workspace_select,
            search_library,
            reveal_source,
            ai_status,
            ai_connect,
            ai_subscription_setup,
            ai_configure_github_oauth,
            ai_import_google_oauth,
            ai_connect_subscription,
            ai_cancel_sign_in,
            ai_refresh_connection,
            ai_disconnect,
            ai_save_models,
            ai_reload_catalog,
            ai_send,
            ai_cancel,
            ai_list_sessions,
            ai_load_session,
            ai_spend,
            ai_manage,
            ai_open_link,
            check_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("College Companion could not start");
}

#[cfg(debug_assertions)]
fn test_home_enabled() -> bool {
    std::env::var_os("COLLEGE_COMPANION_TEST_HOME").is_some()
}
