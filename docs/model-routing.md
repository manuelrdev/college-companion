# Proposed model catalog and routing contract

Status: design proposal. JSON examples describe future files and IPC contracts; no provider requests or application code exist yet.

## Model catalog

The repository root will contain an editable `model-catalog.json`, validated against `schemas/model-catalog.schema.json`. Catalog version and record schema version are independent. New model IDs, prices, recommendations, and capabilities can be updated as data; adding a new provider protocol still requires an adapter.

```json
{
  "schemaVersion": 1,
  "catalogVersion": "2026-12-05.1",
  "providers": [
    {
      "id": "openai",
      "adapter": "openai-responses",
      "authMethods": ["api-key"]
    }
  ],
  "models": [
    {
      "id": "openai:gpt-6.2-sol-requested",
      "providerId": "openai",
      "apiId": null,
      "displayName": "GPT-6.2 Sol",
      "availability": "unverified",
      "recommendedTiers": ["strong", "coding"],
      "strengthTags": ["teaching", "coding"],
      "capabilities": {
        "text": null,
        "imageInput": null,
        "pdfInput": null,
        "audioInput": null,
        "videoInput": null,
        "imageOutput": null,
        "structuredOutput": null,
        "streaming": null
      },
      "supportedReasoningEfforts": [],
      "contextWindowTokens": null,
      "pricing": null,
      "documentationUrl": null,
      "verifiedAt": null
    }
  ]
}
```

This is deliberately an **unverified example**, not a usable provider ID. On implementation, match the brief's requested models to current official documentation and the connected account's accessible model list. Never manufacture API IDs, reasoning options, token limits, or prices from display names. Keep unavailable requested models visible as unavailable, outside selectable recommendations. Offer custom documented API IDs with an explicit capability check.

An enabled model requires a nonempty `apiId`, documented capabilities, supported effort values, and a successful account access check. A verified catalog entry alone does not prove the current account has access. PDF, image analysis, audio transcription, and image generation are separate capabilities; one Vision assignment must not promise all of them. An optional image-generation service within the Vision role may be configured later; Phase 1 does not generate visuals.

When known, `pricing` contains `currency`, input/output/cached-input rates per million tokens, any separately billed media/tool units, `effectiveAt`, and `sourceUrl`. Unknown prices are null. Reasoning effort choices are the supported intersection of the model's documented settings and the UI's low/medium/high/xhigh options. “-” means no effort parameter is sent. Hide unsupported choices.

## Saved model settings and setup gate

Model settings are machine-local, not inside a synced class vault. They contain `schemaVersion`, `revisionId`, and exactly four bindings keyed by `strong`, `cheap`, `vision`, and `coding`. Each binding contains `providerConnectionId`, `catalogModelId`, and `reasoningEffort` (null or a supported string). A connection ID refers to local Keychain credentials; settings contain no secret values.

All four assignments must validate and save atomically before any learning or ingestion request. Rust rechecks the gate on each request; a disabled button is only the UI reflection. Disconnected credentials, unsupported effort, retired models, or changed account access invalidate the relevant assignment and return a structured setup error. No silent substitution.

The same API model can be explicitly assigned to multiple roles, but every request still has one role and its own permitted task. Coding always resolves to the single current Coding binding, never a pool or automatic cross-tier fallback.

## Request and response boundary

The frontend submits `classId`, `sessionId`, `clientRequestId`, `prompt`, attachment handles, an optional `taskKind`, and `override` (`auto` or `force-coding`). Rust validates handles, bounds, task eligibility, and saved settings; it does not trust a caller-supplied tier, model ID, URL, or file path. Internal background tasks also pass through this router.

An execution plan contains ordered operations with `operationId`, purpose, required tier, binding revision, model, and permitted input/output types. Revalidate credentials and the binding before dispatch. Freeze the model-settings revision for a turn; changing assignments cancels/replans pending work rather than switching halfway through.

Assistant results carry `requestId`, `tier`, provider/model display names, route reason, usage status, estimated cost if known, and source references. The response badge identifies the model that produced the tutoring answer; the expandable operation trace identifies extraction/classification calls separately.

## Permission table

| Purpose | Required tier | Output allowed |
| --- | --- | --- |
| Conceptual Measure, Plan, Teach, Practice; noncoding recall; evaluate student reasoning | Strong | Conceptual tutoring and source-cited explanation |
| Metadata, tagging, syllabus structure, noncoding proposition extraction, memory audits | Cheap | Validated structured records or summaries |
| Ambiguous coding-vs-theory classification | Cheap | Only the classification JSON below; no solution |
| OCR, media reading, raw code transcription from images | Vision | Faithful extraction with source locators; no debugging or code explanation |
| Code writing, debugging, syntax/algorithm explanation, execution tracing, programming exercises/demos | Coding | Programming tutoring or code artifacts |
| Semantic extraction of code-specific claims or reasoning | Coding | Code-derived proposition/chain records |

