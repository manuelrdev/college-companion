use crate::{
    error::{AppError, Result},
    portability::{self, Scope},
    sync::{self, runtime},
    with_service, AiState, AppState,
};
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

#[tauri::command]
pub async fn bundle_export(
    scope: Scope,
    id: Option<Uuid>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>> {
    let picker = app.clone();
    let destination = tauri::async_runtime::spawn_blocking(move || {
        picker
            .dialog()
            .file()
            .set_title("Export portable bundle")
            .set_file_name("College Companion.ccbundle")
            .add_filter("College Companion bundle", &["ccbundle"])
            .blocking_save_file()
    })
    .await
    .map_err(|_| AppError::new("picker_unavailable", "The export picker could not open."))?;
    let Some(destination) = destination else {
        return Ok(None);
    };
    let mut destination = destination
        .into_path()
        .map_err(|_| AppError::new("invalid_destination", "Choose a local bundle destination."))?;
    if destination.extension().is_none_or(|e| e != "ccbundle") {
        destination.set_extension("ccbundle");
    }
    with_service(&state, move |service| {
        let mut classes = vec![];
        for class in service.class_members()? {
            let root = service.class_path(class.id)?;
            classes.push((class, root));
        }
        portability::export(&service.local_context()?, scope, id, &classes, &destination)?;
        Ok(Some(destination.display().to_string()))
    })
    .await
}
#[tauri::command]
pub async fn bundle_inspect(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<portability::Inspection>> {
    let picker = app.clone();
    let selected = tauri::async_runtime::spawn_blocking(move || {
        picker
            .dialog()
            .file()
            .set_title("Inspect a portable bundle")
            .add_filter("College Companion bundle", &["ccbundle"])
            .blocking_pick_file()
    })
    .await
    .map_err(|_| AppError::new("picker_unavailable", "The import picker could not open."))?;
    let Some(path) = selected else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|_| {
        AppError::new(
            "invalid_source",
            "Download the bundle to this computer first.",
        )
    })?;
    with_service(&state, move |s| {
        Ok(Some(portability::inspect(&s.local_context()?, &path)?))
    })
    .await
}
#[tauri::command]
pub async fn bundle_import(
    handle: Uuid,
    mode: String,
    semester_id: Option<Uuid>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<crate::vault::Bootstrap> {
    let destination = if mode == "new-library" {
        let selected = crate::pick_folder(
            app.clone(),
            "Choose a local parent folder for the imported library",
        )
        .await?
        .ok_or_else(|| {
            AppError::new(
                "canceled",
                "Import canceled. Your current library is unchanged.",
            )
        })?;
        Some(selected.join("College Companion"))
    } else {
        None
    };
    if !["merge", "copy", "new-library"].contains(&mode.as_str()) {
        return Err(AppError::new(
            "validation",
            "Choose merge, add a copy, or open a full library.",
        ));
    }
    let jobs = app.state::<crate::study::jobs::Runtime>().inner().clone();
    let bootstrap = crate::vault_maintenance(&state, &ai_state, move |s| {
        jobs.require_idle(&s.class_members()?.iter().map(|c| c.id).collect::<Vec<_>>())?;
        let context = s.local_context()?;
        if let Some(destination) = destination {
            let root = portability::open_library(&context, handle, &destination)?;
            s.adopt_import(root)
        } else {
            portability::import_into(&context, handle, mode == "copy", semester_id)?;
            s.bootstrap()
        }
    })
    .await?;
    sync::wake();
    let _ = app.emit("library://changed", ());
    Ok(bootstrap)
}
#[tauri::command]
pub async fn sync_status(app: tauri::AppHandle) -> Result<runtime::Status> {
    runtime::status(&app)
}
#[tauri::command]
pub async fn sync_configure(
    config: runtime::Config,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<runtime::Status> {
    with_service(&state, move |s| {
        runtime::save_config(&s.local_context()?, config)
    })
    .await?;
    runtime::status(&app)
}
#[tauri::command]
pub async fn sync_choose_bridge(app: tauri::AppHandle) -> Result<Option<String>> {
    Ok(
        crate::pick_folder(app, "Choose a shared catch-up bridge folder")
            .await?
            .map(|p| p.display().to_string()),
    )
}
#[tauri::command]
pub async fn sync_now() {
    sync::wake();
}
#[tauri::command]
pub async fn sync_pair_offer(app: tauri::AppHandle) -> Result<sync::lan::PairOffer> {
    sync::lan::offer(&app).await
}
#[tauri::command]
pub async fn sync_setup_offer(app: tauri::AppHandle) -> Result<sync::lan::setup::SetupCode> {
    sync::lan::setup::offer(&app).await
}
#[tauri::command]
pub async fn sync_setup_revoke(app: tauri::AppHandle) -> Result<()> {
    app.state::<runtime::Runtime>().lan.setup.revoke();
    Ok(())
}
#[tauri::command]
pub async fn sync_setup_receive(
    code: String,
    handle: String,
    on_event: tauri::ipc::Channel<sync::lan::setup::Progress>,
    app: tauri::AppHandle,
) -> Result<crate::vault::Bootstrap> {
    sync::lan::setup::receive(&app, zeroize::Zeroizing::new(code), handle, on_event).await
}
#[tauri::command]
pub async fn sync_pair(endpoint: String, code: String, app: tauri::AppHandle) -> Result<()> {
    sync::lan::pair(&app, endpoint, code).await
}
#[tauri::command]
pub async fn sync_forget_peer(id: Uuid, state: State<'_, AppState>) -> Result<()> {
    with_service(&state, move |s| sync::lan::forget(&s.local_context()?, id)).await
}
#[tauri::command]
pub async fn sync_resolve(
    id: Uuid,
    choice: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<runtime::Status> {
    crate::vault_maintenance(&state, &ai_state, move |s| {
        sync::engine::resolve(&s.local_context()?, id, &choice)
    })
    .await?;
    let _ = app.emit("library://changed", ());
    runtime::status(&app)
}
#[tauri::command]
pub async fn sync_restore(
    id: Uuid,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    ai_state: State<'_, AiState>,
) -> Result<runtime::Status> {
    crate::vault_maintenance(&state, &ai_state, move |s| {
        sync::engine::restore(&s.local_context()?, id)
    })
    .await?;
    let _ = app.emit("library://changed", ());
    runtime::status(&app)
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub path: String,
    pub local: String,
    pub remote: String,
    pub binary: bool,
}
#[tauri::command]
pub async fn sync_compare(id: Uuid, state: State<'_, AppState>) -> Result<Comparison> {
    with_service(&state,move|s|{
        let context=s.local_context()?;let conflict=sync::engine::conflicts(&context)?.into_iter().find(|c|c.id==id).ok_or_else(||AppError::new("conflict_missing","This conflict is no longer pending."))?;
        fn text(path:&std::path::Path)->Result<(String,bool)>{use std::io::Read;let mut bytes=vec![];std::fs::File::open(path)?.take(100001).read_to_end(&mut bytes)?;if bytes.len()>100000{return Ok(("This file is too large for inline comparison. Both originals remain in the library and recovery folder.".into(),true));}match String::from_utf8(bytes){Ok(s)=>Ok((s,false)),Err(_)=>Ok(("Binary material: compare the original and its recovery copy in the file manager.".into(),true))}}
        let local_path=crate::storage::safe_join(&context.root,&conflict.path)?;
        let (local,a)=if conflict.local.tombstone{("Deleted locally".into(),false)}else{text(&local_path)?};
        let (remote,b)=if let Some(path)=conflict.copy_path{text(&crate::storage::safe_join(&context.root,&path)?)?}else{("Deleted on the other computer".into(),false)};
        Ok(Comparison{path:conflict.path,local,remote,binary:a||b})
    }).await
}

/// Records where the learner is on this computer for the other computer to offer.
#[tauri::command]
pub async fn resume_save(
    place: sync::resume::ResumeInput,
    state: State<'_, AppState>,
) -> Result<()> {
    with_service(&state, move |service| {
        let context = service.local_context()?;
        let library = context.library()?;
        if !library.classes.iter().any(|m| m.id == place.class_id) {
            return Err(AppError::new(
                "unknown_class",
                "This class is not in the library.",
            ));
        }
        let name = runtime::config(&context)?.device_name;
        sync::resume::save(&context, &name, place).map(|_| ())
    })
    .await
}
/// The newest place another computer recorded, when it is newer than this one's.
#[tauri::command]
pub async fn resume_latest(
    state: State<'_, AppState>,
) -> Result<Option<sync::resume::ResumeState>> {
    with_service(&state, move |service| {
        let context = service.local_context()?;
        let Ok(library) = context.library() else {
            return Ok(None);
        };
        let classes: Vec<Uuid> = library.classes.iter().map(|m| m.id).collect();
        sync::resume::latest_elsewhere(&context, &classes)
    })
    .await
}
