# Proposed portable vault and schemas

Status: design proposal. Records use UTF-8, LF line endings, UTC RFC 3339 timestamps, UUID identifiers, and integer schema versions. Folder/display names can change without changing record identity. IDs in the examples are illustrative UUIDs.

Profile, class, and chat session records with local revision history are implemented. Their exact shapes are published in `schemas/profile.schema.json`, `schemas/class.schema.json`, and `schemas/session.schema.json`. AI settings/catalog schemas are also published. Proposition/chain schemas, media ingestion, watcher reconciliation, distributed merge/tombstones, and cross-device behavior remain planned below; later sections describe that target.

## Storage locations

```text
<user-selected root>/College Companion/
├── profile.json
└── <class-folder>/
    ├── class.json
    ├── syllabus/
    ├── chapters/<chapter-folder>/
    │   ├── sources/
    │   ├── transcripts/
    │   └── summary.md
    ├── sessions/<session-id>.json     # optional trajectory, summary, per-reply context stats
    ├── sessions/attachments/<image-id>.<png|jpg|gif|webp>
    ├── sessions/notes/<session-id>.json  # optional Session Notes plugin (schemas/session-notes.schema.json)
    ├── memory/
    │   ├── propositions/<proposition-id>.json  # optional prerequisites (acyclic) and masteryTier
    │   ├── chains/<chain-id>.md
    │   └── graph-layout.json
    ├── .history/<record-id>/<revision-id>.<json-or-md>
    └── conflicts/

<local application support>/
├── settings.json                 # Chosen roots and local device ID
├── ai-settings.json              # Connection references and four model bindings, no keys
├── model-catalog.json            # Optional validated local override
├── drafts/<class-id>/<session-id>.json # Periodic stream recovery checkpoints
└── usage.sqlite                  # Durable device-local spend ledger

<local application cache>/indexes/<class-id>/
└── search.sqlite                 # Disposable FTS5/vector/graph projections

macOS Keychain                    # API keys/tokens; no iCloud Keychain sync requested
```

Paths are resolved by Tauri's OS directory APIs using the eventual bundle identifier, not by hard-coded home paths. Local settings and Keychain entries are never placed in the selected iCloud vault. SQLite database/WAL files never enter the synced vault.

## Shared record envelope

Every authoritative record has `schemaVersion`, `id`, `revisionId`, `parentRevisionIds` (array), `createdAt`, `updatedAt`, and `writerDeviceId` (random installation identifier, not hardware identity). An initial revision has no parents. A merge lists all resolved parent revisions. Logical deletion uses a revision with `deletedAt` so an old device does not resurrect it.

Writes require the caller's expected revision and validate the full record before committing. Stage a temporary file in the same directory, flush, and atomically replace locally; this does not make a multi-file change or cloud update atomic. Keep immutable history and preserve divergent revisions for explicit reconciliation. Ignore staging files during indexing, validate files after quiet periods, and reconcile by ID/revision/hash on startup and filesystem events. A watcher is a hint; a startup/resume rescan is required.

Never silently discard malformed/unknown-version files or conflict copies. Offer repair/recovery, retain originals, and rebuild derived indexes. Backup before schema migrations. Concurrent sync correctness must be demonstrated with independent devices before Windows/iOS are supported.

## Profile and class records

`profile.json` adds `name`, `majorOrCourse`, `academicLevel`, and `learningPreferences` (explanation style, math/code depth, quiz style). The local default folder path belongs in local settings, not the portable profile. Profile revision history is stored under a sibling root `.history/` directory using the same envelope rules.

`class.json` adds `title`, `description`, `chapters`, `sourceManifest`, `schedule`, and optional portable learning overrides. Each chapter has `id`, `title`, `order`, and a vault-relative `folder`. Schedule items use explicit dates/timezones where relevant and retain syllabus provenance. Sources have stable IDs, relative paths or explicitly external URLs, MIME type, content hash, byte count, and a portable archived flag. Per-device download/availability state belongs in the local index, not this shared manifest. Raw media can be marked archived without deleting derived provenance.

