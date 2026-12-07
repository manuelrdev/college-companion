//! Vault-only write coordination. OAuth, credentials, caches and device settings never enter it.
use super::records::Library;
use crate::{
    error::{AppError, Result},
    storage::{atomic_json, read_json, safe_join},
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

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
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
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    #[schemars(range(min = 1, max = 1))]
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
pub fn tree(root: &Path, relative: &str, result: &mut Vec<Snapshot>) -> Result<()> {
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
            tree(root, &format!("{relative}/{name}"), result)?;
        }
    } else {
        let (sha256, size) = hash(&path)?;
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
    for relative in ["profile.json", "settings.json", "library.json", ".history"] {
        if safe_join(root, relative)?.try_exists()? {
            tree(root, relative, &mut result)?;
        }
    }
    for folder in &library.semesters {
        tree(root, &format!("{folder}/semester.json"), &mut result)?;
        let history = format!("{folder}/.history");
        if safe_join(root, &history)?.try_exists()? {
            tree(root, &history, &mut result)?;
        }
    }
    for class in &library.classes {
        tree(root, &class.path, &mut result)?;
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
fn reconcile_locked(root: &Path, library: &Library, device: Uuid) -> Result<()> {
    // Finish the whole scan before producing tombstones. An I/O failure cannot mean deletion.
    let current = inventory(root, library)?;
    fs::create_dir_all(safe_join(root, "sync")?)?;
    let path = safe_join(root, "sync/manifest.json")?;
    let mut manifest = if path.try_exists()? {
        let value: Manifest = read_json(&path)?;
        if value.library_id != library.id {
            return Err(AppError::new(
                "invalid_manifest",
                "The sync manifest belongs to another library.",
            ));
        }
        value
    } else {
        Manifest {
            schema_version: 1,
            library_id: library.id,
            logical_time: 0,
            files: BTreeMap::new(),
        }
    };
    let mut changed = !path.try_exists()?;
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
        manifest.logical_time += 1;
        let parents = previous.map(|p| vec![p.revision_id]).unwrap_or_default();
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
            },
        );
        changed = true;
    }
    if changed {
        atomic_json(&path, &manifest, true)?;
    }
    if let Some(path) = journal(root, library.id)? {
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
    }
    Ok(())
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
    let result = action()?;
    // Library membership itself may have changed in this transaction.
    let library = super::load(&root)?.ok_or_else(unavailable)?;
    // The user record is already durable. A temporary failure elsewhere in the
    // library leaves the durable journal pending instead of reporting a lost reply.
    let _ = reconcile_locked(&root, &library, device);
    Ok(result)
}
