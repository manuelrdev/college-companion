use super::engine::{self, Snapshot};
use crate::{
    ai,
    error::{AppError, Result},
    storage::{atomic_json, read_json, read_json_limited},
    workspace::Context,
    AiState, AppState,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::{Emitter, Manager};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub lan_enabled: bool,
    pub bridge_path: Option<PathBuf>,
    #[serde(default)]
    pub bridge_device: Option<u64>,
    #[serde(default = "default_name")]
    pub device_name: String,
}
fn default_name() -> String {
    if cfg!(target_os = "windows") {
        "My PC".into()
    } else {
        "My Mac".into()
    }
}
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub config: Config,
    pub label: String,
    pub detail: String,
    pub last_success: Option<String>,
    pub default_bridge: Option<String>,
    #[serde(default)]
    pub default_bridge_provider: Option<String>,
    pub lan_port: Option<u16>,
    pub peers: Vec<super::lan::PeerSummary>,
    pub discovered: Vec<super::lan::Discovered>,
    pub conflicts: Vec<engine::Conflict>,
    pub deleted: Vec<engine::Deleted>,
    pub library_id: Option<Uuid>,
}
#[derive(Clone, Default)]
pub struct Runtime {
    pub status: Arc<Mutex<Status>>,
    pub lan: super::lan::Runtime,
}
#[cfg(test)]
mod bridge_tests {
    use super::*;
    #[test]
    fn bridge_prefers_an_existing_sync_folder_then_provider_priority() {
        let dir = tempfile::tempdir().unwrap();
        let icloud = dir.path().join("icloud");
        let onedrive = dir.path().join("onedrive");
        let dropbox = dir.path().join("dropbox");
        let roots = vec![
            (CloudProvider::ICloud, icloud.clone()),
            (CloudProvider::OneDrive, onedrive.clone()),
            (CloudProvider::GoogleDrive, dir.path().join("missing")),
            (CloudProvider::Dropbox, dropbox.clone()),
        ];
        assert_eq!(pick_bridge(&roots), None);
        fs::create_dir(&dropbox).unwrap();
        fs::create_dir(&onedrive).unwrap();
        // Priority order when no computer has created the folder yet.
        assert_eq!(
            pick_bridge(&roots),
            Some((CloudProvider::OneDrive, onedrive.join(BRIDGE_FOLDER)))
        );
        fs::create_dir(&icloud).unwrap();
        assert_eq!(pick_bridge(&roots).unwrap().0, CloudProvider::ICloud);
        // The PC (no iCloud) and the Mac converge on the folder that already exists.
        fs::create_dir(dropbox.join(BRIDGE_FOLDER)).unwrap();
        assert_eq!(
            pick_bridge(&roots),
            Some((CloudProvider::Dropbox, dropbox.join(BRIDGE_FOLDER)))
        );
    }
}
pub fn config(context: &Context) -> Result<Config> {
    let path = context
        .support
        .join("sync-configs")
        .join(format!("{}.json", context.library()?.id));
    if path.try_exists()? {
        read_json(&path)
    } else {
        Ok(Config {
            device_name: default_name(),
            ..Default::default()
        })
    }
}
pub const BRIDGE_FOLDER: &str = "College Companion Sync";

/// A desktop-synced cloud folder that can carry the asynchronous bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudProvider {
    ICloud,
    OneDrive,
    GoogleDrive,
    Dropbox,
}
impl CloudProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::ICloud => "iCloud",
            Self::OneDrive => "OneDrive",
            Self::GoogleDrive => "Google Drive",
            Self::Dropbox => "Dropbox",
        }
    }
}

