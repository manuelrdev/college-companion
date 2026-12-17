import { invoke, Channel } from "@tauri-apps/api/core";
import { z } from "zod";
import { citationSchema, phaseSchema, type Phase } from "./study-contracts";
import type { SearchScope } from "./contracts";

export const tiers = ["strong", "cheap", "vision", "coding"] as const;
export type Tier = (typeof tiers)[number];
export const apiProviderIds = ["openai", "anthropic", "gemini"] as const;
export const providerIds = [
  "openai",
  "anthropic",
  "gemini",
  "copilot",
] as const;
export type AuthMethod = "api-key" | "chatgpt" | "google" | "copilot";
export type SubscriptionMethod = Exclude<AuthMethod, "api-key">;
export type Provider = (typeof providerIds)[number];
export const providerNames: Record<Provider, string> = {
  openai: "OpenAI",
  anthropic: "Anthropic",
  gemini: "Google Gemini",
  copilot: "GitHub Copilot",
};
export const tierLabels: Record<Tier, string> = {
  strong: "Strong",
  cheap: "Cheap",
  vision: "Vision",
  coding: "Coding",
};
const modelSchema = z.object({
  id: z.string(),
  provider: z.enum(providerIds),
  apiId: z.string(),
  name: z.string(),
  recommendedTiers: z.array(z.enum(tiers)),
  strengths: z.array(z.string()),
  vision: z.boolean(),
  efforts: z.array(z.string()),
  pricing: z
    .object({
      input: z.number(),
      cachedInput: z.number(),
      cacheWrite: z.number(),
      output: z.number(),
    })
    .nullable(),
  documentationUrl: z.string(),
});
export type Model = z.infer<typeof modelSchema>;
const bindingSchema = z.object({
  connectionId: z.uuid(),
  modelId: z.string(),
  reasoningEffort: z.string().nullable(),
});
export type Binding = z.infer<typeof bindingSchema>;
const settingsSchema = z.object({
  strong: bindingSchema.nullable(),
  cheap: bindingSchema.nullable(),
  vision: bindingSchema.nullable(),
  coding: bindingSchema.nullable(),
});
export type ModelSettings = z.infer<typeof settingsSchema>;
const connectionSchema = z.object({
  id: z.uuid(),
  provider: z.enum(providerIds),
  label: z.string(),
  modelIds: z.array(z.string()),
  checkedAt: z.string(),
  authMethod: z
    .enum(["api-key", "chatgpt", "google", "copilot"])
    .default("api-key"),
  accountName: z.string().nullable().default(null),
});
export type Connection = z.infer<typeof connectionSchema>;
const statusSchema = z.object({
  revisionId: z.uuid(),
  connections: z.array(connectionSchema),
  models: settingsSchema,
  catalog: z.object({
    schemaVersion: z.literal(1),
    catalogVersion: z.string(),
    models: z.array(modelSchema),
  }),
  ready: z.boolean(),
  setupIssues: z.array(z.string()),
  testMode: z.boolean(),
  planOnly: z.boolean().default(true),
});
export type AiStatus = z.infer<typeof statusSchema>;
const usageSchema = z.object({
  inputTokens: z.number().nullable(),
  outputTokens: z.number().nullable(),
  cachedInputTokens: z.number(),
  cacheWriteTokens: z.number(),
  reasoningTokens: z.number(),
});
const attributionSchema = z.object({
  tier: z.enum(tiers),
  provider: z.enum(providerIds),
  modelId: z.string(),
  modelName: z.string(),
  reason: z.string(),
  authMethod: z
    .enum(["api-key", "chatgpt", "google", "copilot"])
    .default("api-key"),
});
export type Attribution = z.infer<typeof attributionSchema>;
export const imageAttachmentSchema = z.object({
  id: z.string().uuid(),
  mimeType: z.string(),
  size: z.number().int().nonnegative(),
});
export type ImageAttachment = z.infer<typeof imageAttachmentSchema>;
const messageSchema = z.object({
  id: z.uuid(),
  role: z.enum(["user", "assistant"]),
  content: z.string(),
  thinkOutLoud: z.string().nullable(),
  createdAt: z.string(),
  requestId: z.uuid(),
  status: z.enum(["pending", "complete", "failed", "canceled", "interrupted"]),
  attribution: attributionSchema.nullable(),
  error: z.string().nullable(),
  errorCode: z.string().nullable(),
  operationIds: z.array(z.uuid()),
  usage: usageSchema.nullable(),
  estimatedUsd: z.number().nullable(),
  confidence: z.enum(["low", "medium", "high"]).nullable().optional(),
  attachments: z.array(imageAttachmentSchema).optional(),
  context: z
    .object({
      budgetTokens: z.number().int(),
      approxTokens: z.number().int(),
      dagNodes: z.number().int(),
      sourceChunks: z.number().int(),
      recentTurns: z.number().int(),
      summarizedTurns: z.number().int(),
      trajectoryMilestones: z.number().int(),
    })
    .optional(),
});
export type ContextStats = NonNullable<
  z.infer<typeof messageSchema>["context"]
