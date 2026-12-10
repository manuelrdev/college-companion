use crate::{
    error::{AppError, Result},
    library::{
        self,
        records::{Library, Membership},
    },
    records::RevisionRecord,
    storage::{atomic_json, read_json_limited, safe_join},
    sync::engine,
    workspace::Context,
};
use library::write::FileState;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    Class,
    Semester,
    Library,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BundleManifest {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    pub id: Uuid,
    pub scope: Scope,
    pub label: String,
    pub created_at: String,
    pub library: Library,
    pub files: BTreeMap<String, FileState>,
    #[serde(default)]
    pub tombstones: BTreeMap<String, FileState>,
    #[serde(default)]
    pub conflicts: Vec<engine::Conflict>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub handle: Uuid,
    pub label: String,
    pub scope: Scope,
    pub classes: Vec<String>,
    pub semesters: Vec<String>,
    pub bytes: u64,
    pub collision_count: usize,
    pub can_open_library: bool,
}
fn invalid(message: &str) -> AppError {
    AppError::new("bundle_invalid", message)
}
fn zip_error(_: zip::result::ZipError) -> AppError {
    invalid("The bundle archive is invalid or incomplete. No learner files were overwritten.")
}
pub fn export(
    context: &Context,
    scope: Scope,
    id: Option<Uuid>,
    classes: &[(crate::vault::ClassSummary, PathBuf)],
    destination: &Path,
) -> Result<()> {
    let managed = library::load(&context.root)?;
    if scope != Scope::Class && managed.is_none() {
        return Err(AppError::new(
            "migration_required",
            "Organize the library into semesters before exporting a semester or full library.",
        ));
    }
    let mut record = managed
        .clone()
        .unwrap_or_else(|| Library::new(context.device));
    let selected: Vec<_> = classes
        .iter()
        .filter(|(c, _)| match scope {
            Scope::Class => Some(c.id) == id,
            Scope::Semester => c.semester_id == id,
            Scope::Library => true,
        })
        .collect();
    if scope == Scope::Class && selected.len() != 1 {
        return Err(invalid("Choose a class in your library to export."));
    }
    let mut source_paths = BTreeMap::new();
    if managed.is_none() {
        let (class, _) = selected[0];
        record.classes = vec![Membership {
            id: class.id,
            semester_id: None,
            path: format!(
                "self-study/{}--{}",
                library::migration::slug(&class.title),
                &class.id.to_string()[..8]
            ),
        }];
    } else if scope != Scope::Library {
        record
            .classes
            .retain(|c| selected.iter().any(|(class, _)| class.id == c.id));
        let semesters = record
            .classes
            .iter()
            .filter_map(|c| c.semester_id)
            .collect::<Vec<_>>();
        record.semesters = library::semesters(&context.root, &record)?
            .into_iter()
            .filter(|(_, s)| {
                semesters.contains(&s.id) || Some(s.id) == id && scope == Scope::Semester
            })
            .map(|(p, _)| p)
            .collect();
    }
    for (class, root) in &selected {
        let member = record
            .classes
            .iter()
            .find(|c| c.id == class.id)
            .ok_or_else(|| invalid("A class is not registered in the export."))?;
        let mut files = vec![];
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name == ".DS_Store"
                || name == "cache"
                || name == "search.sqlite"
                || name.starts_with(".cc-")
            {
                continue;
            }
            library::write::tree(root, &name, &mut files)?;
        }
        for file in files {
            source_paths.insert(
                format!("{}/{}", member.path, file.path),
                root.join(file.path),
            );
        }
    }
    if scope != Scope::Class {
        for folder in &record.semesters {
            let mut files = vec![];
            library::write::tree(
                &context.root,
                &format!("{folder}/semester.json"),
                &mut files,
            )?;
            let history = format!("{folder}/.history");
            if safe_join(&context.root, &history)?.try_exists()? {
                library::write::tree(&context.root, &history, &mut files)?;
            }
            for file in files {
                source_paths.insert(file.path.clone(), safe_join(&context.root, &file.path)?);
            }
        }
    } else if managed.is_some() {
        for folder in &record.semesters {
            let relative = format!("{folder}/semester.json");
            source_paths.insert(relative.clone(), safe_join(&context.root, &relative)?);
        }
    }
    if scope == Scope::Library {
        for relative in ["profile.json", "settings.json", "library.json", ".history"] {
            if safe_join(&context.root, relative)?.try_exists()? {
                let mut files = vec![];
                library::write::tree(&context.root, relative, &mut files)?;
                for file in files {
                    source_paths.insert(file.path.clone(), safe_join(&context.root, &file.path)?);
                }
            }
        }
    }
    let tracked = if let Some(lib) = managed.as_ref() {
        library::write::reconcile(&context.root, lib, context.device)?;
        Some(engine::manifest(context)?)
    } else {
        None
    };
    let mut states = BTreeMap::new();
    let mut keys = std::collections::HashSet::new();
    let mut clock = 1;
    for (relative, path) in &source_paths {
        if !keys.insert(engine::portable_key(relative)?) {
            return Err(invalid("Two exported paths collide on another platform."));
        }
        let (hash, size) = library::write::hash(path)?;
        let state = tracked
            .as_ref()
            .and_then(|m| m.files.get(relative))
            .filter(|s| s.sha256 == hash && !s.tombstone)
            .cloned()
            .unwrap_or_else(|| {
                let state = FileState {
                    sha256: hash,
                    size,
                    revision_id: Uuid::new_v4(),
                    parent_revision_ids: vec![],
                    writer_device_id: context.device,
                    logical_time: clock,
                    updated_at: chrono::Utc::now().to_rfc3339(),
                    tombstone: false,
                    clock: BTreeMap::from([(context.device, clock)]),
                };
                clock += 1;
                state
            });
        states.insert(relative.clone(), state);
    }
    let label = match scope {
        Scope::Library => "College Companion library".into(),
        Scope::Class => selected[0].0.title.clone(),
        Scope::Semester => library::semesters(&context.root, &record)?
            .into_iter()
            .find(|(_, s)| Some(s.id) == id)
            .map(|(_, s)| s.label)
            .ok_or_else(|| invalid("Choose a semester to export."))?,
    };
    let manifest = BundleManifest {
        schema_version: 1,
        id: Uuid::new_v4(),
        scope,
        label,
        created_at: chrono::Utc::now().to_rfc3339(),
        library: record,
        tombstones: if scope == Scope::Library {
            tracked
                .as_ref()
                .map(|m| {
                    m.files
                        .iter()
                        .filter(|(_, s)| s.tombstone)
                        .map(|(p, s)| (p.clone(), s.clone()))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            BTreeMap::new()
        },
        files: states,
        conflicts: if scope == Scope::Library {
            engine::conflicts(context)?
        } else {
            vec![]
        },
    };
    let parent = destination
        .parent()
        .ok_or_else(|| invalid("Choose a local bundle destination."))?;
    crate::storage::require_space(parent, manifest.files.values().map(|s| s.size).sum())?;
    let mut staging = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut zip = zip::ZipWriter::new(staging.as_file_mut());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o600);
        zip.start_file("bundle.json", options).map_err(zip_error)?;
        serde_json::to_writer(&mut zip, &manifest)?;
        for (relative, path) in source_paths {
            let state = &manifest.files[&relative];
            let compression = if state.size > 8 * 1024 * 1024 {
                zip::CompressionMethod::Stored
            } else {
                zip::CompressionMethod::Deflated
            };
            zip.start_file(
                format!("data/{relative}"),
                options
                    .compression_method(compression)
                    .large_file(state.size > u32::MAX as u64),
            )
            .map_err(zip_error)?;
            let mut source = fs::File::open(path)?;
            let mut buffer = [0u8; 65536];
            let mut hash = Sha256::new();
            let mut size = 0;
            loop {
                let n = source.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                size += n as u64;
                hash.update(&buffer[..n]);
                zip.write_all(&buffer[..n])?;
            }
            if size != state.size || format!("{:x}", hash.finalize()) != state.sha256 {
                return Err(invalid("A source changed during export. Your existing bundle and learner files were preserved; export again after saving your edits."));
            }
        }
        zip.finish().map_err(zip_error)?;
    }
    staging.as_file().sync_all()?;
    staging.persist(destination).map_err(|e| e.error)?;
    Ok(())
}
fn directory(context: &Context, handle: Uuid) -> Result<PathBuf> {
    let parent = context.support.join("bundle-imports");
    fs::create_dir_all(&parent)?;
    Ok(parent.join(handle.to_string()))
}
pub fn inspect(context: &Context, path: &Path) -> Result<Inspection> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path)?).map_err(zip_error)?;
    if archive.len() > 50001 {
        return Err(invalid("This archive contains too many files."));
    }
    let manifest: BundleManifest = {
        let mut file = archive.by_name("bundle.json").map_err(zip_error)?;
        if file.size() > 32 * 1024 * 1024 {
            return Err(invalid("The bundle manifest is too large."));
        }
        let mut bytes = vec![];
        file.by_ref()
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 32 * 1024 * 1024 {
            return Err(invalid("The bundle manifest is too large."));
        }
        serde_json::from_slice(&bytes)
            .map_err(|_| invalid("The bundle manifest cannot be read."))?
    };
    if manifest.schema_version != 1
        || manifest.files.len() + 1 != archive.len()
        || manifest.files.len() > 50000
        || manifest.label.len() > 200
    {
        return Err(invalid("The bundle format or file list is invalid."));
    }
    manifest.library.validate()?;
    let mut complete = manifest.files.clone();
    for (path, state) in &manifest.tombstones {
        if manifest.scope != Scope::Library
            || !state.tombstone
            || complete.insert(path.clone(), state.clone()).is_some()
        {
            return Err(invalid("The bundle deletion history is invalid."));
        }
    }
    let snapshot = engine::Snapshot {
        schema_version: 1,
        id: manifest.id,
        library_id: manifest.library.id,
        device_id: context.device,
        device_name: "Bundle inspection".into(),
        files: complete,
    };
    engine::validate(&snapshot)?;
    if manifest.files.values().any(|s| s.tombstone) {
        return Err(invalid(
            "A portable bundle must contain actual files, not deletion instructions.",
        ));
    }
    if manifest.conflicts.len() > 5000 {
        return Err(invalid("This bundle has too many conflict records."));
    }
    for conflict in &manifest.conflicts {
        let snapshot = engine::Snapshot {
            schema_version: 1,
            id: conflict.id,
            library_id: manifest.library.id,
            device_id: context.device,
            device_name: conflict.peer.clone(),
            files: BTreeMap::from([(conflict.path.clone(), conflict.remote.clone())]),
        };
        engine::validate(&snapshot)?;
        if let Some(copy) = &conflict.copy_path {
            if !copy.starts_with(".history/sync-conflicts/")
                || manifest.files.get(copy).is_none_or(|s| {
                    s.sha256 != conflict.remote.sha256 || s.size != conflict.remote.size
                })
            {
                return Err(invalid("A bundled conflict recovery copy is invalid."));
            }
        }
        if manifest
            .files
            .get(&conflict.path)
            .or_else(|| manifest.tombstones.get(&conflict.path))
            .is_none_or(|s| s.revision_id != conflict.local.revision_id)
        {
            return Err(invalid(
                "A bundled conflict does not match its local revision.",
            ));
        }
    }
    let total = manifest
        .files
        .values()
        .try_fold(0u64, |sum, s| sum.checked_add(s.size))
        .ok_or_else(|| invalid("The bundle size is invalid."))?;
    if total > 64 * 1024 * 1024 * 1024 {
        return Err(invalid(
            "This bundle is larger than the 64 GB import limit.",
        ));
    }
    let mut keys = std::collections::HashSet::new();
    for i in 0..archive.len() {
        let file = archive.by_index(i).map_err(zip_error)?;
        let name = file.name().map_err(zip_error)?.into_owned();
        if file.enclosed_name().is_none()
            || file.is_dir()
            || file.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000)
        {
            return Err(invalid(
                "Folders, links, and unsafe archive paths cannot be imported.",
            ));
        }
        if name == "bundle.json" {
            continue;
        }
        let relative = name
            .strip_prefix("data/")
            .ok_or_else(|| invalid("The bundle contains an unexpected archive entry."))?;
        if !keys.insert(engine::portable_key(relative)?) {
            return Err(invalid(
                "The bundle contains duplicate or case-colliding filenames.",
            ));
        }
        let expected = manifest
            .files
            .get(relative)
            .ok_or_else(|| invalid("An archive entry is missing from its manifest."))?;
        if file.size() != expected.size
            || file.size() > 8 * 1024 * 1024 * 1024
            || (file.size() > 64 * 1024 * 1024
                && file.compressed_size() > 0
                && file.size() / file.compressed_size() > 250)
        {
            return Err(invalid(
                "An archive entry exceeds its declared size or safe expansion limit.",
            ));
        }
    }
    crate::storage::require_space(&context.support, total)?;
    let handle = Uuid::new_v4();
    let destination = directory(context, handle)?;
    fs::create_dir(&destination)?;
    let files = destination.join("data");
    fs::create_dir(&files)?;
    let result = (|| -> Result<()> {
        for (relative, state) in &manifest.files {
            let target = safe_join(&files, relative)?;
            fs::create_dir_all(target.parent().unwrap())?;
            let mut entry = archive
                .by_name(&format!("data/{relative}"))
                .map_err(zip_error)?;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)?;
            let mut hash = Sha256::new();
            let mut buffer = [0u8; 65536];
            let mut size = 0u64;
            loop {
                let count = entry.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                size += count as u64;
                if size > state.size {
                    return Err(invalid(
                        "An archive entry expanded beyond its declared size.",
                    ));
                }
                hash.update(&buffer[..count]);
                file.write_all(&buffer[..count])?;
            }
            file.sync_all()?;
            if size != state.size || format!("{:x}", hash.finalize()) != state.sha256 {
                return Err(invalid("A bundled file failed its SHA-256 check."));
            }
        }
        validate_records(&files, &manifest.library, manifest.scope == Scope::Library)?;
        atomic_json(&destination.join("bundle.json"), &manifest, false)?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&destination);
        return Err(error);
    }
    // First-run sync has device support/cache directories but no working
    // library yet. Inspection must not create a placeholder learner profile.
    let existing = if context.root.try_exists()? {
        library::load(&context.root)?
    } else {
        None
    };
    let collision_count = manifest
        .library
        .classes
        .iter()
        .filter(|c| {
            existing
                .as_ref()
                .is_some_and(|l| l.classes.iter().any(|e| e.id == c.id))
        })
        .count();
    let mut class_titles = vec![];
    for class in &manifest.library.classes {
        let value: crate::records::ClassRecord =
            crate::storage::read_json(&safe_join(&files, &format!("{}/class.json", class.path))?)?;
        class_titles.push(value.title);
    }
    let mut semester_titles = vec![];
    for relative in &manifest.library.semesters {
        let value: crate::library::records::Semester =
            crate::storage::read_json(&safe_join(&files, &format!("{relative}/semester.json"))?)?;
        semester_titles.push(value.label);
    }
    Ok(Inspection {
        handle,
        label: manifest.label,
        scope: manifest.scope,
        classes: class_titles,
        semesters: semester_titles,
        bytes: total,
        collision_count,
        can_open_library: manifest.scope == Scope::Library,
    })
}
pub fn validate_records(root: &Path, library: &Library, full: bool) -> Result<()> {
    library.validate()?;
    if full {
        let profile: crate::records::Profile =
            crate::storage::read_json_versions(&safe_join(root, "profile.json")?, &[1, 2])?;
        profile.validate()?;
        let settings: crate::library::records::AppSettings =
            crate::storage::read_json(&safe_join(root, "settings.json")?)?;
        for theme in settings.custom_themes {
            let theme: crate::themes::Theme = serde_json::from_value(theme)?;
            theme.validate()?;
        }
        if let Some(theme) = settings.school_theme {
            let theme: crate::themes::Theme = serde_json::from_value(theme)?;
            theme.validate()?;
        }
        let record: Library = crate::storage::read_json(&safe_join(root, "library.json")?)?;
        record.validate()?;
        if record.id != library.id {
            return Err(invalid("The bundled library identity does not match."));
        }
    }
    library::semesters(root, library)?;
    for member in &library.classes {
        let class_root = safe_join(root, &member.path)?;
        let class: crate::records::ClassRecord =
            crate::storage::read_json(&safe_join(&class_root, "class.json")?)?;
        class.validate()?;
        if class.id != member.id {
            return Err(invalid("A bundled class has a mismatched identity."));
        }
        let state = crate::study::status(&class_root)?;
        for material in state.materials {
            material.validate()?;
            crate::storage::validate_relative(&material.original_path)?;
            if material.sha256.len() != 64 {
                return Err(invalid("A material source hash is invalid."));
            }
            if library::write::hash(&safe_join(&class_root, &material.original_path)?)?
                != (material.sha256.clone(), material.size)
            {
                return Err(invalid("A material attachment does not match its record."));
            }
            if material.status == "ready" {
                let chunks = crate::study::chunks(&class_root, material.id)?;
                if chunks.source_id != material.id
                    || chunks.source_hash != material.sha256
                    || chunks.chunks.len() > 10000
                {
                    return Err(invalid("A material transcript has invalid provenance."));
                }
            }
        }
        for citation in state
            .propositions
            .iter()
            .flat_map(|i| i.citations.iter())
            .chain(state.chains.iter().flat_map(|i| i.citations.iter()))
        {
            citation.validate()?;
        }
        let sessions = safe_join(&class_root, "sessions")?;
        if sessions.try_exists()? {
            for entry in fs::read_dir(sessions)? {
                let entry = entry?;
                if entry.file_type()?.is_file()
                    && entry.path().extension().is_some_and(|s| s == "json")
                {
                    let session: crate::ai::Session =
                        crate::storage::read_json_versions(&entry.path(), &[1, 2])?;
                    session.validate()?;
                    if session.class_id != member.id {
                        return Err(invalid("A session does not belong to its bundled class."));
                    }
                }
            }
        }
    }
    Ok(())
}
fn load(context: &Context, handle: Uuid) -> Result<(PathBuf, BundleManifest)> {
    let folder = directory(context, handle)?;
    let manifest = read_json_limited(&folder.join("bundle.json"), &[1], 32 * 1024 * 1024)?;
    Ok((folder, manifest))
}
pub fn inspected_library_id(context: &Context, handle: Uuid) -> Result<Uuid> {
    Ok(load(context, handle)?.1.library.id)
}
pub fn discard_inspection(context: &Context, handle: Uuid) -> Result<()> {
    let path = directory(context, handle)?;
    if path.try_exists()? {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}
pub fn open_library(context: &Context, handle: Uuid, destination: &Path) -> Result<PathBuf> {
    let (folder, manifest) = load(context, handle)?;
    if manifest.scope != Scope::Library {
        return Err(invalid(
            "Only full-library bundles can open as a new library.",
        ));
    }
    if destination.try_exists()? || destination.starts_with(&context.root) {
        return Err(invalid(
            "Choose a new local College Companion folder outside your existing library.",
        ));
    }
    let parent = destination
        .parent()
        .ok_or_else(|| invalid("Choose a local library destination."))?;
    crate::storage::require_space(parent, manifest.files.values().map(|s| s.size).sum())?;
    let staging = tempfile::Builder::new()
        .prefix(".cc-library-import-")
        .tempdir_in(parent)?;
    for (relative, state) in &manifest.files {
        let source = safe_join(&folder.join("data"), relative)?;
        if library::write::hash(&source)? != (state.sha256.clone(), state.size) {
            return Err(invalid("The inspected bundle changed. Inspect it again."));
        }
        let target = safe_join(staging.path(), relative)?;
        fs::create_dir_all(target.parent().unwrap())?;
        fs::copy(source, &target)?;
        crate::storage::sync_file(&target)?;
    }
    validate_records(staging.path(), &manifest.library, true)?;
    fs::create_dir_all(staging.path().join("sync"))?;
    let mut files = manifest.files;
    files.extend(manifest.tombstones);
    let clock = files.values().map(|s| s.logical_time).max().unwrap_or(0);
    atomic_json(
        &staging.path().join("sync/manifest.json"),
        &library::write::Manifest {
            schema_version: 2,
            library_id: manifest.library.id,
            logical_time: clock,
            files,
        },
        false,
    )?;
    let staging = staging.keep();
    fs::rename(&staging, destination)?;
    library::write::register(destination, &context.support)?;
    if !manifest.conflicts.is_empty() {
        let folder = context
            .support
            .join("libraries")
            .join(manifest.library.id.to_string());
        fs::create_dir_all(&folder)?;
        atomic_json(&folder.join("conflicts.json"), &manifest.conflicts, true)?;
    }
    Ok(destination.to_path_buf())
}
pub fn import_into(
    context: &Context,
    handle: Uuid,
    copy: bool,
    semester: Option<Uuid>,
) -> Result<engine::Applied> {
    let (folder, manifest) = load(context, handle)?;
    let files = folder.join("data");
    let mut target = context.library()?;
    let mut ids = BTreeMap::<String, String>::new();
    if copy {
        for relative in manifest.files.keys().filter(|p| p.ends_with(".json")) {
            let path = safe_join(&files, relative)?;
            if let Ok(value) =
                read_json_limited::<serde_json::Value>(&path, &[1, 2], 32 * 1024 * 1024)
            {
                for key in ["id", "revisionId"] {
                    if let Some(id) = value.get(key).and_then(|v| v.as_str()) {
                        if Uuid::parse_str(id).is_ok() {
                            ids.entry(id.into())
                                .or_insert_with(|| Uuid::new_v4().to_string());
                        }
                    }
                }
            }
        }
    }
    let remap_id = |id: Uuid| {
        ids.get(&id.to_string())
            .and_then(|s| Uuid::parse_str(s).ok())
            .unwrap_or(id)
    };
    let mut prefixes = BTreeMap::new();
    if manifest.scope != Scope::Class {
        for source in &manifest.library.semesters {
            let mut dest = source.clone();
            if copy {
                dest = format!("{source}--import-{}", &handle.to_string()[..8]);
            }
            if !target.semesters.contains(&dest) {
                target.semesters.push(dest.clone());
            }
            prefixes.insert(source.clone(), dest);
        }
    }
    for member in &manifest.library.classes {
        let id = remap_id(member.id);
        if let Some(existing) = target.classes.iter().find(|c| c.id == id) {
            library::ensure_writable_class(&safe_join(&context.root, &existing.path)?)?;
            prefixes.insert(member.path.clone(), existing.path.clone());
            continue;
        }
        let (path, semester_id) = if manifest.scope == Scope::Class {
            let parent = library::workspace_path(&context.root, &target, semester)?;
            let title = crate::storage::read_json::<crate::records::ClassRecord>(&safe_join(
                &files,
                &format!("{}/class.json", member.path),
            )?)?
            .title;
            let folder = format!(
                "{}--{}",
                library::migration::slug(&title),
                &id.to_string()[..8]
            );
            (
                parent
                    .join(folder)
                    .strip_prefix(&context.root)
                    .map_err(|_| invalid("The selected workspace escaped the library."))?
                    .to_string_lossy()
                    .replace('\\', "/"),
                semester,
            )
        } else {
            let old_semester = manifest
                .library
                .semesters
                .iter()
                .find(|p| member.path.starts_with(&format!("{p}/")));
            if let Some(old) = old_semester {
                (
                    member.path.replacen(old, &prefixes[old], 1),
                    member.semester_id.map(remap_id),
                )
            } else {
                (
                    if copy {
                        format!("{}--import-{}", member.path, &handle.to_string()[..8])
                    } else {
                        member.path.clone()
                    },
                    None,
                )
            }
        };
        prefixes.insert(member.path.clone(), path.clone());
        target.classes.push(Membership {
            id,
            semester_id,
            path,
        });
    }
    target.validate()?;
    let staging = tempfile::Builder::new()
        .prefix(".cc-bundle-apply-")
        .tempdir_in(&context.support)?;
    let object_folder = staging.path();
    let mut incoming = BTreeMap::new();
    let current = engine::manifest(context)?;
    let mut clock = current.logical_time.max(
        manifest
            .files
            .values()
            .map(|s| s.logical_time)
            .max()
            .unwrap_or(0),
    );
    let mut ordered_prefixes = prefixes.into_iter().collect::<Vec<_>>();
    ordered_prefixes.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    for (relative, state) in &manifest.files {
        if relative == "library.json"
            || relative == "profile.json"
            || relative == "settings.json"
            || relative.starts_with(".history/")
        {
            continue;
        }
        let Some((old, new)) = ordered_prefixes
            .iter()
            .find(|(p, _)| relative.starts_with(&format!("{p}/")))
        else {
            continue;
        };
        let mut path = relative.replacen(old, new, 1);
        if copy {
            for (a, b) in &ids {
                path = path.replace(a, b);
            }
        }
        let source = safe_join(&files, relative)?;
        if library::write::hash(&source)? != (state.sha256.clone(), state.size) {
            return Err(invalid("The inspected bundle changed. Inspect it again."));
        }
        let mut state = state.clone();
        if copy && relative.ends_with(".json") {
            let mut value: serde_json::Value =
                read_json_limited(&source, &[1, 2], 32 * 1024 * 1024)?;
            remap_json(&mut value, &ids);
            let mut bytes = serde_json::to_vec_pretty(&value)?;
            bytes.push(b'\n');
            state.sha256 = format!("{:x}", Sha256::digest(&bytes));
            state.size = bytes.len() as u64;
            fs::write(object_folder.join(&state.sha256), bytes)?;
        } else {
            let object = object_folder.join(&state.sha256);
            if !object.try_exists()? {
                fs::copy(&source, &object)?;
                crate::storage::sync_file(&object)?;
            }
        }
        if copy {
            clock += 1;
            state.revision_id = Uuid::new_v4();
            state.parent_revision_ids = vec![];
            state.writer_device_id = context.device;
            state.logical_time = clock;
            state.clock = BTreeMap::from([(context.device, clock)]);
        }
        incoming.insert(path, state);
    }
    // The new membership record is the last file applied by the common transaction engine.
    let expected = target.next(context.device);
    let _ = expected;
    let mut bytes = serde_json::to_vec_pretty(&target)?;
    bytes.push(b'\n');
    let hash = format!("{:x}", Sha256::digest(&bytes));
    fs::write(object_folder.join(&hash), &bytes)?;
    let previous = current
        .files
        .get("library.json")
        .ok_or_else(|| invalid("The library change manifest is missing."))?;
    clock += 1;
    let mut state = previous.clone();
    state.sha256 = hash;
    state.size = bytes.len() as u64;
    state.revision_id = Uuid::new_v4();
    state.parent_revision_ids = vec![previous.revision_id];
    state.logical_time = clock;
    state.clock.insert(context.device, clock);
    state.writer_device_id = context.device;
    incoming.insert("library.json".into(), state.clone());
    let mut history = state;
    history.revision_id = Uuid::new_v4();
    history.parent_revision_ids = vec![];
    incoming.insert(
        format!(".history/{}/{}.json", target.id, target.revision_id),
        history,
    );
    let snapshot = engine::Snapshot {
        schema_version: 1,
        id: handle,
        library_id: target.id,
        device_id: context.device,
        device_name: "Bundle import".into(),
        files: incoming,
    };
    engine::apply(context, &snapshot, object_folder)
}
fn remap_json(value: &mut serde_json::Value, ids: &BTreeMap<String, String>) {
    match value {
        serde_json::Value::String(s) => {
            if let Some(new) = ids.get(s) {
                *s = new.clone();
            } else if s.contains('/') {
                for (old, new) in ids {
                    *s = s.replace(old, new);
                }
            }
        }
        serde_json::Value::Array(values) => {
            for v in values {
                remap_json(v, ids)
            }
        }
        serde_json::Value::Object(values) => {
            let old = std::mem::take(values);
            for (key, mut value) in old {
                remap_json(&mut value, ids);
                values.insert(ids.get(&key).cloned().unwrap_or(key), value);
            }
        }
        _ => {}
    }
}
