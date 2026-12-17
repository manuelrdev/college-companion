import { z } from "zod";
export const phaseSchema = z.enum(["measure", "plan", "teach", "practice"]);
export type Phase = z.infer<typeof phaseSchema>;
export const citationSchema = z.object({
  id: z.uuid(),
  classId: z.uuid(),
  sourceId: z.uuid().nullable(),
  relativePath: z.string(),
  title: z.string(),
  sourceHash: z.string(),
  page: z.number().nullable(),
  startSeconds: z.number().nullable(),
  endSeconds: z.number().nullable(),
  excerpt: z.string(),
  label: z.string(),
});
export type Citation = z.infer<typeof citationSchema>;
const record = z.object({
  schemaVersion: z.literal(1),
  id: z.uuid(),
  revisionId: z.uuid(),
  parentRevisionIds: z.array(z.uuid()),
  writerDeviceId: z.uuid(),
  createdAt: z.string(),
  updatedAt: z.string(),
  title: z.string(),
});
export const chapterSchema = record.extend({
  order: z.number(),
  goal: z.string(),
});
export type Chapter = z.infer<typeof chapterSchema>;
export const materialSchema = record.extend({
  chapterId: z.uuid().nullable(),
  filename: z.string(),
  kind: z.string(),
  originalPath: z.string(),
  sha256: z.string(),
  size: z.number(),
  status: z.string(),
  error: z.string().nullable(),
  warnings: z.array(z.string()),
  chunkCount: z.number(),
});
export type Material = z.infer<typeof materialSchema>;
export const ideaSchema = record.extend({
  body: z.string(),
  citations: z.array(citationSchema),
  prerequisites: z.array(z.uuid()).optional(),
  masteryTier: z.enum(["primer", "core", "mastery"]).nullable().optional(),
});
export type Idea = z.infer<typeof ideaSchema>;
export const chainSchema = record.extend({
  steps: z.array(z.uuid()),
  explanation: z.string(),
  citations: z.array(citationSchema),
});
export type Chain = z.infer<typeof chainSchema>;
export const reviewCardSchema = z.object({
  schemaVersion: z.literal(1),
  propositionId: z.uuid(),
  chapterId: z.uuid().nullable(),
  stability: z.number(),
  difficulty: z.number(),
  due: z.string(),
  lastReview: z.string().nullable(),
  reps: z.number().int(),
  lapses: z.number().int(),
  lastRating: z.enum(["again", "hard", "good", "easy"]).nullable(),
  lastConfidence: z.enum(["low", "medium", "high"]).nullable(),
  hypercorrectionFlag: z.boolean(),
  confidentReviews: z.number().int(),
  confidentCorrect: z.number().int(),
  updatedAt: z.string(),
  writerDeviceId: z.uuid(),
});
export const studySchema = z.object({
  chapters: z.array(chapterSchema),
  materials: z.array(materialSchema),
  propositions: z.array(ideaSchema),
  chains: z.array(chainSchema),
  reviews: z.array(reviewCardSchema).optional().default([]),
  layout: z
    .object({
      positions: z.record(z.string(), z.tuple([z.number(), z.number()])),
    })
    .optional(),
});
export type Study = z.infer<typeof studySchema>;
export const jobSchema = z.object({
  id: z.uuid(),
  classId: z.uuid(),
  sourceId: z.uuid(),
  title: z.string(),
  status: z.string(),
  error: z.string().nullable(),
  updatedAt: z.string(),
});
export type Job = z.infer<typeof jobSchema>;
export const sourceViewSchema = z.object({
  title: z.string(),
  kind: z.string(),
  text: z.string(),
  assetPath: z.string().nullable(),
  previewPng: z.string().nullable(),
  pageCount: z.number().nullable(),
  stale: z.boolean(),
  page: z.number().nullable(),
  startSeconds: z.number().nullable(),
});
export type SourceView = z.infer<typeof sourceViewSchema>;
