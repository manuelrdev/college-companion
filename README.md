# College Companion

A local-first AI learning companion for college students and self-learners.

**Platform order: macOS first → Windows after the macOS app is stable and meets the owner's needs → iOS later.** We will share domain logic and file formats across platforms without building or claiming support for the later platforms yet.

The planned app combines a Measure → Plan → Teach → Practice tutoring loop, a constellation of propositions and reasoning chains, source-linked course memory, and four strictly routed AI model tiers.

## Current status

**Batch 1 is implemented for macOS:** a native Tauri v2 app with the original SVG identity, three-step onboarding, editable learner profile, class library, native folder pickers, class creation in the default or a separately selected folder, reopening, and the empty Knowledge Graph workspace.

Rust validates records and selected-folder handles, preserves profile revisions, stages file writes, and creates disposable SQLite FTS5 indexes outside the vault. The UI blocks chats and honestly marks provider/model connections as the next batch. No AI requests are implemented yet.

See [development and build instructions](docs/development.md) and [Batch 1 validation](docs/batch-1-validation.md).

## Design documents

- [Architecture and exact proposed repository layout](docs/architecture.md)
- [Model catalog and strict routing contract](docs/model-routing.md)
- [Vault structure and record schemas](docs/vault-schema.md)
- [macOS milestones, dependencies, and stability gates](docs/roadmap.md)
- [Original project brief](docs/project-brief.md) — platform sequencing above supersedes its simultaneous macOS/Windows Phase 1.

## Storage boundaries

GitHub stores application source, designs, and synthetic test fixtures. Learner profiles, real class materials, conversations, API credentials, and local search indexes belong outside this repository.

The chosen vault folder contains portable Markdown/JSON and course files. Credentials stay in macOS Keychain; machine settings stay in the local application support directory; rebuildable indexes stay in the local cache directory. Cloud AI requests require a connected provider and send the selected context to that provider. Local-first storage does not imply offline AI inference.

## Development approach

Deliver small, reviewable macOS batches and validate them before expanding scope. Next come provider connections and four-tier setup, then routing and cost accounting. Ingestion and active tutoring follow. Windows work starts only after the macOS stability gate is met and the owner agrees it does everything required.
