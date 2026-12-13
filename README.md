<p align="center">
  <img src="assets/branding/college-companion.svg" width="72" alt="" />
</p>

<h1 align="center">College Companion</h1>

<p align="center">
  <strong>A local-first AI tutor that teaches the way learning science says you learn.</strong><br />
  macOS (Apple Silicon) · Windows x64 · your files stay on your computers
</p>

<p align="center">
  <a href="https://github.com/manuelrdev/college-companion/releases/latest/download/College-Companion_aarch64.dmg"><img alt="Download for macOS (.dmg)" src="https://img.shields.io/badge/Download-macOS%20.dmg-b4a1dc?style=for-the-badge&logo=apple&logoColor=white" /></a>
  &nbsp;
  <a href="https://github.com/manuelrdev/college-companion/releases/latest/download/College-Companion_x64-setup.exe"><img alt="Download for Windows (.exe)" src="https://img.shields.io/badge/Download-Windows%20.exe-7fb8a4?style=for-the-badge&logo=windows&logoColor=white" /></a>
</p>

<p align="center">
  <img src="docs/images/workspace.svg" alt="The College Companion study workspace: a Practice-phase problem, the review queue, and a resume banner from the Home PC" width="920" />
  <br /><sub>Workspace illustration</sub>
</p>

## Why College Companion

College Companion is inspired by **The Learning Harness**: instead of a chat box that answers whatever you type, every class runs through a fixed loop of **Measure → Plan → Teach → Practice**. The tutor tests what you already know, plans spaced and mixed review, teaches with examples and diagrams, then makes you try problems before it shows answers.

Everything you study lives in a folder you choose: classes, chapters, source files, saved ideas, and conversations as plain Markdown and JSON. Search indexes can be rebuilt. AI providers only see the context you send in a chat.

<p align="center">
  <img src="docs/images/learning-loop.svg" alt="Measure, Plan, Teach, Practice loop with an FSRS review queue, and a MacBook and Windows PC kept in sync over Wi-Fi or a shared cloud folder" width="920" />
</p>

## Download

**Sign in to GitHub before downloading.** This repository is private, so GitHub shows **404** unless your browser is signed in to an account with access. The buttons above always point to the latest release.

### macOS (Apple Silicon)

1. Download **College-Companion_aarch64.dmg** and open it.
2. Drag **College Companion** to **Applications**. (For a single-user install like `pnpm app:install` creates, use `~/Applications` instead.)
3. Later versions: **Settings → Check update → Update & restart**. In-app updates use the signed `College-Companion_aarch64.app.tar.gz` package from the same release.

There is no native Intel Mac package.

### Windows x64

1. Download **College-Companion_x64-setup.exe** and run it once.
2. It installs one copy in `%LOCALAPPDATA%\College Companion`, retires recognized older installs, and keeps your learner data and credentials.
3. Later versions: **Settings → Check update → Update & restart**.

Text, PPTX, and searchable PDFs are extracted locally on Windows. Scans, images, audio, and video need an imported or edited transcript there. See the [Windows guide](docs/windows.md).

### Updates never reset your data

Before an in-app update installs, the app copies its local settings, AI settings, OAuth registration, device identity, and sync configuration into `pre-update-backup/` in its support folder. If any of those are missing on the next start, they are restored automatically, so an update cannot send you back to onboarding. On Windows the installer always runs in update mode, and if an older uninstaller removes your settings, they are put back. Your library folder, Keychain or DPAPI secrets, and usage history are never touched by version cleanup.

## MacBook at school, Windows PC at home

Your library is a working copy on each computer. Changes move between them two ways:

- **Same Wi-Fi:** the computers pair and exchange verified revisions directly.
- **Apart:** each computer drops verified snapshot batches into a shared **College Companion Sync** folder. The app finds iCloud Drive, OneDrive, Google Drive, or Dropbox (in that order) and prefers whichever already has the folder, so both computers meet in the same place.

**Set it up once**

1. On the Mac: **Settings → Sync**, turn sync on, and choose **Use … folder** (or any shared folder).
2. On the PC: on the welcome page choose **Sync from other computer**. On the Mac open **Settings → Sync → Show setup code** and type it on the PC. Your library, profile, and themes copy over and both computers are paired.
3. On the PC, pick the same cloud folder in **Settings → Sync**. Both computers need that provider's desktop app; if the Mac suggested iCloud and the PC has only OneDrive, choose the OneDrive folder on the Mac too.

**Start where you stopped.** Each computer records the class, session, chapter, learning phase, and tab you were in. When you open the app on the other computer and its place is newer, a banner offers **Resume where you stopped on Home PC** and opens exactly that spot. Each computer writes its own small file under `resume/`, so this never causes sync conflicts.

Keep the working library itself outside cloud folders; the cloud folder is only the bridge. Provider sign-ins and secrets stay on each computer. Details: [sync setup](docs/sync-setup.md).

