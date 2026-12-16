use crate::{
    ai,
    error::{AppError, Result},
};
use chrono::Utc;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{ipc::Channel, AppHandle};
use tauri_plugin_updater::{Update, UpdaterExt};

const REPO: &str = "manuelrdev/college-companion";
const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

#[derive(Default)]
pub struct UpdateState {
    busy: AtomicBool,
    pending: Mutex<Option<Pending>>,
}
#[derive(Clone)]
struct Pending {
    update: Update,
    asset: Asset,
}
struct Busy<'a>(&'a AtomicBool);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}
impl UpdateState {
    fn claim(&self) -> Result<Busy<'_>> {
        self.busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| error("update_busy", "An update operation is already running."))?;
        Ok(Busy(&self.busy))
    }
}
struct Maintenance(ai::SharedAi);
impl Drop for Maintenance {
    fn drop(&mut self) {
        if let Ok(mut service) = ai::lock(&self.0) {
            service.end_maintenance();
        }
    }
}
#[derive(Debug, Clone, Deserialize)]
struct Asset {
    id: u64,
    name: String,
    size: u64,
}
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    published_at: Option<String>,
    assets: Vec<Asset>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    version: String,
    notes: String,
    published_at: Option<String>,
    bytes: u64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    current_version: String,
    checked_at: String,
    available: Option<AvailableUpdate>,
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    stage: &'static str,
    downloaded: u64,
    total: u64,
}

fn error(code: &str, message: &str) -> AppError {
    AppError::new(code, message)
}
fn unavailable() -> AppError {
    error(
        "update_unavailable",
        "Could not reach GitHub to check for updates. Check your internet connection, then try again.",
    )
}
fn invalid() -> AppError {
    error(
        "invalid_release",
        "The GitHub release is incomplete or invalid. Your current app has not been changed.",
    )
}

const API: &str = "https://api.github.com";

