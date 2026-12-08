# Combined macOS upgrade — v0.6.0

Milestone 1 shipped in v0.5.0. The owner requested milestones 2–5 in one subsequent release. This document describes the implemented behavior, including the deliberate limits.

## Native boundaries

The `workspace` context contains the selected local root, native device identity, App Support, and cache paths. It never serializes credentials to React. New modules are `portability`, `sync/{engine,lan,runtime}`, `themes`/`themes::extract`, `study/{records,jobs,media,memory}`, `feature_commands`, and `transfer_commands`. Existing provider, updater, vault and routing services remain the enforcement points.

Portable records use schema 1; sessions and revision manifests support schemas 1 and 2. A session can save a chapter, learning phase, and per-answer citations. The manifest adds per-file version vectors while retaining hashes, tombstones and revision parents. Published JSON schemas cover chapters, materials, chunks, citations, propositions, chains, themes, bundles, ingestion status, and sync snapshots.

Device identity, pairing configuration, public certificates, jobs, conflict review metadata, object caches and indexes stay in device App Support/cache. The LAN private key and per-library peer credentials use a separate native Keychain service. No sync credential enters the webview or a bundle. Provider credentials retain their existing native store.

## Portability and recovery

Settings → Export & Import exports a complete library; each class and semester has an export control. `.ccbundle` is a ZIP with `bundle.json`, an explicit relative file list, SHA-256 hashes, and `data/` plain files. Device/configuration/cache files are excluded. Import first inspects paths, duplicate and Windows-normalized names, links, schemas, hashes, sizes and safe expansion. Review shows class/semester titles and existing IDs before applying.

Merge retains identities and preserves competing edits; Add a copy remaps record IDs/references and creates independent records. Partial class imports use the selected writable semester or Self-Study. A full library can open in a new local folder, retaining its library identity for syncing another computer. A full-library seed also retains deletion clocks so older bridge batches cannot resurrect removed files. Current profile/preferences remain when merging into an existing library. Indexes rebuild locally.

Limits: 50,000 files, 8 GB per original, 64 GB per bundle import, and bounded JSON records. Original files stream through export/import; they are not loaded as one large byte array. A free-space check precedes large copies. Failed inspection is isolated from working data.

## Dual transport sync

Settings → Sync & Recovery starts disabled. Enable it explicitly after organizing a legacy library. A detected `~/Library/Mobile Documents/com~apple~CloudDocs/College Companion Sync` is suggested. A custom bridge can use existing Syncthing/NAS/external storage. The working root must remain local; native ubiquitous-item detection rejects an iCloud working root. Missing/mismatched drives queue updates instead of recreating a replacement drive folder.

Seed a second computer with a full-library bundle. LAN pairing requires the same library identity, uses a two-minute/single-use six-digit code with at most five attempts, and runs SPAKE2 with explicit device identities and HMAC key confirmation binding both certificates and the library. Unverified TLS is confined to the PAKE exchange; data requests use the paired certificate, no system roots/proxy/redirects, and a native library-scoped bearer credential. Bonjour discovery is advisory; a local IPv4 address and port also work. Unpair removes authorization for the peer.

The bridge publishes content-addressed objects before immutable per-device snapshot batches. A complete incoming batch is size/hash checked before activation. Missing or partial objects wait; a placeholder or unavailable folder cannot imply deletion. LAN and bridge share one version-vector engine, so duplicate revisions are skipped. Concurrent distinct edits keep the working version plus a named `.conflict-<device>-<timestamp>` recovery copy and a compare/keep-local/use-incoming/keep-both choice. Structured JSON keep-both siblings use a `.recovered` suffix so duplicate record IDs cannot enter normal collections. Deletions have retained data/metadata and a Restore action. Core topology deletion requires review.

A durable native receipt makes interrupted file application resumable before new edits. Membership activates after its referenced records; prospective topology and active record types are validated first. Incoming apply waits while an AI reply or material job is active. Each save updates the manifest, a shared notifier wakes sync, and an eight-second reconciliation loop catches external changes and resume. Large immutable originals use size/inode/change-time hints for local inventory only; incoming transfer/export verification hashes real bytes.

Status describes local observations. A successful local bridge check cannot prove Apple’s server upload completion. Errors retain queued local changes and recovery data. No cloud storage purchase, billing enablement, provider budget increase, or paid fallback is performed.

Windows-format checks include reserved names, Unicode/case collisions and offline/recall file attributes. The future Windows default path is `%USERPROFILE%\iCloudDrive\College Companion Sync`; its setup tip says Always keep on this device. This release ships the macOS app only.

## Themes

