//! Pre-update snapshot of machine-local support pointers. The learner library,
//! Keychain/DPAPI secrets, caches and usage history are never copied or removed here.
use crate::error::{AppError, Result};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const BACKUP_DIR: &str = "pre-update-backup";
/// Small JSON pointers that let a fresh install reopen the same library and providers.
const FILES: [&str; 4] = [
    "settings.json",
    "ai-settings.json",
    "oauth-registration.json",
    "device.json",
];
const SYNC_CONFIGS: &str = "sync-configs";
const MAX_FILE: u64 = 4 * 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Receipt<'a> {
    schema_version: u32,
    created_at: String,
    app_version: &'a str,
    files: Vec<String>,
}

fn copy_json(source: &Path, target: &Path) -> Result<bool> {
    let Ok(meta) = fs::symlink_metadata(source) else {
        return Ok(false);
    };
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Ok(false);
    }
    fs::copy(source, target)?;
    crate::storage::sync_file(target)?;
    Ok(true)
}

/// Copies the support pointers into `pre-update-backup/`, replacing the previous
/// snapshot only after the new one is complete.
pub fn snapshot(support: &Path, app_version: &str) -> Result<PathBuf> {
    let stage = tempfile::Builder::new()
        .prefix(".cc-pre-update-")
        .tempdir_in(support)?;
    let mut files = vec![];
    for name in FILES {
        if copy_json(&support.join(name), &stage.path().join(name))? {
            files.push(name.to_owned());
        }
    }
    let configs = support.join(SYNC_CONFIGS);
    if configs.is_dir() {
        fs::create_dir(stage.path().join(SYNC_CONFIGS))?;
        for entry in fs::read_dir(&configs)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(text) = name.to_str() else { continue };
            if !text.ends_with(".json") || text.starts_with('.') {
                continue;
            }
            if copy_json(&entry.path(), &stage.path().join(SYNC_CONFIGS).join(text))? {
                files.push(format!("{SYNC_CONFIGS}/{text}"));
            }
        }
    }
    crate::storage::atomic_json(
        &stage.path().join("receipt.json"),
        &Receipt {
            schema_version: 1,
            created_at: chrono::Utc::now().to_rfc3339(),
            app_version,
            files,
        },
        false,
    )?;
    let destination = support.join(BACKUP_DIR);
    let previous = support.join(format!(".cc-pre-update-old-{}", uuid::Uuid::new_v4()));
    if destination.exists() {
        fs::rename(&destination, &previous)?;
    }
    let staged = stage.keep();
    if let Err(error) = fs::rename(&staged, &destination) {
        // Put the earlier snapshot back so a failed refresh never leaves none.
        if previous.exists() {
            let _ = fs::rename(&previous, &destination);
        }
        let _ = fs::remove_dir_all(&staged);
        return Err(error.into());
    }
    if previous.exists() {
        let _ = fs::remove_dir_all(&previous);
    }
    Ok(destination)
}

