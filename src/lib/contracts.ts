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
  schoolWebsiteUrl: z.string().max(2048).nullable().optional(),
  // Omitted keeps the saved picture; an empty string removes it.
  avatarDataUrl: z.string().max(358400).nullable().optional(),
});
export type ProfileInput = z.infer<typeof profileInputSchema>;
export const profileDraftSchema = profileInputSchema.extend({
  name: z.string().max(80),
  majorOrCourse: z.string().max(120),
});
export const profileSchema = profileInputSchema.extend({
  schemaVersion: z.union([z.literal(1), z.literal(2)]),
  id: z.uuid(),
  revisionId: z.uuid(),
  parentRevisionIds: z.array(z.uuid()),
  createdAt: z.string(),
  updatedAt: z.string(),
  writerDeviceId: z.uuid(),
  schoolWebsiteUrl: z.string().nullable().optional(),
  activeThemeId: z.string().nullable().optional(),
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
  semesterId: z.uuid().nullable(),
  readOnly: z.boolean(),
});
export type ClassSummary = z.infer<typeof classSummarySchema>;
export const semesterInputSchema = z.object({
  label: z.string().trim().min(1, "Name this semester.").max(80),
  startDate: z.string().nullable(),
  endDate: z.string().nullable(),
});
export type SemesterInput = z.infer<typeof semesterInputSchema>;
export const semesterSchema = semesterInputSchema.extend({
  id: z.uuid(),
  revisionId: z.uuid(),
  status: z.enum(["active", "archived"]),
  classCount: z.number(),
  displayPath: z.string(),
});
export type Semester = z.infer<typeof semesterSchema>;
export const migrationPreviewSchema = z.object({
  token: z.uuid(),
  semesterLabel: z.string(),
  totalBytes: z.number(),
  availableBytes: z.number(),
  resumable: z.boolean(),
  destinationPath: z.string(),
  classes: z.array(
    z.object({
      id: z.uuid(),
      title: z.string(),
      sourcePath: z.string(),
      fileCount: z.number(),
      bytes: z.number(),
    }),
  ),
});
export type MigrationPlan = z.infer<typeof migrationPreviewSchema>;
export type SearchScope = "class" | "semester" | "include-past";
export const searchHitSchema = z.object({
  classId: z.uuid(),
  classTitle: z.string(),
  semesterId: z.uuid().nullable(),
  relativePath: z.string(),
  title: z.string(),
  snippet: z.string(),
  sessionId: z.uuid().nullable(),
});
export type SearchHit = z.infer<typeof searchHitSchema>;
export const bootstrapSchema = z.object({
  profile: profileSchema.nullable(),
  rootPath: z.string().nullable(),
  classes: z.array(classSummarySchema),
  activeClassId: z.uuid().nullable(),
  warnings: z.array(z.string()),
  appVersion: z.string(),
  libraryId: z.uuid().nullable(),
  semesters: z.array(semesterSchema),
  activeSemesterId: z.uuid().nullable(),
  selfStudy: z.boolean(),
  migrationRequired: z.boolean(),
  workspacePath: z.string().nullable(),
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
