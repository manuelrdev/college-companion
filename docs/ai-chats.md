# AI chats — macOS implementation and validation

The app now supports streaming text conversations through OpenAI, Anthropic, and Google Gemini. The owner's updated choice of Google Gemini replaces Grok. The original brief remains unchanged as historical input.

## Getting started

1. Open or create a class, then open **Models & providers**.
2. Choose an API provider, enter its key in the app, and click **Connect & check models**. This checks the account's model list; no course content is sent by this check.
3. Assign **Strong, Cheap, Vision, and Coding**, choose supported reasoning efforts, and save. All four assignments are required. One model can fill multiple roles when explicitly chosen.
4. Ask a question in the class workspace. Use **Think Out Loud** to include your own reasoning, **Force Coding** for a programming question, and **Stop** to preserve a partial reply.
5. Use the saved-session selector to reopen a conversation or **New session** to start another. Failed/stopped replies can be retried without duplicating the learner question.

ChatGPT and Google Gemini subscription rows lead to their API-key paths and account management. GitHub Copilot is shown as unavailable. Subscription plans do not automatically grant this app API inference or API credits. API keys should be entered in the app, never committed or shared in chat.

## Implemented behavior

- Rust performs model discovery and all inference; keys stay in macOS Keychain. The webview receives connection references and model metadata only.
- The editable, validated [model catalog](../model-catalog.json) supplies documented API IDs, role recommendations, image-input capability, supported effort settings, and optional standard paid token prices. Account discovery filters selectable models. **Edit catalog** creates a machine-local override; **Reload catalog** validates changes.
- Native routing reserves conceptual tutoring for Strong and programming for Coding. A bounded local detector handles clear cases; ambiguous intent uses Cheap only for classification JSON with a 1.5-second deadline. Failure asks the learner to choose; no cross-tier fallback occurs.
- OpenAI Responses, Anthropic Messages, and Gemini streaming protocols support incremental text, reported usage, redacted errors, cancellation, and partial-response preservation. Hidden provider reasoning is not displayed.
- Safe Markdown supports tables, fenced code, and user-clicked HTTPS links. Remote images, raw HTML, tool calls, and code execution are disabled.
- Sessions are portable JSON under each class's `sessions/` folder. Revision checks, immutable history, periodic local checkpoints, interrupted-reply recovery, and conflict preservation protect received text. Unsent prompt/reasoning drafts stay in the local webview store.
- A durable, device-local SQLite ledger records every dispatched operation, including classification, canceled calls, and retries. Costs are estimates using reported tokens and catalog prices. Missing usage/prices remain unknown; free tiers, credits, and billing adjustments may differ.
- Only the bounded conversation, learner profile/preferences, and selected class metadata go to the provider. No class-folder scan or file upload occurs during chat.

## Validation

The 7 frontend tests and 16 Rust tests cover setup gating, Gemini subscription UI, failed-send draft retention, streaming/Stop behavior, native tier isolation, fragmented UTF-8/SSE parsing, usage merging, strict classification, HTTP errors, incomplete streams, duplicate prevention, session recovery, stale revisions, schema drift, and disconnect/setup enforcement. Protocol integration tests exercise all three adapters through isolated local HTTP servers. TypeScript/Vite production build and strict Clippy checks also pass.

The separately bundled native test app was exercised with a Gemini fixture connection: connect → assign four roles → save → conceptual Strong reply → automatic Coding reply with Think Out Loud → conceptual pivot → Stop → new session → reopen history. Markdown tables/code rendered correctly. On-disk inspection found two completed replies and one canceled partial reply, matching the three ledger operations. No fixture key appeared in settings or vault files.

These tests use synthetic responses and credentials. A live provider response and real-account Keychain persistence have not been exercised without the owner's API key. Enter the key in the production app to perform that acceptance check.

## Remaining scope

Vision is configured and validated for image input, but attachments, OCR, PDF/audio/video ingestion, source citations, memory extraction, the interactive graph, Consult Memory, and the structured Measure → Plan → Teach → Practice engine are later milestones. Text chats teach from the supplied conversation; they do not claim access to unsupplied course files or memories. Cross-device reconciliation and Windows/iOS remain deferred.