## Learning science built in

| Phase | What the tutor does | Evidence |
| --- | --- | --- |
| Measure | Pre-test with retrieval questions, a confidence rating for each, and no answers before your attempt | Roediger & Karpicke 2006; Kornell et al. 2009 |
| Plan | Review at about 1, 3, 7, and 14 days, mixing chapters | Dunlosky et al. 2013; Rohrer & Taylor 2007 |
| Teach | A worked example plus a Mermaid diagram or table, then a why/how question you answer in your own words | Chi et al. 1994; Dunlosky et al. 2013 |
| Practice | Interleaved transfer problems; you attempt first, then get feedback | Rohrer & Taylor 2007 |

- **Review queue.** Every saved idea becomes an FSRS-5 card with stability, difficulty, and a due date. You rate your confidence, try to recall, reveal, then grade **Again / Hard / Good / Easy**. Confident errors come back first (hypercorrection, Butterfield & Metcalfe 2001) and chapters are interleaved.
- **Calibration.** The queue shows how often your "Certain" answers were actually right.
- **Study chips.** One click starts an **Interleaved retrieval drill** or a **Feynman self-explanation**.
- **Profile picture.** Choose a photo in your profile; it is cropped to 192×192 and syncs with your library.

Review cards are stored in each class and sync with it. Full write-up: [learning science](docs/learning-science.md).

## AI models and plans

This build uses **plan-only mode**: connect **ChatGPT** or **GitHub Copilot** in **Models & providers**, then assign the four roles. API-key and Google Cloud inference are blocked in production because they bill separately, and Copilot requests are refused if paid overages are on or included quota can't be verified. **Open Gemini** opens Google's own app for Gemini plan usage.

| Role | Used for | ChatGPT plan | GitHub Copilot plan |
| --- | --- | --- | --- |
| Strong | Tutoring, diagnostics, plans | GPT-6.3 Astra | Claude Opus 5.5 (if listed) or GPT-6.3 Astra |
| Coding | Programming help and practice | GPT-6.2 Sol | Claude Sonnet 5.5 |
| Vision | Slides, handwriting, diagrams | GPT-6.1 Terra | Claude Sonnet 5.5 or GPT-6.1 Terra |
| Cheap | Routing tie-breaks, extraction | GPT-6 Luna | Claude Haiku 5.5 or GPT-6 Luna |

Only models your account actually lists can be selected, and a failed call never falls back to another model. Development-build API recommendations and prices are in [model routing](docs/model-routing.md#best-model-per-tier-catalog-2026-12-131).

### Connecting GitHub Copilot

Copilot sign-in uses GitHub's Device Flow with a GitHub OAuth App.

- **Release builds** include the Client ID from the repository variable `COLLEGE_COMPANION_GITHUB_CLIENT_ID`, so **Connect GitHub Copilot** works without setup.
- **Your own OAuth App** (optional, or for builds without the variable): on GitHub open **Settings → Developer settings → OAuth Apps → New OAuth App**, name it *College Companion*, use `https://github.com/manuelrdev/college-companion` as the homepage and `http://127.0.0.1:1455/auth/callback` as the callback, then check **Enable Device Flow**. Paste its **Client ID** (not a secret) into the Copilot setup panel. Extra spaces or quotes are removed automatically, and a saved Client ID overrides the built-in one on that computer.

If GitHub refuses, the app says why: Device Flow disabled, Client ID not recognized, or app not allowed. It then reopens the setup panel so you can fix it. See [provider authorization](docs/provider-authorization.md).

## Privacy and storage

- **Your library folder:** portable Markdown and JSON plus your course files.
- **Each computer:** machine settings in the app support folder; rebuildable indexes in the cache folder; credentials in macOS Keychain or per-user Windows DPAPI storage.
- **This repository:** source code, designs, and synthetic test fixtures only. Never learner data or credentials.

Local-first storage does not mean offline AI: a chat sends the selected context to the provider you connected.

## For developers

- [Development setup](docs/development.md) and [architecture](docs/architecture.md)
- [Vault structure and record schemas](docs/vault-schema.md) (JSON Schemas in [`schemas/`](schemas))
- [Releases and updates](docs/updates.md): every distributable change bumps the version (`pnpm release:version patch`, or `minor` for a feature milestone) and updates `docs/release-notes.txt`. Pushing to `main` validates on macOS and Windows, builds the signed `.app.tar.gz`, `.dmg`, and `.exe`, and publishes one release with `latest.json`.
- [Roadmap](docs/roadmap.md) and the [original project brief](docs/project-brief.md) (its Grok references and platform order are superseded by Google Gemini and macOS-first).

Rust owns filesystem access, source provenance, conflict recovery, credentials, routing, and billing guards. The React frontend never sees tokens.
