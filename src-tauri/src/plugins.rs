//! Core plugins: optional study features the learner turns on in Settings.
//!
//! Toggles live in the synced app settings. Running code on this computer is a
//! separate device-only permission (never synced), and every run still needs
//! the learner's confirmation in the app. Session notes are revision-checked
//! records inside the class folder, so they sync and travel in bundles.
use crate::{
    error::{AppError, Result},
    library::records::PluginSettings,
    records::RevisionRecord,
    storage::{read_json, safe_join, write_revision},
};
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::AsyncReadExt;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginStatus {
    pub plugins: PluginSettings,
    /// Device-only permission to run code snippets locally.
    pub local_code_runs: bool,
    /// Which local toolchains were found on this computer.
    pub tools: Vec<ToolInfo>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub language: &'static str,
    pub program: &'static str,
    pub available: bool,
}

/// A snippet language the runner accepts, and how to run it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    JavaScript,
    Python,
    Rust,
}
impl Language {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "js" | "javascript" | "node" | "mjs" => Some(Self::JavaScript),
            "py" | "python" | "python3" => Some(Self::Python),
            "rs" | "rust" => Some(Self::Rust),
            _ => None,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::JavaScript => "javascript",
            Self::Python => "python",
            Self::Rust => "rust",
        }
    }
    fn programs(self) -> &'static [&'static str] {
        match self {
            Self::JavaScript => &["node"],
            Self::Python if cfg!(windows) => &["python", "py"],
            Self::Python => &["python3"],
            Self::Rust => &["rustc"],
        }
    }
    fn file(self) -> &'static str {
        match self {
            Self::JavaScript => "main.mjs",
            Self::Python => "main.py",
            Self::Rust => "main.rs",
        }
    }
}

