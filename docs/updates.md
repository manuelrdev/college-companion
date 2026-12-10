# Manual desktop app updates

Open **Settings → Check update**. The app reads the latest published stable release of `manuelrdev/college-companion`, compares versions, and shows release notes and package size. **Update & restart** downloads, verifies, replaces the previous app bundle, and restarts. Checking never installs automatically; there is no background polling.

The repository stays private. The native app uses GitHub CLI from a standard Homebrew installation on Mac or its normal Windows installation, with the existing GitHub sign-in; tokens do not pass through the webview or get copied into app configuration. If access is unavailable, sign in using `gh auth login` and retry. Requests are restricted to this repository's release API. Metadata and packages are bounded in size and time. Apple Silicon macOS and Windows x64 packages are published together.

The updater requires a valid package signature and a signed version matching the release metadata. It rejects missing assets, prereleases, downgrades, duplicate assets, oversized packages, invalid signatures, and incomplete downloads. A failed check/download leaves the current app installed. The Tauri updater stages replacement and preserves the old bundle if rollback is needed; on success temporary backups are removed. Updates wait for active AI work to finish and prevent new paid dispatch while installing.

The canonical app is `~/Applications/College Companion.app`. Libraries, profile/class/session files, Keychain credentials, usage records, and local settings live outside that app bundle and are preserved. Unsent chat drafts stay in the webview's existing store, using the same bundle identifier. The app does not scan unrelated directories and delete similarly named apps. Historical private GitHub releases remain recovery artifacts, not installed copies.

## Release workflow

1. Run `pnpm release:version patch` or `minor`, and edit `docs/release-notes.txt`.
2. Run frontend/native checks, commit, and push to main.
3. After validation succeeds on macOS and Windows, `.github/workflows/macos.yml` builds the Apple Silicon app and Windows x64 installer, signs both using the Actions secret, uploads both packages, their signatures, and a combined manifest to a draft release, then publishes the complete release as latest. Existing version tags are not overwritten.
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
