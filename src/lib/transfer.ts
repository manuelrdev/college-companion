import { Channel, invoke } from "@tauri-apps/api/core";
import { z } from "zod";
import { bootstrapSchema } from "./contracts";
const configSchema = z.object({
  enabled: z.boolean(),
  lanEnabled: z.boolean(),
  bridgePath: z.string().nullable(),
  deviceName: z.string(),
});
const stateSchema = z
  .object({
    sha256: z.string(),
    size: z.number(),
    revisionId: z.string(),
    tombstone: z.boolean(),
  })
  .passthrough();
export const syncStatusSchema = z.object({
  config: configSchema,
  label: z.string(),
  detail: z.string(),
  lastSuccess: z.string().nullable(),
  defaultBridge: z.string().nullable(),
  defaultBridgeProvider: z.string().nullable().optional(),
  lanPort: z.number().nullable(),
  libraryId: z.string().nullable(),
  peers: z.array(
    z.object({ id: z.string(), name: z.string(), endpoint: z.string() }),
  ),
  discovered: z.array(
    z.object({ name: z.string(), address: z.string(), deviceId: z.string() }),
  ),
  conflicts: z.array(
    z.object({
      id: z.string(),
      path: z.string(),
      peer: z.string(),
      local: stateSchema,
      remote: stateSchema,
      copyPath: z.string().nullable(),
    }),
  ),
  deleted: z.array(
    z.object({ id: z.string(), path: z.string(), deletedAt: z.string() }),
  ),
});
export type SyncStatus = z.infer<typeof syncStatusSchema>;
export type SyncConfig = z.infer<typeof configSchema>;
const inspectionSchema = z.object({
  handle: z.string(),
  label: z.string(),
  scope: z.enum(["class", "semester", "library"]),
  classes: z.string().array(),
  semesters: z.string().array(),
  bytes: z.number(),
  collisionCount: z.number(),
  canOpenLibrary: z.boolean(),
});
export type Inspection = z.infer<typeof inspectionSchema>;
const setupProgressSchema = z.object({
  stage: z.enum([
    "connecting",
    "preparing",
    "downloading",
    "verifying",
    "opening",
    "pairing",
  ]),
  received: z.number(),
  total: z.number().nullable(),
});
export type SetupProgress = z.infer<typeof setupProgressSchema>;
export const workspaceTabs = [
  "sessions",
  "chapters",
  "ideas",
  "review",
] as const;
export type WorkspaceTab = (typeof workspaceTabs)[number];
export const resumePlaceSchema = z.object({
  semesterId: z.uuid().nullable(),
  classId: z.uuid(),
  sessionId: z.uuid().nullable(),
  chapterId: z.uuid().nullable(),
  phase: z.enum(["measure", "plan", "teach", "practice"]),
  workspaceTab: z.enum(workspaceTabs),
});
export type ResumePlace = z.infer<typeof resumePlaceSchema>;
export const resumeStateSchema = resumePlaceSchema.extend({
  schemaVersion: z.literal(1),
  deviceId: z.uuid(),
  deviceName: z.string(),
  updatedAt: z.string(),
});
export type ResumeState = z.infer<typeof resumeStateSchema>;
export const resumeApi = {
  save: async (place: ResumePlace) => {
    await invoke("resume_save", { place });
  },
  latest: async () =>
    resumeStateSchema.nullable().parse(await invoke("resume_latest")),
};
export const transferApi = {
  setupOffer: async () =>
    z
      .object({
        codes: z.string().array().min(1),
        expiresInSeconds: z.number(),
      })
      .parse(await invoke("sync_setup_offer")),
  setupRevoke: async () => {
    await invoke("sync_setup_revoke");
  },
  setupReceive: async (
    code: string,
    handle: string,
    onProgress: (event: SetupProgress) => void,
  ) => {
    const channel = new Channel<unknown>();
    channel.onmessage = (event) => {
      const parsed = setupProgressSchema.safeParse(event);
      if (parsed.success) onProgress(parsed.data);
    };
    return bootstrapSchema.parse(
      await invoke("sync_setup_receive", { code, handle, onEvent: channel }),
    );
  },
  export: async (
    scope: "class" | "semester" | "library",
    id: string | null = null,
  ) =>
    z
      .string()
      .nullable()
      .parse(await invoke("bundle_export", { scope, id })),
  inspect: async () =>
    inspectionSchema.nullable().parse(await invoke("bundle_inspect")),
  import: async (
    handle: string,
    mode: "merge" | "copy" | "new-library",
    semesterId: string | null,
  ) =>
    bootstrapSchema.parse(
      await invoke("bundle_import", { handle, mode, semesterId }),
    ),
  status: async () => syncStatusSchema.parse(await invoke("sync_status")),
  configure: async (config: SyncConfig) =>
    syncStatusSchema.parse(await invoke("sync_configure", { config })),
  chooseBridge: async () =>
    z
      .string()
      .nullable()
      .parse(await invoke("sync_choose_bridge")),
  now: async () => {
    await invoke("sync_now");
  },
  offer: async () =>
    z
      .object({
        code: z.string(),
        expiresInSeconds: z.number(),
        port: z.number(),
      })
      .parse(await invoke("sync_pair_offer")),
  pair: async (endpoint: string, code: string) => {
    await invoke("sync_pair", { endpoint, code });
  },
  forget: async (id: string) => {
    await invoke("sync_forget_peer", { id });
  },
  resolve: async (id: string, choice: "local" | "remote" | "both") =>
    syncStatusSchema.parse(await invoke("sync_resolve", { id, choice })),
  restore: async (id: string) =>
    syncStatusSchema.parse(await invoke("sync_restore", { id })),
  compare: async (id: string) =>
    z
      .object({
        path: z.string(),
        local: z.string(),
        remote: z.string(),
        binary: z.boolean(),
      })
      .parse(await invoke("sync_compare", { id })),
};