/// Restores pointers that are missing after an update. Existing files are never
/// overwritten. Returns the relative paths that were restored.
pub fn recover_missing(support: &Path) -> Result<Vec<String>> {
    let backup = support.join(BACKUP_DIR);
    if !backup.is_dir() {
        return Ok(vec![]);
    }
    let mut candidates: Vec<String> = FILES.iter().map(|s| (*s).to_owned()).collect();
    let configs = backup.join(SYNC_CONFIGS);
    if configs.is_dir() {
        for entry in fs::read_dir(&configs)? {
            if let Some(name) = entry?.file_name().to_str() {
                if name.ends_with(".json") && !name.starts_with('.') {
                    candidates.push(format!("{SYNC_CONFIGS}/{name}"));
                }
            }
        }
    }
    let mut restored = vec![];
    for relative in candidates {
        let source = backup.join(&relative);
        let target = support.join(&relative);
        if target.try_exists()? || !source.is_file() {
            continue;
        }
        // Only restore content that still parses; a damaged copy stays in the backup.
        let bytes = fs::read(&source)?;
        if bytes.len() as u64 > MAX_FILE
            || serde_json::from_slice::<serde_json::Value>(&bytes).is_err()
        {
            continue;
        }
        let parent = target
            .parent()
            .ok_or_else(|| AppError::new("unsafe_path", "The folder has no parent."))?;
        fs::create_dir_all(parent)?;
        let staging = tempfile::Builder::new()
            .prefix(".cc-restore-")
            .tempfile_in(parent)?;
        fs::write(staging.path(), &bytes)?;
        crate::storage::sync_file(staging.path())?;
        match staging.persist_noclobber(&target) {
            Ok(_) => restored.push(relative),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.error.into()),
        }
    }
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(support: &Path) {
        fs::create_dir_all(support.join(SYNC_CONFIGS)).unwrap();
        fs::write(
            support.join("settings.json"),
            r#"{"schemaVersion":1,"marker":"a"}"#,
        )
        .unwrap();
        fs::write(support.join("ai-settings.json"), r#"{"v":1}"#).unwrap();
        fs::write(
            support.join("oauth-registration.json"),
            r#"{"githubClientId":"Ov23liX0000001"}"#,
        )
        .unwrap();
        fs::write(support.join("device.json"), r#"{"id":"d"}"#).unwrap();
        fs::write(
            support.join(SYNC_CONFIGS).join("lib.json"),
            r#"{"enabled":true}"#,
        )
        .unwrap();
        fs::write(support.join("usage.sqlite"), b"not copied").unwrap();
    }

    #[test]
    fn snapshot_copies_only_support_pointers_and_replaces_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let support = dir.path();
        seed(support);
        let backup = snapshot(support, "0.9.0").unwrap();
        for name in FILES {
            assert!(backup.join(name).is_file(), "{name}");
        }
        assert!(backup.join("sync-configs/lib.json").is_file());
        assert!(!backup.join("usage.sqlite").exists());
        assert!(backup.join("receipt.json").is_file());
        fs::write(
            support.join("settings.json"),
            r#"{"schemaVersion":1,"marker":"b"}"#,
        )
        .unwrap();
        snapshot(support, "0.9.1").unwrap();
        assert!(fs::read_to_string(backup.join("settings.json"))
            .unwrap()
            .contains("\"b\""));
        // No staging folders are left behind.
        assert!(fs::read_dir(support).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".cc-")));
    }

    #[test]
    fn recovery_restores_missing_files_without_overwriting_existing_ones() {
        let dir = tempfile::tempdir().unwrap();
        let support = dir.path();
        seed(support);
        snapshot(support, "0.9.0").unwrap();
        fs::remove_file(support.join("settings.json")).unwrap();
        fs::remove_file(support.join(SYNC_CONFIGS).join("lib.json")).unwrap();
        fs::write(support.join("ai-settings.json"), r#"{"v":2}"#).unwrap();
        let mut restored = recover_missing(support).unwrap();
        restored.sort();
        assert_eq!(restored, vec!["settings.json", "sync-configs/lib.json"]);
        assert!(fs::read_to_string(support.join("settings.json"))
            .unwrap()
            .contains("\"a\""));
        assert_eq!(
            fs::read_to_string(support.join("ai-settings.json")).unwrap(),
            r#"{"v":2}"#
        );
        assert!(recover_missing(support).unwrap().is_empty());
    }

    #[test]
    fn recovery_skips_damaged_backups_and_missing_folders() {
        let dir = tempfile::tempdir().unwrap();
        assert!(recover_missing(dir.path()).unwrap().is_empty());
        fs::create_dir(dir.path().join(BACKUP_DIR)).unwrap();
        fs::write(dir.path().join(BACKUP_DIR).join("settings.json"), "{broken").unwrap();
        assert!(recover_missing(dir.path()).unwrap().is_empty());
        assert!(!dir.path().join("settings.json").exists());
    }
}