## Source reference schema

Source references are structured objects, never unvalidated executable links. They require `sourceId` and a `kind` (file, session, or external), plus a compatible locator. Examples:

```json
[
  {
    "sourceId": "381e2b1a-9e57-4671-b3d0-673768295039",
    "kind": "file",
    "relativePath": "chapters/ch01-foundations/sources/notes.pdf",
    "locator": { "type": "page", "page": 3 }
  },
  {
    "sourceId": "e9cdd888-563b-4e9b-97d8-36beb4a7ef7a",
    "kind": "file",
    "relativePath": "chapters/ch01-foundations/sources/lecture.m4a",
    "locator": { "type": "time", "startMs": 1120000, "endMs": 1145000 }
  }
]
```

Pages are 1-based, timestamps are nonnegative integer milliseconds, and end time must exceed start time. Other locators are `text` (start/end lines and optional quote), `session` (session ID and message ID), and `image-region` (normalized bounds). File references resolve under the current class root; reject traversal, absolute paths, and symlink escapes. External URLs are allowlisted HTTP(S) and opened through a validated native command. Missing/archived sources remain visible with an availability explanation.

## Proposition Markdown schema

One file stores one standalone claim in YAML front matter; the body may elaborate on it. All IDs/references must validate. No mastery, intelligence, ability rating, or learner score is stored on a proposition or graph node.

```markdown
---
schemaVersion: 1
id: "af18be99-d865-4fae-8a03-fc9e94c3a350"
revisionId: "089d9bc7-30ca-4412-bc94-17038a530659"
parentRevisionIds: []
createdAt: "2026-12-05T20:00:00Z"
updatedAt: "2026-12-05T20:00:00Z"
writerDeviceId: "a38433f9-4f62-4a14-97cb-88378af41b7d"
classId: "47bc893c-593f-441d-8620-e3c9495bea65"
chapterId: "6736d220-a676-449c-9cb6-e3185e05c9c5"
kind: definition
claim: "Acceleration is the rate of change of velocity with respect to time."
tags: [kinematics, acceleration]
sourceRefs:
  - sourceId: "381e2b1a-9e57-4671-b3d0-673768295039"
    kind: file
    relativePath: "chapters/ch01-foundations/sources/notes.pdf"
    locator: { type: page, page: 3 }
---

This claim distinguishes a change in velocity from velocity itself.
```

`kind` is one of definition/rule/claim/insight. `claim` is required nonempty text; `sourceRefs` must contain at least one valid source or a session message documenting an explicitly learner-authored claim. Relations live in chain records, so duplicate incoming/outgoing lists cannot drift out of sync.

## Reasoning-chain Markdown schema

```markdown
---
schemaVersion: 1
id: "e568f7c8-5b84-4bbe-8f61-78934da1adfa"
revisionId: "8b9b590a-a32f-453e-8452-9d9f01d51962"
parentRevisionIds: []
createdAt: "2026-12-05T20:01:00Z"
updatedAt: "2026-12-05T20:01:00Z"
writerDeviceId: "a38433f9-4f62-4a14-97cb-88378af41b7d"
classId: "47bc893c-593f-441d-8620-e3c9495bea65"
title: "Constant velocity implies zero acceleration"
premiseIds:
  - "af18be99-d865-4fae-8a03-fc9e94c3a350"
steps:
  - id: s1
    inputIds: ["af18be99-d865-4fae-8a03-fc9e94c3a350"]
    inference: "For constant velocity, the change in velocity over any nonzero interval is zero."
    outputPropositionId: "e368ed82-322b-4598-99c7-0c00cd87b036"
conclusionId: "e368ed82-322b-4598-99c7-0c00cd87b036"
sourceRefs:
  - sourceId: "381e2b1a-9e57-4671-b3d0-673768295039"
    kind: file
    relativePath: "chapters/ch01-foundations/sources/notes.pdf"
    locator: { type: page, page: 3 }
---

The chain preserves the inference connecting a definition to its consequence.
```

