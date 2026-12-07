import type { AiStatus, Model, Session, Spend } from "../lib/ai";
export const uuid = (n: number) =>
  `00000000-0000-4000-8000-${n.toString().padStart(12, "0")}`;
export const zeroSpend: Spend = {
  knownEstimatedUsd: 0,
  unknownCostOperations: 0,
  operationCount: 0,
  inputTokens: 0,
  outputTokens: 0,
};
export function aiFixture(assigned = false): AiStatus {
  const model = (
    apiId: string,
    name: string,
    recommendedTiers: Model["recommendedTiers"],
  ): Model => ({
    id: `gemini:${apiId}`,
    provider: "gemini",
    apiId,
    name,
    recommendedTiers,
    strengths: ["test fixture"],
    vision: true,
    efforts: ["low", "medium", "high", "xhigh"],
    pricing: null,
    documentationUrl: "https://example.com",
  });
  const models = [
    model("gemini-4-carbon", "Gemini 4 Carbon", ["strong"]),
    model("gemini-4-hydrogen", "Gemini 4 Hydrogen", ["cheap"]),
    model("gemini-4-neon", "Gemini 4 Neon", ["vision", "coding"]),
  ];
  const binding = (id: string) => ({
    connectionId: uuid(1),
    modelId: `gemini:${id}`,
    reasoningEffort: "medium",
  });
  return {
    revisionId: uuid(2),
    connections: [
      {
        id: uuid(1),
        provider: "gemini",
        label: "Synthetic account",
        modelIds: models.map((m) => m.apiId),
        checkedAt: "2026-12-05T20:00:00Z",
        authMethod: "api-key",
        accountName: null,
      },
    ],
    catalog: { schemaVersion: 1, catalogVersion: "fixture", models },
    models: assigned
      ? {
          strong: binding("gemini-4-carbon"),
          cheap: binding("gemini-4-hydrogen"),
          vision: binding("gemini-4-neon"),
          coding: binding("gemini-4-neon"),
        }
      : { strong: null, cheap: null, vision: null, coding: null },
    ready: assigned,
    setupIssues: [],
    testMode: false,
    planOnly: false,
  };
}
export function sessionFixture(prompt = "Explain momentum"): Session {
  return {
    schemaVersion: 1,
    id: uuid(3),
    revisionId: uuid(4),
    parentRevisionIds: [],
    createdAt: "2026-12-05T20:00:00Z",
    updatedAt: "2026-12-05T20:00:00Z",
    writerDeviceId: uuid(5),
    classId: uuid(6),
    title: prompt,
    intent: "strong",
    messages: [
      {
        id: uuid(7),
        role: "user",
        content: prompt,
        thinkOutLoud: null,
        createdAt: "2026-12-05T20:00:00Z",
        requestId: uuid(9),
        status: "complete",
        attribution: null,
        error: null,
        errorCode: null,
        operationIds: [],
        usage: null,
        estimatedUsd: null,
      },
      {
        id: uuid(8),
        role: "assistant",
        content: "",
        thinkOutLoud: null,
        createdAt: "2026-12-05T20:00:01Z",
        requestId: uuid(9),
        status: "pending",
        attribution: {
          tier: "strong",
          provider: "gemini",
          modelId: "gemini-4-carbon",
          modelName: "Gemini 4 Carbon",
          reason: "Conceptual question",
          authMethod: "api-key",
        },
        error: null,
        errorCode: null,
        operationIds: [],
        usage: null,
        estimatedUsd: null,
      },
    ],
  };
}
