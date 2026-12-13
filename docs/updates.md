# Manual desktop app updates

Open **Settings → Check update**. The app reads the latest published stable release of `manuelrdev/college-companion`, compares versions, and shows release notes and package size. **Update & restart** downloads, verifies, replaces the previous app bundle, and restarts. Checking never installs automatically; there is no background polling.

The repository stays private. The native app uses GitHub CLI from a standard Homebrew installation on Mac or its normal Windows installation, with the existing GitHub sign-in; tokens do not pass through the webview or get copied into app configuration. If access is unavailable, sign in using `gh auth login` and retry. Requests are restricted to this repository's release API. Metadata and packages are bounded in size and time. Apple Silicon macOS and Windows x64 packages are published together.

The updater requires a valid package signature and a signed version matching the release metadata. It rejects missing assets, prereleases, downgrades, duplicate assets, oversized packages, invalid signatures, and incomplete downloads. A failed check/download leaves the current app installed. The Tauri updater stages replacement and preserves the old bundle if rollback is needed; on success temporary backups are removed. Updates wait for active AI work to finish and prevent new paid dispatch while installing.

The canonical app is `~/Applications/College Companion.app`. Libraries, profile/class/session files, Keychain credentials, usage records, and local settings live outside that app bundle and are preserved. Unsent chat drafts stay in the webview's existing store, using the same bundle identifier. The app does not scan unrelated directories and delete similarly named apps. Historical private GitHub releases remain recovery artifacts, not installed copies.

### Data safety during updates

Before **Update & restart** replaces anything, the app copies `settings.json`, `ai-settings.json`, `oauth-registration.json`, `device.json`, and `sync-configs/` into `pre-update-backup/` in its support folder (the previous snapshot is replaced only once the new one is complete). If that copy fails, nothing is installed. On every start, any of those files that is missing is restored from the snapshot; existing files are never overwritten. Local `settings.json` accepts and keeps fields added by newer versions, while still refusing a newer schema version.

On Windows the in-app updater runs the installer with `/UPDATE /R /CCPREVIOUS=…`, so NSIS keeps shortcuts, autostart, and app data. When setup retires an older registered installation, it first copies `%APPDATA%\dev.manuelr.college-companion` (except regenerable sync object caches) to a temporary folder, and if the old uninstaller removed `settings.json` it restores the missing files, then deletes the temporary copy.

## Release assets

Every release carries exactly: `College-Companion_aarch64.dmg` (first install on Mac), `College-Companion_aarch64.app.tar.gz` and `.sig` (Mac in-app updates), `College-Companion_x64-setup.exe` and `.sig` (Windows install and updates), and `latest.json`. `scripts/release-manifest.mjs` defines the list and `scripts/publish-release.mjs` refuses to publish if any is missing.

## Release workflow

1. Run `pnpm release:version patch` or `minor`, and edit `docs/release-notes.txt`.
2. Run frontend/native checks, commit, and push to main.
3. After validation succeeds on macOS and Windows, `.github/workflows/macos.yml` builds the Apple Silicon app and disk image (`--bundles app,dmg`) and the Windows x64 installer, signs the updater packages using the Actions secret, uploads both packages, their signatures, and a combined manifest to a draft release, then publishes the complete release as latest. Existing version tags are not overwritten.
4. Verify the workflow and release assets. Installed apps can then receive the update through Settings.

The private signing key is stored at `~/.tauri/college-companion.key` on the development Mac and in GitHub's encrypted `TAURI_SIGNING_PRIVATE_KEY` Actions secret. It must never be printed, committed, or included in a release. Preserve it for future releases. The verification public key is bundled in `tauri.conf.json`. This updater signature is separate from Apple Developer ID/notarization; current local/private builds retain ad-hoc Apple signatures.

For a local bootstrap build:

```sh
TAURI_SIGNING_PRIVATE_KEY="$HOME/.tauri/college-companion.key" TAURI_SIGNING_PRIVATE_KEY_PASSWORD='' pnpm tauri build --bundles app
# Quit the running app safely first.
pnpm app:install
```

The installer verifies the bundle, stages replacement in `~/Applications`, and removes only the known superseded bundles in this repository after replacement succeeds. It refuses to overwrite a running app. Open the canonical app and verify its version and existing class library.

Debug UI/CI packaging does not need the release signing secret:

```sh
pnpm tauri build --debug --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

Debug apps cannot install production updates. Update acceptance uses real signed release packages and the installed production app.

## Windows

Download the private release’s `College-Companion_x64-setup.exe`. It installs per-user in `%LOCALAPPDATA%\College Companion`. Settings → Check update selects only the Windows package and uses the same private GitHub CLI access and signature checks. The NSIS installer replaces that installation and restarts it, preserving learner data and DPAPI credentials outside the app directory. See [Windows setup](windows.md) for first installation, GitHub CLI sign-in, and Mac library transfer.

## Windows replacement

The Windows NSIS package uses a pinned Tauri 2.13.0 template with College Companion hooks. The optional maintenance/directory pages are replaced by one identity-checked preflight. It examines current-user/all-user uninstall registrations in both registry views and a bounded list of known program folders. Matching publisher and executable product metadata are required; registry command strings are never executed verbatim. NSIS uninstallers receive `/S /UPDATE` to preserve data, and MSI removal uses only a validated product GUID. Machine installations may require UAC consent. Program cleanup never recursively deletes user folders. Unregistered copies lose only their verified main executable.

The native updater supplies its previous executable as one URL-safe encoded argument, so a portable copy can retire itself without a disk scan. `/P /UPDATE /R` performs passive replacement and restart. Internal origin arguments are not forwarded into the restarted app. Installers and uninstallers refuse a running app rather than force-killing it; the in-app updater first uses the existing AI maintenance gate and exits. The installed app’s GitHub authentication and signature requirements are unchanged.

The Windows smoke test starts from the pinned signed v0.8.0 release in a custom location, adds a recognized portable copy and preservation sentinels, tests rejection of a foreign executable and a running app, upgrades to the new version, and exercises the native updater’s passive restart mode. It verifies one canonical executable and unchanged settings, device identity, credential bytes, and user files.
