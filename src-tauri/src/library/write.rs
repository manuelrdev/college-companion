//! Vault-only write coordination. OAuth, credentials, caches and device settings never enter it.
use super::records::Library;
use crate::{
    error::{AppError, Result},
    storage::{atomic_json, safe_join},
};
use chrono::Utc;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
use uuid::Uuid;

static WRITES: Mutex<()> = Mutex::new(());
static CONTEXTS: OnceLock<Mutex<BTreeMap<PathBuf, PathBuf>>> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileState {
    pub sha256: String,
    pub size: u64,
    pub revision_id: Uuid,
    pub parent_revision_ids: Vec<Uuid>,
    pub writer_device_id: Uuid,
    pub logical_time: u64,
    pub updated_at: String,
    pub tombstone: bool,
    #[serde(default)]
    pub clock: BTreeMap<Uuid, u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    #[schemars(range(min = 1, max = 2))]
    pub schema_version: u32,
    pub library_id: Uuid,
    pub logical_time: u64,
    pub files: BTreeMap<String, FileState>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snapshot {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

pub fn register(root: &Path, support: &Path) -> Result<()> {
    CONTEXTS
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| unavailable())?
        .insert(root.to_path_buf(), support.to_path_buf());
    Ok(())
}
fn unavailable() -> AppError {
    AppError::new(
        "write_unavailable",
        "The vault write coordinator needs to restart. Your files are preserved.",
    )
}
fn journal(root: &Path, id: Uuid) -> Result<Option<PathBuf>> {
    let contexts = CONTEXTS
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| unavailable())?;
    let Some(support) = contexts.get(root) else {
        return Ok(None);
    };
    let folder = support.join("libraries").join(id.to_string());
    fs::create_dir_all(&folder)?;
    Ok(Some(folder.join("pending-write.json")))
}
pub fn hash(path: &Path) -> Result<(String, u64)> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if cloud_placeholder_attributes(meta.file_attributes()) {
            return Err(AppError::new("sync_waiting","This cloud file is not downloaded. In File Explorer, choose Always keep on this device and retry. No deletion was inferred."));
        }
    }
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(AppError::new(
            "unsafe_path",
            "Only original regular files can enter the vault.",
        ));
    }
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut size = 0;
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
        size += count as u64;
    }
    Ok((format!("{:x}", hasher.finalize()), size))
}
pub fn cloud_placeholder_attributes(attributes: u32) -> bool {
    // FILE_ATTRIBUTE_OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS.
    attributes & (0x1000 | 0x40000 | 0x400000) != 0
}
pub fn tree(root: &Path, relative: &str, result: &mut Vec<Snapshot>) -> Result<()> {
    tree_inner(root, relative, result, false)
}
fn tree_inner(root: &Path, relative: &str, result: &mut Vec<Snapshot>, cached: bool) -> Result<()> {
    if result.len() > 50000 {
        return Err(AppError::new(
            "library_too_large",
            "This operation supports up to 50,000 files at a time.",
        ));
    }
    let path = safe_join(root, relative)?;
    let meta = fs::symlink_metadata(&path)?;
    if meta.file_type().is_symlink() {
        return Err(AppError::new(
            "unsafe_path",
            "Linked files cannot be migrated or indexed. Choose the original folder.",
        ));
    }
    if meta.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| AppError::new("unsafe_path", "A filename is not valid Unicode."))?;
            if name == ".DS_Store"
                || name.starts_with(".cc-")
                || name == "search.sqlite"
                || name == "cache"
            {
                continue;
            }
            tree_inner(root, &format!("{relative}/{name}"), result, cached)?;
        }
    } else {
        let (sha256, size) = if cached {
            inventory_hash(&path, relative)?
        } else {
            hash(&path)?
        };
        result.push(Snapshot {
            path: relative.into(),
            sha256,
            size,
        });
    }
    Ok(())
}
pub fn inventory(root: &Path, library: &Library) -> Result<Vec<Snapshot>> {
    let mut result = vec![];
    for relative in [
        "profile.json",
        "settings.json",
        "library.json",
        ".history",
        crate::sync::resume::FOLDER,
    ] {
        if safe_join(root, relative)?.try_exists()? {
            tree_inner(root, relative, &mut result, true)?;
        }
    }
    for folder in &library.semesters {
        tree_inner(root, &format!("{folder}/semester.json"), &mut result, true)?;
        let history = format!("{folder}/.history");
        if safe_join(root, &history)?.try_exists()? {
            tree_inner(root, &history, &mut result, true)?;
        }
    }
    for class in &library.classes {
        tree_inner(root, &class.path, &mut result, true)?;
    }
    result.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}

