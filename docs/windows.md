# Windows

College Companion v0.7.2 adds a native Windows x64 installer for Intel/AMD PCs. ARM64 Windows may run this x64 build through Windows emulation; a native ARM64 package has not been validated. Use a supported Windows 11 installation with Microsoft Edge WebView2. The installer downloads Microsoft's free WebView2 runtime if it is missing.

## Install

1. Sign in to GitHub with the account that can access `manuelrdev/college-companion`.
2. Open the latest private [release](https://github.com/manuelrdev/college-companion/releases/latest) and download `College-Companion_x64-setup.exe`.
3. Run the installer. It installs for your user in `%LOCALAPPDATA%\College Companion`, with a Start menu shortcut, and replaces the existing app at the same location on future installs.
4. Choose a local learner-library folder during setup. Connect your existing ChatGPT plan in Models & providers. Sign-ins are device-specific and are not included in library transfers. Copilot additionally needs the Client ID of your own College Companion GitHub OAuth registration.

The package has the same cryptographic updater signature as the macOS release. It does not have a paid Microsoft Authenticode certificate, so Windows may identify the publisher as unknown. No certificate purchase, cloud billing, or credits were added.

## Update manually

Install the free [GitHub CLI](https://cli.github.com/) in its normal location and run `gh auth login` for the account with repository access. Then use **Settings → Check update → Update & restart**. GitHub credentials remain inside GitHub CLI/Windows secure storage and never enter the webview. Only the fixed College Companion release paths are accessible to the native updater.

The NSIS updater verifies the package and signed version before launching the installer. Installation replaces the same app and restarts it. Learner files, history, credentials, and settings stay outside the installation directory. Older GitHub releases remain available for recovery.

## Bring your Mac library

On the Mac, use Settings → Import / Export to export a full-library `.ccbundle`. Copy the bundle to Windows, inspect it in the same settings page, and choose **Open as a new library** in a local folder. This preserves semesters, classes, sessions, materials, themes, and source links. Credentials and local caches remain device-specific. Reconnect providers on Windows.

For ongoing sync, configure the same bridge on both computers, or enable LAN and pair the trusted computers using the expiring six-digit code. Sync is off initially. If using iCloud for Windows, choose the actual downloaded iCloud Drive bridge folder and select **Always keep on this device**. Never use the same cloud-synchronized folder as both the working library and sync bridge. Cross-device sync should be verified with both computers present before relying on it as a backup.

## Features and limits

The Windows app includes classes, semesters, archives, class deletion/recovery, AI chats, learning phases, chapters, rich math/code rendering, search, source memory, the knowledge graph, themes, portable bundles, and paired/folder sync.

Text, PPTX, and searchable PDF text extraction run locally. PDFs include page citations and Windows PDF previews. PDFs up to 64 MB and 1,000 pages are accepted for Windows extraction. Scanned PDFs, images, audio, and video retain their originals but need a UTF-8 transcript or Add transcript; Apple's OCR, video-frame extraction, and Speech implementation remain macOS-specific. No paid cloud transcription/OCR fallback exists.

Windows stores provider and pairing secrets encrypted with the current user's Windows Data Protection API (DPAPI), in `%LOCALAPPDATA%\dev.manuelr.college-companion\credentials`. Settings are in `%APPDATA%\dev.manuelr.college-companion`; learner files stay in the chosen library folder. Do not copy credential files between computers; reconnect instead.

All production inference keeps the existing plan-only restrictions: no API keys or Google Cloud inference, no automatic credit purchases, no separately billed fallback, and no Copilot requests unless included quota is verifiable and paid overages are disabled. Gemini opens its own website for existing Google plan usage.

## Validation

The desktop workflow validates on actual macOS and Windows runners. Windows tests cover library creation, revision-safe saves, migration, bundle transfer, sync/recovery, billing guards, long-token DPAPI round trips/tamper rejection, and local PDF extraction/preview. A release smoke test installs the production Windows package, opens its native window, verifies the rendered interface and native backend connection, closes it, reinstalls over the same location, checks settings preservation, and opens it again. Live provider sign-in and real two-computer sync still require acceptance on the owner's Windows PC.