The conclusion proposition is a separate record, omitted from this illustrative excerpt. A chain has at least one premise, one ordered step, and one conclusion. Each step references existing premise/prior-step propositions, and its output is a proposition ID. Validate that step dependencies are acyclic, the final output matches `conclusionId`, and all propositions belong to this class. Relations may cross chapters. Temporarily missing synced records are marked unresolved for revalidation rather than deleted or invented.

## Sessions, graph layout, and indexing

Current session JSON uses the shared envelope plus `classId`, `title`, nullable routing `intent`, and ordered `messages`. Messages contain stable IDs, role, content, timestamp, request ID, status, optional learner `thinkOutLoud`, actual tier/model attribution, usage operation IDs, usage, estimate, and error details. Recoverable streaming checkpoints stay local; complete/partial turns commit with revision checks. Chapter/phase/source references and Markdown export remain planned. Any future export will be derived from session JSON.

`graph-layout.json` contains only view metadata: schema version, cluster IDs/colors, proposition-ID positions, and layout preferences. Knowledge comes from proposition/chain records. Layout loss must not lose learning content.

Phase 1 creates a per-class SQLite FTS5 schema with file hash, record ID, schema version, relative path, and index status. Later hybrid retrieval adds vector embeddings keyed by source hash + chunk + embedding model/version, fused with FTS5 and graph traversal. No cloud embedding uploads are implicit. An embedding model change invalidates the corresponding derived vectors. Cache deletion or index corruption must be recoverable from vault files alone.

## Core plugins (v0.12.0)

- `settings.json` (library-wide, synced) gains an optional `plugins` object with five booleans: `codingQuestions`, `drawingPad`, `flashcards`, `richCodeBlocks`, `sessionNotes`. It is written only once a plugin is on, so files from earlier versions load unchanged and stay readable by them until then.
- The permission to run code locally (`localCodeRuns`) is stored only in the device's own support-folder settings, so it never syncs or travels in a bundle.
- `sessions/notes/<session-id>.json` holds `schemaVersion: 1`, `id` (the session id), the usual `revisionId` / `parentRevisionIds` / `writerDeviceId` envelope, `createdAt`, `updatedAt`, and `markdown` (at most 200,000 characters). Saves are revision-checked like every other record; a copy import remaps the id in both the file name and the record.

## Semester libraries (v0.5.0)

`library.json` is the activation marker for the semester layout. It stores a library UUID, revision envelope, semester-relative folders, and class membership by UUID and relative path. Semester records live at `semesters/<slug>--<id>/semester.json`; class folders live in that semester's `classes/`. Self-Study classes live directly under `self-study/`. The selected semester/class is device-local; archival status is portable.

Root `settings.json` contains portable appearance/sync preferences. It is distinct from App Support `settings.json`, which retains paths and current selection. App Support `device.json` preserves the existing device UUID and never enters the vault. Credentials and connection bindings remain unchanged in their existing local stores.

Profile v2 reserves nullable `schoolWebsiteUrl` and `activeThemeId`; theme UI arrives separately. Readers accept profile v1/v2 and continue accepting existing v1 class/session records. Older app versions reject v2 profiles safely.

Migration records its exact plan in App Support before copying, verifies source and destination hashes, preserves original folders and record IDs, and publishes `library.json` last. An interrupted prepared migration can resume. New library onboarding uses the same recovery path. A destination selected with the native picker can relocate a library out of a semester-named parent folder without overwriting the source library.

`sync/manifest.json` tracks only approved portable files, with SHA-256 hashes, sizes, causal revision links, writer IDs, logical times, and tombstones. Writer UUIDs are non-secret record provenance; device configuration is excluded. A local pending-write journal is cleared only after a complete reconciliation. Incomplete scans cannot create deletions. This release performs local change tracking only; bridge/LAN transport and bundle import/export are later milestones.

Search caches remain device-local and disposable. Native membership filtering scopes class, selected semester/Self-Study, and whole-library searches. Search indexes text/Markdown and saved session content; PDF/media extraction and AI-grounded Consult memory are later milestones. Search results open their class or saved session and can reveal their source in Finder.
