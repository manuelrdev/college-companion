import { invoke } from "@tauri-apps/api/core";
import { z } from "zod";

export const pluginSettingsSchema = z.object({
  codingQuestions: z.boolean().default(false),
  drawingPad: z.boolean().default(false),
  flashcards: z.boolean().default(false),
  richCodeBlocks: z.boolean().default(false),
  sessionNotes: z.boolean().default(false),
});
export type PluginSettings = z.infer<typeof pluginSettingsSchema>;
export type PluginId = keyof PluginSettings;
export const pluginStatusSchema = z.object({
  plugins: pluginSettingsSchema,
  localCodeRuns: z.boolean(),
  tools: z.array(
    z.object({
      language: z.string(),
      program: z.string(),
      available: z.boolean(),
    }),
  ),
});
export type PluginStatus = z.infer<typeof pluginStatusSchema>;
export const runResultSchema = z.object({
  program: z.string(),
  exitCode: z.number().int().nullable(),
  stdout: z.string(),
  stderr: z.string(),
  timedOut: z.boolean(),
  truncated: z.boolean(),
});
export type RunResult = z.infer<typeof runResultSchema>;
export const notesSchema = z.object({
  schemaVersion: z.literal(1),
  id: z.uuid(),
  revisionId: z.uuid(),
  parentRevisionIds: z.array(z.uuid()),
  writerDeviceId: z.uuid(),
  createdAt: z.string(),
  updatedAt: z.string(),
  markdown: z.string(),
});
export type SessionNotes = z.infer<typeof notesSchema>;
export const flashcardSchema = z.object({
  cue: z.string(),
  answer: z.string(),
  sourceIds: z.array(z.uuid()),
});
export type FlashcardProposal = z.infer<typeof flashcardSchema>;

/** Languages the local runner accepts (Rust validates again). */
export const runnableLanguages: Record<string, string> = {
  js: "javascript",
  javascript: "javascript",
  mjs: "javascript",
  py: "python",
  python: "python",
  python3: "python",
  rs: "rust",
  rust: "rust",
};

export const pluginsApi = {
  status: async () => pluginStatusSchema.parse(await invoke("plugins_status")),
  save: async (plugins: PluginSettings) =>
    pluginStatusSchema.parse(await invoke("plugins_save", { plugins })),
  setCodeRuns: async (enabled: boolean) =>
    pluginStatusSchema.parse(await invoke("code_runs_set", { enabled })),
  run: async (language: string, source: string) =>
    runResultSchema.parse(await invoke("code_run", { language, source })),
  loadNotes: async (classId: string, sessionId: string) =>
    notesSchema
      .nullable()
      .parse(await invoke("session_notes_load", { classId, sessionId })),
  saveNotes: async (
    classId: string,
    sessionId: string,
    expectedRevision: string | null,
    markdown: string,
  ) =>
    notesSchema.parse(
      await invoke("session_notes_save", {
        classId,
        sessionId,
        expectedRevision,
        markdown,
      }),
    ),
  flashcards: async (classId: string) =>
    z
      .array(flashcardSchema)
      .parse(await invoke("flashcards_generate", { classId })),
};
