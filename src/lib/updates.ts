import { Channel, invoke } from "@tauri-apps/api/core";
import { z } from "zod";

const resultSchema = z.object({
  currentVersion: z.string(),
  checkedAt: z.string(),
  available: z
    .object({
      version: z.string(),
      notes: z.string(),
      publishedAt: z.string().nullable(),
      bytes: z.number(),
    })
    .nullable(),
});
export type UpdateResult = z.infer<typeof resultSchema>;
const progressSchema = z.object({
  stage: z.enum(["downloading", "verifying", "installing", "restarting"]),
  downloaded: z.number(),
  total: z.number(),
});
export type UpdateProgress = z.infer<typeof progressSchema>;
export const updateApi = {
  check: async () => resultSchema.parse(await invoke("check_update")),
  install: async (
    version: string,
    onProgress: (progress: UpdateProgress) => void,
  ) => {
    const channel = new Channel<unknown>();
    channel.onmessage = (value) => onProgress(progressSchema.parse(value));
    await invoke("install_update", { version, onEvent: channel });
  },
};
