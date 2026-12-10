# College Companion

A local-first AI learning companion for college students and self-learners.

**Platforms: macOS (Apple Silicon) and Windows x64.** Native desktop builds share domain logic and portable learner files. iOS remains a later milestone. See [Windows installation and transfer instructions](docs/windows.md).

The planned app combines a Measure → Plan → Teach → Practice tutoring loop, a constellation of propositions and reasoning chains, source-linked course memory, and four strictly routed AI model tiers.

## Downloads

<p>
  <a href="#macos-version"><kbd>🍎 macOS version</kbd></a>
  &nbsp;
  <a href="#windows-version"><kbd>🪟 Windows version</kbd></a>
</p>

**Sign in to GitHub before downloading.** This repository is private. Open this README in a browser signed into an account with repository access; otherwise GitHub shows **404** for the downloads. The links below always point to the latest published release.

### macOS version

**Apple Silicon · `.app.tar.gz` archive**

**[⬇ Download the macOS app](https://github.com/manuelrdev/college-companion/releases/latest/download/College-Companion_aarch64.app.tar.gz)**

- First installation: extract the archive and move **College Companion.app** to `~/Applications`.
- Already installed: use **Settings → Check update → Update & restart** to replace the existing app in place.
- This package is for Apple Silicon Macs. A native Intel Mac package is not included.

### Windows version

**Windows x64 · Intel / AMD · `.exe` installer**

**[⬇ Download the Windows x64 installer](https://github.com/manuelrdev/college-companion/releases/latest/download/College-Companion_x64-setup.exe)**

- Run the installer once. It checks recognized older installations, retires their program files, and installs one copy in `%LOCALAPPDATA%\College Companion`, preserving learner data. After that, use **Settings → Check update → Update & restart**; no manual installer is needed.
- Connect your existing AI plan in **Models & providers**. Provider sign-ins stay on each computer.
- On the welcome page, choose **Sync from other computer**. On your Mac, open **Settings → Sync → Show setup code**, then enter that code on Windows. See the [setup and transfer guide](docs/windows.md).
- Text, PPTX, and searchable PDFs are extracted locally. Scans, images, audio, and video need an imported or edited transcript on Windows.

See [all releases](https://github.com/manuelrdev/college-companion/releases) for version history and recovery downloads, and [update instructions](docs/updates.md) for private GitHub CLI sign-in.

## Current status

**v0.8.1 adds automatic Windows installation cleanup and keeps setup-code transfer from your Mac to a new Windows computer.** The welcome page can copy your full library, profile, and themes directly over your private network, rebuild search, and pair both computers for future sync. Semester and Self-Study workspaces, read-only archives, portable bundles, an optional folder catch-up bridge, chapters, source-linked course memory, the knowledge graph, and AI chats remain available on both platforms.

Rust owns filesystem access, source provenance, conflict recovery, credentials, routing, and inference billing guards. Originals remain in the learner's vault; local SQLite indexes can be rebuilt. Sync starts off until the owner enables it. A detected iCloud Drive folder is the suggested bridge, with folder overrides for existing shared storage. See [the combined upgrade and its limits](docs/upgrade-0.6.md).

This personal build uses **plan-only mode** at the owner's request. Start with **Models & providers → Connect ChatGPT** or **Connect GitHub Copilot**, then save Strong, Cheap, Vision, and Coding assignments. API-key and Google Cloud connections are blocked because they use separate billing. **Open Gemini** opens Google's own app for Google plan usage. See [authorization and billing policy](docs/provider-authorization.md), [AI chat validation](docs/ai-chats.md), and [development instructions](docs/development.md).

## Design documents

- [Architecture and exact proposed repository layout](docs/architecture.md)
- [Model catalog and implemented routing](docs/model-routing.md)
- [Vault structure and record schemas](docs/vault-schema.md)
- [macOS milestones, dependencies, and stability gates](docs/roadmap.md)
- [Original project brief](docs/project-brief.md) — preserved as supplied. The macOS-first sequence and Google Gemini choice above supersede its platform order and Grok references.

## Storage boundaries

GitHub stores application source, designs, and synthetic test fixtures. Learner profiles, real class materials, conversations, API credentials, and local search indexes belong outside this repository.

The chosen vault folder contains portable Markdown/JSON and course files. Credentials stay in macOS Keychain or per-user Windows DPAPI storage; machine settings stay in the local application support directory; rebuildable indexes stay in the local cache directory. Cloud AI requests require a connected provider and send the selected context to that provider. Local-first storage does not imply offline AI inference.

## Development approach

The owner requested the remaining milestones in one combined release. The native and frontend suites cover billing restrictions, migration, portability, sync recovery, provenance, routing, and rendering. The Windows package now validates on a Windows runner, including install, native-window startup, replacement, and restart. iOS binaries are not part of this release.

## App updates

The production app lives at `~/Applications/College Companion.app`. Open **Settings → Check update** to check the private GitHub repository, review the release, and choose **Update & restart**. Signed packages replace the installed app in place and remove the superseded bundle; learner files, settings, and provider keys are preserved. GitHub CLI must remain signed in on each computer for private release access. Windows installs in `%LOCALAPPDATA%\College Companion` and updates in place through the same Settings button. No token is embedded in the app.

Every distributed code update has a new app version and a signed GitHub Release. See [release and installation instructions](docs/updates.md). Source commits become available in the app after the release workflow completes.
