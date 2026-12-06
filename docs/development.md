# Developing the macOS app

## Prerequisites

- macOS with Xcode and its command-line tools.
- Node 24 and pnpm 11.25.0 (recorded in `package.json`). `.nvmrc` and `.node-version` select Node 24.
- A current stable Rust toolchain with Cargo, rustfmt, and Clippy. The declared Rust floor is 1.94; the initial build was tested with Rust 1.100.1. Use stable when resolving the locked dependency graph.

Use a normal development Node runtime. The Node embedded in ChatGPT is hardened and cannot load third-party native modules such as the Tauri CLI. On this Mac, Homebrew Node 24 is installed at `/opt/homebrew/opt/node@24/bin`. Rust is installed under `~/.cargo/bin`; shell startup files were not modified.

For this Mac's current tool paths:

```sh
export PATH="/opt/homebrew/opt/node@24/bin:$HOME/.cargo/bin:$PATH"
```

## Run and build

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

`pnpm dev` alone is a web interface preview. It explicitly disables native folder selection and persistence; use `pnpm tauri dev` for the real application.

```sh
pnpm tauri build --bundles app
```

The local optimized build is `src-tauri/target/release/bundle/macos/College Companion.app`. Release packaging now also creates a signed updater archive and needs `TAURI_SIGNING_PRIVATE_KEY`; see [update/release instructions](updates.md). Use `pnpm app:install` after quitting the app to replace the canonical `~/Applications/College Companion.app` and clean superseded repository bundles. The frontend is embedded and runs without a development server. Local/private builds use an ad-hoc Apple signature; public distribution still needs Developer ID/notarization. No Windows or iOS targets are configured.

## Verification

```sh
pnpm build
pnpm test
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

The macOS GitHub Actions workflow runs these checks and packages a debug app. Action revisions and application dependencies are pinned by commit or lockfile. Tests use temporary directories and synthetic learner data.

## Portable schemas

The authoritative native types are in `src-tauri/src/records.rs` and `src-tauri/src/ai/types.rs`. JSON schemas are generated, committed, and checked against those types in Rust tests:

```sh
cargo run --manifest-path src-tauri/Cargo.toml --example export_schemas
```

The frontend validates IPC responses with Zod before rendering. Published schemas cover profile, class, session, model catalog, model settings, and AI settings. Proposition, chain, and source schemas arrive with ingestion/memory.

## Icon exports

Edit `assets/branding/college-companion.svg`, then run:

```sh
pnpm icons
```

Tauri's icon tooling exports ICNS, ICO, PNG, and mobile icon sets to `src-tauri/icons`. Only the macOS icon set is referenced by the app bundle. The other exported artwork does not configure or implement another platform.

## Storage and recovery

Onboarding creates `College Companion/profile.json` under the selected parent, or reuses an explicitly selected existing library. Selecting an existing profile shows an **Open existing library** action; onboarding never overwrites it. New classes use a readable slug plus a stable ID suffix to avoid folder collisions. The class dialog can select a different parent folder through a native picker.

Machine settings use Tauri's application data directory for `dev.manuelr.college-companion`. `ai-settings.json`, `usage.sqlite`, optional `model-catalog.json`, and stream checkpoints live there. Search indexes use the application's cache directory under `indexes/<class-id>/search.sqlite`. API keys are stored separately in macOS Keychain; neither keys nor SQLite files enter the class vault.

Profile updates require the revision that was opened and keep immutable copies in `.history/`. Unsupported versions and malformed records are preserved. Invalid local settings receive a recovery copy before settings can be recreated. Deleted or corrupt search caches rebuild from class metadata; ingestion indexing is still pending. These are local recovery measures, not a completed multi-device merge protocol.

Refresh rescans the default library and registered class folders. Returning focus to the app also refreshes when no dialog/task is active. Continuous file watching, automatic iCloud download coordination, and conflict reconciliation are later work. iCloud Drive is selectable with the native picker; cross-device/offline sync behavior has not yet been qualified.

## Isolated native smoke tests

Build a debug bundle and launch its executable with `COLLEGE_COMPANION_TEST_HOME` pointing to a temporary directory. Debug builds put settings/cache under that directory so a test does not adopt a fake learner profile in the real app. Production builds ignore this variable.

Use the actual native picker to choose a separate test vault folder, complete onboarding, create classes in default/custom locations, edit the profile, quit, and relaunch with the same test home. Verify class folders and `.history` directly. Do not use a browser-only preview as proof of native filesystem behavior.

For AI UI testing, run `node scripts/mock-ai-server.mjs`, then launch a separate debug bundle with both `COLLEGE_COMPANION_TEST_HOME` and `COLLEGE_COMPANION_TEST_API` (the loopback URL printed by the server). Build the separate app with:

```sh
pnpm tauri build --debug --bundles app --config '{"identifier":"dev.manuelr.college-companion.testing","productName":"College Companion Test"}'
```

Test mode uses in-memory synthetic keys, a visible fixture banner, and a bounded loopback-only endpoint. Enter a synthetic key such as `fixture-test-key`. It deliberately forgets keys when the test process exits. Include `slow response` in a question to exercise Stop, or `rate limit test` to exercise HTTP 429 handling. Production builds ignore both test environment variables and use official provider endpoints and Keychain. Never enter real credentials into the fixture app. Rust integration tests independently run all three provider protocols against temporary HTTP fixtures.