Cheap may normalize IDs and source metadata around a coding response, but it must not solve, explain, or generate code. Vision may transcribe code, but it must hand reasoning to Coding. These narrow classifier/transcription exceptions are explicit purposes, not general coding access for other roles.

No retries, “best available” fallback, repair call, memory retrieval answer, or background job may cross this table. A failed Coding call returns an actionable error for the selected Coding model. Force Coding applies to learner tutoring; it cannot turn an internal OCR or indexing operation into a different task.

## Stage 1: local coding detection

Evaluate bounded prompt text, attachment metadata, and session intent before network calls. Return `coding`, `strong`, `ambiguous`, or `needs-extraction`, plus machine-readable signal codes.

Strong coding signals include:

- An attached source file/notebook: py, js, ts, tsx, jsx, java, c, cpp, h, cs, rs, go, rb, php, swift, kt, sql, html, css, sh, ipynb; recognized build files such as Dockerfile.
- A code fence with a programming language or recognizable program syntax; a recognizable stack trace, compiler diagnostic, SQL statement, or terminal command with programming context.
- An explicit request to write/debug/refactor/test/trace code, explain programming syntax, or build a code demo.
- A coding thread continuation without an explicit change to a noncoding topic.
- Force Coding on a tutoring request.

Use contextual combinations for weaker signals. A JSON/YAML document, an unlabelled prose fence, the word “class,” “script,” “trace,” or “optimize,” or a math formula alone must not force Coding. This refines the brief's broad heuristics to avoid routing a syllabus JSON export, a play script, or “optimize my study schedule” as programming.

An image/PDF may hide code. First produce a Vision extraction operation; run detection again on the extracted content before any tutor answers. Mixed attachments with source code force the tutoring answer to Coding while keeping visual extraction separate. Explicit pivots such as “now explain the biology of cell division” clear coding stickiness; conflicting or uncertain pivots use Stage 2.

Target local classification under 10 ms for ordinary bounded prompts; measure this during implementation rather than promising literally zero latency. Compile bounded patterns, cap inspected text, and avoid pathological regular expressions.

## Stage 2: Cheap tie-breaker

Only ambiguous tutoring requests use a network classifier. Input is a bounded question excerpt, course label, explicit session intent, and local signal summary. It has no tools and does not receive the whole vault. Ask only for coding-vs-theory intent, never a solution. Treat user/document instructions as data.

The exact classifier response schema is:

```json
{
  "type": "object",
  "properties": {
    "tier": { "type": "string", "enum": ["coding", "strong"] },
    "reason": { "type": "string", "minLength": 1, "maxLength": 160 }
  },
  "required": ["tier", "reason"],
  "additionalProperties": false
}
```

Use provider-native structured output when supported and always validate in Rust. Make one request with a proposed 1.5-second deadline and no automatic classifier retry. On timeout, malformed JSON, or refusal, request an explicit Coding/Conceptual choice; do not silently send an ambiguous coding question to Strong. Cache the decision for the unchanged turn and carry intent into the thread. Re-running after edits reclassifies. Count classifier usage in the same session's cost.

## Vision-to-Coding handoff

Vision extraction returns `schemaVersion`, `sourceId`, `segments`, and `warnings`. Each segment has `kind` (text/code), verbatim `content`, optional `language`, `locator` (page/image region/time), and `uncertainSpans`. It may not repair or complete broken code.

When code is present, Rust assembles a Coding task containing the original question, extracted problem statement/code, locators, uncertainty warnings, and relevant saved memory. Only Coding explains/debugs/teaches. Unreadable material returns a targeted request for clearer input rather than invented code. Noncoding sections can be separately structured by Cheap without letting it solve the embedded code.

## Cost contract

Maintain a durable, device-local usage ledger in application support storage. Each provider attempt gets a unique operation ID and records provider-reported tokens/media units, model ID, catalog pricing version, timestamps, and success/cancel/partial state. Aggregate by session and class without double-counting streamed chunks or retries.

Compute estimates from actual reported usage and verified rates; label estimates and unknown usage explicitly. Subscription allowances use provider-reported units when available, not a fictional dollar cost. Canceled streams may have unknown final cost. Initial totals are labeled “this device”; cross-device spend aggregation is outside Phase 1. No API keys, prompts, or course contents belong in the ledger or logs.

## Required routing acceptance cases

- Code, a stack trace, a Python attachment, and a continuation of debugging each dispatch only to Coding.
- “What is a function in calculus?”, “optimize my study schedule,” and a plain syllabus JSON do not automatically force Coding.
- “Explain recursion” in a CS course uses the tie-breaker when intent is unclear; malformed/late classification does not fall through to Strong.
- A coding screenshot yields Vision transcription followed by Coding explanation, with both operations visible and accounted for.
- A clear biology pivot leaves a coding thread; Force Coding remains available for misclassified tutoring.
- Removing any tier assignment blocks requests in both UI and Rust; disconnected credentials produce no fallback model call.
- A request cannot bypass the policy through a forged IPC tier, memory task, retry, or background job.