/// Folders a cloud client keeps in sync, in priority order: iCloud Drive, OneDrive,
/// Google Drive, then Dropbox. Only well-known locations are probed.
fn cloud_roots() -> Vec<(CloudProvider, PathBuf)> {
    use CloudProvider::*;
    let mut roots = vec![];
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let children = |parent: &Path, prefix: &str| -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(parent)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
                    .map(|e| e.path())
                    .collect()
            })
            .unwrap_or_default();
        found.sort();
        found
    };
    #[cfg(target_os = "macos")]
    if let Some(home) = &home {
        let storage = home.join("Library/CloudStorage");
        roots.push((
            ICloud,
            home.join("Library/Mobile Documents/com~apple~CloudDocs"),
        ));
        for path in children(&storage, "OneDrive") {
            roots.push((OneDrive, path));
        }
        roots.push((OneDrive, home.join("OneDrive")));
        for path in children(&storage, "GoogleDrive") {
            roots.push((GoogleDrive, path.join("My Drive")));
        }
        roots.push((GoogleDrive, home.join("Google Drive/My Drive")));
        roots.push((Dropbox, storage.join("Dropbox")));
    }
    #[cfg(windows)]
    {
        if let Some(home) = &home {
            roots.push((ICloud, home.join("iCloudDrive")));
        }
        for variable in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Some(path) = std::env::var_os(variable) {
                roots.push((OneDrive, PathBuf::from(path)));
            }
        }
        if let Some(home) = &home {
            roots.push((OneDrive, home.join("OneDrive")));
            roots.push((GoogleDrive, home.join("Google Drive").join("My Drive")));
        }
        // Google Drive for desktop mounts a virtual drive at G: by default. Other
        // letters are not probed: a disconnected network drive can stall a check.
        roots.push((GoogleDrive, PathBuf::from("G:\\My Drive")));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = &children;
    // Dropbox records its real location in info.json on both systems.
    let info = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Dropbox/info.json"))
    } else {
        home.as_ref().map(|h| h.join(".dropbox/info.json"))
    };
    if let Some(text) = info.and_then(|p| fs::read_to_string(p).ok()) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            for account in ["personal", "business"] {
                if let Some(path) = value[account]["path"].as_str() {
                    roots.push((Dropbox, PathBuf::from(path)));
                }
            }
        }
    }
    if let Some(home) = &home {
        roots.push((Dropbox, home.join("Dropbox")));
    }
    roots
}