pub fn copy_directories(source: &Path, destination: &Path) -> Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| AppError::new("unsafe_path", "A filename is not valid Unicode."))?;
        if name == ".DS_Store" || name.starts_with(".cc-") || name == "cache" {
            continue;
        }
        let path = safe_join(source, &name)?;
        if fs::symlink_metadata(&path)?.is_dir() {
            let target = safe_join(destination, &name)?;
            fs::create_dir_all(&target)?;
            copy_directories(&path, &target)?;
        }
    }
    Ok(())
}
pub(crate) fn reconcile_locked(root: &Path, library: &Library, device: Uuid) -> Result<()> {
    if let Some(support) = support(root)? {
        if support
            .join("libraries")
            .join(library.id.to_string())
            .join("pending-sync.json")
            .try_exists()?
        {
            return Err(AppError::new(
                "sync_recovery",
                "A local sync transaction is being recovered. Changes remain queued.",
            ));
        }
    }
    // Finish the whole scan before producing tombstones. An I/O failure cannot mean deletion.
    let current = inventory(root, library)?;
    fs::create_dir_all(safe_join(root, "sync")?)?;
    let path = safe_join(root, "sync/manifest.json")?;
    let mut manifest = if path.try_exists()? {
        let value: Manifest = crate::storage::read_json_limited(&path, &[1, 2], 64 * 1024 * 1024)?;
        if value.library_id != library.id {
            return Err(AppError::new(
                "invalid_manifest",
                "The sync manifest belongs to another library.",
            ));
        }
        value
    } else {
        Manifest {
            schema_version: 2,
            library_id: library.id,
            logical_time: 0,
            files: BTreeMap::new(),
        }
    };
    let mut changed = !path.try_exists()? || manifest.schema_version != 2;
    manifest.schema_version = 2;
    for state in manifest.files.values_mut() {
        if state.clock.is_empty() {
            state
                .clock
                .insert(state.writer_device_id, state.logical_time);
            changed = true;
        }
    }
    let seen: std::collections::HashSet<_> = current.iter().map(|s| s.path.as_str()).collect();
    let removed: Vec<_> = manifest
        .files
        .iter()
        .filter(|(path, state)| !state.tombstone && !seen.contains(path.as_str()))
        .map(|(path, _)| path.clone())
        .collect();
    for (relative, hash, size, tombstone) in current
        .iter()
        .map(|s| (s.path.clone(), s.sha256.clone(), s.size, false))
        .chain(removed.into_iter().map(|p| (p, String::new(), 0, true)))
    {
        let previous = manifest.files.get(&relative);
        if previous.is_some_and(|p| p.sha256 == hash && p.size == size && p.tombstone == tombstone)
        {
            continue;
        }
        manifest.logical_time = manifest.logical_time.checked_add(1).ok_or_else(|| {
            AppError::new("invalid_manifest", "The change counter exceeded its limit.")
        })?;
        let parents = previous.map(|p| vec![p.revision_id]).unwrap_or_default();
        let mut clock = previous.map(|p| p.clock.clone()).unwrap_or_default();
        clock.insert(device, manifest.logical_time);
        // Plain files receive causal revisions here; JSON's own revision envelope remains intact.
        manifest.files.insert(
            relative,
            FileState {
                sha256: hash,
                size,
                revision_id: Uuid::new_v4(),
                parent_revision_ids: parents,
                writer_device_id: device,
                logical_time: manifest.logical_time,
                updated_at: Utc::now().to_rfc3339(),
                tombstone,
                clock,
            },
        );
        changed = true;
    }
    if changed {
        crate::sync::engine::cache_if_enabled(root, &manifest)?;
        atomic_json(&path, &manifest, true)?;
        crate::sync::wake();
    }
    if let Some(path) = journal(root, library.id)? {
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}
pub(crate) fn exclusive<T>(action: impl FnOnce() -> Result<T>) -> Result<T> {
    let _guard = WRITES.lock().map_err(|_| unavailable())?;
    action()
}
pub(crate) fn support(root: &Path) -> Result<Option<PathBuf>> {
    Ok(CONTEXTS
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| unavailable())?
        .get(root)
        .cloned())
}
pub fn reconcile(root: &Path, library: &Library, device: Uuid) -> Result<()> {
    let _guard = WRITES.lock().map_err(|_| unavailable())?;
    reconcile_locked(root, library, device)
}
pub fn coordinated<T>(
    record_root: &Path,
    device: Uuid,
    action: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let Some(root) = super::containing(record_root)? else {
        return action();
    };
    // Inactive staging folders are never syncable and are published by their parent transaction.
    if record_root.strip_prefix(&root).ok().is_some_and(|p| {
        p.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with(".cc-"))
    }) {
        return action();
    }
    let _guard = WRITES.lock().map_err(|_| unavailable())?;
    let library = super::load(&root)?.ok_or_else(unavailable)?;
    if let Some(path) = journal(&root, library.id)? {
        atomic_json(
            &path,
            &serde_json::json!({"schemaVersion":1,"libraryId":library.id,"pending":true}),
            true,
        )?;
    }
    if let Some(support) = support(&root)? {
        if support
            .join("libraries")
            .join(library.id.to_string())
            .join("pending-sync.json")
            .try_exists()?
        {
            return Err(AppError::new("sync_recovery","Finish local sync recovery before editing this library. Your prompt and existing files are preserved."));
        }
    }
    let result = action()?;
    // Library membership itself may have changed in this transaction.
    let library = super::load(&root)?.ok_or_else(unavailable)?;
    // The user record is already durable. A temporary failure elsewhere in the
    // library leaves the durable journal pending instead of reporting a lost reply.
    let _ = reconcile_locked(&root, &library, device);
    Ok(result)
}

