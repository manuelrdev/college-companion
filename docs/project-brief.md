# Project Brief: Build **College Companion** (Local-First, AI-Powered Cross-Platform Learning App)

You are a senior full-stack and cross-platform software architect. Help me design and build a brand-new application from scratch called **College Companion**—an AI-powered learning, tutoring, and long-term study memory app for **macOS (MacBook)**, **Windows 11**, and **iOS (iPhone/iPad)**.

The app is conceptually inspired by active-learning tools like `learnharness` (using a structured **Measure → Plan → Teach → Practice** tutoring loop, a "Think Out Loud" reasoning box, a living constellation graph of **propositions and reasoning chains**, and tiered model routing), rebuilt from the ground up for college students and self-learners who want **local-first file storage**, **iCloud Drive syncing across all devices**, **multimedia course ingestion**, **cross-chapter memory recall**, and **strict task-specific AI model routing with automatic coding detection**.

---

## 1. Branding, Identity & First-Launch Onboarding

- **App Name:** `College Companion`
- **App Icon & Visual Identity:**
  - Design a clean, modern, college-related app icon (e.g., a minimalist graduation cap / mortarboard paired with an open notebook or subtle glowing constellation spark, in deep navy/indigo with warm gold or slate accents).
  - Generate a clean master SVG icon and scripts/instructions to export all platform formats (`.icns` for macOS, `.ico` for Windows 11, and `AppIcon` assets for iOS via Tauri icon tooling).
  - Default to a refined dark-mode workspace aesthetic (charcoal/near-black canvas, crisp monospace/serif accents, subtle borders, minimal clutter).
- **First-Launch Onboarding Wizard (Personalization & Knowledge Baseline):**
  - Prompt the user to create a local learner profile (`profile.json`) asking for:
    1. **User's Name** (used for personalized tutoring and study dashboards).
    2. **Major / Course / Degree Program** (e.g., Computer Science, Mechanical Engineering, Nursing, Business) and **Academic Level** (e.g., Freshman, Sophomore, Graduate, Self-Learner).
    3. **Optional Learning Preferences** (explanation style, math/code depth, preferred quiz style).
    4. **Default Storage Root** (e.g., selecting their local `iCloud Drive/College Companion/` folder).
  - **Why this matters:** Inject the user's name, major/course, and academic level into the AI's system context so the tutor calibrates its baseline assumptions, analogies, terminology, and rigor to the student's actual background—both for college classes and open self-study topics.

---

## 2. Providers Hub, Pre-Chat Setup Gate & 4-Tier Strict Model Routing

### A. Providers Settings Panel

Build a clean **PROVIDERS** settings screen split into two sections:

1. **`MODEL API KEYS`:**
   - A **`+ Add a provider`** flow supporting multiple API key providers (OpenAI, Anthropic, Google Gemini, DeepSeek, xAI, OpenRouter, etc.) with a badge showing total supported/connected providers.
   - Store API keys securely using native OS keychain/credential storage (keep keys out of iCloud-synced vault files).
2. **`SUBSCRIPTIONS`:**
   - Dedicated rows with **`Connect`** / account-switcher dropdown + **`Manage...`** buttons for:
     - **ChatGPT** (OAuth / subscription integration where supported, or clean fallback to OpenAI API key)
     - **GitHub Copilot**
     - **Grok**

### B. Empty-State Workspace & Pre-Chat Model Setup Gate

- When opening a class with no active session yet, display a minimal dark-mode screen featuring:
  - A subtle graph icon + **`Knowledge graph`** heading.
  - Subtext: _"Start a session to begin learning. Attach your material with the paperclip or drag and drop."_
  - A bottom prompt bar with placeholder **`What do you want to learn?`**, a **paperclip attachment button** (also supporting drag-and-drop), a subtle **`Auto`** routing indicator pill, and a submit arrow button.
- **Mandatory Pre-Chat Gate:** Immediately after connecting an AI provider (and whenever any required model tier is unassigned), display a prominent **`Set up your models`** button directly above the prompt bar and block starting chats until all four tiers are configured and saved.

### C. `Set up your models` Modal (4 Required Tiers + Reasoning Effort)

Build the **`Set up your models`** modal with subtitle: _"Pick the model for each tier. All four are required before chats can start."_

Each tier row includes:

