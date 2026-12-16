# Proposed architecture — macOS first

Current delivery: v0.6.0, December 7, 2026. The five macOS upgrade milestones are implemented; see [the combined upgrade](upgrade-0.6.md) for native commands, schemas, data/credential boundaries, sync design, ingestion limits, and validation. The proposed layout and historical design notes below remain useful background; current module names are in the linked delivery document.

## Core decisions

- Tauri v2 hosts React, TypeScript, Vite, and Tailwind CSS. Rust owns filesystem access, credentials, provider requests, model routing, usage accounting, and indexing.
- The frontend calls typed domain commands. It cannot supply an arbitrary filesystem path or directly dispatch a provider/model request.
- Only macOS builds and manual acceptance are in the initial scope. Use the current Apple Silicon Mac as the first development target; Intel macOS support needs a separate build and validation decision.
- The initial distribution target is a directly distributed macOS app. Local development comes first; signing, hardened runtime, and notarization belong to release readiness. Mac App Store sandboxing is a later distribution decision.
- A user-selected folder is the vault. Portable files are the source of truth; SQLite is a disposable per-device index.
- Scope the native file service to selected vault roots. Validate relative paths, symlinks, and file sizes in Rust; do not grant blanket frontend filesystem or shell access.
- A native credential abstraction uses macOS Keychain now and can gain a Windows backend later. Provider calls and secrets remain outside the webview.

## Exact proposed repository layout

The tree below describes the complete Phase 1 implementation target, not the exact current layout. The current native modules are `records.rs`, `vault.rs`, `storage.rs`, `index.rs`, `error.rs`, `lib.rs`, and `ai/{mod,types,credentials,provider,routing,ledger,sessions}.rs`. The frontend adds `features/providers/ProviderHub.tsx` and `features/chat/`. The root model catalog and profile/class/session/model/AI schemas exist; memory/source schemas remain planned.

```text
college-companion/
├── README.md
├── .gitignore
├── .gitattributes
├── .github/workflows/macos.yml
├── package.json
├── pnpm-lock.yaml
├── tsconfig.json
├── vite.config.ts
├── index.html
├── model-catalog.json
├── assets/branding/college-companion.svg
├── scripts/export-icons.mjs
├── schemas/
│   ├── model-catalog.schema.json
│   ├── model-settings.schema.json
│   ├── profile.schema.json
│   ├── class.schema.json
│   ├── proposition.schema.json
│   ├── reasoning-chain.schema.json
│   ├── session.schema.json
│   └── source-ref.schema.json
├── src/
│   ├── main.tsx
│   ├── app/{App.tsx,AppShell.tsx}
│   ├── components/
│   ├── features/
│   │   ├── onboarding/
│   │   ├── workspace/
│   │   ├── providers/
│   │   └── model-setup/
│   ├── lib/{ipc.ts,contracts.ts}
│   └── styles/app.css
├── src-tauri/
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── build.rs
│   ├── tauri.conf.json
│   ├── capabilities/main.json
│   ├── icons/
│   └── src/
│       ├── main.rs
│       ├── lib.rs
│       ├── commands/{mod.rs,profile.rs,vault.rs,providers.rs,models.rs,chat.rs}
│       ├── domain/
│       │   ├── mod.rs
│       │   ├── routing/{mod.rs,heuristics.rs,classifier.rs,policy.rs}
│       │   ├── vault/{mod.rs,records.rs,paths.rs,revisions.rs}
│       │   └── memory/{mod.rs,proposition.rs,chain.rs,source.rs}
│       ├── providers/{mod.rs,openai.rs,anthropic.rs,gemini.rs,compatible.rs}
│       ├── storage/{mod.rs,settings.rs,credentials.rs,atomic.rs}
│       ├── platform/{mod.rs,macos.rs}
│       └── index/{mod.rs,schema.rs,watcher.rs}
├── tests/
│   ├── routing/
│   ├── vault/
│   └── fixtures/                 # Synthetic material only
└── docs/
    ├── project-brief.md
    ├── architecture.md
    ├── model-routing.md
    ├── vault-schema.md
    └── roadmap.md
```

The platform module exposes vault picking, persisted access, and credential capabilities. Windows and iOS implementations are deferred. The shared domain layer receives vault handles and relative paths rather than hard-coded iCloud paths.

## Risks and corresponding design choices

