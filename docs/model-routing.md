# Model catalog and strict routing

Status: implemented for text chats. Attachments and ingestion remain planned. See [AI setup and validation](ai-chats.md) for usage and acceptance limits.

## Catalog and account access

The root [model-catalog.json](../model-catalog.json) is bundled into the native app and validated against [its schema](../schemas/model-catalog.schema.json). The provider hub can create an editable machine-local override and reload it after validation. Catalog version and schema version are independent. New IDs, recommendations, efforts, and token prices can change as data; a new provider protocol needs code.

Each entry has a unique `provider:apiId` identity, display name, recommended roles, strengths, image-input flag, supported effort choices, optional token pricing, and an official documentation URL. The bundled catalog contains documented OpenAI, Anthropic, and Google Gemini models. Connect/Refresh checks the account's model list, then intersects it with the catalog before selection. A successful model-list response does not guarantee inference quota or access to every operation; generation failures explain reconnect/refresh or billing actions and never substitute another model.

Reasoning choices are the model's documented intersection with low/medium/high/xhigh. Models without choices omit the effort parameter. Prices are optional standard paid USD rates per million input, cached-input, cache-write, and output tokens. Unknown prices remain null. Provider free tiers, credits, discounts, and account billing can differ.

## Four-tier setup gate

Machine-local `ai-settings.json` contains a version, revision UUID, connection metadata, and exactly four binding slots: `strong`, `cheap`, `vision`, and `coding`. Each selected binding contains `connectionId`, `modelId`, and nullable `reasoningEffort`. Connections identify `authMethod` (API key, ChatGPT, Google, or Copilot) and an optional verified account display name. Keys and OAuth tokens are referenced by connection UUID in macOS Keychain; settings and vaults contain no secrets. See [AI settings](../schemas/ai-settings.schema.json) and [binding schema](../schemas/model-settings.schema.json).

All four roles must validate and save atomically before any chat dispatch. Rust checks this independently of the UI. Vision requires verified image input even though attachment ingestion is not enabled yet. Disconnect clears all dependent bindings; catalog/model refresh can make an assignment invalid and block requests. Retired IDs, unavailable credentials, and unsupported efforts produce explicit errors. A single API model can fill multiple roles when explicitly assigned, while each request still has exactly one permitted purpose and tier.

Settings mutations require an idle chat service. A turn takes a fixed snapshot of model choices and credentials, so streaming cannot silently switch models.

## Request boundary

The frontend sends `classId`, optional session ID and expected revision, a unique request UUID, prompt, optional learner Think Out Loud, routing mode, and optional failed-reply ID for retry. It cannot supply a provider endpoint, model override, arbitrary file path, or internal task purpose. Rust checks class membership, session identity, revision, payload bounds, setup, and duplicate dispatch before networking.

The native response channel emits started/status/routed/delta/finished events. Assistant records include the actual tier/provider/model, route reason, operation IDs, usage, estimate, and failure state. Only one turn runs at a time. Stop cancels the in-flight operation and saves received text; retries are explicit and retain the original learner question. A failed call never falls through to another role.

## Permission table

| Purpose                                                                                 | Required tier | Current output                     |
| --------------------------------------------------------------------------------------- | ------------- | ---------------------------------- |
| Conceptual tutoring and nonprogramming questions                                        | Strong        | Tutoring text                      |
| Ambiguous coding-vs-theory classification                                               | Cheap         | Validated classification JSON only |
| Programming explanations, code writing, debugging, syntax, tracing                      | Coding        | Programming tutoring text/code     |
| Chat turns with learner images (pasted, dropped, or picked)                             | Vision        | Tutoring text from the images      |
| Study assistant: recall checks, concept extraction, chain suggestions, search expansion | Cheap         | Validated strict-schema JSON only  |
| OCR/media reading of class materials                                                    | Vision        | Planned faithful extraction only   |
| Semantic extraction of code claims/reasoning                                            | Coding        | Planned code-derived records       |

The gateway enforces purpose-to-tier permissions immediately before dispatch. Cheap's classification exception does not permit it to solve the question. Future Vision extraction must hand code reasoning to Coding. No background job, repair, retry, or eventual memory answer may bypass this boundary.

## Images in chat

The composer accepts PNG, JPEG, GIF, and WebP images up to 5 MB, at most four per message, by paste, drag and drop, or the image button. Rust recognizes the format from the file's own bytes (the declared type is ignored), stores the image in the class at `sessions/attachments/<id>.<ext>`, and records `{id, mimeType, size}` on the learner message. Images travel with the class through sync.

