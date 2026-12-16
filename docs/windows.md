# Windows

College Companion v0.7.2 adds a native Windows x64 installer for Intel/AMD PCs. ARM64 Windows may run this x64 build through Windows emulation; a native ARM64 package has not been validated. Use a supported Windows 11 installation with Microsoft Edge WebView2. The installer downloads Microsoft's free WebView2 runtime if it is missing.

## Install

1. Open the latest [release](https://github.com/manuelrdev/college-companion/releases/latest) and download `College-Companion_x64-setup.exe`.
2. Run the installer. It checks recognized older registrations and known portable app locations, uninstalls the verified old program, and installs one copy in `%LOCALAPPDATA%\College Companion`, with a Start menu shortcut. Finish or stop active replies and close any running copy first; setup does not kill the app. Existing all-user installations may require Windows administrator consent to uninstall. Learner data and credentials are preserved.
3. Choose **Sync from other computer** to bring an existing Mac library, or continue with a new learner profile. Connect your existing ChatGPT plan in Models & providers after setup. Sign-ins are device-specific and are not included in library transfers. Copilot additionally needs the Client ID of your own College Companion GitHub OAuth registration.

The package has the same cryptographic updater signature as the macOS release. It does not have a paid Microsoft Authenticode certificate, so Windows may identify the publisher as unknown. No certificate purchase, cloud billing, or credits were added.

## Update manually

Use **Settings → Check update → Update & restart**. No GitHub account or GitHub CLI is needed: the app reads the public release over HTTPS. Only the fixed College Companion release paths are reachable by the native updater, and every package must pass the built-in signature check.

Versions 0.10.0 and older checked through GitHub CLI. If one of those says GitHub CLI is needed, download and run the latest `College-Companion_x64-setup.exe` once from the release page; it updates in place and keeps your library, and later updates work from Settings.

No installer needs to be downloaded or run manually for normal updates. Once the signed GitHub release workflow finishes, Check update finds the new version and Update & restart handles the download, signature verification, replacement, and relaunch. Source commits are distributed only after validation and release publication.

The NSIS updater verifies the package and signed version before launching the installer in passive mode. Installation replaces the same app and restarts it. Learner files, history, credentials, and settings stay outside the installation directory. Older GitHub releases remain available for recovery. Installation cleanup checks app registrations and explicit program locations; it does not scan unrelated folders or delete similarly named applications. Unregistered copies outside known locations are retired when that copy initiates an update, using a native, identity-checked origin handoff. Learner libraries and files placed beside portable executables are retained.

## Bring your Mac library

Update both apps to **v0.8.0 or later** before starting.

1. Keep both computers on the same private Wi-Fi or wired network, with College Companion open. Allow local-network/private-network access if macOS or Windows asks. Finish any active AI reply before starting the copy.
2. On the Mac, open **Settings → Sync → Show setup code**. This explicitly enables local-network sync for the current library. The code includes the Mac's address and an expiring six-digit password.
3. On the Windows welcome page, choose **Sync from other computer**. Enter the **full code**, including its address, colon, and slash. A code looks like `192.168.1.20:54321/123456`.
4. Choose a local parent folder. Setup creates a new `College Companion` library inside it and refuses to replace an existing folder or profile.
5. Choose **Sync my library** and keep both apps open through copying, verification, search rebuilding, and pairing. Your imported profile and theme apply when the library opens.

This transfers the full saved library: profile/username and learning preferences, school/custom themes, semesters and archives, class materials and original documents, notes/transcripts, AI conversations, propositions/chains, and revision/deletion recovery records. Search indexes are rebuilt from the copied content; unsaved search queries and drafts are not library records. Provider credentials, device identities, local billing/usage ledgers, and machine-specific paths remain on each computer. Reconnect your existing provider plan on Windows. No cloud relay, paid storage, or inference request is used for setup.

Each setup code expires after five minutes and authorizes one computer. A proved transfer may continue for up to two hours. Use **Revoke setup code** to cancel its authorization. If a code cannot connect, show a new one, check local-network permission/firewall settings, and try another local interface under **Other network addresses** on the Mac. A failed or interrupted copy preserves the existing library and allows retry. Full-library transfers are limited to 64 GiB of expanded files, with adequate temporary disk space required on both computers.

After setup, trusted computers sync changes while both apps are open and reachable on the local network. You can also use **Sync now**. If automatic pairing fails after a successful copy, the app opens the copied library with a warning; finish pairing in Settings → Sync with a new same-library pairing code. See [the transfer protocol and validation](sync-setup.md).

If Windows already has a learner profile, keep it intact: use **Settings → Import / Export** to inspect a full-library `.ccbundle` exported from the Mac and **Open as a new library** in a separate local folder, then pair in Settings → Sync. The first-page setup flow is for an unconfigured computer.

For an optional catch-up bridge, configure the same existing shared folder on both computers. If using iCloud for Windows, select **Always keep on this device** for that bridge. Never use the same cloud-synchronized folder as both the working library and bridge. Verify sync with both of your computers before relying on it as a backup.

## Features and limits

The Windows app includes classes, semesters, archives, class deletion/recovery, AI chats, learning phases, chapters, rich math/code rendering, search, source memory, the knowledge graph, themes, portable bundles, and paired/folder sync.

Text, PPTX, and searchable PDF text extraction run locally. PDFs include page citations and Windows PDF previews. PDFs up to 64 MB and 1,000 pages are accepted for Windows extraction. Scanned PDFs, images, audio, and video retain their originals but need a UTF-8 transcript or Add transcript; Apple's OCR, video-frame extraction, and Speech implementation remain macOS-specific. No paid cloud transcription/OCR fallback exists.

Windows stores provider and pairing secrets encrypted with the current user's Windows Data Protection API (DPAPI), in `%LOCALAPPDATA%\dev.manuelr.college-companion\credentials`. Settings are in `%APPDATA%\dev.manuelr.college-companion`; learner files stay in the chosen library folder. Do not copy credential files between computers; reconnect instead.

All production inference keeps the existing plan-only restrictions: no API keys or Google Cloud inference, no automatic credit purchases, no separately billed fallback, and no Copilot requests unless included quota is verifiable and paid overages are disabled. Gemini opens its own website for existing Google plan usage.

## Validation

The desktop workflow validates on actual macOS and Windows runners. Windows tests cover library creation, revision-safe saves, migration, bundle transfer, sync/recovery, billing guards, long-token DPAPI round trips/tamper rejection, and local PDF extraction/preview. A release smoke test installs the production Windows package, opens its native window, verifies the rendered interface and native backend connection, closes it, reinstalls over the same location, checks settings preservation, and opens it again. Live provider sign-in and real two-computer sync still require acceptance on the owner's Windows PC.