/// Finds a toolchain on PATH and in the usual install folders. Desktop apps
/// on macOS start with a short PATH, so Homebrew and rustup locations are added.
fn find_program(name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        dirs.push(PathBuf::from(home).join(".cargo").join("bin"));
    }
    if cfg!(target_os = "macos") {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    }
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    dirs.into_iter()
        // The Microsoft Store "python" stubs open the Store instead of running.
        .filter(|d| !d.to_string_lossy().contains("WindowsApps"))
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
}
pub fn tools() -> Vec<ToolInfo> {
    [Language::JavaScript, Language::Python, Language::Rust]
        .into_iter()
        .map(|l| ToolInfo {
            language: l.name(),
            program: l.programs()[0],
            available: l.programs().iter().any(|p| find_program(p).is_some()),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub program: String,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub truncated: bool,
}
pub const MAX_SOURCE: usize = 64 * 1024;
const MAX_OUTPUT: usize = 64 * 1024;
const RUN_LIMIT: Duration = Duration::from_secs(10);
const COMPILE_LIMIT: Duration = Duration::from_secs(60);

async fn execute(program: &Path, args: &[&str], dir: &Path, limit: Duration) -> Result<RunResult> {
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    let mut child = command
        .spawn()
        .map_err(|_| AppError::new("code_run_failed", "The local tool could not be started."))?;
    let mut stdout = child.stdout.take().expect("piped");
    let mut stderr = child.stderr.take().expect("piped");
    let read = |mut pipe: Box<dyn tokio::io::AsyncRead + Unpin + Send>| async move {
        let mut bytes = Vec::new();
        let mut chunk = vec![0u8; 8192];
        let mut truncated = false;
        loop {
            let n = pipe.read(&mut chunk).await.unwrap_or(0);
            if n == 0 {
                break;
            }
            let room = MAX_OUTPUT.saturating_sub(bytes.len());
            if n > room {
                truncated = true;
            }
            bytes.extend_from_slice(&chunk[..n.min(room)]);
        }
        (String::from_utf8_lossy(&bytes).into_owned(), truncated)
    };
    let run = async {
        let (out, err) = tokio::join!(
            read(Box::new(
                &mut stdout as &mut (dyn tokio::io::AsyncRead + Unpin + Send)
            )),
            read(Box::new(
                &mut stderr as &mut (dyn tokio::io::AsyncRead + Unpin + Send)
            ))
        );
        let status = child.wait().await.ok();
        (out, err, status)
    };
    match tokio::time::timeout(limit, run).await {
        Ok(((stdout, a), (stderr, b), status)) => Ok(RunResult {
            program: program
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            exit_code: status.and_then(|s| s.code()),
            stdout,
            stderr,
            timed_out: false,
            truncated: a || b,
        }),
        Err(_) => Ok(RunResult {
            program: program
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            exit_code: None,
            stdout: String::new(),
            stderr: format!("Stopped after {} seconds.", limit.as_secs()),
            timed_out: true,
            truncated: false,
        }),
    }
}

/// Runs one confirmed snippet with a local toolchain in a fresh temporary
/// folder. It is NOT sandboxed: it runs with the learner's own permissions,
/// which is why it needs the device permission plus a per-run confirmation.
pub async fn run(language: Language, source: &str) -> Result<RunResult> {
    if source.trim().is_empty() || source.len() > MAX_SOURCE {
        return Err(AppError::new(
            "validation",
            "Code to run must be between 1 byte and 64 KB.",
        ));
    }
    let program = language
        .programs()
        .iter()
        .find_map(|p| find_program(p))
        .ok_or_else(|| {
            AppError::new(
                "tool_missing",
                format!(
                    "{} is not installed on this computer, so this snippet cannot run.",
                    language.programs()[0]
                ),
            )
        })?;
    let dir = tempfile::Builder::new()
        .prefix("college-companion-run-")
        .tempdir()?;
    std::fs::write(dir.path().join(language.file()), source)?;
    let result = match language {
        Language::Rust => {
            let compiled = execute(
                &program,
                &["--edition", "2021", "-O", "-o", "main", "main.rs"],
                dir.path(),
                COMPILE_LIMIT,
            )
            .await?;
            if compiled.exit_code != Some(0) {
                compiled
            } else {
                let binary = dir
                    .path()
                    .join(if cfg!(windows) { "main.exe" } else { "main" });
                execute(&binary, &[], dir.path(), RUN_LIMIT).await?
            }
        }
        _ => execute(&program, &[language.file()], dir.path(), RUN_LIMIT).await?,
    };
    // The temporary folder (only what this run created) is removed on drop.
    drop(dir);
    Ok(result)
}

/// Markdown notes kept beside one learning session.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionNotes {
    #[schemars(range(min = 1, max = 1))]
    pub schema_version: u32,
    /// The session these notes belong to.
    pub id: Uuid,
    pub revision_id: Uuid,
    pub parent_revision_ids: Vec<Uuid>,
    pub writer_device_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub markdown: String,
}
pub const MAX_NOTES: usize = 200_000;
impl RevisionRecord for SessionNotes {
    fn id(&self) -> Uuid {
        self.id
    }
    fn revision(&self) -> Uuid {
        self.revision_id
    }
    fn parents(&self) -> &[Uuid] {
        &self.parent_revision_ids
    }
    fn validate(&self) -> Result<()> {
        crate::records::validate_version(self.schema_version)?;
        if self.markdown.len() > MAX_NOTES {
            return Err(AppError::new(
                "validation",
                "Keep session notes under 200,000 characters.",
            ));
        }
        Ok(())
    }
}
fn notes_path(session: Uuid) -> String {
    format!("sessions/notes/{session}.json")
}
pub fn load_notes(root: &Path, session: Uuid) -> Result<Option<SessionNotes>> {
    let path = safe_join(root, &notes_path(session))?;
    if !path.try_exists()? {
        return Ok(None);
    }
    let notes: SessionNotes = read_json(&path)?;
    notes.validate()?;
    if notes.id != session {
        return Err(AppError::new(
            "invalid_notes",
            "These notes belong to another session. The file is preserved.",
        ));
    }
    Ok(Some(notes))
}
pub fn save_notes(
    root: &Path,
    device: Uuid,
    session: Uuid,
    expected: Option<Uuid>,
    markdown: String,
) -> Result<SessionNotes> {
    crate::library::ensure_writable_class(root)?;
    // The session must exist in this class.
    if !safe_join(root, &format!("sessions/{session}.json"))?.try_exists()? {
        return Err(AppError::new(
            "unknown_session",
            "Save the session before adding notes.",
        ));
    }
    let now = Utc::now();
    let notes = match load_notes(root, session)? {
        Some(existing) => SessionNotes {
            revision_id: Uuid::new_v4(),
            parent_revision_ids: expected.into_iter().collect(),
            writer_device_id: device,
            updated_at: now,
            markdown,
            ..existing
        },
        None => SessionNotes {
            schema_version: 1,
            id: session,
            revision_id: Uuid::new_v4(),
            parent_revision_ids: expected.into_iter().collect(),
            writer_device_id: device,
            created_at: now,
            updated_at: now,
            markdown,
        },
    };
    std::fs::create_dir_all(safe_join(root, "sessions/notes")?)?;
    write_revision(root, &notes_path(session), &notes, expected)?;
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_and_limits() {
        assert_eq!(Language::parse("Python"), Some(Language::Python));
        assert_eq!(Language::parse("js"), Some(Language::JavaScript));
        assert_eq!(Language::parse("rs"), Some(Language::Rust));
        assert_eq!(Language::parse("bash"), None);
        assert_eq!(Language::parse("sh"), None);
        assert_eq!(tools().len(), 3);
    }
    #[tokio::test]
    async fn runs_only_bounded_snippets_and_reports_output() {
        let error = run(Language::Python, "   ").await.unwrap_err();
        assert_eq!(error.code, "validation");
        let error = run(Language::Python, &"x".repeat(MAX_SOURCE + 1))
            .await
            .unwrap_err();
        assert_eq!(error.code, "validation");
        if find_program("python3").is_some() || find_program("python").is_some() {
            let ok = run(Language::Python, "print(6 * 7)").await.unwrap();
            assert_eq!(ok.stdout.trim(), "42");
            assert_eq!(ok.exit_code, Some(0));
            let failed = run(Language::Python, "raise SystemExit(3)").await.unwrap();
            assert_eq!(failed.exit_code, Some(3));
        }
        if find_program("node").is_some() {
            let slow = execute(
                &find_program("node").unwrap(),
                &["-e", "setTimeout(()=>{}, 5000)"],
                &std::env::temp_dir(),
                Duration::from_millis(300),
            )
            .await
            .unwrap();
            assert!(slow.timed_out);
        }
    }
    #[test]
    fn notes_are_revision_checked_and_bounded() {
        let root = tempfile::tempdir().unwrap();
        let session = Uuid::new_v4();
        let device = Uuid::new_v4();
        assert_eq!(
            save_notes(root.path(), device, session, None, "x".into())
                .unwrap_err()
                .code,
            "unknown_session"
        );
        std::fs::create_dir_all(root.path().join("sessions")).unwrap();
        std::fs::write(root.path().join(format!("sessions/{session}.json")), "{}").unwrap();
        assert!(load_notes(root.path(), session).unwrap().is_none());
        let first = save_notes(
            root.path(),
            device,
            session,
            None,
            "# Impulse\n$J=\\Delta p$".into(),
        )
        .unwrap();
        let second = save_notes(
            root.path(),
            device,
            session,
            Some(first.revision_id),
            "Updated".into(),
        )
        .unwrap();
        assert_eq!(
            load_notes(root.path(), session).unwrap().unwrap().markdown,
            "Updated"
        );
        assert_eq!(second.created_at, first.created_at);
        // A stale editor cannot overwrite newer notes.
        assert_eq!(
            save_notes(
                root.path(),
                device,
                session,
                Some(first.revision_id),
                "Stale".into()
            )
            .unwrap_err()
            .code,
            "revision_conflict"
        );
        assert_eq!(
            save_notes(
                root.path(),
                device,
                session,
                Some(second.revision_id),
                "y".repeat(MAX_NOTES + 1)
            )
            .unwrap_err()
            .code,
            "validation"
        );
    }
}

#[cfg(test)]
mod settings_tests {
    use crate::library::records::{AppSettings, PluginSettings};

    #[test]
    fn plugin_settings_stay_compatible_with_older_settings_files() {
        // A settings file written before plugins existed still loads, all off.
        let old = serde_json::to_value(AppSettings::default()).unwrap();
        assert!(old.get("plugins").is_none());
        let parsed: AppSettings = serde_json::from_value(old).unwrap();
        assert!(parsed.plugins.is_default());
        // Turning one on writes only then, and reads back.
        let on = AppSettings {
            plugins: PluginSettings {
                session_notes: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let value = serde_json::to_value(&on).unwrap();
        assert_eq!(value["plugins"]["sessionNotes"], true);
        let back: AppSettings = serde_json::from_value(value).unwrap();
        assert!(back.plugins.session_notes && !back.plugins.coding_questions);
    }
}