A turn with images always uses the **Vision** binding, which must be a catalog model with verified image input. Only the latest learner turn's images are sent, inline as OpenAI `input_image`, Anthropic `image`, or Gemini `inlineData` parts. An image turn does not change whether follow-ups are routed as coding or conceptual. GitHub Copilot's runtime does not accept images in this app, so an image turn on a Copilot Vision binding fails with a clear message; no other model is called.

## Study assistant (Cheap tier)

[ai/assist.rs](../src-tauri/src/ai/assist.rs) runs bounded, structured tasks on the saved Cheap model only. Each one sends a strict JSON schema (native structured output on OpenAI, Anthropic, and Gemini; a JSON-only instruction plus tolerant parsing on Copilot), is recorded in the usage ledger with the class, goes through the plan-only billing guard, and never falls back to another tier. Results are validated in Rust; nothing is written to the vault until the learner confirms it.

| Task                 | Trigger                                                            | Budget | On failure                                  |
| -------------------- | ------------------------------------------------------------------ | ------ | ------------------------------------------- |
| `recall_check`       | **Check attempt with AI** in the Review queue                      | 25 s   | Shows the error; the learner rates manually |
| `concept_extract`    | After a completed Teach or Measure answer                          | 30 s   | Silent; no proposals are shown              |
| `chain_suggest`      | **Auto-link chains with AI** in the Knowledge graph                | 30 s   | Shows the error                             |
| `query_expand`       | Every grounded chat turn and library search                        | 1.5 s  | Silent; literal search only                 |
| `trajectory_plan`    | After a completed Plan reply (≥300 characters)                     | 30 s   | Silent; the previous trajectory is kept     |
| `session_summary`    | Before a reply, when ≥4 older messages left the recent window      | 20 s   | Silent; recent turns only                   |
| `flashcard_generate` | **Generate flashcards** in the Review queue (Flashcards plugin on) | 40 s   | Shows the error; nothing is saved           |

Query expansion only runs when the Cheap binding is a ChatGPT-plan connection (or the isolated test server). Copilot's isolated runtime cannot start within 1.5 seconds, so Copilot setups always use literal search. Expansion merges up to eight sanitized one- or two-word terms into the FTS5 `bm25` query; offline, unconfigured, or slow setups search exactly as before.

### Math formatting

Every tier's system prompt and every phase's guidance require LaTeX for math: `$...$` inline and `$$...$$` for display equations, never plain-text ASCII math. The renderer also rewrites `\( \)` and `\[ \]` delimiters to dollar signs outside code, so math always reaches KaTeX. KaTeX is bundled and runs with `trust` off.

### Core plugins and routing

Drawings from the Drawing Pad are ordinary chat images, so a message carrying one routes to the Vision tier exactly like a pasted photo. Flashcard generation is one Cheap-tier task (above). Local code runs never call a model: they run a confirmed snippet with `node`, `python3` (`python` or `py` on Windows), or `rustc` on the learner's own computer.

## Stage 1: local detection

A bounded native detector checks explicit code fences/syntax, programming tasks/languages, nonprogramming contextual terms, saved session intent, and explicit conceptual pivots. It routes clear programming requests to Coding and conceptual questions to Strong. It avoids treating a calculus function, physics class, function notation, or a play script as a programming request. Coding intent persists across follow-up questions until the learner clearly changes subject.

**Force Coding** always selects the Coding binding for learner tutoring. The conceptual choice offered after an ambiguous failure does not override strong code signals.

## Stage 2: Cheap tie-breaker

Ambiguous terms such as recursion without enough context can invoke the selected Cheap model with a narrow classification purpose. It receives a bounded current question and the class title as untrusted data, requests a small JSON answer, and has a 1.5-second deadline:

```json
{ "tier": "coding", "reason": "Code-level explanation is needed." }
```

Only `coding` or `strong` and a short reason validate. Invalid JSON, invalid roles, provider errors, or deadline expiry preserve the learner question and ask for **Use Coding** or **Conceptual**. No tutoring call is made until the choice is resolved. Classifier usage is recorded separately, including unknown cost on timeout.

## Usage and persistence

Every dispatched operation first creates a pending row in local `usage.sqlite` with request/class/session/tier/model/catalog attribution. Completion stores reported token usage, operation status, and the estimate where possible. Interrupted pending rows become interrupted on startup; missing usage is not displayed as zero cost. Aggregates show session and class spend for this device and include classification, failed calls, and explicit retries.

