use crate::{
    error::{AppError, Result},
    records::RevisionRecord,
};
use serde::{de::DeserializeOwned, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};
use tempfile::Builder;
use uuid::Uuid;

const MAX_RECORD_BYTES: u64 = 2 * 1024 * 1024;

pub(crate) fn require_space(path: &Path, bytes: u64) -> Result<()> {
    let parent = path.ancestors().find(|p| p.exists()).ok_or_else(|| {
        AppError::new("drive_unavailable", "The destination drive is unavailable.")
    })?;
    if fs2::available_space(parent)? < bytes.saturating_add(16 * 1024 * 1024) {
        return Err(AppError::new("disk_full","There is not enough free space for a safe copy. Free some space or choose another drive; existing learner files are preserved."));
    }
    Ok(())
}

pub fn validate_relative(value: &str) -> Result<()> {
    if value.is_empty()
        || value.contains(['\\', ':'])
        || Path::new(value)
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        || value
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(AppError::new(
            "unsafe_path",
            "The requested path must stay inside the selected class folder.",
        ));
    }
    Ok(())
}

pub fn safe_join(root: &Path, relative: &str) -> Result<PathBuf> {
    validate_relative(relative)?;
    let canonical_root = fs::canonicalize(root)?;
    let mut path = canonical_root.clone();
    for part in Path::new(relative).components() {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => return Err(AppError::new("unsafe_path", "Linked files or folders inside a vault cannot be used. Choose the original folder instead.")),
            Ok(_) => { if !fs::canonicalize(&path)?.starts_with(&canonical_root) { return Err(AppError::new("unsafe_path", "The file is outside the selected folder.")); } }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(path)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    read_json_versions(path, &[1])
}

pub fn read_json_versions<T: DeserializeOwned>(path: &Path, versions: &[u64]) -> Result<T> {
    read_json_limited(path, versions, MAX_RECORD_BYTES)
}

pub fn read_json_limited<T: DeserializeOwned>(
    path: &Path,
    versions: &[u64],
    max: u64,
) -> Result<T> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > max {
        return Err(AppError::new(
            "invalid_record",
            "The record must be a regular JSON file within its size limit.",
        ));
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(AppError::new("invalid_record", "This record is too large."));
    }
    // Report an unknown future schema before deserializing its potentially different shape.
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    if let Some(version) = value.get("schemaVersion").and_then(|v| v.as_u64()) {
        if !versions.contains(&version) {
            return Err(AppError::new("unsupported_version", format!("This file uses an unsupported schema version ({version}). The original is preserved.")));
        }
    }
    Ok(serde_json::from_value(value)?)
}

pub fn atomic_json<T: Serialize>(path: &Path, value: &T, replace: bool) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::new("unsafe_path", "The folder has no parent."))?;
    let mut staging = Builder::new().prefix(".cc-write-").tempfile_in(parent)?;
    serde_json::to_writer_pretty(staging.as_file_mut(), value)?;
    staging.write_all(b"\n")?;
    staging.as_file().sync_all()?;
    if replace {
        staging.persist(path).map_err(|e| e.error)?;
    } else {
        staging.persist_noclobber(path).map_err(|e| e.error)?;
    }
    sync_directory(parent)?;
    Ok(())
}