>;
export const masteryTierSchema = z.enum(["primer", "core", "mastery"]);
export type MasteryTier = z.infer<typeof masteryTierSchema>;
export const trajectorySchema = z.object({
  title: z.string(),
  milestones: z.array(
    z.object({
      id: z.uuid(),
      title: z.string(),
      stage: masteryTierSchema,
      focus: z.string().optional().default(""),
      covered: z.boolean().optional().default(false),
    }),
  ),
  updatedAt: z.string(),
});
export type Trajectory = z.infer<typeof trajectorySchema>;
export type ChatMessage = z.infer<typeof messageSchema>;
export const sessionSchema = z.object({
  schemaVersion: z.union([z.literal(1), z.literal(2)]),
  id: z.uuid(),
  revisionId: z.uuid(),
  parentRevisionIds: z.array(z.uuid()),
  createdAt: z.string(),
  updatedAt: z.string(),
  writerDeviceId: z.uuid(),
  classId: z.uuid(),
  title: z.string(),
  intent: z.enum(tiers).nullable(),
  messages: z.array(messageSchema),
  chapterId: z.uuid().nullable().optional(),
  phase: phaseSchema.optional(),
  citationMap: z.record(z.string(), citationSchema.array()).optional(),
  trajectory: trajectorySchema.optional(),
  summary: z
    .object({
      text: z.string(),
      throughMessageId: z.uuid(),
      summarizedMessages: z.number().int(),
      updatedAt: z.string(),
    })
    .optional(),
});
export type Session = z.infer<typeof sessionSchema>;
const sessionSummarySchema = z.object({
  id: z.uuid(),
  title: z.string(),
  updatedAt: z.string(),
  messageCount: z.number(),
});
export type SessionSummary = z.infer<typeof sessionSummarySchema>;
const spendSchema = z.object({
  knownEstimatedUsd: z.number(),
  unknownCostOperations: z.number(),
  operationCount: z.number(),
  inputTokens: z.number(),
  outputTokens: z.number(),
});
export type Spend = z.infer<typeof spendSchema>;
export const eventSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("started"), session: sessionSchema }),
  z.object({ type: z.literal("status"), label: z.string() }),
  z.object({ type: z.literal("routed"), attribution: attributionSchema }),
  z.object({ type: z.literal("delta"), text: z.string() }),
  z.object({
    type: z.literal("finished"),
    session: sessionSchema,
    spend: spendSchema,
    warning: z.string().nullable(),
  }),
]);
export type ChatEvent = z.infer<typeof eventSchema>;
export type RoutingMode = "auto" | "force-coding" | "conceptual";
export type SendInput = {
  classId: string;
  sessionId: string | null;
  expectedRevision: string | null;
  requestId: string;
  prompt: string;
  thinkOutLoud: string | null;
  mode: RoutingMode;
  retryMessageId: string | null;
  chapterId?: string | null;
  phase?: Phase;
  memoryScope?: SearchScope | null;
  /** Structured confidence for Measure and Practice answers. */
  confidence?: "low" | "medium" | "high" | null;
  /** Images stored with `aiApi.addImage`; they route the turn to Vision. */
  attachmentIds?: string[];
  /** Grounds a "Fix in chat" turn in a saved idea's own sources. */
  propositionId?: string | null;
};
export const aiApi = {
  subscriptionSetup: async () =>
    subscriptionSetupSchema.parse(await invoke("ai_subscription_setup")),
  configureGithub: async (clientId: string) =>
    subscriptionSetupSchema.parse(
      await invoke("ai_configure_github_oauth", { clientId }),
    ),
  importGoogle: async () =>
    subscriptionSetupSchema
      .nullable()
      .parse(await invoke("ai_import_google_oauth")),
  connectSubscription: async (
    method: SubscriptionMethod,
    onEvent: (event: SignInEvent) => void,
  ) => {
    const channel = new Channel<unknown>();
    channel.onmessage = (value) => onEvent(signInEventSchema.parse(value));
    return statusSchema.parse(
      await invoke("ai_connect_subscription", { method, onEvent: channel }),
    );
  },
  cancelSignIn: async () => {
    await invoke("ai_cancel_sign_in");
  },
  status: async () => statusSchema.parse(await invoke("ai_status")),
  connect: async (provider: Provider, label: string, apiKey: string) =>
    statusSchema.parse(
      await invoke("ai_connect", { input: { provider, label, apiKey } }),
    ),
  refreshConnection: async (id: string) =>
    statusSchema.parse(await invoke("ai_refresh_connection", { id })),
  disconnect: async (id: string) =>
    statusSchema.parse(await invoke("ai_disconnect", { id })),
  saveModels: async (models: ModelSettings, expectedRevision: string) =>
    statusSchema.parse(
      await invoke("ai_save_models", { models, expectedRevision }),
    ),
  reloadCatalog: async () =>
    statusSchema.parse(await invoke("ai_reload_catalog")),
  sessions: async (classId: string) =>
    z
      .object({
        sessions: z.array(sessionSummarySchema),
        warnings: z.array(z.string()),
      })
      .parse(await invoke("ai_list_sessions", { classId })),
  loadSession: async (classId: string, sessionId: string) =>
    sessionSchema.parse(
      await invoke("ai_load_session", { classId, sessionId }),
    ),
  spend: async (classId: string, sessionId: string | null = null) =>
    spendSchema.parse(await invoke("ai_spend", { classId, sessionId })),
  send: async (input: SendInput, onEvent: (event: ChatEvent) => void) => {
    const channel = new Channel<unknown>();
    channel.onmessage = (value) => onEvent(eventSchema.parse(value));
    return sessionSchema.parse(
      await invoke("ai_send", { input, onEvent: channel }),
    );
  },
  cancel: async (requestId: string) => {
    await invoke("ai_cancel", { requestId });
  },
  addImage: async (classId: string, data: string) =>
    imageAttachmentSchema.parse(
      await invoke("chat_image_add", { classId, data }),
    ),
  readImage: async (classId: string, id: string) =>
    z.string().parse(await invoke("chat_image_read", { classId, id })),
  manage: async (destination: string) => {
    await invoke("ai_manage", { destination });
  },
  openLink: async (url: string) => {
    await invoke("ai_open_link", { url });
  },
};
const subscriptionSetupSchema = z.object({
  googleConfigured: z.boolean(),
  googleProject: z.string().nullable(),
  githubClientId: z.string().nullable(),
  githubClientIdBuiltIn: z.boolean().optional().default(false),
});
/** Trims whitespace and accidental surrounding quotes from a pasted GitHub Client ID. */
export function cleanClientId(raw: string) {
  let value = raw.trim();
  for (;;) {
    const next = value
      .replace(
        /^["'`\u201C\u201D\u2018\u2019]+|["'`\u201C\u201D\u2018\u2019]+$/g,
        "",
      )
      .trim();
    if (next === value) return value;
    value = next;
  }
}
export function isClientIdShape(value: string) {
  return /^[A-Za-z0-9._-]{8,160}$/.test(value);
}
/** GitHub errors the learner can fix by correcting the Client ID or OAuth app settings. */
export const githubSetupErrorCodes = [
  "oauth_github_client_id",
  "oauth_github_device_flow_disabled",
  "oauth_github_unauthorized",
] as const;
export type SubscriptionSetup = z.infer<typeof subscriptionSetupSchema>;
const signInEventSchema = z.object({
  label: z.string(),
  deviceCode: z.string().nullable(),
});
export type SignInEvent = z.infer<typeof signInEventSchema>;
export function availableModels(status: AiStatus, tier: Tier) {
  return status.connections.flatMap((connection) =>
    status.catalog.models
      .filter(
        (model) =>
          (!status.planOnly ||
            connection.authMethod === "chatgpt" ||
            connection.authMethod === "copilot") &&
          model.provider === connection.provider &&
          (tier !== "vision" || model.vision) &&
          connection.modelIds.some(
            (id) => id === model.apiId || id.startsWith(`${model.apiId}-`),
          ),
      )
      .map((model) => ({ connection, model })),
  );
}
export function spendLabel(spend: Spend | null) {
  if (!spend || spend.operationCount === 0) return "No AI usage";
  const known = spend.knownEstimatedUsd;
  const usd = known < 0.01 ? known.toFixed(4) : known.toFixed(2);
  if (spend.unknownCostOperations === spend.operationCount)
    return "Cost unavailable";
  return `~$${usd}${spend.unknownCostOperations ? " + unknown" : ""}`;
}
