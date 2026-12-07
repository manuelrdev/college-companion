use super::{
    records::{AppSettings, Library, Membership, Semester, SemesterInput},
    write::{self, Snapshot},
};
use crate::{
    error::{AppError, Result},
    records::Profile,
    storage::{atomic_json, read_json, read_json_versions, safe_join, write_revision},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MigrationClass {
    pub id: Uuid,
    pub title: String,
    pub source_path: PathBuf,
    pub destination: String,
    pub files: Vec<Snapshot>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Plan {
    schema_version: u32,
    token: Uuid,
    root: PathBuf,
    source_root: PathBuf,
    root_history: Vec<Snapshot>,
    settings: AppSettings,
    classes: Vec<MigrationClass>,
    semester: Semester,
    library: Library,
    original_profile_hash: String,
    profile: Profile,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationPreview {
    pub token: Uuid,
    pub classes: Vec<MigrationClassPreview>,
    pub semester_label: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub resumable: bool,
    pub destination_path: String,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationClassPreview {
    pub id: Uuid,
    pub title: String,
    pub source_path: String,
    pub file_count: usize,
    pub bytes: u64,
}

fn plan_path(support: &Path, root: &Path) -> Result<PathBuf> {
    use sha2::{Digest, Sha256};
    let folder = support.join("migrations");
    fs::create_dir_all(&folder)?;
    Ok(folder.join(format!(
        "{:x}.json",
        Sha256::digest(root.to_string_lossy().as_bytes())
    )))
}
fn space(root: &Path) -> Result<u64> {
    let output = std::process::Command::new("/bin/df")
        .arg("-Pk")
        .arg(root)
        .output()?;
    if output.status.success() {
        if let Some(value) = String::from_utf8_lossy(&output.stdout)
            .lines()
            .last()
            .and_then(|l| l.split_whitespace().nth(3))
            .and_then(|v| v.parse::<u64>().ok())
        {
            return Ok(value.saturating_mul(1024));
        }
    }
    Err(AppError::new(
        "space_unavailable",
        "Free disk space could not be checked. Reopen the library and try again.",
    ))
}
pub fn slug(title: &str) -> String {
    let value: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let value = value
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let value = value
        .chars()
        .take(60)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string();
    if value.is_empty() {
        "workspace".into()
    } else {
        value
    }
}
pub fn preview(
    root: &Path,
    destination: &Path,
    support: &Path,
    device: Uuid,
    input: SemesterInput,
    classes: Vec<(PathBuf, crate::records::ClassRecord)>,
) -> Result<MigrationPreview> {
    if super::load(root)?.is_some() {
        return Err(AppError::new(
            "already_migrated",
            "This library already uses semesters.",
        ));
    }
    input.validate()?;
    let path = plan_path(support, root)?;
    let resumable = path.try_exists()?;
    let plan: Plan = if resumable {
        let value: Plan = read_json(&path)?;
        if value.source_root != root {
            return Err(AppError::new(
                "invalid_migration",
                "The migration belongs to another library.",
            ));
        }
        value
    } else {
        if destination != root && (destination.starts_with(root) || destination.try_exists()?) {
            return Err(AppError::new("migration_destination", "Choose a new College Companion folder outside the original library. Existing folders will not be overwritten."));
        }
        if safe_join(root, "semesters")?.try_exists()? {
            return Err(AppError::new("migration_review","An unrecognized semesters folder already exists. No files were changed; choose the correct library root."));
        }
        let semester = Semester::new(input, device)?;
        let folder = format!(
            "semesters/{}--{}",
            slug(&semester.label),
            &semester.id.to_string()[..8]
        );
        let mut library = Library::new(device);
        library.semesters.push(folder.clone());
        let mut all = vec![];
        let mut ids = std::collections::HashSet::new();
        for (source, record) in classes {
            if !ids.insert(record.id) {
                return Err(AppError::new(
                    "duplicate_class",
                    "Two existing folders share a class ID. Review them before migration.",
                ));
            }
            if root.starts_with(&source) || destination.starts_with(&source) {
                return Err(AppError::new("nested_library","A class contains the library itself. Choose a library root outside that class before migrating."));
            }
            let destination = format!(
                "{folder}/classes/{}--{}",
                slug(&record.title),
                &record.id.to_string()[..8]
            );
            let mut files = vec![];
            for entry in fs::read_dir(&source)? {
                let entry = entry?;
                let name = entry.file_name().into_string().map_err(|_| {
                    AppError::new("unsafe_path", "A class filename is not valid Unicode.")
                })?;
                if name == ".DS_Store"
                    || name.starts_with(".cc-")
                    || name == "cache"
                    || name == "search.sqlite"
                {
                    continue;
                }
                write::tree(&source, &name, &mut files)?;
            }
            files.sort_by(|a, b| a.path.cmp(&b.path));
            library.classes.push(Membership {
                id: record.id,
                semester_id: Some(semester.id),
                path: destination.clone(),
            });
            all.push(MigrationClass {
                id: record.id,
                title: record.title,
                source_path: source,
                destination,
                files,
            });
        }
        let profile_path = safe_join(root, "profile.json")?;
        let mut profile: Profile = read_json_versions(&profile_path, &[1, 2])?;
        let original_profile_hash = write::hash(&profile_path)?.0;
        profile.schema_version = 2;
        profile.parent_revision_ids = vec![profile.revision_id];
        profile.revision_id = Uuid::new_v4();
        profile.writer_device_id = device;
        profile.updated_at = chrono::Utc::now();
        let mut root_history = vec![];
        if safe_join(root, ".history")?.try_exists()? {
            write::tree(root, ".history", &mut root_history)?;
        }
        let settings = if safe_join(root, "settings.json")?.try_exists()? {
            read_json(&safe_join(root, "settings.json")?)?
        } else {
            AppSettings::default()
        };
        let plan = Plan {
            schema_version: 1,
            token: Uuid::new_v4(),
            root: destination.into(),
            source_root: root.into(),
            root_history,
            settings,
            classes: all,
            semester,
            library,
            original_profile_hash,
            profile,
        };
        // Persist the exact plan before creating any target directories.
        atomic_json(&path, &plan, false)?;
        plan
    };
    check_sources(&plan)?;
    let total_bytes = plan
        .classes
        .iter()
        .flat_map(|c| &c.files)
        .map(|f| f.size)
        .sum::<u64>();
    let available_bytes = space(plan.root.parent().unwrap_or(root))?;
    Ok(MigrationPreview {
        token: plan.token,
        classes: plan
            .classes
            .iter()
            .map(|c| MigrationClassPreview {
                id: c.id,
                title: c.title.clone(),
                source_path: c.source_path.display().to_string(),
                file_count: c.files.len(),
                bytes: c.files.iter().map(|f| f.size).sum(),
            })
            .collect(),
        semester_label: plan.semester.label,
        total_bytes,
        available_bytes,
        resumable,
        destination_path: plan.root.display().to_string(),
    })
}
fn check_sources(plan: &Plan) -> Result<()> {
    let current_profile: Profile =
        read_json_versions(&safe_join(&plan.source_root, "profile.json")?, &[1, 2])?;
    if write::hash(&safe_join(&plan.source_root, "profile.json")?)?.0 != plan.original_profile_hash
        && current_profile.revision_id != plan.profile.revision_id
    {
        return Err(AppError::new("migration_stale","The learner profile changed after the preview. Its files are preserved. Start a new preview before migrating."));
    }
    for class in &plan.classes {
        let mut now = vec![];
        for entry in fs::read_dir(&class.source_path)? {
            let entry = entry?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| AppError::new("unsafe_path", "Invalid filename."))?;
            if name == ".DS_Store"
                || name.starts_with(".cc-")
                || name == "cache"
                || name == "search.sqlite"
            {
                continue;
            }
            write::tree(&class.source_path, &name, &mut now)?;
        }
        now.sort_by(|a, b| a.path.cmp(&b.path));
        if now != class.files {
            return Err(AppError::new("migration_stale","A class changed after the preview. Its original files are preserved. Refresh the migration preview."));
        }
    }
    Ok(())
}
pub fn apply(root: &Path, support: &Path, token: Uuid) -> Result<(PathBuf, Library)> {
    let path = plan_path(support, root)?;
    let plan: Plan = read_json(&path)?;
    if plan.token != token || plan.source_root != root {
        return Err(AppError::new(
            "migration_stale",
            "Refresh the migration preview before continuing.",
        ));
    }
    let root = &plan.root;
    if root.try_exists()? {
        if let Some(library) = super::load(root)? {
            if library.id == plan.library.id {
                return Ok((root.clone(), library));
            }
            return Err(AppError::new(
                "already_migrated",
                "This library already uses semesters.",
            ));
        }
    }
    check_sources(&plan)?;
    let required = plan
        .classes
        .iter()
        .flat_map(|c| &c.files)
        .map(|f| f.size)
        .sum::<u64>()
        + 16 * 1024 * 1024;
    if space(root.parent().unwrap_or(root))? < required {
        return Err(AppError::new("disk_full","There is not enough free space for a verified copy. The originals have not been moved."));
    }
    fs::create_dir_all(root)?;
    let staging = safe_join(root, &format!(".cc-migration-{}", plan.token))?;
    fs::create_dir_all(&staging)?;
    let published = safe_join(root, "semesters")?.try_exists()?;
    let target = if published { root } else { &staging };
    let semester_path = &plan.library.semesters[0];
    fs::create_dir_all(safe_join(target, &format!("{semester_path}/classes"))?)?;
    let record_path = safe_join(target, &format!("{semester_path}/semester.json"))?;
    if !record_path.try_exists()? {
        atomic_json(&record_path, &plan.semester, false)?;
    }
    let actual: Semester = read_json(&record_path)?;
    if actual.revision_id != plan.semester.revision_id {
        return Err(AppError::new(
            "migration_conflict",
            "The staged semester changed. The originals and staged copy are preserved.",
        ));
    }
    for class in &plan.classes {
        fs::create_dir_all(safe_join(target, &class.destination)?)?;
        write::copy_directories(&class.source_path, &safe_join(target, &class.destination)?)?;
        for file in &class.files {
            let destination = safe_join(target, &format!("{}/{}", class.destination, file.path))?;
            if destination.try_exists()? {
                if write::hash(&destination)? != (file.sha256.clone(), file.size) {
                    return Err(AppError::new(
                        "migration_conflict",
                        "A staged file differs from its original. Both copies are preserved.",
                    ));
                }
                continue;
            }
            fs::create_dir_all(
                destination
                    .parent()
                    .ok_or_else(|| AppError::new("unsafe_path", "Invalid destination."))?,
            )?;
            let mut source = fs::File::open(safe_join(&class.source_path, &file.path)?)?;
            let mut copy = tempfile::NamedTempFile::new_in(destination.parent().unwrap())?;
            std::io::copy(&mut source, &mut copy)?;
            copy.as_file().sync_all()?;
            if write::hash(copy.path())? != (file.sha256.clone(), file.size) {
                return Err(AppError::new(
                    "migration_stale",
                    "A file changed during copying. The originals remain untouched.",
                ));
            }
            copy.persist_noclobber(&destination).map_err(|e| e.error)?;
        }
    }
    check_sources(&plan)?;
    if !published {
        fs::rename(
            safe_join(&staging, "semesters")?,
            safe_join(root, "semesters")?,
        )?;
    }
    fs::create_dir_all(safe_join(root, "self-study")?)?;
    let settings = safe_join(root, "settings.json")?;
    if settings.try_exists()? {
        let _: AppSettings = read_json(&settings)?;
    } else {
        atomic_json(&settings, &plan.settings, false)?;
    }
    if plan.source_root != plan.root {
        for file in &plan.root_history {
            let destination = safe_join(root, &file.path)?;
            if !destination.try_exists()? {
                fs::create_dir_all(destination.parent().unwrap())?;
                fs::copy(safe_join(&plan.source_root, &file.path)?, &destination)?;
                fs::File::open(&destination)?.sync_all()?;
            }
            if write::hash(&destination)? != (file.sha256.clone(), file.size) {
                return Err(AppError::new(
                    "migration_conflict",
                    "The profile history changed. Both libraries are preserved.",
                ));
            }
        }
    }
    let profile_path = safe_join(root, "profile.json")?;
    if !profile_path.try_exists()? {
        let original: Profile =
            read_json_versions(&safe_join(&plan.source_root, "profile.json")?, &[1, 2])?;
        atomic_json(&profile_path, &original, false)?;
    }
    let current: Profile = read_json_versions(&profile_path, &[1, 2])?;
    if current.revision_id != plan.profile.revision_id {
        write_revision(
            root,
            "profile.json",
            &plan.profile,
            Some(current.revision_id),
        )?;
    }
    // The library marker is the activation point. Until here, legacy paths remain authoritative.
    write_revision(root, "library.json", &plan.library, None)?;
    write::register(root, support)?;
    write::reconcile(root, &plan.library, plan.library.writer_device_id)?;
    // Keep the completed local plan as a recovery receipt; it is never exported.
    Ok((root.clone(), plan.library))
}

pub fn discard_stale_preview(root: &Path, support: &Path) -> Result<()> {
    let path = plan_path(support, root)?;
    if !path.try_exists()? {
        return Ok(());
    }
    let plan: Plan = read_json(&path)?;
    // Never erase a partially published migration or learner files.
    if plan.root.join("semesters").try_exists()? {
        return Err(AppError::new(
            "migration_resume",
            "Resume the prepared migration; a verified semester copy is already present.",
        ));
    }
    fs::rename(
        &path,
        path.with_extension(format!("recovery-{}.json", plan.token)),
    )?;
    Ok(())
}