// FlushFileBuffers needs a writable handle on Windows. Opening directories as
// ordinary files is Unix-only; staged file contents are flushed on both OSes.
pub(crate) fn sync_file(path: &Path) -> Result<()> {
    #[cfg(windows)]
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?
        .sync_all()?;
    #[cfg(not(windows))]
    File::open(path)?.sync_all()?;
    Ok(())
}
fn sync_directory(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

pub fn write_revision<T: RevisionRecord>(
    root: &Path,
    relative: &str,
    record: &T,
    expected: Option<Uuid>,
) -> Result<()> {
    let device = serde_json::to_value(record)?
        .get("writerDeviceId")
        .and_then(|v| v.as_str())
        .and_then(|v| Uuid::parse_str(v).ok())
        .unwrap_or_default();
    crate::library::write::coordinated(root, device, || {
        write_revision_inner(root, relative, record, expected)
    })
}
fn write_revision_inner<T: RevisionRecord>(
    root: &Path,
    relative: &str,
    record: &T,
    expected: Option<Uuid>,
) -> Result<()> {
    record.validate()?;
    let path = safe_join(root, relative)?;
    let check = || -> Result<()> {
        if path.try_exists()? {
            let previous: T = read_json_versions(&path, T::supported_versions())?;
            previous.validate()?;
            if Some(previous.revision()) != expected || previous.id() != record.id() {
                return Err(AppError::new("revision_conflict", "This file changed since it was opened. Refresh before saving. Your existing data has been preserved."));
            }
        } else if expected.is_some() {
            return Err(AppError::new(
                "revision_conflict",
                "The original file is missing. Reopen the folder before saving.",
            ));
        }
        Ok(())
    };
    if record.parents() != expected.as_slice() {
        return Err(AppError::new(
            "revision_conflict",
            "The new revision does not match the revision being edited.",
        ));
    }
    check()?;
    let history = safe_join(root, &format!(".history/{}", record.id()))?;
    fs::create_dir_all(&history)?;
    let history_file = safe_join(
        root,
        &format!(".history/{}/{}.json", record.id(), record.revision()),
    )?;
    if history_file.try_exists()? {
        let saved: T = read_json_versions(&history_file, T::supported_versions())?;
        if serde_json::to_value(&saved)? != serde_json::to_value(record)? {
            return Err(AppError::new(
                "revision_conflict",
                "This revision already exists with different content. Your files are preserved.",
            ));
        }
    } else {
        atomic_json(&history_file, record, false)?;
    }
    check()?;
    atomic_json(&path, record, expected.is_some())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::records::*;

    pub fn input() -> ProfileInput {
        ProfileInput {
            name: "Test Learner".into(),
            major_or_course: "Physics".into(),
            academic_level: AcademicLevel::Freshman,
            school_website_url: None,
            avatar_data_url: None,
            learning_preferences: LearningPreferences {
                explanation_style: ExplanationStyle::Balanced,
                depth: Depth::Balanced,
                quiz_style: QuizStyle::Mixed,
            },
        }
    }

    #[test]
    fn rejects_traversal_and_symlinks() {
        let root = tempfile::tempdir().unwrap();
        for path in [
            "../secret",
            "/etc/passwd",
            "one/../../two",
            "C:\\secret",
            "./file",
            "one//two",
            "",
        ] {
            assert!(safe_join(root.path(), path).is_err(), "{path}");
        }
        #[cfg(unix)]
        let outside = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(outside.path(), root.path().join("linked")).unwrap();
        #[cfg(unix)]
        assert!(safe_join(root.path(), "linked/profile.json").is_err());
        assert!(safe_join(root.path(), "chapters/ch01/sources").is_ok());
    }

    #[test]
    fn stale_revisions_preserve_existing_data_and_history() {
        let root = tempfile::tempdir().unwrap();
        let first = Profile::new(input(), Uuid::new_v4()).unwrap();
        write_revision(root.path(), "profile.json", &first, None).unwrap();
        let mut next = first.clone();
        next.name = "Updated Learner".into();
        next.revision_id = Uuid::new_v4();
        next.parent_revision_ids = vec![first.revision_id];
        next.updated_at = chrono::Utc::now();
        write_revision(root.path(), "profile.json", &next, Some(first.revision_id)).unwrap();
        let mut stale = next.clone();
        stale.name = "Stale edit".into();
        stale.revision_id = Uuid::new_v4();
        assert_eq!(
            write_revision(root.path(), "profile.json", &stale, Some(first.revision_id))
                .unwrap_err()
                .code,
            "revision_conflict"
        );
        let loaded: Profile = read_json(&root.path().join("profile.json")).unwrap();
        assert_eq!(loaded.name, "Updated Learner");
        assert_eq!(
            fs::read_dir(root.path().join(format!(".history/{}", first.id)))
                .unwrap()
                .count(),
            2
        );
    }

    #[test]
    fn rejects_future_versions_and_malformed_files_without_modification() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("profile.json");
        fs::write(&path, "{\"schemaVersion\":99,\"futureField\":true}").unwrap();
        assert_eq!(
            read_json::<Profile>(&path).unwrap_err().code,
            "unsupported_version"
        );
        fs::write(&path, "not JSON").unwrap();
        assert!(read_json::<Profile>(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "not JSON");
    }
}