| Area                  | Constraint                                                                                                    | Proposed response                                                                                                                                                                                                                                  |
| --------------------- | ------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS iCloud Drive    | A selected folder may contain cloud placeholders; files can move, disappear, or be unavailable offline.       | Use the system picker, explicit availability/error states, read retries, stable vault IDs, and rescan after resume. Test with real iCloud folders before claiming support.                                                                         |
| macOS sandbox         | Filesystem scope and persistent access are distinct from holding a path string.                               | Scope access in Rust; if a sandboxed distribution is chosen, add and test native security-scoped bookmarks. Re-prompt when access expires.                                                                                                         |
| iOS folder access     | Tauri's standard dialog plugin currently does not support folder picking on iOS.                              | Later build a Swift document-picker plugin using security-scoped directory URLs/bookmarks and coordinated file access. Treat this as a separate native milestone.                                                                                  |
| Windows iCloud        | Availability and filesystem behavior differ from macOS.                                                       | Later validate pinned/offline files, path rules, atomic replacement, case collisions, and watcher behavior on Windows itself. No Windows support claim now.                                                                                        |
| Sync conflicts        | Plain files avoid a shared SQLite lock but do not resolve concurrent edits.                                   | Immutable record IDs, revision parents, saved prior versions, local atomic writes, conflict preservation, tombstones, and reconciliation. iCloud provides transport, not distributed transactions.                                                 |
| Subscription auth     | Sign-in, model entitlement, API access, and billing are separate capabilities.                                | Production permits existing plan allowances only; API-key and Google Cloud OAuth inference is blocked. Subscription Connect flows require a supported app identity and verified entitlement/quota.                                                 |
| Coding classification | Words such as “class,” “function,” “trace,” and “optimize” have non-programming meanings.                     | Use bounded, contextual signals, a narrow Cheap tie-breaker, sticky thread intent with explicit pivots, and Force Coding. Test known false positives.                                                                                              |
| Tier enforcement      | A badge or frontend preference cannot ensure isolation.                                                       | Rust enforces task-to-tier permissions immediately before every outbound call, including retries, extraction, and background jobs. Never silently fail over across tiers.                                                                          |
| FFmpeg                | Binary size, architecture, signing, cancellation, and build-dependent licensing require deliberate packaging. | Defer to ingestion. Select an audited build and codec set, record its provenance/build flags, package signed sidecars, and test cancellation/large files.                                                                                          |
| Constellation graph   | Continuous simulation, glow, edge density, and labels can overwhelm a webview.                                | Later prototype Sigma.js/Graphology, worker-based layout, clustering, zoom-dependent labels, bounded effects, and reduced motion. Provide a searchable list as an accessible alternative. Benchmark WKWebView before committing to visual effects. |
| Local-first privacy   | Imported material can still be uploaded for cloud inference.                                                  | Show the selected provider and material being sent; only send retrieved/relevant context. Keep offline browsing and editing usable without providers.                                                                                              |

## Provider feasibility

ChatGPT's documented dynamic-registration flow supports locally run personal apps. College Companion implements that browser flow with a stable host ID, fresh state/nonce/PKCE, validated identity and granted plan scope, Keychain credentials, serialized token refresh, account-specific model discovery, and public Responses API requests. It does not reuse browser cookies or another application's client identity. See [official local-app authorization](https://developers.openai.com/siwc/token-sharing-open-source).

The official Copilot SDK is integrated as a version-pinned native subprocess in Empty mode. It uses an explicitly authorized token, disables ambient account fallback and configuration discovery, denies tools/permissions, isolates its working/config directories, and allows only the selected model. Device authorization requires the owner's registered OAuth app with Device flow enabled. Account metadata supplies the available models/capabilities. See [Copilot SDK authentication](https://docs.github.com/en/copilot/how-tos/copilot-sdk/auth/authenticate).

The owner selected Google Gemini in place of Grok. Google API-key and OAuth connections share the native model discovery/streaming adapter. OAuth requires the owner's Google Desktop client and Cloud project, verified identity, renewable Keychain tokens, and a quota-project header. This authorizes Gemini API usage rather than transferring Google One limits. See [Google OAuth setup](https://ai.google.dev/gemini-api/docs/oauth) and [app registration instructions](provider-authorization.md).

Model names in the brief are requested recommendations. Each must be matched to a documented provider API ID and tested for the connected account. Display names from an app or subscription are not sufficient evidence of an API ID or supported reasoning setting.

## Technical references

- [Tauri dialog platform support](https://v2.tauri.app/plugin/dialog/) and [persisted scope](https://v2.tauri.app/plugin/persisted-scope/).
- [Apple directory access and bookmarks](https://developer.apple.com/documentation/uikit/providing-access-to-directories).
- [Apple: keep iCloud Drive files downloaded on Windows](https://support.apple.com/en-ph/guide/icloud-windows/icw8531ad6b7/icloud).
- [Tauri macOS signing and notarization](https://v2.tauri.app/distribute/sign/macos/).
- [FFmpeg license/build guidance](https://ffmpeg.org/legal.html) — packaging review deferred until a build is selected.
- [Sigma performance guidance](https://www.sigmajs.org/how-to/technical/performance/).
