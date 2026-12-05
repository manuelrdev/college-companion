# Batch 1 validation — December 5, 2026

## Delivered

- Tauri v2 / React / TypeScript / Tailwind macOS application and dark workspace.
- Original college-themed SVG master and Tauri platform icon export script.
- Onboarding for name, major/course, academic level, learning preferences, and native folder choice.
- Existing-library recovery that does not overwrite the learner profile.
- Editable profile with revision checks and immutable history.
- Class creation, separate per-class storage selection, native class opening, library search, class switching, and Finder reveal actions.
- Empty Knowledge Graph screen, explicit model setup status, and disabled chat/ingestion controls.
- Rust-only filesystem operations, selected-folder handles, bounded JSON reading, unsafe-path/symlink rejection, staged writes, version validation, and per-device FTS5 index initialization/recovery.
- A macOS-only CI workflow and committed JavaScript/Rust lockfiles.

## Automated checks

Frontend production build and TypeScript check passed. Three UI behavior tests passed: folder picker cancellation preserves form state, existing-library opening does not attempt profile replacement, and native write errors remain visible with the selected folder available for retry.

Both debug and optimized `.app` bundles were built. The optimized app was opened and its first-launch screen was inspected in the native window. Local bundles use ad-hoc signing; Developer ID distribution/notarization is not part of this batch.

Seven Rust tests passed, covering traversal/symlinks; malformed/future records; published schema alignment; invalid-settings/class preservation; library recovery; stale-revision preservation; and onboarding/class creation/restart/cache rebuilding. The FTS5 test performs a real keyword query against bundled SQLite, then deletes/corrupts the cache and verifies recovery. Clippy passed with warnings denied.

## Native UI verification

The packaged debug `.app` was launched on this Apple Silicon Mac, using an isolated test home and synthetic learner data. Verified in the actual macOS window:

1. All three onboarding steps rendered correctly; canceling the native picker returned to setup without losing progress.
2. Selecting a test parent created the portable profile/library and opened the class library.
3. Creating “Introduction to Physics” wrote a class vault and opened its Knowledge Graph workspace.
4. The four model roles showed **needed**, with no connected provider, no API spend fabricated, and chat submission disabled.
5. Editing the learner name saved a second profile revision and updated the workspace.
6. Creating “Data Structures” with a separately selected parent saved it outside the default library.
7. A cold restart restored both classes, the edited profile, and the active class.
8. Opening the external class through the native class picker returned to that workspace without duplicating it.

Direct file inspection confirmed both class folder trees, two profile-history files, correct IDs, and SQLite indexes outside both vaults. Synthetic data was kept outside the repository and outside the learner's normal app settings.

## Scope limits

Provider connections/Keychain, model selection, AI routing/streaming/cost accounting, material ingestion, the interactive graph, and tutoring are subsequent batches. Current indexes cover class metadata, not yet course material. Native iCloud selection is available, but real multi-device iCloud sync, concurrent edits, placeholders/offline behavior, and sandboxed directory bookmarks remain unqualified. Windows and iOS have not been started.