/// Prefer a provider that already holds the bridge folder, so the Mac and the PC
/// converge on the same one; otherwise the first available provider in priority order.
pub fn pick_bridge(roots: &[(CloudProvider, PathBuf)]) -> Option<(CloudProvider, PathBuf)> {
    roots
        .iter()
        .find(|(_, root)| root.join(BRIDGE_FOLDER).is_dir())
        .or_else(|| roots.iter().find(|(_, root)| root.is_dir()))
        .map(|(provider, root)| (*provider, root.join(BRIDGE_FOLDER)))
}
pub fn default_bridge_with_provider() -> Option<(CloudProvider, PathBuf)> {
    pick_bridge(&cloud_roots())
}
pub fn default_bridge() -> Option<PathBuf> {
    default_bridge_with_provider().map(|(_, path)| path)
}
/// The cloud provider a configured bridge lives in, if it is a known one.
pub fn bridge_provider(bridge: &Path) -> Option<CloudProvider> {
    cloud_roots()
        .into_iter()
        .find(|(_, root)| bridge.starts_with(root))
        .map(|(provider, _)| provider)
}
pub fn save_config(context: &Context, mut value: Config) -> Result<()> {
    crate::records::validate_text(&value.device_name, "Device name", 100)?;
    if value.enabled {
        context.library()?;
        #[cfg(target_os = "macos")]
        if crate::study::media::extract(
            &context.root,
            "cloud",
            "en-US",
            0,
            false,
            &std::sync::atomic::AtomicBool::new(false),
        )?
        .cloud
        .unwrap_or(false)
        {
            return Err(AppError::new("cloud_working_copy","Keep the working library outside iCloud Drive. Export a full-library bundle and open it in a local folder, then use iCloud only as the bridge."));
        }
        if let Some(path) = value.bridge_path.as_ref() {
            if !path.is_absolute() {
                return Err(AppError::new(
                    "invalid_bridge",
                    "Choose an absolute bridge folder.",
                ));
            }
            let ancestor = path.ancestors().find(|p| p.exists()).ok_or_else(|| {
                AppError::new("invalid_bridge", "The bridge drive is unavailable.")
            })?;
            let canonical = fs::canonicalize(ancestor)?;
            if canonical.starts_with(&context.root)
                || context.root.starts_with(&canonical) && canonical == *path
            {
                return Err(AppError::new(
                    "invalid_bridge",
                    "Keep the bridge separate from your working library.",
                ));
            }
            fs::create_dir_all(path)?;
            let canonical = fs::canonicalize(path)?;
            if canonical.starts_with(&context.root) || context.root.starts_with(&canonical) {
                return Err(AppError::new(
                    "invalid_bridge",
                    "Keep the bridge separate from your working library.",
                ));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                value.bridge_device = Some(fs::metadata(&canonical)?.dev());
            }
            value.bridge_path = Some(canonical);
        }
    }
    let folder = context.support.join("sync-configs");
    fs::create_dir_all(&folder)?;
    atomic_json(
        &folder.join(format!("{}.json", context.library()?.id)),
        &value,
        true,
    )?;
    super::wake();
    Ok(())
}
pub fn context(app: &tauri::AppHandle) -> Result<Context> {
    app.state::<AppState>()
        .0
        .lock()
        .map_err(|_| unavailable())?
        .local_context()
}
fn unavailable() -> AppError {
    AppError::new(
        "sync_unavailable",
        "Sync is temporarily busy. Your local files are preserved.",
    )
}
pub fn snapshot(app: &tauri::AppHandle) -> Result<Snapshot> {
    let state = app.state::<AppState>();
    let service = state.0.lock().map_err(|_| unavailable())?;
    let context = service.local_context()?;
    let config = config(&context)?;
    if !config.enabled {
        return Err(AppError::new(
            "sync_disabled",
            "Sync is disabled for this library.",
        ));
    }
    engine::snapshot(&context, config.device_name)
}
pub fn apply(
    app: &tauri::AppHandle,
    incoming: &Snapshot,
    objects: &Path,
) -> Result<engine::Applied> {
    let ai_state = app.state::<AiState>();
    ai::lock(&ai_state.0)?.begin_maintenance()?;
    let result = (|| {
        let state = app.state::<AppState>();
        let mut service = state.0.lock().map_err(|_| unavailable())?;
        let classes = service
            .local_context()?
            .library()?
            .classes
            .iter()
            .map(|c| c.id)
            .collect::<Vec<_>>();
        app.state::<crate::study::jobs::Runtime>()
            .require_idle(&classes)?;
        let context = service.local_context()?;
        let applied = engine::apply(&context, incoming, objects)?;
        if applied.changed > 0 {
            service.bootstrap()?;
            let _ = app.emit("library://changed", ());
        }
        Ok(applied)
    })();
    ai::lock(&ai_state.0)?.end_maintenance();
    result
}
pub fn bridge_publish(context: &Context, bridge: &Path, snapshot: &Snapshot) -> Result<()> {
    let root = bridge.join(snapshot.library_id.to_string());
    let objects = root.join("objects");
    fs::create_dir_all(&objects)?;
    let own = engine::objects(context)?;
    for state in snapshot.files.values().filter(|s| !s.tombstone) {
        let target = engine::object_path(&objects, &state.sha256)?;
        if target.try_exists()? && fs::metadata(&target)?.len() == state.size {
            continue;
        }
        let source = engine::object_path(&own, &state.sha256)?;
        let mut staged = tempfile::NamedTempFile::new_in(&objects)?;
        std::io::copy(&mut fs::File::open(source)?, &mut staged)?;
        staged.as_file().sync_all()?;
        staged.persist(target).map_err(|e| e.error)?;
    }
    let batches = root.join("batches").join(snapshot.device_id.to_string());
    fs::create_dir_all(&batches)?;
    let destination = batches.join(format!("{}.json", snapshot.id));
    if !destination.try_exists()? {
        atomic_json(&destination, snapshot, false)?;
    }
    Ok(())
}
pub fn bridge_batches(context: &Context, bridge: &Path) -> Result<Vec<(Snapshot, PathBuf)>> {
    let root = bridge.join(context.library()?.id.to_string());
    let batches = root.join("batches");
    if !batches.try_exists()? {
        return Ok(vec![]);
    }
    let mut values = vec![];
    let mut count = 0;
    for entry in fs::read_dir(batches)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir()
            || Uuid::parse_str(&entry.file_name().to_string_lossy()).is_err()
        {
            continue;
        }
        for batch in fs::read_dir(entry.path())? {
            let batch = batch?;
            if !batch.file_type()?.is_file() || batch.path().extension().is_none_or(|x| x != "json")
            {
                continue;
            }
            count += 1;
            if count > 20000 {
                return Err(AppError::new("bridge_limit","This bridge has too many batches. Choose a fresh bridge folder; working files are preserved."));
            }
            let snapshot: Snapshot = read_json_limited(&batch.path(), &[1], 32 * 1024 * 1024)?;
            engine::validate(&snapshot)?;
            if snapshot.device_id != context.device && engine::needed(context, &snapshot)? {
                values.push((snapshot, root.join("objects")));
            }
        }
    }
    values.sort_by_key(|(s, _)| s.files.values().map(|f| f.logical_time).max().unwrap_or(0));
    Ok(values)
}
pub fn status(app: &tauri::AppHandle) -> Result<Status> {
    let runtime = app.state::<Runtime>();
    let mut status = runtime.status.lock().map_err(|_| unavailable())?.clone();
    let detected = default_bridge_with_provider();
    status.default_bridge = detected.as_ref().map(|(_, p)| p.display().to_string());
    status.default_bridge_provider = detected.as_ref().map(|(c, _)| c.label().to_owned());
    let current_id = context(app)
        .ok()
        .and_then(|c| c.library().ok())
        .map(|l| l.id);
    if current_id != status.library_id {
        status = Status {
            label: "Checking local sync…".into(),
            default_bridge: detected.as_ref().map(|(_, p)| p.display().to_string()),
            default_bridge_provider: detected.as_ref().map(|(c, _)| c.label().to_owned()),
            ..Default::default()
        };
    }
    if let Ok(context) = context(app) {
        if let Ok(library) = context.library() {
            status.library_id = Some(library.id);
            status.config = config(&context)?;
            status.conflicts = engine::conflicts(&context)?;
            status.deleted = engine::deleted(&context)?;
            status.peers = super::lan::peers(&context)?
                .into_iter()
                .map(|p| p.summary())
                .collect();
        }
    }
    status.discovered = runtime
        .lan
        .discovered
        .lock()
        .map_err(|_| unavailable())?
        .values()
        .cloned()
        .collect();
    status.lan_port = *runtime.lan.port.lock().map_err(|_| unavailable())?;
    if !status.config.enabled {
        status.label = "Local only".into();
        status.detail = "Sync is off. Your working library stays on this computer.".into();
    }
    Ok(status)
}
fn set_status(app: &tauri::AppHandle, label: &str, detail: String, success: bool) {
    if let Ok(mut status) = app.state::<Runtime>().status.lock() {
        status.library_id = context(app)
            .ok()
            .and_then(|c| c.library().ok())
            .map(|l| l.id);
        status.label = label.into();
        status.detail = detail;
        if success {
            status.last_success = Some(chrono::Utc::now().to_rfc3339());
        }
    }
    let _ = app.emit("sync://changed", ());
}
pub fn start(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_published = None;

        loop {
            let result=async{
                let ctx=context(&app)?;let Ok(_)=ctx.library()else{super::lan::stop(&app).await;return Ok(());};
                // Recovery is always local and runs even when the user has disabled transports.
                let receipt=ctx.support.join("libraries").join(ctx.library()?.id.to_string()).join("pending-sync.json");
                if receipt.try_exists()? {let incoming:Snapshot=read_json_limited(&receipt,&[1],32*1024*1024)?;apply(&app,&incoming,&engine::objects(&ctx)?)?;}
                let cfg=config(&ctx)?;if !cfg.enabled{super::lan::stop(&app).await;return Ok(());}
                if cfg.lan_enabled{super::lan::start(app.clone()).await?;}else{super::lan::stop(&app).await;}
                let own=snapshot(&app)?;
                let mut changed=false;
                if let Some(bridge)=cfg.bridge_path.as_ref(){
                    if !bridge.is_dir(){return Err(AppError::new("bridge_unavailable","The bridge drive or folder is unavailable. Changes remain queued locally."));}
                    #[cfg(unix)]{use std::os::unix::fs::MetadataExt;if cfg.bridge_device.is_some_and(|device|fs::metadata(bridge).map(|m|m.dev()!=device).unwrap_or(true)){return Err(AppError::new("bridge_unavailable","The configured bridge drive changed. Choose the mounted bridge folder again in Settings; local changes remain queued."));}}
                    let cloud=bridge_provider(bridge).map(CloudProvider::label);set_status(&app,&format!("{} Bridge · Catching up…",cloud.unwrap_or("Folder")),"Checking verified batches; partial downloads remain queued.".into(),false);
                    if last_published!=Some((own.library_id,own.id,bridge.clone())) {bridge_publish(&ctx,bridge,&own)?;last_published=Some((own.library_id,own.id,bridge.clone()));}
                    for (incoming,objects) in bridge_batches(&ctx,bridge)?{let result=apply(&app,&incoming,&objects)?;changed|=result.changed>0;}
                }
                let lan=if cfg.lan_enabled{super::lan::exchange(&app,&ctx).await?}else{false};
                if changed{super::wake();}
                let cloud=cfg.bridge_path.as_deref().and_then(bridge_provider).map(CloudProvider::label);let bridge_label=cloud.map(|c|format!("Synced · Local + {c}")).unwrap_or_else(||"Synced · Local + bridge".into());let (label,detail)=if cfg.bridge_path.is_some(){(bridge_label.as_str(),"All available bridge batches verified. Cloud upload/download runs through its desktop client; this app cannot confirm the provider's server status.")}
                    else if lan{("LAN Peer · Synced","The paired computer and this working library exchanged verified revisions.")}
                    else{("Offline · Changes queued","Waiting for a paired computer or an available bridge. Changes remain saved locally.")};
                set_status(&app,label,detail.into(),true);Ok::<_,AppError>(())
            }.await;
            if let Err(error) = result {
                if !["no_library", "migration_required"].contains(&error.code.as_str()) {
                    set_status(&app, "Offline · Changes queued", error.message, false);
                }
            }
            let notifier = super::notifier();
            tokio::select! {_=tokio::time::sleep(std::time::Duration::from_secs(8))=>{},_=notifier.notified()=>{}}
        }
    });
}
