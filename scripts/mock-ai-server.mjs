// Explicit local development fixture. Production builds cannot use this transport.
import http from "node:http";
import { readFile } from "node:fs/promises";
const catalog = JSON.parse(
  await readFile(new URL("../model-catalog.json", import.meta.url), "utf8"),
);
const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  const provider = url.pathname.split("/")[1];
  if (!["openai", "anthropic", "gemini"].includes(provider)) {
    res.writeHead(404).end();
    return;
  }
  const key =
    req.headers.authorization ??
    req.headers["x-api-key"] ??
    req.headers["x-goog-api-key"];
  if (!key || String(key).includes("invalid")) {
    res.writeHead(401, { "content-type": "application/json" }).end("{}");
    return;
  }
  if (req.method === "GET") {
    const models = catalog.models.filter(
      (model) => model.provider === provider,
    );
    res
      .writeHead(200, { "content-type": "application/json" })
      .end(
        JSON.stringify(
          provider === "gemini"
            ? {
                models: models.map((model) => ({
                  name: `models/${model.apiId}`,
                  supportedGenerationMethods: ["generateContent"],
                })),
              }
            : {
                data: models.map((model) => ({ id: model.apiId })),
                has_more: false,
              },
        ),
      );
    return;
  }
  let raw = "";
  for await (const chunk of req) {
    raw += chunk;
    if (raw.length > 500000) {
      res.writeHead(413).end();
      return;
    }
  }
  let body;
  try {
    body = JSON.parse(raw);
  } catch {
    res.writeHead(400).end();
    return;
  }
  const classifier =
    body.stream === false || url.pathname.endsWith(":generateContent");
  const context = JSON.stringify(body);
  if (context.includes("rate limit test")) {
    res.writeHead(429, { "content-type": "application/json" }).end("{}");
    return;
  }
  if (classifier) {
    const text = JSON.stringify(structuredFixture(context));
    const answer =
      provider === "openai"
        ? {
            status: "completed",
            output: [{ content: [{ text }] }],
            usage: { input_tokens: 24, output_tokens: 14 },
          }
        : provider === "anthropic"
          ? {
              content: [{ type: "text", text }],
              usage: { input_tokens: 24, output_tokens: 14 },
            }
          : {
              candidates: [
                { content: { parts: [{ text }] }, finishReason: "STOP" },
              ],
              usageMetadata: { promptTokenCount: 24, candidatesTokenCount: 14 },
            };
    res
      .writeHead(200, { "content-type": "application/json" })
      .end(JSON.stringify(answer));
    return;
  }
  const system =
    provider === "openai"
      ? body.input?.[0]?.content
      : provider === "anthropic"
        ? body.system
        : body.systemInstruction?.parts?.[0]?.text;
  const coding = String(system).includes("role for this turn is coding");
  const text = coding
    ? "## Let’s trace it together\n\nHere is a small recursive example:\n\n```python\ndef factorial(n):\n    if n <= 1:\n        return 1\n    return n * factorial(n - 1)\n```\n\nThe **base case** stops the recursion. Each call reduces the problem by one.\n\nFor `factorial(3)`, the calls unwind as `3 × 2 × 1 = 6`.\n\nWhat would happen if the base case were missing?\n\n*This is an isolated test response.*"
    : "## Momentum connects mass and motion\n\nMomentum is the product of mass and velocity: **p = m × v**.\n\nA 2 kg object moving at 3 m/s has momentum of **6 kg·m/s**. The direction matters because velocity is a vector.\n\n| Quantity | Value |\n| --- | --- |\n| Mass | 2 kg |\n| Velocity | 3 m/s |\n| Momentum | 6 kg·m/s |\n\nIf the velocity doubles while mass stays the same, what happens to momentum?\n\n*This is an isolated test response.*";
  res.writeHead(200, {
    "content-type": "text/event-stream",
    "cache-control": "no-cache",
    connection: "close",
  });
  const event = (value) => res.write(`data: ${JSON.stringify(value)}\n\n`);
  if (provider === "anthropic")
    event({
      type: "message_start",
      message: { usage: { input_tokens: 120, output_tokens: 0 } },
    });
  const parts = text.match(/[\s\S]{1,16}/g) ?? [];
  let index = 0;
  const timer = setInterval(
    () => {
      if (index < parts.length) {
        const part = parts[index++];
        event(
          provider === "openai"
            ? { type: "response.output_text.delta", delta: part }
            : provider === "anthropic"
              ? {
                  type: "content_block_delta",
                  delta: { type: "text_delta", text: part },
                }
              : { candidates: [{ content: { parts: [{ text: part }] } }] },
        );
        return;
      }
      clearInterval(timer);
      if (provider === "openai")
        event({
          type: "response.completed",
          response: {
            usage: {
              input_tokens: 120,
              output_tokens: 96,
              input_tokens_details: { cached_tokens: 20 },
            },
          },
        });
      else if (provider === "anthropic") {
        event({ type: "message_delta", usage: { output_tokens: 96 } });
        event({ type: "message_stop" });
      } else
        event({
          candidates: [{ finishReason: "STOP" }],
          usageMetadata: {
            promptTokenCount: 120,
            candidatesTokenCount: 80,
            thoughtsTokenCount: 16,
            cachedContentTokenCount: 20,
          },
        });
      res.end();
    },
    context.includes("slow response") ? 180 : 25,
  );
  res.on("close", () => clearInterval(timer));
});
server.listen(0, "127.0.0.1", () =>
  console.log(
    `Isolated fixture API: http://127.0.0.1:${server.address().port}`,
  ),
);

// Synthetic structured answers for the Cheap-tier study assistant tasks.
function structuredFixture(context) {
  if (context.includes("Task: recall_check"))
    return {
      suggestedRating: "hard",
      feedback:
        "You have the right quantities, but impulse equals the change in momentum, not energy.",
      missingPoint: "J = F·Δt = Δp",
    };
  if (context.includes("Task: query_expand"))
    return { terms: ["impulse", "momentum", "collision", "force", "velocity"] };
  if (context.includes("Task: concept_extract"))
    return {
      concepts: [
        {
          title: "Momentum is mass times velocity",
          body: "Momentum p = m·v is a vector, so its direction follows the velocity.",
          citationLabels: [],
        },
        {
          title: "Doubling speed doubles momentum",
          body: "With mass fixed, momentum is proportional to velocity.",
          citationLabels: [],
        },
      ],
      links: [
        {
          title: "From velocity to momentum",
          explanation: "Momentum depends on velocity, so changing speed changes momentum in proportion.",
          steps: ["new:0", "new:1"],
        },
      ],
    };
  if (context.includes("Task: chain_suggest")) {
    const ids = [
      ...new Set(
        context.match(
          /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/g,
        ) ?? [],
      ),
    ];
    return ids.length >= 3
      ? {
          chains: [
            {
              title: "From force to momentum change",
              explanation:
                "A net force acting over time is an impulse, and impulse changes momentum.",
              steps: ids.slice(0, 3),
            },
          ],
        }
      : { chains: [] };
  }
  return {
    tier: "coding",
    reason: "This fixture identifies code-level recursion tutoring.",
  };
}