ChatGPT and Copilot subscription operations retain reported tokens but have no invented USD price. Their replies identify plan usage. Google OAuth uses Cloud API billing and the same estimate rules as its API-key connection. ChatGPT's classifier requests also stream and omit unsupported API-only fields. Copilot uses Empty mode with tools denied and an exact selected-model allowlist, so the SDK cannot select an automatic fallback. Its account-provided catalog is cached separately in local `copilot-models.json` and validated before merging into the selectable catalog.

Portable session JSON lives under `sessions/<uuid>.json` in the selected class. A question and pending reply save before dispatch; final saves require the opened revision and preserve history. Stream checkpoints stay in local app support. Restart recovery restores the checkpoint and marks the reply interrupted. A conflicting final save preserves the received result locally and attempts a class conflict copy rather than overwriting another revision.

## Verified cases and remaining acceptance

Tests cover explicit Coding, noncoding false positives, sticky intent and pivots, Cheap-only classification, invalid classifier results, all-three-provider streaming, fragmented UTF-8, ignored hidden reasoning, usage merging, cancellation, HTTP failures, incomplete streams, duplicate prevention, setup/disconnect enforcement, schema drift, and stale revision recovery. The native Gemini fixture walkthrough verifies setup, badges, Markdown, Stop, and history.

Live account inference and real-account Keychain persistence remain to be accepted with the owner's in-app connection. Vision-to-Coding media handoff, source citations, ingestion costs, retrieval, and independent-device conflict handling require their later implementations and tests.

## Best model per tier (catalog 2026-12-13.1)

These are recommendations for the four bindings. The app never picks for you: each slot is assigned explicitly, and a model only appears if the connected account lists it. Production builds allow plan connections only (ChatGPT and GitHub Copilot); API-key and Google Cloud OAuth inference is blocked, so the second table applies to development and test builds.

### Plan-only (production)

| Tier   | ChatGPT plan                               | GitHub Copilot plan                                                | Why                                                                  |
| ------ | ------------------------------------------ | ------------------------------------------------------------------ | -------------------------------------------------------------------- |
| Strong | GPT-6.3 Astra (`high`; `xhigh` for proofs) | Claude Opus 5.5 if your Copilot list offers it, else GPT-6.3 Astra | Deepest reasoning for conceptual tutoring, diagnostics, and planning |
| Coding | GPT-6.2 Sol                                | Claude Sonnet 5.5                                                  | Strong code explanation and debugging at lower latency               |
| Vision | GPT-6.1 Terra                              | Claude Sonnet 5.5 or GPT-6.1 Terra                                 | Reliable reading of slides, handwriting, and diagrams                |
| Cheap  | GPT-6 Luna                                 | Claude Haiku 5.5 or GPT-6 Luna                                     | Fast, accurate enough for the 1.5 s classifier and extraction        |

Copilot premium models draw down the plan's included requests at their multiplier. College Companion refuses Copilot requests when paid overages are enabled or the included quota cannot be verified, so a heavier Strong model spends your allowance faster but never adds charges.

### API and alternative setups (development builds only)

| Tier   | Best quality     | Best value                       | Standard price, USD per 1M input / output |
| ------ | ---------------- | -------------------------------- | ----------------------------------------- |
| Strong | Claude Fable 5.2 | Claude Opus 5.5                  | 8 / 40; 4 / 20                            |
| Coding | Claude Opus 5.5  | Claude Sonnet 5.5 or GPT-6.2 Sol | 4 / 20; 2 / 10                            |
| Vision | Gemini 4 Neon    | Claude Sonnet 5.5                | 3 / 15; 2 / 10                            |
| Cheap  | Claude Haiku 5.5 | GPT-6 Luna                       | 0.10 / 0.50 (both)                        |

### Pricing sources and confidence

- Anthropic rates (Fable 5.2, Opus 5.5, Sonnet 5.5, Haiku 5.5) are Anthropic's first-party API list prices as of November 2026. Cache reads are the published rates; cache writes use the standard 1.25× five-minute write multiplier. Haiku 5.5's price applies to prompts up to 100K tokens.
- GPT-6.3 Astra was released December 11, 2026. Its $8 / $40 rate (cache read $0.40) comes from API aggregators and news coverage; OpenAI's own price page did not confirm it at the time of writing. Check it before relying on the estimate. GPT-6.2 Astra stays at `null` (unknown) as before.
- Gemini 4 sources disagree with each other, so the existing Gemini prices are unchanged. Plan connections show token counts with no invented USD price either way.
