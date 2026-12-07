# AI chats — macOS implementation and validation

**Current production policy:** The owner requires existing plan allowances with no extra charges. API-key and Google Cloud OAuth dispatch are blocked in native code. Use ChatGPT or Copilot account authorization; Copilot requests additionally require verifiable included quota with overages disabled. The direct API adapters below remain covered by isolated protocol fixtures and cannot be enabled from this build's UI. See [plan-only policy](provider-authorization.md#plan-only-policy-for-this-personal-build).

The app supports streaming text conversations through OpenAI, Anthropic, and Google Gemini API keys, plus account authorization for ChatGPT, Google Gemini, and GitHub Copilot. Google and GitHub require app registration before sign-in. Google Gemini replaces Grok; the original brief is preserved as historical input.

## Getting started

1. Open or create a class, then open **Models & providers**.
2. Click **Add provider** for a searchable API-provider list, then enter a key and click **Connect & check models**. Alternatively, use a subscription/account **Connect** button for browser authorization. See [registration and authorization](provider-authorization.md). Model discovery sends no course content.
3. Assign **Strong, Cheap, Vision, and Coding**, choose supported reasoning efforts, and save. All four assignments are required. One model can fill multiple roles when explicitly chosen.
4. Ask a question in the class workspace. Use **Think Out Loud** to include your own reasoning, **Force Coding** for a programming question, and **Stop** to preserve a partial reply.
5. Use the saved-session selector to reopen a conversation or **New session** to start another. Failed/stopped replies can be retried without duplicating the learner question.

ChatGPT can authorize eligible plan usage directly. Copilot authorization uses the official SDK and the account's Copilot entitlement. Google account authorization connects the Gemini API to the selected Cloud project; Google One allowances and API billing remain separate. API keys remain available as a separate connection method and should be entered only in the app.

## Implemented behavior

- Rust performs model discovery and all inference; keys stay in macOS Keychain. The webview receives connection references and model metadata only.
- OAuth uses the system browser, fresh state/PKCE, validated account identity, and Keychain token storage. Refreshes are serialized and a failed/canceled new sign-in preserves existing connections. Copilot uses the official SDK in Empty mode with no host tools, ambient sign-in, or automatic model fallback.
- The editable, validated [model catalog](../model-catalog.json) supplies documented API IDs, role recommendations, image-input capability, supported effort settings, and optional standard paid token prices. Account discovery filters selectable models. **Edit catalog** creates a machine-local override; **Reload catalog** validates changes.
- Native routing reserves conceptual tutoring for Strong and programming for Coding. A bounded local detector handles clear cases; ambiguous intent uses Cheap only for classification JSON with a 1.5-second deadline. Failure asks the learner to choose; no cross-tier fallback occurs.
- OpenAI Responses, Anthropic Messages, and Gemini streaming protocols support incremental text, reported usage, redacted errors, cancellation, and partial-response preservation. Hidden provider reasoning is not displayed.
- Safe Markdown supports tables, fenced code, and user-clicked HTTPS links. Remote images, raw HTML, tool calls, and code execution are disabled.
- Sessions are portable JSON under each class's `sessions/` folder. Revision checks, immutable history, periodic local checkpoints, interrupted-reply recovery, and conflict preservation protect received text. Unsent prompt/reasoning drafts stay in the local webview store.
- A durable, device-local SQLite ledger records every dispatched operation, including classification, canceled calls, and retries. Costs are estimates using reported tokens and catalog prices. Missing usage/prices remain unknown; free tiers, credits, and billing adjustments may differ.
- Only the bounded conversation, learner profile/preferences, and selected class metadata go to the provider. No class-folder scan or file upload occurs during chat.

## Validation

Automated checks cover setup gating, searchable provider selection, account authorization UI, failed-send draft retention, streaming/Stop, tier isolation, UTF-8/SSE parsing, usage, strict classification, HTTP failures, duplicate prevention, recovery, schema drift, and disconnect enforcement. OAuth checks reject wrong-state/duplicate callbacks and client swaps; credentials-import tests verify secrets stay out of settings. Copilot checks exclude hidden reasoning, tools, ambient authentication, and cross-model fallback. Protocol fixtures exercise the three direct API adapters. Live subscription acceptance requires the owner's consent and registered Google/GitHub apps.

The separately bundled native test app was exercised with a Gemini fixture connection: connect → assign four roles → save → conceptual Strong reply → automatic Coding reply with Think Out Loud → conceptual pivot → Stop → new session → reopen history. Markdown tables/code rendered correctly. On-disk inspection found two completed replies and one canceled partial reply, matching the three ledger operations. No fixture key appeared in settings or vault files.

These tests use synthetic responses and credentials. A live provider response and real-account Keychain persistence have not been exercised without the owner's API key. Enter the key in the production app to perform that acceptance check.

## Remaining scope

Vision is configured and validated for image input, but attachments, OCR, PDF/audio/video ingestion, source citations, memory extraction, the interactive graph, Consult Memory, and the structured Measure → Plan → Teach → Practice engine are later milestones. Text chats teach from the supplied conversation; they do not claim access to unsupplied course files or memories. Cross-device reconciliation and Windows/iOS remain deferred.