/// Release requests go only to GitHub over HTTPS. The repository is public, so
/// no account, token, or GitHub CLI is involved; package signatures are still
/// verified against the public key built into the app before anything installs.
fn allowed_host(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some_and(|host| {
            host == "api.github.com"
                || host == "github.com"
                || host.ends_with(".githubusercontent.com")
        })
}
fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("College-Companion/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 5 || !allowed_host(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| unavailable())
}
// Only fixed API paths in this repository reach this helper.
async fn github(
    path: &str,
    maximum: u64,
    progress: Option<(&Channel<Progress>, u64)>,
) -> Result<Vec<u8>> {
    // Boxed so the command future stays small on the 1 MB Windows UI-thread
    // stack (an oversized update future previously closed the app).
    Box::pin(github_inner(path, maximum, progress)).await
}
async fn github_inner(
    path: &str,
    maximum: u64,
    progress: Option<(&Channel<Progress>, u64)>,
) -> Result<Vec<u8>> {
    let accept = if path.starts_with(&format!("repos/{REPO}/releases/assets/")) {
        "application/octet-stream"
    } else {
        "application/vnd.github+json"
    };
    let operation = async {
        let mut response = client()?
            .get(format!("{API}/{path}"))
            .header(reqwest::header::ACCEPT, accept)
            .header("X-GitHub-Api-Version", "2022-11-28")
            .send()
            .await
            .map_err(|_| unavailable())?;
        if !allowed_host(response.url()) {
            return Err(unavailable());
        }
        let status = response.status();
        if status == reqwest::StatusCode::FORBIDDEN
            || status == reqwest::StatusCode::TOO_MANY_REQUESTS
        {
            return Err(error(
                "update_rate_limited",
                "GitHub is limiting update checks from this network right now. Your app is unchanged; try again in about an hour.",
            ));
        }
        if !status.is_success() {
            return Err(unavailable());
        }
        if response.content_length().is_some_and(|n| n > maximum) {
            return Err(invalid());
        }
        let mut bytes = Vec::new();
        let mut last_progress = Instant::now();
        while let Some(chunk) = response.chunk().await.map_err(|_| unavailable())? {
            if bytes.len() as u64 + chunk.len() as u64 > maximum {
                return Err(invalid());
            }
            bytes.extend_from_slice(&chunk);
            if let Some((channel, total)) = progress {
                if last_progress.elapsed() < Duration::from_millis(100)
                    && bytes.len() as u64 != total
                {
                    continue;
                }
                let _ = channel.send(Progress {
                    stage: "downloading",
                    downloaded: bytes.len() as u64,
                    total,
                });
                last_progress = Instant::now();
            }
        }
        Ok(bytes)
    };
    tokio::time::timeout(
        Duration::from_secs(if progress.is_some() { 300 } else { 30 }),
        operation,
    )
    .await
    .map_err(|_| {
        error(
            "update_timeout",
            "The GitHub update request timed out. Your current app is unchanged; try again.",
        )
    })?
}
fn platform_asset() -> Result<String> {
    asset_for(std::env::consts::OS, std::env::consts::ARCH)
}
fn asset_for(os: &str, arch: &str) -> Result<String> {
    match (os, arch) {
        ("macos", "aarch64" | "x86_64") => Ok(format!("College-Companion_{arch}.app.tar.gz")),
        ("windows", "x86_64") => Ok("College-Companion_x64-setup.exe".into()),
        _ => Err(error(
            "unsupported_platform",
            "No update package is available for this operating system and architecture.",
        )),
    }
}
fn select_release(
    release: &Release,
    current: &Version,
    name: &str,
) -> Result<Option<(Version, Asset, Asset)>> {
    let version = Version::parse(release.tag_name.strip_prefix('v').ok_or_else(invalid)?)
        .map_err(|_| invalid())?;
    if release.draft || release.prerelease || !version.pre.is_empty() {
        return Err(invalid());
    }
    if version <= *current {
        return Ok(None);
    }
    let find = |name: &str| -> Result<Asset> {
        let matching: Vec<_> = release.assets.iter().filter(|a| a.name == name).collect();
        if matching.len() != 1 || matching[0].id == 0 {
            return Err(invalid());
        }
        Ok(matching[0].clone())
    };
    let asset = find(name)?;
    let signature = find(&format!("{name}.sig"))?;
    if asset.size == 0 || asset.size > MAX_PACKAGE || signature.size == 0 || signature.size > 16_384
    {
        return Err(invalid());
    }
    Ok(Some((version, asset, signature)))
}
fn packaged_app() -> Result<PathBuf> {
    let executable = std::env::current_exe()?;
    if cfg!(debug_assertions) {
        return Err(error("update_development", "Check update is available in the installed app. Development builds are updated from source."));
    }
    #[cfg(target_os = "windows")]
    {
        if executable
            .file_name()
            .is_some_and(|n| n == "college-companion.exe")
        {
            Ok(executable)
        } else {
            Err(invalid())
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let bundle = executable
            .parent()
            .and_then(std::path::Path::parent)
            .and_then(std::path::Path::parent)
            .ok_or_else(invalid)?;
        if bundle.extension().is_none_or(|e| e != "app") {
            return Err(error("update_development", "Check update is available in the installed app. Development builds are updated from source."));
        }
        Ok(bundle.to_owned())
    }
}

#[cfg(any(test, target_os = "windows"))]
fn installer_origin_argument(path: &std::path::Path) -> Result<String> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let path = path.to_str().ok_or_else(invalid)?;
    // One URL-safe value, with no shell metacharacters or whitespace. The
    // installer verifies the executable's identity before removing a copy.
    Ok(format!(
        "/CCPREVIOUS={}",
        URL_SAFE_NO_PAD.encode(path.as_bytes())
    ))
}

/// NSIS arguments for an in-app update: always update mode, relaunch, and the
/// verified location of the copy being replaced.
#[cfg(any(test, target_os = "windows"))]
fn windows_installer_args(previous: &std::path::Path) -> Result<Vec<String>> {
    Ok(vec![
        "/UPDATE".to_string(),
        "/R".to_string(),
        installer_origin_argument(previous)?,
    ])
}

