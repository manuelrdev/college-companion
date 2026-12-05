mod error;
mod index;
pub mod records;
mod storage;
mod vault;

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
async fn reveal_folder(class_id: Option<Uuid>, state: State<'_, AppState>) -> Result<()> {
    let path = with_service(&state, move |service| service.reveal_path(class_id)).await?;
    // Only validated library/class paths can reach Finder. There is no shell command IPC.
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("/usr/bin/open")
            .arg("-R")
            .arg(path)
            .status()?;
        if !status.success() {
            return Err(AppError::new(
                "finder_unavailable",
                "Finder could not reveal this folder.",
            ));
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err(AppError::new(
            "unsupported_platform",
            "This build currently supports macOS only.",
        ))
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
            let service = VaultService::new(support, cache)?;
            app.manage(AppState(Arc::new(Mutex::new(service))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap,
            choose_storage_root,
            finish_onboarding,
            open_library,
            create_class,
            choose_class_parent,
            open_class_folder,
            select_class,
            update_profile,
            reveal_folder
        ])
        .run(tauri::generate_context!())
        .expect("College Companion could not start");
}
