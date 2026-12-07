# College Companion

A local-first AI learning companion for college students and self-learners.

**Platform order: macOS first → Windows after the macOS app is stable and meets the owner's needs → iOS later.** We will share domain logic and file formats across platforms without building or claiming support for the later platforms yet.

The planned app combines a Measure → Plan → Teach → Practice tutoring loop, a constellation of propositions and reasoning chains, source-linked course memory, and four strictly routed AI model tiers.

## Current status

**v0.6.0 completes the five macOS upgrade milestones.** Semester and Self-Study workspaces, read-only archives, and scoped search now work alongside portable class/semester/library bundles, optional paired LAN sync and an iCloud/folder catch-up bridge, school/custom themes, chapters and on-device material extraction, source-grounded Consult memory, editable propositions and reasoning chains, the interactive learning phases, rich technical rendering, and a searchable Learning Guide.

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

The chosen vault folder contains portable Markdown/JSON and course files. Credentials stay in macOS Keychain; machine settings stay in the local application support directory; rebuildable indexes stay in the local cache directory. Cloud AI requests require a connected provider and send the selected context to that provider. Local-first storage does not imply offline AI inference.

## Development approach

The owner requested the remaining milestones in one combined release. The native and frontend suites cover billing restrictions, migration, portability, sync recovery, provenance, routing, and rendering. Windows work starts after the owner accepts macOS stability; Windows and iOS binaries are not part of this release.

## App updates

The production app lives at `~/Applications/College Companion.app`. Open **Settings → Check update** to check the private GitHub repository, review the release, and choose **Update & restart**. Signed packages replace the installed app in place and remove the superseded bundle; learner files, settings, and provider keys are preserved. GitHub CLI must remain signed in on this Mac for private release access. No token is embedded in the app.

Every distributed code update has a new app version and a signed GitHub Release. See [release and installation instructions](docs/updates.md). Source commits become available in the app after the release workflow completes.
