import { z } from "zod";

export const academicLevels = [
  "freshman",
  "sophomore",
  "junior",
  "senior",
  "graduate",
  "self-learner",
] as const;
export const levelLabels: Record<(typeof academicLevels)[number], string> = {
  freshman: "Freshman",
  sophomore: "Sophomore",
  junior: "Junior",
  senior: "Senior",
  graduate: "Graduate",
  "self-learner": "Self-learner",
};
export const preferencesSchema = z.object({
  explanationStyle: z.enum(["balanced", "step-by-step", "visual", "concise"]),
  depth: z.enum(["foundations", "balanced", "in-depth"]),
  quizStyle: z.enum(["mixed", "short-answer", "multiple-choice"]),
});
export const profileInputSchema = z.object({
  name: z.string().trim().min(1, "Please enter your name.").max(80),
  majorOrCourse: z
    .string()
    .trim()
    .min(1, "Please enter your major or area of study.")
    .max(120),
  academicLevel: z.enum(academicLevels),
  learningPreferences: preferencesSchema,
});
export type ProfileInput = z.infer<typeof profileInputSchema>;
export const profileDraftSchema = profileInputSchema.extend({
  name: z.string().max(80),
  majorOrCourse: z.string().max(120),
});
export const profileSchema = profileInputSchema.extend({
  schemaVersion: z.literal(1),
  id: z.uuid(),
  revisionId: z.uuid(),
  parentRevisionIds: z.array(z.uuid()),
  createdAt: z.string(),
  updatedAt: z.string(),
  writerDeviceId: z.uuid(),
});
export type Profile = z.infer<typeof profileSchema>;
export const accentValues = ["indigo", "sage", "amber", "rose"] as const;
export type Accent = (typeof accentValues)[number];
export const classInputSchema = z.object({
  title: z.string().trim().min(1, "Give your class a name.").max(100),
  courseCode: z.string().trim().max(40),
  description: z.string().trim().max(500),
  accent: z.enum(accentValues),
});
export type ClassInput = z.infer<typeof classInputSchema>;
export const classSummarySchema = z.object({
  id: z.uuid(),
  title: z.string(),
  courseCode: z.string(),
  description: z.string(),
  accent: z.enum(accentValues),
  displayPath: z.string(),
  chapterCount: z.number().int().nonnegative(),
  propositionCount: z.number().int().nonnegative(),
  chainCount: z.number().int().nonnegative(),
  sessionCount: z.number().int().nonnegative(),
  indexReady: z.boolean(),
});
export type ClassSummary = z.infer<typeof classSummarySchema>;
export const bootstrapSchema = z.object({
  profile: profileSchema.nullable(),
  rootPath: z.string().nullable(),
  classes: z.array(classSummarySchema),
  activeClassId: z.uuid().nullable(),
  warnings: z.array(z.string()),
  appVersion: z.string(),
});
export type Bootstrap = z.infer<typeof bootstrapSchema>;
export const rootSelectionSchema = z.object({
  handle: z.string(),
  displayPath: z.string(),
  existingProfile: profileSchema.nullable(),
});
export type RootSelection = z.infer<typeof rootSelectionSchema>;
export const folderSelectionSchema = z.object({
  handle: z.string(),
  displayPath: z.string(),
});
export type FolderSelection = z.infer<typeof folderSelectionSchema>;
export const defaultProfile: ProfileInput = {
  name: "",
  majorOrCourse: "",
  academicLevel: "freshman",
  learningPreferences: {
    explanationStyle: "balanced",
    depth: "balanced",
    quizStyle: "mixed",
  },
};