The 0.6.2 reference-layout correction separates optional `colors.sidebar` and `colors.action` from canvas/surface and text accents. School themes use a solid primary-color sidebar, neutral white workspace/cards, and secondary-color actions and selected navigation. Sidebar foregrounds, count badges, avatars, and content surfaces have independent contrast checks. Missing roles retain legacy theme behavior; existing custom records are preserved. Pitt State's published crimson/gold values take priority over its website's generic framework gray. The custom builder exposes both roles independently.

The 0.6.1 correction makes applying school colors select a complete light palette: white canvas and brand-tinted surfaces throughout the app. It no longer retains the previous dark mode. The custom builder starts from the current palette and changes base when a light canvas is chosen; Dark/System remain explicit choices. Graph illustrations and Mermaid rendering use the active semantic palette, including after a theme change.

Settings → Appearance & Themes includes Dark/Light/System and all eight requested presets, custom named palettes, reset/delete and live preview. The profile includes School website URL and Apply school colors. Rust follows bounded public HTTPS redirects with resolved-address validation/pinning, excludes private/local/embedded-credential URLs, and checks metadata, web manifest, brand CSS and a bounded favicon fallback. Blocked or weak sites offer manual swatches.

Semantic canvas/sidebar/surface/elevated, text/muted, border/control, primary/secondary/soft accent, focus, graph-glow and status tokens replace legacy hard-coded surface/text colors. Linear-sRGB contrast normalization covers both modes, including extreme custom swatches, with AA text and control contrast. Theme choices are portable; preview requests are sequenced and remain temporary until saved/applied.

## Learning workspace

Chapters stores ordered titles/goals, original materials, extracted chunks, and focused saved sessions. Syllabus detection offers headings for review; it does not silently add chapters. Cancel/retry jobs retain originals and native job receipts. Text uses UTF-8; PPTX follows presentation relationship order, not archive filename order. PDFKit text plus Vision OCR, image OCR, on-device Speech, and AVFoundation video-frame OCR are compiled into the macOS app. No external media service is required.

Limits: PDF/PPTX up to 1,000 pages/slides, 10,000 excerpts, text input up to 16 MB, native extracted text up to 16 MB, recordings shorter than three hours. Audio uses short clips, cancellation/timeouts, explicit language, macOS Speech permission and `requiresOnDeviceRecognition`; unsupported speech produces a clear manual-transcript path. Video frame OCR samples at least 30 seconds apart with at most about 120 frames, so it does not claim every frame or spoken word was understood. Manual transcripts state that timestamps were not supplied.

Consult memory uses disposable per-class FTS caches and native class/semester/past-semester scope enforcement. Source IDs/hashes, page numbers, recording times, excerpts and labels are attached to answers. Source opening resolves only owned class paths and marks a changed original. A question with no matching evidence stops before AI dispatch. Regular focused chat can still ask general questions when sources are missing. At most eight bounded excerpts are sent through the existing plan-gated gateway on an explicit question.

Propositions and ordered reasoning chains support create/edit, source inspection, graph selection, dragging/zoom and saved layout. The stepper saves Measure/Plan/Teach/Practice and chapter focus. Starter chips fill a draft; they do not spend allowance until Send. Think Out Loud remains learner-provided reasoning. Attached programming syntax forces Coding in Auto; no other role answers that coding turn. Subscription status is clean while historical ledger estimates remain available.

KaTeX uses untrusted mode/limits, GFM tables and syntax highlighting are local. Mermaid uses strict settings and limits. Inline SVG and generated diagrams pass sanitization that removes scripts, embedded HTML, styles/imports, events, external references and escaped CSS URL attributes; raw Markdown HTML is disabled. Diagrams can fall back to source text when unsupported. Generated code is displayed, never executed.

The searchable Learning Guide has college-class and Self-Study workflows, real feature actions and device-local reading progress. It states what extraction/sync can verify and the later Windows boundary.

## Validation

Local acceptance on this Mac used a separate bundle identifier, synthetic vault/profile, and device cache. The walkthrough checked Dark/Light settings and presets, chapters and reviewed syllabus headings, graph inspection, source opening, readable memory results, math/tables/highlighted code, and real Mermaid/SVG rendering in WKWebView. No live AI inference or billing changes were needed for these checks.

The native suite covers the existing billing, credentials, migration and updater protections plus bundle round trips/copy identities/malformed input, offline conflicts/resolve/deletion/rename, bridge catch-up and transport deduplication, incomplete batches, crash receipts, prospective topology, Windows path/placeholder guards, PDFKit page/preview extraction, PPTX slide order, memory provenance/no-evidence refusal, grounded Coding-only routing, TLS pinning/PAKE proofs, and theme contrast. Frontend checks cover existing chats/providers/settings plus math/tables/code, SVG sanitization, diagram handling, saved source actions and guide filtering/actions.

Real second-Mac and actual iCloud-account behavior require an available second computer/account acceptance run. Protocol/two-root/loopback TLS tests do not substitute for that environment check. No Windows binary or native Windows media validation is claimed.