- Tier name + a **`needed`** badge (clears once selected)
- Short role description underneath
- Primary **`Pick a model...`** dropdown (populated from the user's connected providers, **grouped with a "Recommended for this tier" section at the top** showing short strength tags so the user knows which model fits best)
- Secondary dropdown beside it for **reasoning effort / thinking level** (`low`, `medium`, `high`, `xhigh`, or `-` if not applicable)
- A **`Save models`** button (enabled once all four tiers are assigned) and a subtle **per-session / per-class API cost indicator** in the workspace corner.

#### The 4 Required Model Tiers & Strict Task Isolation

Design a central **Model Router** that remembers the user's selections in local settings and **strictly enforces task-to-tier isolation**—each model handles only the category of work it is suited for:

1. **`Strong`** — _Prober, teacher, cross-chapter synthesis_
   - **Tasks:** Diagnostic probing (`Measure`), lesson planning (`Plan`), conceptual Socratic teaching (`Teach`), evaluating "Think Out Loud" reasoning, and bridging concepts across chapters (e.g., Chapter 5 → Chapter 1).
   - **Built-in Recommended List:** `GPT-6.2 Astra`, `GPT-6.2 Sol`, `Claude Opus 5.5`, `Claude Fable 5.2`, `Gemini 4 Carbon`, `Gemini 4 Neon`.
2. **`Cheap`** — _Researcher, extractor, auditor, intent router_
   - **Tasks:** Background research/indexing, syllabus parsing, proposition & reasoning-chain metadata extraction, memory auditing, fast tagging, lightweight summarization, and tie-breaking ambiguous intent classification.
   - **Built-in Recommended List:** `GPT-6 Luna`, `Claude Haiku 5.5`, `Gemini 4 Hydrogen`.
3. **`Vision`** — _Visual maker + PDF/slide/media reader_
   - **Tasks:** Reading PDFs, textbook pages, lecture slides, diagrams, handwritten notes, whiteboard photos, and extracted lecture video keyframes, plus creating visual diagrams/explanations.
   - **Built-in Recommended List:** `GPT-6.1 Terra` (+ `GPT-Image-2.6 Sunburst/Flare` for generated visuals), `Gemini 4 Neon`, `Gemini 4 Hydrogen` (native PDF/image/audio/video).
4. **`Coding`** _(Strictly Isolated — Dedicated Single Model)_ — _Code tutor, debugger, interactive code demo & exercise builder_
   - **Tasks:** Every programming-related task—writing code, debugging student code, explaining syntax/algorithms, tracing execution, generating coding exercises, and building interactive code demos.
   - **Hard Isolation Rule:** Coding tasks **must exclusively call the user's selected `Coding` model**—do not route coding prompts to `Strong`, `Cheap`, or `Vision`. Likewise, non-coding conceptual tutoring, PDF OCR, or metadata extraction should stay on their respective tiers rather than calling `Coding`.
   - **Built-in Recommended List:** `Claude Opus 5.5`, `Claude Sonnet 5.5`, `GPT-6.2 Sol`, `GPT-6.2 Astra`, `Gemini 4 Neon`, `DeepSeek V4.1 Flash`, or connected GitHub Copilot / Codex coding models.

### D. Automatic Coding Detection (Zero-Friction Routing)

Implement an **Automatic Coding Detection** pipeline inside the Model Router so the user does not have to manually toggle modes before asking a coding question:

1. **Stage 1 — Instant Local Heuristic Classifier (Runs Locally, Zero Latency/Cost):**
   - Inspects the incoming prompt, attached files, and current session metadata for strong coding signals:
     - **Attachments:** Source code or notebook extensions (`.py`, `.js`, `.ts`, `.tsx`, `.jsx`, `.java`, `.c`, `.cpp`, `.h`, `.cs`, `.rs`, `.go`, `.rb`, `.php`, `.swift`, `.kt`, `.sql`, `.html`, `.css`, `.sh`, `.ipynb`, `.json`, `.yaml`, `Dockerfile`, etc.).
     - **Text Patterns:** Fenced code blocks (` ``` `), stack traces, compiler/linker/runtime errors, terminal commands, SQL queries, regex, or clear programming syntax/symbols.
     - **Explicit Intent Phrases:** Requests to write, fix, debug, refactor, optimize, trace, compile, unit-test, or build an interactive code demo.
   - If Stage 1 triggers, dispatch immediately and exclusively to the **`Coding`** model.
2. **Stage 2 — Lightweight Intent Tie-Breaker (Only for Ambiguous Prompts):**
   - For borderline prompts without obvious code syntax (e.g., _"Walk me through recursion"_ or _"How does a hash map handle collisions?"_ inside a Computer Science class), issue a minimal structured JSON classification call (`{ "tier": "coding" | "strong", "reason": "..." }`) via the **`Cheap`** tier to decide whether the student needs code-level tutoring (`Coding`) or high-level conceptual theory (`Strong`).
   - Keep the conversation sticky within a coding thread unless the user clearly pivots to a non-coding topic.
3. **Vision-to-Coding Handoff (Code in Images, Slides, or PDFs):**
   - When the user attaches a screenshot of an IDE, a whiteboard photo of code, or a coding lab PDF, invoke **`Vision`** strictly to extract/transcribe the raw code and problem statement faithfully, then automatically hand that extracted payload off to the **`Coding`** model to explain, debug, or tutor—so `Vision` does not perform coding tasks itself.
4. **Transparency & Escape Hatch:**
   - Display a subtle tier badge on every assistant response (e.g., `Coding · Claude Opus 5.5` or `Strong · GPT-6.2 Astra`) so the user can see which model handled the turn.
   - Keep the prompt bar in **`Auto`** mode by default, with a small click-to-override option (`Force Coding` / `Re-run with Coding`) in case a borderline question ever gets misrouted.

_(Maintain an editable `model-catalog.json` registry so new model releases and pricing can be updated without code rewrites.)_

---

## 3. Target Platforms & Tech Stack

Use a single shared codebase that supports native local file/folder access across all three platforms:

- **App Framework:** **Tauri v2** (React + TypeScript + Tailwind CSS frontend, Rust backend core).
  - **macOS & Windows 11:** Native desktop apps with full local filesystem access and folder pickers.
  - **iOS (iPhone/iPad):** Native iOS target compiled via Xcode on macOS, using Apple's native Files / iCloud Drive document access so the user can open the same synced class folders on mobile.
- **Local Search & Retrieval Engine:** Per-device embedded full-text + vector index (e.g., SQLite with FTS5 + local vector search) stored in each device's **local OS app cache directory** (outside iCloud Drive).
- **Graph Visualization:** Performant 2D Canvas/WebGL graph renderer (such as ForceGraph / Sigma.js / custom Canvas/WebGL) capable of rendering glowing constellation-style clusters smoothly on desktop and mobile.
- **Media Processing:** Local FFmpeg integration (on desktop) for extracting audio tracks and key visual frames from lecture videos, plus transcription support (e.g., OpenAI `GPT-Transcribe` or native Gemini 4 audio).

---

## 4. Local-First Storage & iCloud Drive Sync Architecture

The user must be able to **choose where each class is saved** on their machine—specifically supporting **iCloud Drive** so one class folder can be opened and synced across MacBook, Windows 11 (using iCloud for Windows with _"Always keep on this device"_ enabled), and iPhone.

### Sync-Safe Plain-File Vault Structure

To reduce database lock conflicts across macOS, Windows, and iOS sync clients, **plain Markdown and JSON files are the source of truth** inside the synced class folder, while each device maintains its own private search index locally and incrementally re-indexes when synced files change.

```text
<User-Chosen Folder>/College Companion/
├── profile.json                        # User name, major/course, academic level, preferences
└── <Class-Name>/                       # e.g., Physics-101/ or CS-201-Data-Structures/
    ├── class.json                      # Class metadata, chapter map, optional per-class settings
    ├── syllabus/
    │   └── syllabus.pdf                # Original syllabus + parsed schedule/topics
    ├── chapters/
    │   ├── ch01-foundations/
    │   │   ├── sources/                # Notes, slides, voice memos, videos (or external links)
    │   │   ├── transcripts/            # Timestamped audio/video transcripts + key slide frames
    │   │   └── summary.md              # Distilled local chapter guide
    │   └── ch05-advanced-topic/
    │       └── ...
    ├── sessions/                       # Saved teaching & practice session transcripts (JSON/MD)
    └── memory/
        ├── propositions/               # One Markdown + YAML card per proposition (claim)
        ├── chains/                     # Reasoning chains (premises -> derived claim + logic)
        └── graph-layout.json           # Color-coded cluster metadata (by chapter/topic)
```

---

## 5. Knowledge That Carries Forward (Propositions, Reasoning Chains & Visual Graph)

### A. Data Philosophy (Ideas & Connections, Not Ability Ratings)

- **Propositions:** What the student learns accumulates as atomic **propositions**—clear, standalone claims, rules, definitions, or insights.
- **Reasoning Chains:** Propositions connect into explicit **reasoning chains** showing the individual premises and intermediate steps that lead to a conclusion.
- **No Ability Ratings in the Graph:** The knowledge graph stores **ideas and their logical connections, not scores or ratings of the student's ability**.
- **Direct Links Back to Sources:** Every proposition and reasoning chain stores clickable backlinks to the exact **source teaching session**, imported note file, PDF page number, or voice memo / lecture video timestamp where it originated.

### B. How the Graph Powers Future Learning

- **Teaching Sessions Carry Forward:** Before starting a new lesson, the assigned tutor model (`Strong` or automatically routed `Coding`) reads the relevant subgraph of existing propositions and reasoning chains so it builds directly on what has already been established instead of starting from scratch.
- **Practice Draws from the Graph:** Practice sessions pull directly from stored propositions and reasoning chains—asking the student to apply a claim, justify why a conclusion follows from its premises, or reconstruct a reasoning chain (automatically routing code exercises strictly to `Coding`).
- **Note Importing:** Include a one-click **`Import notes...`** flow that ingests Markdown, text, or PDF notes and extracts them into propositions and reasoning chains linked to the graph.

### C. Interactive Constellation Knowledge Graph UI

Build a dedicated, dark-mode **Constellation Knowledge Graph** view:

- **Visual Style:** Deep dark canvas with glowing nodes and edges grouped into **color-coded clusters** (each color representing a chapter, unit, or thematic branch radiating from the center).
- **Top Control Bar:**
  - **`Search nodes...`** input to instantly filter, highlight, and pan to any proposition across chapters.
  - **`Chains`** toggle/panel to step through and highlight full reasoning chains (premises → conclusion) on the graph.
  - **`Import notes...`** button right in the toolbar.
  - **Settings icon** for graph layout/clustering controls, Providers, and Model Setup.
  - **Subtle API Spend Indicator** (e.g., `$0.49` in the top-right corner) tracking estimated token spend cleanly.
- **Interactive Inspection:** Clicking any node shows the proposition text, incoming premises, outgoing conclusions, reasoning chains, and clickable links back to the original teaching session or chapter source.

---

## 6. Multimodal Course Ingestion Pipeline

Allow the user to import course materials into any class or chapter via paperclip or drag-and-drop. Run a **one-time local ingestion pipeline** routed across the appropriate model tiers (allowing the user to optionally archive large raw video files later without losing what was learned):

1. **Syllabus (PDF, DOCX, Markdown):** Routed to `Vision` (if scanned/PDF) + `Cheap` extractor to produce a structured chapter roadmap, exam dates, and topic sequence saved to `class.json`.
2. **Class Notes & Slides (PDF, PPTX, Markdown, Images / Whiteboard Photos):** Routed to `Vision` + `Cheap` extractor (with automatic Vision-to-Coding handoff when code snippets appear) to pull definitions, formulas, diagrams, and page references into chapter summaries, propositions, and reasoning chains.
3. **Class Voice Memos (`.m4a`, `.mp3`, `.wav` + quick capture):** Transcribe speech with timestamps, separate core explanations from side remarks, and extract timestamped Markdown transcripts + propositions.
4. **Lecture Videos (`.mp4`, `.mov`, or YouTube links):**
   - **OpenAI / standard pipeline:** Use local FFmpeg preprocessing to extract and transcribe audio with timestamps, capture key visual frames on slide/whiteboard scene changes, pass keyframes to `Vision` and transcript structuring to `Cheap`, and hand off extracted code blocks to `Coding`.
   - **Native multimodal option:** If the user assigns a `Gemini 4` model to `Vision`, allow direct video/audio ingestion.

---

## 7. Active Learning Engine & Cross-Chapter Recall

### A. Active Tutoring Loop (Learn Anything)

- **Measure:** Brief 2–4 question diagnostic (`Strong`, or automatically routed `Coding` for programming topics) informed by the student's profile major/course and existing graph propositions.
- **Plan:** Inspectable, editable lesson roadmap with prerequisite steps.
- **Teach (with "Think Out Loud"):** Dedicated reasoning box alongside answers so the student can type or dictate _why_ they think something; the AI catches faulty premises before advancing and commits newly built propositions and reasoning chains to the local graph.
- **Practice:** Conceptual drills (`Strong`) and hands-on programming exercises / interactive code demos (`Coding` exclusively via automatic detection) drawn directly from the class graph.

### B. Cross-Chapter Recall (e.g., Chapter 5 → Chapter 1)

- When the student is studying **Chapter 5** and has a doubt rooted in **Chapter 1**, **College Companion** runs a hybrid local lookup across the entire class folder—combining **keyword search**, **semantic vector search**, and **proposition/reasoning-chain graph traversal**.
- It retrieves the exact Chapter 1 propositions, linking reasoning chains, prior teaching session snippets, and timestamped excerpts from Chapter 1 voice memos or lecture videos.
- The automatically routed tutor model (`Strong` for theory/concepts, or **`Coding` exclusively** if automatic coding detection flags programming/code) responds with:
  1. A **direct answer and bridge explanation** showing how Chapter 1 premises support Chapter 5, citing the user's own stored sources (e.g., _"From Ch. 1 Voice Memo @ 18:40, Ch. 1 Notes p. 3, & Session #2"_).
  2. An optional **1–2 question refresher exercise** built from that Chapter 1 reasoning chain, appending newly clarified insights back into the local graph.
- Include a dedicated **"Consult Memory"** tab alongside the Knowledge Graph for querying the entire local vault anytime.

---

## 8. Phased Development Plan & How I Want Us to Work

Do **not** dump the entire app in one message. Work with me step-by-step like a disciplined engineering partner:

- **Phase 1 — Foundation, Branding, Providers, 4-Tier Setup & Auto Coding Router (macOS + Windows 11):**
  - Scaffold the Tauri v2 + React + TypeScript + Tailwind CSS project for **College Companion**.
  - Create the college-themed SVG app icon and icon export setup.
  - Build the First-Launch Onboarding Wizard (Name, Course/Major, Academic Level, Default Folder).
  - Build the **Providers Hub** (API Keys + ChatGPT/GitHub Copilot/Grok Subscriptions), the **Empty-State Knowledge Graph screen** with the **`Set up your models`** gate, the **4-Tier Model Setup Modal** (`Strong`, `Cheap`, `Vision`, strictly isolated `Coding` with curated category recommendations + reasoning effort selector), and the **Model Router with Two-Stage Automatic Coding Detection** + active tier badge + live cost tracker.
  - Implement the Local Vault Manager (create/open any class folder, including iCloud Drive) using the plain-file Markdown/JSON schema (`propositions/`, `chains/`, `sessions/`, `chapters/`) and per-device local search index skeleton.
- **Phase 2 — Multimodal Ingestion & Note Importing:**
  - Build drag-and-drop / paperclip ingestion for Syllabi, PDFs/Slides/Whiteboard Images, Voice Memos, and Lecture Videos (FFmpeg transcript + keyframe extraction)—plus the quick `Import notes...` action—extracting propositions, reasoning chains, and source backlinks locally with automatic Vision-to-Coding handoff for code materials.
- **Phase 3 — Interactive Constellation Graph, Active Tutor & Cross-Chapter Recall:**
  - Build the dark-mode color-coded **Constellation Knowledge Graph** (`Search nodes...`, `Chains` viewer, `Import notes...`, clickable source backlinks, API spend indicator).
  - Implement the _Measure → Plan → Teach → Practice_ loop with "Think Out Loud", graph-aware teaching continuity, automatic `Coding` detection/isolation for all code tasks and demos, and automatic Chapter 5 → Chapter 1 cross-chapter recall.
- **Phase 4 — iOS Companion & Sync Hardening:**
  - Configure the Tauri v2 iOS target in Xcode with native iCloud Drive folder access, touch-friendly constellation graph exploration, mobile voice memo capture/review views, and conflict-safe file watching across macOS, Windows 11, and iOS.

### Your First Response

Start by:

1. Reviewing this architecture and flagging any potential pitfalls (especially around Tauri v2 iCloud Drive file access on iOS/Windows, subscription OAuth flows vs. API keys for ChatGPT/Copilot/Grok, making two-stage automatic coding detection fast and accurate without false positives, FFmpeg bundling, and rendering the constellation graph smoothly on desktop and mobile).
2. Proposing the exact repository folder structure, `model-catalog.json` / strict 4-tier auto-router contract (including Stage 1 heuristics, Stage 2 `Cheap` classifier schema, and Vision-to-Coding handoff), proposition/reasoning-chain file schemas, and Rust/TypeScript dependencies for **Phase 1**.
3. Asking me to confirm before generating the first batch of setup commands and starter code.
