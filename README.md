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
  <br />
  <sub><a href="https://github.com/manuelrdev/college-companion/releases/latest">All files and release notes</a></sub>
</p>

<p align="center">
  <img src="docs/images/screens/chat.png" alt="College Companion running a Practice-phase problem in a Physics 101 class" width="920" />
</p>

## What it is

College Companion is a study app for your college classes. You organize classes by semester, add your syllabus, notes, and slides, and study with an AI tutor that uses your own course material.

It doesn't just answer whatever you type. Every class runs through the same four steps: **Measure → Plan → Teach → Practice**. The tutor first checks what you already know, then plans spaced, mixed review. It teaches with examples and diagrams, and makes you try problems before it shows answers. Ideas you save become review cards that come back right before you would forget them.

Everything lives in a folder you choose, as plain Markdown and JSON. It works with the ChatGPT or GitHub Copilot plan you already pay for, with no API keys and no extra charges. It runs on a Mac and a Windows PC and keeps them in sync.

## Getting started

### 1. Install

No GitHub account is needed. Download the file for your computer:

**macOS (Apple Silicon)**

1. Download **[College-Companion_aarch64.dmg](https://github.com/manuelrdev/college-companion/releases/latest/download/College-Companion_aarch64.dmg)** and open it.
2. Drag **College Companion** into **Applications**.
3. The app isn't notarized by Apple, so the first launch is blocked. Open **System Settings → Privacy & Security**, scroll down, and choose **Open Anyway**. After that it opens normally.

There is no Intel Mac version.

**Windows x64**

1. Download **[College-Companion_x64-setup.exe](https://github.com/manuelrdev/college-companion/releases/latest/download/College-Companion_x64-setup.exe)** and run it.
2. The installer isn't code-signed, so Windows SmartScreen may warn you. Choose **More info → Run anyway**.
3. It installs for your user only in `%LOCALAPPDATA%\College Companion`, so no administrator password is needed.

Text, PPTX, and searchable PDFs are read locally on Windows. Scans, images, audio, and video need a transcript there. See the [Windows guide](docs/windows.md).

### 2. Create your library

On first launch, enter your name, major, and year, then choose a folder for your library. A **College Companion** folder is created there. Everything you study is saved in it, and nothing is uploaded.

Already use the app on another computer? Choose **Sync from other computer** instead (see [step 6](#6-add-your-other-computer-optional)).

### 3. Connect your AI plan

Open **Models & providers** in the sidebar, connect **ChatGPT** or **GitHub Copilot**, and sign in with your account. Then open **Set up your models**, pick a model for each of the four roles (Strong, Cheap, Vision, Coding), and choose **Save models**. Chats start once all four are set.

<p align="center">
  <img src="docs/images/screens/models.png" alt="Set up your models: GPT-6.3 Astra for Strong, GPT-6 Luna for Cheap, GPT-6.1 Terra for Vision, GPT-6.2 Sol for Coding" width="720" />
</p>

### 4. Add a class and its material

1. Pick your **Semester** in the sidebar, then use **+** next to **Your classes** to create a class.
2. Open the class's **Chapters** tab and choose **Attach materials** to add your syllabus, notes, slides, or recordings. With a syllabus PDF or PPTX, **Create chapters from syllabus** builds your chapter list for you. You can also add chapters yourself, or use **Write a note** to paste text.

<p align="center">
  <img src="docs/images/screens/chapters.png" alt="The Chapters tab with Kinematics, Newton's Laws, Momentum, and Energy and Work" width="920" />
</p>

### 5. Study

1. In **Learning sessions**, choose a step (**Measure**, **Plan**, **Teach**, or **Practice**), optionally focus on a chapter, and type what you want to learn. Or click a chip such as **Quiz my weak spots** or **Feynman self-explanation**.
2. Use **Save idea** under a useful answer. Saved ideas appear in the **Knowledge graph** and become review cards.
3. Open **Review queue** every day. Say how sure you are, try to recall the answer, reveal it, and grade yourself. Answers you were sure of but got wrong come back first.

### 6. Add your other computer (optional)

Install the app on the second computer and choose **Sync from other computer** on its welcome page. On the first computer, open **Settings → Sync & Recovery → Show setup code** and type the code on the second one. Your library, profile, and themes copy over, and the two computers stay paired. See [MacBook at school, Windows PC at home](#macbook-at-school-windows-pc-at-home) for syncing when they are apart.

### 7. Stay up to date

Open **Settings → App updates → Check update**, then **Update & restart**. Your library, sign-ins, and settings stay in place. You only need to download an installer once.

## Screens

<table>
  <tr>
    <td width="50%"><img src="docs/images/screens/home.png" alt="A class home with the four learning steps and study chips" /><br /><sub><b>Class home.</b> The four learning steps, study chips, and where your sources come from.</sub></td>
    <td width="50%"><img src="docs/images/screens/chat.png" alt="A tutor reply in the Practice step" /><br /><sub><b>Practice.</b> The tutor mixes chapters and asks you to try first.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/screens/review.png" alt="The review queue showing a confident error to fix first" /><br /><sub><b>Review queue.</b> Spaced review cards, a confidence rating, and calibration.</sub></td>
    <td width="50%"><img src="docs/images/screens/graph.png" alt="The knowledge graph of saved ideas" /><br /><sub><b>Knowledge graph.</b> Every saved idea, linkable into reasoning chains.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/screens/chapters.png" alt="Chapters and class materials" /><br /><sub><b>Chapters.</b> Attach materials and organize the course.</sub></td>
    <td width="50%"><img src="docs/images/screens/updates.png" alt="Settings with App updates and Check update" /><br /><sub><b>Settings.</b> One-click signed updates, sync, export, and themes.</sub></td>
  </tr>
</table>

<sub>Screenshots are from the real app with a made-up demo student.</sub>

## MacBook at school, Windows PC at home

Your library is a working copy on each computer. Changes move between them two ways:

- **Same Wi-Fi:** the computers pair and exchange verified revisions directly.
- **Apart:** each computer drops verified snapshot batches into a shared **College Companion Sync** folder. The app finds iCloud Drive, OneDrive, Google Drive, or Dropbox (in that order) and prefers whichever already has the folder, so both computers meet in the same place.

**Set it up once**

1. On the Mac: **Settings → Sync & Recovery**, turn sync on, and choose **Use … folder** (or any shared folder).
2. On the PC: on the welcome page choose **Sync from other computer**. On the Mac open **Settings → Sync & Recovery → Show setup code** and type it on the PC. Your library, profile, and themes copy over and both computers are paired.
3. On the PC, pick the same cloud folder in **Settings → Sync & Recovery**. Both computers need that provider's desktop app; if the Mac suggested iCloud and the PC has only OneDrive, choose the OneDrive folder on the Mac too.

**Start where you stopped.** Each computer records the class, session, chapter, learning phase, and tab you were in. When you open the app on the other computer and its place is newer, a banner offers **Resume where you stopped on Home PC** and opens exactly that spot. Each computer writes its own small file under `resume/`, so this never causes sync conflicts.

Keep the working library itself outside cloud folders; the cloud folder is only the bridge. Provider sign-ins and secrets stay on each computer. Details: [sync setup](docs/sync-setup.md).

## Learning science built in

<p align="center">
  <img src="docs/images/learning-loop.svg" alt="Measure, Plan, Teach, Practice loop with an FSRS review queue, and a MacBook and Windows PC kept in sync over Wi-Fi or a shared cloud folder" width="920" />
</p>

| Phase    | What the tutor does                                                                                    | Evidence                                      |
| -------- | ------------------------------------------------------------------------------------------------------ | --------------------------------------------- |
| Measure  | Pre-test with retrieval questions, a confidence rating for each, and no answers before your attempt    | Roediger & Karpicke 2006; Kornell et al. 2009 |
| Plan     | Review at about 1, 3, 7, and 14 days, mixing chapters                                                  | Dunlosky et al. 2013; Rohrer & Taylor 2007    |
| Teach    | A worked example plus a Mermaid diagram or table, then a why/how question you answer in your own words | Chi et al. 1994; Dunlosky et al. 2013         |
| Practice | Interleaved transfer problems; you attempt first, then get feedback                                    | Rohrer & Taylor 2007                          |

- **Review queue.** Every saved idea becomes an FSRS-6 card with stability, difficulty, and a due date. You rate your confidence, try to recall, reveal, then grade **Again / Hard / Good / Easy**. Confident errors come back first (hypercorrection, Butterfield & Metcalfe 2001) and chapters are interleaved.
- **Calibration.** The queue shows how often your "Certain" answers were actually right.
- **Study chips.** One click starts an **Interleaved retrieval drill** or a **Feynman self-explanation**.
- **AI study help.** Check a recall attempt with AI and get a suggested rating, jump from a missed card straight into a Teach session with **Fix in chat**, save concepts the tutor extracts from an answer, auto-link ideas into reasoning chains, and pick a confidence with one click. You confirm everything before it is saved. [Details](docs/learning-science.md#ai-study-help).
- **Images in chat.** Paste, drop, or pick a photo of handwriting, a slide, or a diagram; it goes to your Vision model.
- **Profile picture.** Choose a photo in your profile; it is cropped to 192×192 and syncs with your library.
- **Math in LaTeX.** The tutor writes every equation in LaTeX and the app renders it with KaTeX, in chat and on review cards.

### Core plugins

Optional features in **Settings → Core plugins**. All start off; each has an Enabled/Disabled status, a settings gear, and a switch. The switches sync with your library.

| Plugin                  | What it adds                                                                                                                                                                                                                                                                                                                                                                                                       |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Coding questions**    | A _Coding practice question_ study chip and syntax-highlighted code. Optionally, **Run locally** tests JavaScript, Python, or Rust snippets with tools already installed on your computer. Local runs are **not sandboxed** (they run with your permissions), so they need a separate per-computer permission that never syncs, plus a confirmation of the exact code every time. Each run stops after 10 seconds. |
| **Drawing Pad**         | A canvas with pen, highlighter, eraser, undo, and clear. Draw over a question image (kept read-only) and attach the result as a PNG for your Vision model.                                                                                                                                                                                                                                                         |
| **Flashcards (FSRS-6)** | **Generate flashcards from Knowledge graph** in the Review queue. Your configured Cheap model writes atomic fact-recall cards from your saved ideas; the ones you keep join the graph and the FSRS-6 queue. Native only, with no Anki import or export.                                                                                                                                                            |
| **Rich code blocks**    | Renders `smiles` (chemical structures), `abc` (music notation), and `tikz` (common `\draw`/`\fill`/`\node` diagrams) blocks inside the app, with a **View source** toggle and a fallback to the source when a block can't be drawn. No network access.                                                                                                                                                             |
| **Session Notes**       | A collapsible Markdown and LaTeX notes panel beside each session. Notes are saved in the class folder (`sessions/notes/`), sync and export with the class, are included in search, and are revision-checked so an older copy never overwrites newer notes.                                                                                                                                                         |

Review cards are stored in each class and sync with it. Full write-up: [learning science](docs/learning-science.md).

## AI models and plans

This build uses **plan-only mode**: connect **ChatGPT** or **GitHub Copilot** in **Models & providers**, then assign the four roles. API-key and Google Cloud inference are blocked in production because they bill separately, and Copilot requests are refused if paid overages are on or included quota can't be verified. **Open Gemini** opens Google's own app for Gemini plan usage.

| Role   | Used for                       | ChatGPT plan  | GitHub Copilot plan                          |
| ------ | ------------------------------ | ------------- | -------------------------------------------- |
| Strong | Tutoring, diagnostics, plans   | GPT-6.3 Astra | Claude Opus 5.5 (if listed) or GPT-6.3 Astra |
| Coding | Programming help and practice  | GPT-6.2 Sol   | Claude Sonnet 5.5                            |
| Vision | Slides, handwriting, diagrams  | GPT-6.1 Terra | Claude Sonnet 5.5 or GPT-6.1 Terra           |
| Cheap  | Routing tie-breaks, extraction | GPT-6 Luna    | Claude Haiku 5.5 or GPT-6 Luna               |

Only models your account actually lists can be selected, and a failed call never falls back to another model. Development-build API recommendations and prices are in [model routing](docs/model-routing.md#best-model-per-tier-catalog-2026-12-131).

### Connecting GitHub Copilot

Copilot sign-in uses GitHub's Device Flow with a GitHub OAuth App.

- **Release builds** include the Client ID from the repository variable `COLLEGE_COMPANION_GITHUB_CLIENT_ID`, so **Connect GitHub Copilot** works without setup.
- **Your own OAuth App** (optional, or for builds without the variable): on GitHub open **Settings → Developer settings → OAuth Apps → New OAuth App**, name it _College Companion_, use `https://github.com/manuelrdev/college-companion` as the homepage and `http://127.0.0.1:1455/auth/callback` as the callback, then check **Enable Device Flow**. Paste its **Client ID** (not a secret) into the Copilot setup panel. Extra spaces or quotes are removed automatically, and a saved Client ID overrides the built-in one on that computer.

If GitHub refuses, the app says why: Device Flow disabled, Client ID not recognized, or app not allowed. It then reopens the setup panel so you can fix it. See [provider authorization](docs/provider-authorization.md).

## Privacy and storage

- **Your library folder:** portable Markdown and JSON plus your course files.
- **Each computer:** machine settings in the app support folder; rebuildable indexes in the cache folder; credentials in macOS Keychain or per-user Windows DPAPI storage.
- **This repository:** source code, designs, and synthetic test fixtures only. Never learner data or credentials.

Local-first storage does not mean offline AI: a chat sends the selected context to the provider you connected.

### Updates never reset your data

Before an in-app update installs, the app copies its local settings, AI settings, OAuth registration, device identity, and sync configuration into `pre-update-backup/` in its support folder. If any of those are missing on the next start, they are restored automatically, so an update cannot send you back to onboarding. On Windows the installer always runs in update mode, and if an older uninstaller removes your settings, they are put back. Your library folder, Keychain or DPAPI secrets, and usage history are never touched by version cleanup.

## For developers

- [Development setup](docs/development.md) and [architecture](docs/architecture.md)
- [Vault structure and record schemas](docs/vault-schema.md) (JSON Schemas in [`schemas/`](schemas))
- [Releases and updates](docs/updates.md): every distributable change bumps the version (`pnpm release:version patch`, or `minor` for a feature milestone) and updates `docs/release-notes.txt`. Pushing to `main` validates on macOS and Windows, builds the signed `.app.tar.gz`, `.dmg`, and `.exe`, and publishes one release with `latest.json`.
- [Roadmap](docs/roadmap.md) and the [original project brief](docs/project-brief.md) (its Grok references and platform order are superseded by Google Gemini and macOS-first).

Rust owns filesystem access, source provenance, conflict recovery, credentials, routing, and billing guards. The React frontend never sees tokens.
