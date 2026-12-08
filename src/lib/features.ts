import { invoke } from "@tauri-apps/api/core";
import { z } from "zod";
export const colorsSchema = z.object({
  primary: z.string(),
  secondary: z.string(),
  canvas: z.string(),
  surface: z.string(),
  graphGlow: z.string(),
  sidebar: z.string().nullable().optional(),
  action: z.string().nullable().optional(),
});
export const themeSchema = z.object({
  id: z.string(),
  name: z.string(),
  preferredMode: z.enum(["dark", "light"]),
  colors: colorsSchema,
  sourceUrl: z.string().nullable().optional(),
  confidence: z.string().nullable().optional(),
});
export type Theme = z.infer<typeof themeSchema>;
export const tokensSchema = z.record(z.string(), z.string());
export const appearanceSchema = z.object({
  mode: z.enum(["dark", "light", "system"]),
  activeId: z.string(),
  themes: z.array(themeSchema),
  school: themeSchema.nullable(),
  dark: tokensSchema,
  light: tokensSchema,
});
export type Appearance = z.infer<typeof appearanceSchema>;
export const featureApi = {
  appearance: async () => appearanceSchema.parse(await invoke("theme_status")),
  previewTheme: async (theme: Theme) =>
    z
      .object({ dark: tokensSchema, light: tokensSchema })
      .parse(await invoke("theme_preview", { theme })),
  applyTheme: async (id: string, mode: string) =>
    appearanceSchema.parse(await invoke("theme_apply", { id, mode })),
  saveTheme: async (theme: Theme) =>
    appearanceSchema.parse(await invoke("theme_save_custom", { theme })),
  deleteTheme: async (id: string) =>
    appearanceSchema.parse(await invoke("theme_delete_custom", { id })),
  extractPalette: async (url: string) =>
    themeSchema.parse(await invoke("school_palette_extract", { url })),
  applySchool: async (theme: Theme) =>
    appearanceSchema.parse(await invoke("theme_apply_school", { theme })),
};
