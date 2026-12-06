# macOS-first delivery plan

Status: Batch 1 and text-chat portions of Batches 2–3 are implemented. Local protocol tests and native Gemini fixture walkthroughs pass; live account inference/Keychain acceptance remains for the owner's connection. Vision ingestion is still planned. See [AI evidence and scope limits](ai-chats.md) and [Batch 1 validation](batch-1-validation.md). Windows remains deferred until macOS is stable and meets the owner's needs; iOS follows later.

## Phase 1 dependencies

Use pnpm for JavaScript tooling and Cargo for Rust. Resolve compatible stable releases and commit both lockfiles when implementation is approved; Tauri stays on v2. The dependency names below are the proposed contract, not an assertion of tested versions in a runnable app.

| Layer | Proposed dependencies | Purpose |
| --- | --- | --- |
| Frontend | `react`, `react-dom`, `typescript`, `vite`, `@vitejs/plugin-react` | Typed desktop UI and development build |
| Styling | `tailwindcss`, `@tailwindcss/vite`, `lucide-react` | Dark workspace, consistent controls and icons |
| Native bridge | `@tauri-apps/api`, `@tauri-apps/cli` | Tauri IPC, development, packaging, icon export |
| Frontend validation | `zod` | Validate settings/forms and IPC response shapes |
| Native runtime | `tauri` v2, `tauri-build`, `tauri-plugin-dialog` | Native shell, folder picker, build integration |
| Serialization | `serde`, `serde_json`, `serde_yaml_ng`, `jsonschema` | Portable JSON/YAML, schema validation, typed task enums |
| Identity/time | `uuid` with v4/serde; `chrono` with serde | Stable record and revision IDs; UTC timestamps |
| Native credentials | `security-framework` on macOS; `zeroize` | Native Keychain via a Rust-only abstraction |
| Provider transport | `reqwest` with rustls/json/stream; `tokio`; `futures-util` | Requests, bounded streaming, cancellation and deadlines |
| Storage/index | `rusqlite` with bundled SQLite; `sha2`; `tempfile` | FTS5 index, content hashes, same-directory staged writes |
| Watch/reconcile | `notify`, `notify-debouncer-full`, `walkdir` | Incremental change hints plus full reconciliation scans |
| Errors/logging | `thiserror`, `tracing`, `tracing-subscriber` | Typed errors and redacted operational events |
| Verification | `vitest`, `@testing-library/react`, `@testing-library/user-event`, `jsdom`; Rust built-in tests and `proptest` for path/routing invariants | Behavioral tests for setup, tier isolation, path validation and file recovery |

Verify serialization-crate maintenance/MSRV and current Keychain backend requirements when pinning; do not copy stale feature flags. Prove FTS5 availability in the packaged SQLite build. Shared JSON schemas and canonical Rust records are the contract; TypeScript IPC shapes must stay aligned through a schema/contract check.

No frontend HTTP, filesystem, or shell plugin is needed: Rust exposes the narrow domain operations. The account-connection milestone bundles the official Copilot runtime with tools disabled. FFmpeg, graph/vector engines, and mobile dependencies remain deferred. Native folder picking can be invoked by Rust so the frontend receives a vault handle rather than unrestricted access.

## Batch 1 — macOS shell, branding, onboarding, and vault

After design approval:

1. Check/install the Rust stable toolchain, verify the required MSRV against the chosen Tauri plugins, and scaffold Tauri v2 with React/TypeScript/Vite/Tailwind.
2. Set the product name and app identity; build the original navy/indigo-and-gold graduation cap/notebook SVG directly as vector artwork. Use Tauri's icon tooling to generate macOS assets; keep the vector as the master and document later Windows/iOS export paths.
3. Build the first-launch wizard for name, major/course, academic level, learning preferences, and a native default-folder picker. Validate inputs and preserve progress through cancellation/errors.
4. Implement create/open class vault, schema validation, safe relative paths, stable IDs, revision-aware writes, and a local cache index skeleton. Allow local and user-selected iCloud Drive folders.
5. Render the dark empty Knowledge Graph workspace and an honest setup-required state. No placeholder “connected” providers, simulated chat answers, or fake API spend.

Acceptance: the app launches on this Mac; onboarding survives restart; a class can be created/reopened in a chosen folder; profile/class files match schemas; no secrets or SQLite files appear in the vault. Picker cancellation, unavailable folders, invalid files, and stale revisions return recoverable errors. Inspect the real native app, not just the browser frontend.

## Batch 2 — provider hub and four-tier setup