// Large originals are immutable in the app. Stat hints avoid rereading a multi-GB
// recording on each keystroke. Export and all incoming verification still hash bytes.
#[cfg(unix)]
fn inventory_hash(path: &Path, relative: &str) -> Result<(String, u64)> {
    use std::os::unix::fs::MetadataExt;
    type Stamp = (u64, u64, u64, i64, i64, i64, i64);
    type Cache = BTreeMap<PathBuf, (Stamp, (String, u64))>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let meta = fs::symlink_metadata(path)?;
    if meta.len() < 16 * 1024 * 1024
        || (!relative.contains("/materials/originals/")
            && !relative.contains("/.history/")
            && !relative.starts_with(".history/"))
    {
        return hash(path);
    }
    if !meta.is_file() || meta.file_type().is_symlink() {
        return hash(path);
    }
    let stamp = |m: &fs::Metadata| {
        (
            m.dev(),
            m.ino(),
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        )
    };
    let key = stamp(&meta);
    let cache = CACHE.get_or_init(Default::default);
    if let Some((saved, value)) = cache.lock().map_err(|_| unavailable())?.get(path) {
        if *saved == key {
            return Ok(value.clone());
        }
    }
    let result = hash(path)?;
    if stamp(&fs::symlink_metadata(path)?) == key {
        let mut cache = cache.lock().map_err(|_| unavailable())?;
        if cache.len() > 20000 {
            cache.clear();
        }
        cache.insert(path.to_path_buf(), (key, result.clone()));
    }
    Ok(result)
}
#[cfg(not(unix))]
fn inventory_hash(path: &Path, _relative: &str) -> Result<(String, u64)> {
    hash(path)
}
