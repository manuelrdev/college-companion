use crate::{
    error::{AppError, Result},
    library::{
        self,
        records::Library,
        write::{FileState, Manifest},
    },
    records::RevisionRecord,
    storage::{atomic_json, read_json_limited, safe_join},
    workspace::Context,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snapshot {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub id: Uuid,
    pub library_id: Uuid,
    pub device_id: Uuid,
    pub device_name: String,
    pub files: BTreeMap<String, FileState>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Conflict {
    pub id: Uuid,
    pub path: String,
    pub local: FileState,
    pub remote: FileState,
    pub copy_path: Option<String>,
    pub peer: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Deleted {
    pub id: Uuid,
    pub path: String,
    pub state: FileState,
    pub deleted_at: String,
}
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    pub changed: usize,
    pub conflicts: usize,
    pub skipped: usize,
}
fn invalid(message: &str) -> AppError {
    AppError::new("sync_invalid", message)
}
pub fn portable_key(path: &str) -> Result<String> {
    crate::storage::validate_relative(path)?;
    if path.len() > 4096 {
        return Err(invalid("A portable path is too long."));
    }
    for part in path.split('/') {
        let base = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        if part.ends_with([' ', '.'])
            || part.encode_utf16().count() > 240
            || part.chars().any(|c| c < ' ' || "<>\"|?*".contains(c))
            || ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str())
            || (base.len() == 4
                && (base.starts_with("COM") || base.starts_with("LPT"))
                && base.as_bytes()[3].is_ascii_digit()
                && base.as_bytes()[3] != b'0')
        {
            return Err(invalid(
                "A filename is not portable to Windows. Rename it before exporting or syncing.",
            ));
        }
    }
    Ok(path.nfc().flat_map(char::to_uppercase).collect())
}
pub fn allowed_path(path: &str) -> bool {
    ["profile.json", "settings.json", "library.json"].contains(&path)
        || path.starts_with("semesters/")
        || path.starts_with("self-study/")
        || path.starts_with(".history/")
        || super::resume::is_resume_path(path)
}
pub fn validate(snapshot: &Snapshot) -> Result<()> {
    if snapshot.schema_version != 1
        || snapshot.files.len() > 50000
        || snapshot.device_name.len() > 100
    {
        return Err(invalid("This sync snapshot is unsupported or too large."));
    }
    let mut paths = std::collections::HashSet::new();
    for (path, state) in &snapshot.files {
        if !allowed_path(path)
            || !paths.insert(portable_key(path)?)
            || path.split('/').any(|p| {
                p.starts_with(".cc-")
                    || [
                        "cache",
                        "device.json",
                        "search.sqlite",
                        "ai-settings.json",
                        "oauth-registration.json",
                    ]
                    .contains(&p)
            })
        {
            return Err(invalid(
                "This snapshot includes an excluded or duplicate path.",
            ));
        }
        if state.size > 8 * 1024 * 1024 * 1024
            || state.clock.is_empty()
            || state.clock.len() > 64
            || state.clock.values().any(|v| *v > state.logical_time)
            || state.clock.values().any(|v| *v > 9_000_000_000_000_000)
            || state.logical_time > 9_000_000_000_000_000
            || (!state.tombstone
                && (state.sha256.len() != 64
                    || !state.sha256.bytes().all(|b| b.is_ascii_hexdigit())))
            || state.parent_revision_ids.len() > 16
        {
            return Err(invalid(
                "This snapshot has invalid hashes, sizes, or revision clocks.",
            ));
        }
    }
    Ok(())
}
pub fn manifest(context: &Context) -> Result<Manifest> {
    read_json_limited(
        &safe_join(&context.root, "sync/manifest.json")?,
        &[1, 2],
        64 * 1024 * 1024,
    )
}
pub fn objects(context: &Context) -> Result<PathBuf> {
    let library = context.library()?;
    let path = context
        .support
        .join("libraries")
        .join(library.id.to_string())
        .join("objects");
    fs::create_dir_all(&path)?;
    Ok(path)
}
pub fn cache_if_enabled(root: &Path, manifest: &Manifest) -> Result<()> {
    if let Some(support) = library::write::support(root)? {
        let path = support
            .join("sync-configs")
            .join(format!("{}.json", manifest.library_id));
        if path.try_exists()? {
            let config: serde_json::Value = crate::storage::read_json(&path)?;
            if config.get("enabled").and_then(|v| v.as_bool()) == Some(true) {
                return cache_objects(root, manifest);
            }
        }
    }
    Ok(())
}
pub fn cache_objects(root: &Path, manifest: &Manifest) -> Result<()> {
    let Some(support) = library::write::support(root)? else {
        return Ok(());
    };
    let folder = support
        .join("libraries")
        .join(manifest.library_id.to_string())
        .join("objects");
    fs::create_dir_all(&folder)?;
    for (relative, state) in manifest.files.iter().filter(|(_, s)| !s.tombstone) {
        let target = folder.join(&state.sha256);
        if target.try_exists()? {
            continue;
        }
        let source = safe_join(root, relative)?;
        let mut original = fs::File::open(&source)?;
        let mut staging = tempfile::NamedTempFile::new_in(&folder)?;
        let mut digest = Sha256::new();
        let mut buffer = [0u8; 65536];
        let mut size = 0u64;
        loop {
            let n = original.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            size += n as u64;
            digest.update(&buffer[..n]);
            staging.write_all(&buffer[..n])?;
        }
        if size != state.size || format!("{:x}", digest.finalize()) != state.sha256 {
            return Err(invalid(
                "A file changed while its sync object was prepared. It will be retried.",
            ));
        }
        staging.as_file().sync_all()?;
        match staging.persist_noclobber(target) {
            Ok(_) => {}
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.error.into()),
        }
    }
    Ok(())
}
pub fn snapshot(context: &Context, name: String) -> Result<Snapshot> {
    let library = context.library()?;
    library::write::reconcile(&context.root, &library, context.device)?;
    let manifest = manifest(context)?;
    cache_objects(&context.root, &manifest)?;
    let mut files = manifest.files;
    // Stream checkpoints are device-local. Pending replies are not handed to another computer.
    files.retain(|path, state| {
        if state.tombstone || !path.ends_with(".json") {
            return true;
        }
        let Ok(file) = safe_join(&context.root, path) else {
            return false;
        };
        if fs::metadata(&file).is_ok_and(|m| m.len() < 2_000_000) {
            if let Ok(value) =
                crate::storage::read_json_versions::<serde_json::Value>(&file, &[1, 2])
            {
                if value
                    .get("messages")
                    .and_then(|v| v.as_array())
                    .and_then(|m| m.last())
                    .and_then(|m| m.get("status"))
                    .and_then(|v| v.as_str())
                    == Some("pending")
                {
                    return false;
                }
            }
        }
        true
    });
    let digest = Sha256::digest(serde_json::to_vec(&files)?);
    let result = Snapshot {
        schema_version: 1,
        id: Uuid::new_v5(&context.device, &digest),
        library_id: library.id,
        device_id: context.device,
        device_name: name.chars().take(100).collect(),
        files,
    };
    validate(&result)?;
    Ok(result)
}
fn dominates(a: &FileState, b: &FileState) -> bool {
    a.clock != b.clock
        && b.clock
            .iter()
            .all(|(device, count)| a.clock.get(device).copied().unwrap_or(0) >= *count)
}
fn merged_clock(a: &FileState, b: &FileState) -> BTreeMap<Uuid, u64> {
    let mut clock = a.clock.clone();
    for (id, value) in &b.clock {
        let entry = clock.entry(*id).or_default();
        *entry = (*entry).max(*value);
    }
    clock
}
pub fn object_path(folder: &Path, hash: &str) -> Result<PathBuf> {
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("The sync object hash is invalid."));
    }
    Ok(folder.join(hash))
}
pub fn needed(context: &Context, snapshot: &Snapshot) -> Result<bool> {
    validate(snapshot)?;
    if snapshot.library_id != context.library()?.id {
        return Err(invalid("This update belongs to another library. Import a full-library bundle to join its sync group."));
    }
    let current = manifest(context)?;
    let pending = conflicts(context)?;
    Ok(snapshot.files.iter().any(|(path, remote)| {
        current.files.get(path).is_none_or(|local| {
            local.revision_id != remote.revision_id
                && !dominates(local, remote)
                && !pending.iter().any(|c| {
                    c.path == *path
                        && c.local.revision_id == local.revision_id
                        && c.remote.revision_id == remote.revision_id
                })
        })
    }))
}
fn conflicts_path(context: &Context) -> Result<PathBuf> {
    let path = context
        .support
        .join("libraries")
        .join(context.library()?.id.to_string())
        .join("conflicts.json");
    Ok(path)
}
pub fn conflicts(context: &Context) -> Result<Vec<Conflict>> {
    let path = conflicts_path(context)?;
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    let mut values: Vec<Conflict> = read_json_limited(&path, &[1], 16 * 1024 * 1024)?;
    let current = manifest(context)?;
    let mut changed = false;
    values.retain_mut(|conflict| {
        if let Some(head) = current.files.get(&conflict.path) {
            if dominates(head, &conflict.remote) {
                changed = true;
                return false;
            }
            if head.revision_id != conflict.local.revision_id {
                conflict.local = head.clone();
                conflict.id = ancestry_conflict_id(
                    current.library_id,
                    &conflict.path,
                    head.revision_id,
                    conflict.remote.revision_id,
                );
                changed = true;
            }
        }
        true
    });
    if changed {
        atomic_json(&path, &values, true)?;
    }
    Ok(values)
}
fn save_conflicts(context: &Context, values: &[Conflict]) -> Result<()> {
    atomic_json(&conflicts_path(context)?, &values, true)
}
fn metadata(path: &str) -> bool {
    path == "library.json"
        || path == "profile.json"
        || path == "settings.json"
        || path.ends_with("/class.json")
        || path.ends_with("/semester.json")
}
fn validate_topology(
    context: &Context,
    changes: &BTreeMap<String, FileState>,
    available: &Path,
) -> Result<()> {
    for (relative, state) in changes.iter().filter(|(_, s)| !s.tombstone) {
        validate_content(relative, &object_path(available, &state.sha256)?)?;
    }
    // Validate a prospective topology in isolation. No incoming membership marker may
    // activate a missing or mismatched class/semester, including during conflict review.
    let stage = tempfile::Builder::new()
        .prefix(".cc-topology-")
        .tempdir_in(&context.support)?;
    let get = |relative: &str| -> Result<PathBuf> {
        match changes.get(relative).filter(|s| !s.tombstone) {
            Some(state) => object_path(available, &state.sha256),
            None => safe_join(&context.root, relative),
        }
    };
    let lib: Library = crate::storage::read_json(&get("library.json")?)?;
    lib.validate()?;
    if lib.id != context.library()?.id {
        return Err(invalid("The incoming library identity changed."));
    }
    for relative in ["profile.json", "settings.json"] {
        let target = stage.path().join(relative);
        fs::copy(get(relative)?, &target)?;
        if relative == "profile.json" {
            let profile: crate::records::Profile =
                crate::storage::read_json_versions(&target, &[1, 2])?;
            profile.validate()?;
            let old: crate::records::Profile =
                crate::storage::read_json_versions(&safe_join(&context.root, relative)?, &[1, 2])?;
            if profile.id != old.id {
                return Err(invalid(
                    "Sync cannot replace this learner profile with a different identity.",
                ));
            }
        } else {
            let settings: crate::library::records::AppSettings =
                crate::storage::read_json(&target)?;
            for theme in settings
                .custom_themes
                .iter()
                .chain(settings.school_theme.iter())
            {
                let theme: crate::themes::Theme = serde_json::from_value(theme.clone())?;
                theme.validate()?;
            }
        }
    }
    for relative in lib
        .semesters
        .iter()
        .map(|p| format!("{p}/semester.json"))
        .chain(lib.classes.iter().map(|m| format!("{}/class.json", m.path)))
    {
        let target = safe_join(stage.path(), &relative)?;
        fs::create_dir_all(target.parent().unwrap())?;
        fs::copy(get(&relative)?, target)?;
    }
    library::semesters(stage.path(), &lib)?;
    for member in &lib.classes {
        let record: crate::records::ClassRecord = crate::storage::read_json(&safe_join(
            stage.path(),
            &format!("{}/class.json", member.path),
        )?)?;
        record.validate()?;
        if record.id != member.id {
            return Err(invalid("A synced class has a mismatched identity."));
        }
    }
    Ok(())
}
fn validate_content(relative: &str, source: &Path) -> Result<()> {
    use crate::study::records::*;
    if relative.contains("/.history/") || relative.starts_with(".history/") {
        return Ok(());
    }
    if super::resume::is_resume_path(relative) {
        let record: super::resume::ResumeState = read_json_limited(source, &[1], 64 * 1024)?;
        record.validate()?;
        if format!("resume/{}.json", record.device_id) != relative {
            return Err(invalid("A resume record has a mismatched device identity."));
        }
    } else if relative.ends_with("/chapter.json") {
        let record: Chapter = crate::storage::read_json(source)?;
        record.validate()?;
    } else if relative.ends_with(".json") {
        if relative.contains("/materials/records/") {
            let record: Material = crate::storage::read_json(source)?;
            record.validate()?;
        } else if relative.contains("/materials/chunks/") {
            let record: Chunks = read_json_limited(source, &[1], 32 * 1024 * 1024)?;
            record.validate()?;
        } else if relative.contains("/memory/propositions/") {
            let record: Proposition = crate::storage::read_json(source)?;
            record.validate()?;
        } else if relative.contains("/memory/reviews/") {
            let record: crate::study::review::ReviewCard =
                read_json_limited(source, &[1], 64 * 1024)?;
            record.validate()?;
        } else if relative.contains("/memory/chains/") {
            let record: ReasoningChain = crate::storage::read_json(source)?;
            record.validate()?;
        } else if relative.contains("/sessions/") {
            let record: crate::ai::Session = crate::storage::read_json_versions(source, &[1, 2])?;
            record.validate()?;
        }
    }
    Ok(())
}
fn ancestry_conflict_id(library: Uuid, path: &str, a: Uuid, b: Uuid) -> Uuid {
    let mut ids = [a, b];
    ids.sort();
    Uuid::new_v5(&library, format!("{path}:{}:{}", ids[0], ids[1]).as_bytes())
}
pub fn apply(context: &Context, incoming: &Snapshot, available: &Path) -> Result<Applied> {
    validate(incoming)?;
    let library = context.library()?;
    if incoming.library_id != library.id {
        return Err(invalid("This sync data belongs to another library."));
    }
    // Verify the complete incoming batch before changing any working file.
    for state in incoming.files.values().filter(|s| !s.tombstone) {
        let path = object_path(available, &state.sha256)?;
        if !path.try_exists()? {
            return Err(AppError::new(
                "sync_waiting",
                "Waiting for cloud files to download. No local deletions were inferred.",
            ));
        }
        if library::write::hash(&path)? != (state.sha256.clone(), state.size) {
            return Err(AppError::new("sync_waiting","An incoming object is incomplete or does not match its hash. Waiting for a complete copy."));
        }
    }
    let cached = objects(context)?;
    for state in incoming.files.values().filter(|s| !s.tombstone) {
        let target = object_path(&cached, &state.sha256)?;
        if !target.try_exists()?
            || (available != cached
                && library::write::hash(&target)? != (state.sha256.clone(), state.size))
        {
            let mut staged = tempfile::NamedTempFile::new_in(&cached)?;
            std::io::copy(
                &mut fs::File::open(object_path(available, &state.sha256)?)?,
                &mut staged,
            )?;
            staged.as_file().sync_all()?;
            staged.persist(&target).map_err(|e| e.error)?;
        }
    }
    library::write::exclusive(|| {
        let mut current = manifest(context)?;
        let mut keys = std::collections::BTreeMap::new();
        for path in current.files.keys().chain(incoming.files.keys()) {
            let key = portable_key(path)?;
            if let Some(previous) = keys.insert(key, path) {
                if previous != path {
                    return Err(AppError::new("sync_path_conflict","Two paths differ only in case or Unicode spelling. Rename one before syncing; no working files were changed."));
                }
            }
        }
        let mut existing_conflicts = conflicts(context)?;
        let mut applied = Applied::default();
        // A durable receipt makes a process exit between file copies and manifest publication resumable.
        let local = context
            .support
            .join("libraries")
            .join(library.id.to_string());
        fs::create_dir_all(&local)?;

        current.logical_time = current.logical_time.max(
            incoming
                .files
                .values()
                .map(|s| s.logical_time)
                .max()
                .unwrap_or(0),
        );
        let mut changes: BTreeMap<String, FileState> = BTreeMap::new();
        for (path, remote) in &incoming.files {
            let Some(local_state) = current.files.get(path).cloned() else {
                changes.insert(path.clone(), remote.clone());
                continue;
            };
            if local_state.revision_id == remote.revision_id || dominates(&local_state, remote) {
                applied.skipped += 1;
                continue;
            }
            if dominates(remote, &local_state) {
                changes.insert(path.clone(), remote.clone());
                continue;
            }
            if local_state.clock == remote.clock
                && local_state.sha256 == remote.sha256
                && local_state.tombstone == remote.tombstone
            {
                if remote.revision_id < local_state.revision_id {
                    changes.insert(path.clone(), remote.clone());
                } else {
                    applied.skipped += 1;
                }
                continue;
            }
            if local_state.sha256 == remote.sha256 && local_state.tombstone == remote.tombstone {
                let mut state = remote.clone();
                state.clock = merged_clock(&local_state, remote);
                state.parent_revision_ids = vec![local_state.revision_id, remote.revision_id];
                state.parent_revision_ids.sort();
                state.revision_id = ancestry_conflict_id(
                    library.id,
                    path,
                    local_state.revision_id,
                    remote.revision_id,
                );
                state.writer_device_id =
                    Uuid::new_v5(&library.id, b"automatic-identical-content-merge");
                state.updated_at = local_state.updated_at.max(remote.updated_at.clone());
                state.logical_time = local_state.logical_time.max(remote.logical_time);
                changes.insert(path.clone(), state);
                continue;
            }
            // Distinct class/semester additions can merge their portable membership without dropping either side.
            if path == "library.json" && !remote.tombstone && !local_state.tombstone {
                if let Ok(merged) = merge_library(
                    &context.root,
                    &object_path(available, &remote.sha256)?,
                    context.device,
                ) {
                    let bytes = serde_json::to_vec_pretty(&merged)?;
                    let mut bytes = bytes;
                    bytes.push(b'\n');
                    let hash = format!("{:x}", Sha256::digest(&bytes));
                    let cache = objects(context)?;
                    let target = object_path(&cache, &hash)?;
                    if !target.try_exists()? {
                        let mut file = fs::File::create(&target)?;
                        file.write_all(&bytes)?;
                        file.sync_all()?;
                    }
                    let mut state = remote.clone();
                    state.sha256 = hash;
                    state.size = bytes.len() as u64;
                    state.clock = merged_clock(&local_state, remote);
                    current.logical_time = current.logical_time.max(remote.logical_time) + 1;
                    state.clock.insert(context.device, current.logical_time);
                    state.logical_time = current.logical_time;
                    state.revision_id = Uuid::new_v4();
                    state.parent_revision_ids = vec![local_state.revision_id, remote.revision_id];
                    state.writer_device_id = context.device;
                    let mut history = state.clone();
                    history.revision_id = Uuid::new_v4();
                    history.parent_revision_ids.clear();
                    changes.insert(
                        format!(".history/{}/{}.json", merged.id, merged.revision_id),
                        history,
                    );
                    changes.insert(path.clone(), state);
                    continue;
                }
            }
            let id = ancestry_conflict_id(
                library.id,
                path,
                local_state.revision_id,
                remote.revision_id,
            );
            if !existing_conflicts.iter().any(|c| c.id == id) {
                let copy_path = if !remote.tombstone {
                    let original = Path::new(path);
                    let filename = original
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("file");
                    let extension = original
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("data");
                    let peer = crate::library::migration::slug(&incoming.device_name);
                    let relative = format!(
                        ".history/sync-conflicts/{id}/{filename}.conflict-{peer}-{}.{extension}",
                        chrono::Utc::now().format("%Y%m%dT%H%M%SZ")
                    );
                    let target = safe_join(&context.root, &relative)?;
                    fs::create_dir_all(target.parent().unwrap())?;
                    fs::copy(object_path(available, &remote.sha256)?, &target)?;
                    crate::storage::sync_file(&target)?;
                    Some(relative)
                } else {
                    None
                };
                existing_conflicts.push(Conflict {
                    id,
                    path: path.clone(),
                    local: local_state,
                    remote: remote.clone(),
                    copy_path,
                    peer: incoming.device_name.clone(),
                });
                applied.conflicts += 1;
            }
        }
        // Validate topology JSON before activation. Other record/content files are validated by their native readers.
        for (path, state) in &changes {
            if state.tombstone && metadata(path) {
                continue;
            }
            if metadata(path) && !state.tombstone {
                let cache = objects(context)?;
                let source = if object_path(&cache, &state.sha256)?.try_exists()? {
                    object_path(&cache, &state.sha256)?
                } else {
                    object_path(available, &state.sha256)?
                };
                let json: serde_json::Value = read_json_limited(&source, &[1, 2], 2 * 1024 * 1024)?;
                match path.as_str() {
                    "library.json" => {
                        let record: Library = serde_json::from_value(json)?;
                        record.validate()?;
                        if record.id != library.id {
                            return Err(invalid("The incoming library identity changed."));
                        }
                    }
                    "profile.json" => {
                        let record: crate::records::Profile = serde_json::from_value(json)?;
                        record.validate()?;
                    }
                    "settings.json" => {
                        let _: crate::library::records::AppSettings = serde_json::from_value(json)?;
                    }
                    _ if path.ends_with("/class.json") => {
                        let record: crate::records::ClassRecord = serde_json::from_value(json)?;
                        record.validate()?;
                    }
                    _ => {
                        let record: crate::library::records::Semester =
                            serde_json::from_value(json)?;
                        record.validate()?;
                    }
                }
            }
        }
        validate_topology(context, &changes, &cached)?;
        atomic_json(&local.join("pending-sync.json"), incoming, true)?;
        // Publish data and semester records first; membership/profile markers are last.
        let mut ordered = changes.into_iter().collect::<Vec<_>>();
        ordered.sort_by_key(|(path, _)| {
            if path == "library.json" {
                2
            } else if path == "profile.json" {
                1
            } else {
                0
            }
        });
        for (path, state) in ordered {
            if state.tombstone && metadata(&path) && current.files.contains_key(&path) {
                let local_state = current
                    .files
                    .get(&path)
                    .cloned()
                    .unwrap_or_else(|| state.clone());
                let id = ancestry_conflict_id(
                    library.id,
                    &path,
                    local_state.revision_id,
                    state.revision_id,
                );
                if !existing_conflicts.iter().any(|c| c.id == id) {
                    existing_conflicts.push(Conflict {
                        id,
                        path,
                        local: local_state,
                        remote: state,
                        copy_path: None,
                        peer: incoming.device_name.clone(),
                    });
                    applied.conflicts += 1;
                }
                continue;
            }
            let target = safe_join(&context.root, &path)?;
            if state.tombstone {
                if target.try_exists()? {
                    preserve_deleted(context, &path, current.files.get(&path).unwrap_or(&state))?;
                    fs::remove_file(&target)?;
                }
            } else {
                let own = objects(context)?;
                let source = if object_path(&own, &state.sha256)?.try_exists()? {
                    object_path(&own, &state.sha256)?
                } else {
                    object_path(available, &state.sha256)?
                };
                fs::create_dir_all(target.parent().unwrap())?;
                let mut staged = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
                std::io::copy(&mut fs::File::open(&source)?, &mut staged)?;
                staged.as_file().sync_all()?;
                staged.persist(&target).map_err(|e| e.error)?;
                let cache = object_path(&own, &state.sha256)?;
                if !cache.try_exists()? {
                    fs::copy(source, cache)?;
                }
            }
            current.logical_time = current.logical_time.max(state.logical_time);
            current.files.insert(path, state);
            applied.changed += 1;
        }
        // A merged descendant from another device also resolves local copies of that conflict.
        existing_conflicts.retain(|conflict| {
            current.files.get(&conflict.path).is_none_or(|head| {
                !(dominates(head, &conflict.local)
                    && dominates(head, &conflict.remote)
                    && head.revision_id != conflict.local.revision_id)
            })
        });
        save_conflicts(context, &existing_conflicts)?;
        current.schema_version = 2;
        atomic_json(
            &safe_join(&context.root, "sync/manifest.json")?,
            &current,
            true,
        )?;
        if local.join("pending-sync.json").try_exists()? {
            fs::remove_file(local.join("pending-sync.json"))?;
        }
        Ok(applied)
    })
}
fn merge_library(root: &Path, remote: &Path, device: Uuid) -> Result<Library> {
    let mut local = library::load(root)?.ok_or_else(|| invalid("The local library is missing."))?;
    let other: Library = crate::storage::read_json(remote)?;
    other.validate()?;
    if local.id != other.id {
        return Err(invalid("The library identity changed."));
    }
    for path in other.semesters {
        if !local.semesters.contains(&path) {
            local.semesters.push(path);
        }
    }
    for member in other.classes {
        match local.classes.iter().find(|m| m.id == member.id) {
            Some(existing)
                if existing.path != member.path || existing.semester_id != member.semester_id =>
            {
                return Err(invalid("Concurrent class moves need review."))
            }
            None => local.classes.push(member),
            _ => {}
        }
    }
    let previous = local.next(device);
    local.parent_revision_ids = vec![previous, other.revision_id];
    local.validate()?;
    Ok(local)
}
fn preserve_deleted(context: &Context, path: &str, state: &FileState) -> Result<()> {
    let folder = safe_join(&context.root, ".history/sync-deletions")?;
    fs::create_dir_all(&folder)?;
    let id = Uuid::new_v4();
    let backup = folder.join(format!("{id}.data"));
    fs::copy(safe_join(&context.root, path)?, &backup)?;
    crate::storage::sync_file(&backup)?;
    atomic_json(
        &folder.join(format!("{id}.json")),
        &Deleted {
            id,
            path: path.into(),
            state: state.clone(),
            deleted_at: chrono::Utc::now().to_rfc3339(),
        },
        false,
    )
}
pub fn deleted(context: &Context) -> Result<Vec<Deleted>> {
    let folder = safe_join(&context.root, ".history/sync-deletions")?;
    if !folder.try_exists()? {
        return Ok(vec![]);
    }
    let mut result = vec![];
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.path().extension().is_some_and(|s| s == "json") {
            result.push(crate::storage::read_json(&entry.path())?);
        }
    }
    Ok(result)
}
pub fn resolve(context: &Context, id: Uuid, choice: &str) -> Result<()> {
    if !["local", "remote", "both"].contains(&choice) {
        return Err(invalid(
            "Choose your local copy, the incoming copy, or both.",
        ));
    }
    library::write::exclusive(|| {
        let mut conflicts = conflicts(context)?;
        let conflict = conflicts
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or_else(|| invalid("This conflict was already resolved."))?;
        let mut manifest = manifest(context)?;
        let actual = manifest
            .files
            .get(&conflict.path)
            .cloned()
            .ok_or_else(|| invalid("The conflicted file is unavailable."))?;
        if actual.revision_id != conflict.local.revision_id {
            return Err(invalid(
                "This file changed while the conflict was open. Refresh before resolving it.",
            ));
        }
        let chosen = if choice == "remote" {
            &conflict.remote
        } else {
            &conflict.local
        };
        if chosen.tombstone && metadata(&conflict.path) {
            return Err(invalid(
                "Core library records cannot be deleted by sync. Restore or keep a valid record.",
            ));
        }
        let target = safe_join(&context.root, &conflict.path)?;
        if choice == "remote" && !chosen.tombstone {
            let copy = conflict
                .copy_path
                .as_ref()
                .ok_or_else(|| invalid("The incoming recovery copy is missing."))?;
            let source = safe_join(&context.root, copy)?;
            if library::write::hash(&source)? != (chosen.sha256.clone(), chosen.size) {
                return Err(invalid(
                    "The recovery copy changed. Keep it and review the original before resolving.",
                ));
            }
            let cache = objects(context)?;
            let destination = object_path(&cache, &chosen.sha256)?;
            fs::copy(&source, &destination)?;
            validate_topology(
                context,
                &BTreeMap::from([(conflict.path.clone(), chosen.clone())]),
                &cache,
            )?;
        }
        if choice == "remote" {
            if chosen.tombstone {
                if target.try_exists()? {
                    preserve_deleted(context, &conflict.path, &actual)?;
                    fs::remove_file(&target)?;
                }
            } else {
                let source = conflict
                    .copy_path
                    .as_ref()
                    .ok_or_else(|| invalid("The incoming recovery copy is missing."))?;
                let mut staged = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
                std::io::copy(
                    &mut fs::File::open(safe_join(&context.root, source)?)?,
                    &mut staged,
                )?;
                staged.as_file().sync_all()?;
                staged.persist(&target).map_err(|e| e.error)?;
            }
        } else if choice == "both" && !conflict.remote.tombstone {
            // The incoming conflict copy is retained as a normal sibling file for explicit comparison.
            let source = conflict
                .copy_path
                .as_ref()
                .ok_or_else(|| invalid("The incoming recovery copy is missing."))?;
            let filename = Path::new(source).file_name().unwrap();
            let sibling = target
                .parent()
                .unwrap()
                .join(if conflict.path.ends_with(".json") {
                    format!("{}.recovered", filename.to_string_lossy())
                } else {
                    filename.to_string_lossy().into_owned()
                });
            if !sibling.try_exists()? {
                fs::copy(safe_join(&context.root, source)?, sibling)?;
            }
        }
        let mut state = chosen.clone();
        manifest.logical_time = manifest
            .logical_time
            .max(conflict.local.logical_time)
            .max(conflict.remote.logical_time)
            + 1;
        state.logical_time = manifest.logical_time;
        state.clock = merged_clock(&conflict.local, &conflict.remote);
        state.clock.insert(context.device, manifest.logical_time);
        state.revision_id = Uuid::new_v4();
        state.parent_revision_ids = vec![conflict.local.revision_id, conflict.remote.revision_id];
        state.writer_device_id = context.device;
        state.updated_at = chrono::Utc::now().to_rfc3339();
        manifest.files.insert(conflict.path, state);
        conflicts.retain(|c| c.id != id);
        save_conflicts(context, &conflicts)?;
        cache_objects(&context.root, &manifest)?;
        atomic_json(
            &safe_join(&context.root, "sync/manifest.json")?,
            &manifest,
            true,
        )?;
        Ok(())
    })?;
    crate::sync::wake();
    Ok(())
}
pub fn restore(context: &Context, id: Uuid) -> Result<()> {
    let item = deleted(context)?
        .into_iter()
        .find(|d| d.id == id)
        .ok_or_else(|| invalid("This recovery item is unavailable."))?;
    let target = safe_join(&context.root, &item.path)?;
    if target.try_exists()? {
        return Err(invalid("A newer file already exists at this path. Keep both copies by opening the recovery folder."));
    }
    library::write::coordinated(&context.root, context.device, || {
        fs::create_dir_all(target.parent().unwrap())?;
        fs::copy(
            safe_join(&context.root, &format!(".history/sync-deletions/{id}.data"))?,
            &target,
        )?;
        Ok(())
    })
}

pub fn recover_pending(context: &Context) -> Result<()> {
    let path = context
        .support
        .join("libraries")
        .join(context.library()?.id.to_string())
        .join("pending-sync.json");
    if path.try_exists()? {
        let snapshot: Snapshot = read_json_limited(&path, &[1], 32 * 1024 * 1024)?;
        apply(context, &snapshot, &objects(context)?)?;
    }
    Ok(())
}