pub async fn check(app: &AppHandle, state: &UpdateState) -> Result<CheckResult> {
    let _busy = state.claim()?;
    packaged_app()?;
    *state.pending.lock().map_err(|_| unavailable())? = None;
    let current_version = app.package_info().version.to_string();
    let bytes = github(
        &format!("repos/{REPO}/releases/latest"),
        2 * 1024 * 1024,
        None,
    )
    .await?;
    let release: Release = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    let selected = select_release(&release, &app.package_info().version, &platform_asset()?)?;
    let available = if let Some((version, asset, signature_asset)) = selected {
        let signature = github(
            &format!("repos/{REPO}/releases/assets/{}", signature_asset.id),
            16_384,
            None,
        )
        .await?;
        let signature = String::from_utf8(signature).map_err(|_| invalid())?;
        let notes: String = release
            .body
            .unwrap_or_default()
            .chars()
            .take(12_000)
            .collect();
        let info = AvailableUpdate {
            version: version.to_string(),
            notes: notes.clone(),
            published_at: release.published_at.clone(),
            bytes: asset.size,
        };
        let manifest = serde_json::json!({"version":version.to_string(), "notes":notes, "pub_date":release.published_at,
            "url":format!("https://api.github.com/repos/{REPO}/releases/assets/{}",asset.id), "signature":signature.trim()});
        // restore_update always enforces a cryptographically signed version as well
        // as a package signature. GitHub metadata alone cannot authorize code.
        let builder = app.updater_builder().restart_after_install(true);
        #[cfg(target_os = "windows")]
        // Supply /R ourselves so internal installer arguments are placed before
        // any /ARGS forwarding. They must never become persistent app arguments.
        // /UPDATE keeps NSIS in update mode: shortcuts, autostart and app data stay.
        let builder = builder
            .restart_after_install(false)
            .installer_args(windows_installer_args(&packaged_app()?)?);
        let update = builder
            .build()
            .map_err(|_| invalid())?
            .restore_update(manifest)
            .map_err(|_| invalid())?
            .ok_or_else(invalid)?;
        *state.pending.lock().map_err(|_| unavailable())? = Some(Pending { update, asset });
        Some(info)
    } else {
        None
    };
    Ok(CheckResult {
        current_version,
        checked_at: Utc::now().to_rfc3339(),
        available,
    })
}
pub async fn install(
    app: AppHandle,
    state: &UpdateState,
    ai_service: ai::SharedAi,
    version: String,
    channel: Channel<Progress>,
) -> Result<()> {
    let _busy = state.claim()?;
    packaged_app()?;
    let pending = state
        .pending
        .lock()
        .map_err(|_| unavailable())?
        .clone()
        .ok_or_else(|| error("check_required", "Click Check update before installing."))?;
    if pending.update.version != version {
        return Err(error(
            "update_changed",
            "The selected update changed. Check for updates again.",
        ));
    }
    let support = {
        let mut service = ai::lock(&ai_service)?;
        service.begin_maintenance()?;
        service.support().to_owned()
    };
    let _maintenance = Maintenance(ai_service);
    let _ = channel.send(Progress {
        stage: "downloading",
        downloaded: 0,
        total: pending.asset.size,
    });
    let bytes = github(
        &format!("repos/{REPO}/releases/assets/{}", pending.asset.id),
        MAX_PACKAGE,
        Some((&channel, pending.asset.size)),
    )
    .await?;
    if bytes.len() as u64 != pending.asset.size {
        return Err(invalid());
    }
    let _ = channel.send(Progress {
        stage: "verifying",
        downloaded: bytes.len() as u64,
        total: pending.asset.size,
    });
    pending.update.verify(&bytes).map_err(|_| error("update_signature", "The update signature could not be verified. Nothing was installed. Check for updates again."))?;
    // Snapshot local pointers before anything is replaced. If this fails, nothing is installed.
    let current = app.package_info().version.to_string();
    tauri::async_runtime::spawn_blocking(move || crate::backup::snapshot(&support, &current))
        .await
        .map_err(|_| unavailable())?
        .map_err(|_| error("update_backup", "Local settings could not be backed up, so the update was not installed. Check free disk space and try again."))?;
    let _ = channel.send(Progress {
        stage: "installing",
        downloaded: bytes.len() as u64,
        total: pending.asset.size,
    });
    tauri::async_runtime::spawn_blocking(move || pending.update.install(bytes))
        .await.map_err(|_| unavailable())?.map_err(|_| error("update_install", "The update could not replace the app. Close other copies and retry from a writable app installation folder. Your library and settings are preserved."))?;
    let _ = channel.send(Progress {
        stage: "restarting",
        downloaded: 0,
        total: 0,
    });
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_only_the_matching_platform_installer() {
        assert_eq!(
            asset_for("windows", "x86_64").unwrap(),
            "College-Companion_x64-setup.exe"
        );
        assert_eq!(
            asset_for("macos", "aarch64").unwrap(),
            "College-Companion_aarch64.app.tar.gz"
        );
        assert!(asset_for("windows", "aarch64").is_err());
        assert!(asset_for("linux", "x86_64").is_err());
        let mut release = release();
        release.assets = vec![
            Asset {
                id: 3,
                name: "College-Companion_x64-setup.exe".into(),
                size: 1000,
            },
            Asset {
                id: 4,
                name: "College-Companion_x64-setup.exe.sig".into(),
                size: 400,
            },
        ];
        assert!(select_release(
            &release,
            &Version::parse("0.3.0").unwrap(),
            &asset_for("windows", "x86_64").unwrap()
        )
        .unwrap()
        .is_some());
        assert!(select_release(
            &release,
            &Version::parse("0.3.0").unwrap(),
            &asset_for("macos", "aarch64").unwrap()
        )
        .is_err());
    }
    #[test]
    fn shipped_configuration_enables_signed_restore_with_a_real_endpoint() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let updater: tauri_plugin_updater::Config =
            serde_json::from_value(config["plugins"]["updater"].clone()).unwrap();
        assert!(updater.require_signed_version);
        assert!(!updater.pubkey.is_empty());
        assert!(
            !updater.endpoints.is_empty(),
            "The updater builder rejects empty endpoints even for restore_update"
        );
        assert!(updater
            .endpoints
            .iter()
            .all(|url| url.scheme() == "https" && url.host_str() == Some("github.com")));
    }
    fn release() -> Release {
        serde_json::from_value(serde_json::json!({"tag_name":"v0.3.1","draft":false,"prerelease":false,"body":"Release","published_at":"2026-12-06T06:00:00Z","assets":[{"id":1,"name":"College-Companion_aarch64.app.tar.gz","size":1000},{"id":2,"name":"College-Companion_aarch64.app.tar.gz.sig","size":400}]})).unwrap()
    }
    #[test]
    fn only_accepts_new_complete_stable_releases_for_this_architecture() {
        let current = Version::parse("0.3.0").unwrap();
        let name = "College-Companion_aarch64.app.tar.gz";
        assert!(select_release(&release(), &current, name)
            .unwrap()
            .is_some());
        assert!(
            select_release(&release(), &Version::parse("0.3.1").unwrap(), name)
                .unwrap()
                .is_none()
        );
        assert!(
            select_release(&release(), &Version::parse("0.4.0").unwrap(), name)
                .unwrap()
                .is_none()
        );
        assert!(
            select_release(&release(), &current, "College-Companion_x86_64.app.tar.gz").is_err()
        );
        let mut invalid = release();
        invalid.prerelease = true;
        assert!(select_release(&invalid, &current, name).is_err());
        let mut invalid = release();
        invalid.assets.pop();
        assert!(select_release(&invalid, &current, name).is_err());
        let mut invalid = release();
        invalid.assets[0].size = MAX_PACKAGE + 1;
        assert!(select_release(&invalid, &current, name).is_err());
        let mut invalid = release();
        invalid.assets.push(invalid.assets[0].clone());
        assert!(select_release(&invalid, &current, name).is_err());
    }
    #[test]
    fn windows_updates_always_run_the_installer_in_update_mode() {
        let args = windows_installer_args(std::path::Path::new(
            r"C:\Users\L\AppData\Local\College Companion\college-companion.exe",
        ))
        .unwrap();
        assert_eq!(&args[..2], ["/UPDATE", "/R"]);
        assert!(args[2].starts_with("/CCPREVIOUS="));
        assert_eq!(args.len(), 3);
    }
    #[test]
    fn update_futures_stay_small_enough_for_the_windows_ui_thread() {
        // Tauri builds command futures on the calling (UI) thread before boxing
        // them. Windows gives that thread 1 MB, so large futures crash the app.
        let request = github(
            "repos/manuelrdev/college-companion/releases/latest",
            1,
            None,
        );
        assert!(
            std::mem::size_of_val(&request) < 8 * 1024,
            "github() future is {} bytes",
            std::mem::size_of_val(&request)
        );
    }
    #[test]
    fn release_requests_only_reach_github_over_https() {
        let ok = |u: &str| allowed_host(&reqwest::Url::parse(u).unwrap());
        assert!(ok(
            "https://api.github.com/repos/manuelrdev/college-companion/releases/latest"
        ));
        assert!(ok(
            "https://objects.githubusercontent.com/github-production-release-asset/1"
        ));
        assert!(ok("https://release-assets.githubusercontent.com/x"));
        assert!(!ok("http://api.github.com/repos"));
        assert!(!ok("https://githubusercontent.com.evil.example/x"));
        assert!(!ok("https://evil.example/api.github.com"));
    }
    #[test]
    fn update_operation_unlocks_after_failure() {
        let state = UpdateState::default();
        let busy = state.claim().unwrap();
        assert!(state.claim().is_err());
        drop(busy);
        assert!(state.claim().is_ok());
    }
}
#[test]
fn installer_origin_is_one_shell_safe_argument_and_preserves_unicode_paths() {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let path = std::path::Path::new(r"C:\Users\College & Name\Ω\college-companion.exe");
    let argument = installer_origin_argument(path).unwrap();
    let encoded = argument.strip_prefix("/CCPREVIOUS=").unwrap();
    assert!(encoded
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
    assert_eq!(
        String::from_utf8(URL_SAFE_NO_PAD.decode(encoded).unwrap()).unwrap(),
        path.to_str().unwrap()
    );
}