- Add API-key connections through Rust and Keychain. Build provider adapters in small vertical slices (OpenAI first, then Anthropic/Gemini and documented compatible services); list adapter availability accurately.
- ChatGPT, GitHub Copilot, and Google Gemini now offer browser authorization and account management. Gemini supersedes Grok in the original brief. Google and GitHub require owner-registered OAuth clients; live account acceptance remains pending. Google Cloud API billing remains separate from Google One subscription benefits. See [provider authorization](provider-authorization.md).
- Validate model catalog entries and connected-account access. Build recommended groups/strength tags, four required assignments, model-specific reasoning options, and atomic Save models.
- Enforce the setup gate in native commands and UI. Redact keys from events, errors, settings, logs, and fixtures.

Acceptance: Keychain persists a real connection; disconnect invalidates the relevant tier; unsupported models/efforts cannot be saved; all four valid roles are required. A connection test is explicit and any paid request is identifiable.

## Batch 3 — strict routing, streaming, and usage

- Implement the local detector, Cheap JSON classifier, policy enforcement, and Force Coding, including coding-thread pivots.
- Stream actual provider responses with cancellation, per-response role/model badges, errors, and device-local cost estimates from reported usage.
- Implement and test the typed Vision-to-Coding operation contract. Real PDF/media ingestion remains Phase 2; synthetic extracted payloads can validate the router boundary now.
- Persist session records and usage operations. Keep the empty workspace until an actual session starts.

Acceptance: routing cases in [the contract](model-routing.md) pass; provider retries cannot cross tiers; costs include classification/extraction/retries; unknown usage never displays as free. Validate at least one real end-to-end provider session once the owner supplies their preferred connection.

## Phase 2 — macOS course ingestion

Add drag/drop and paperclip attachment processing, syllabus parsing, Import notes, source backlinks, PDF/slides/images, timestamped audio, and then video preprocessing. Process large files in cancellable jobs. Choose and audit the FFmpeg sidecar build before bundling. Treat transcription and image generation as capabilities distinct from general vision input. YouTube support needs a documented supported access path; local-video ingestion can ship independently.

## Phase 3 — macOS graph, tutor, and cross-chapter memory

Add the interactive constellation graph, search/chain inspection, source navigation, Consult Memory, hybrid retrieval, and the Measure → Plan → Teach → Practice loop. Preserve ideas and logical links without learner ability scores. Exercise Chapter 5 → Chapter 1 recall with exact page/time/session citations. Route all programming explanations and exercises through Coding. Any eventual runnable code demo needs a separate execution boundary; generated code is not automatically executed on the host.

## macOS stability gate before Windows

The owner decides when the macOS feature set meets their needs. Before proposing Windows work, demonstrate:

- The requested macOS onboarding, provider/model setup, ingestion, graph, tutoring, memory recall, and cost flows work with real course material.
- Vault reopen and index rebuild preserve learning data through restarts, malformed files, interrupted writes, unavailable iCloud files, and conflict/recovery cases.
- The selected Coding model is the only solver for programming tasks, including images/PDFs and cross-chapter recall.
- Keychain handles credentials, real class data stays outside the source repository, and no secret appears in logs or synced files.
- A packaged macOS build launches and passes core flows; distributed releases have the appropriate signing/notarization.
- Resource use and responsiveness are acceptable on the owner's Mac during representative graph/media workloads, with no unresolved data-loss bugs.

Record the tested build, acceptance findings, known limitations, and the owner's remaining requests. No calendar date alone triggers the Windows port.

## Later — Windows, then iOS

Windows starts with native vault/credential adapters, filesystem differences, iCloud offline/pinned files, and Windows packaging/tests. Keep the same portable schema and shared routing/domain rules; prove behavior on Windows before declaring support.

iOS follows as a separate native milestone: Swift directory picker, security-scoped bookmark persistence, coordinated iCloud file access, touch-friendly graph, voice capture, and background/foreground reconciliation. Tauri's desktop folder picker does not automatically provide this functionality.

## Local environment before Batch 1 on December 5, 2026

This workspace began empty. GitHub CLI is authenticated as `manuelrdev`; Xcode and its command-line toolchain are installed. Node v24.22.3 and pnpm v11.25.0 are available. `rustc`, `cargo`, and `npm` are not on PATH. No toolchains were installed during the design/repository batch. Use pnpm; install/check Rust as the first approved setup step.

Batch 1 installed the Rust toolchain and Homebrew Node 24. Current setup instructions are in [development.md](development.md).
