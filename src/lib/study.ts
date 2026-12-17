import { invoke, Channel } from "@tauri-apps/api/core";
import { z } from "zod";
import {
  studySchema,
  jobSchema,
  citationSchema,
  sourceViewSchema,
  reviewCardSchema,
  type Phase,
  type Citation,
} from "./study-contracts";
import {
  sessionSchema,
  eventSchema,
  type SendInput,
  type ChatEvent,
} from "./ai";
import type { SearchScope } from "./contracts";
import type { ReviewCard } from "./fsrs";
const recallCheckSchema = z.object({
  suggestedRating: z.enum(["again", "hard", "good", "easy"]),
  feedback: z.string(),
  missingPoint: z.string(),
});
export type RecallCheck = z.infer<typeof recallCheckSchema>;
const stepRefSchema = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("existing"), id: z.string().uuid() }),
  z.object({ kind: z.literal("new"), index: z.number().int().min(0) }),
]);
const extractionSchema = z.object({
  concepts: z.array(
    z.object({
      title: z.string(),
      body: z.string(),
      citations: z.array(citationSchema),
    }),
  ),
  links: z.array(
    z.object({
      title: z.string(),
      explanation: z.string(),
      steps: z.array(stepRefSchema),
    }),
  ),
});
export type Extraction = z.infer<typeof extractionSchema>;
const chainProposalSchema = z.object({
  title: z.string(),
  explanation: z.string(),
  steps: z.array(z.string().uuid()),
});
export type ChainProposal = z.infer<typeof chainProposalSchema>;
export const studyApi = {
  checkRecall: async (
    classId: string,
    propositionId: string,
    attempt: string,
    confidence: "low" | "medium" | "high" | null,
  ) =>
    recallCheckSchema.parse(
      await invoke("review_check", {
        classId,
        propositionId,
        attempt,
        confidence,
      }),
    ),
  extractConcepts: async (
    classId: string,
    sessionId: string,
    messageId: string,
  ) =>
    extractionSchema.parse(
      await invoke("concepts_extract", { classId, sessionId, messageId }),
    ),
  suggestChains: async (classId: string) =>
    chainProposalSchema
      .array()
      .parse(await invoke("chains_suggest", { classId })),
  saveReview: async (classId: string, card: ReviewCard) =>
    reviewCardSchema
      .array()
      .parse(await invoke("review_save", { classId, card })),
  status: async (classId: string) =>
    studySchema.parse(await invoke("study_status", { classId })),
  chapter: async (
    classId: string,
    input: {
      id: string | null;
      expectedRevision: string | null;
      title: string;
      order: number;
      goal: string;
    },
  ) => studySchema.parse(await invoke("chapter_upsert", { classId, input })),
  import: async (
    classId: string,
    chapterId: string | null,
    language = "en-US",
    transcribe = true,
  ) =>
    studySchema.nullable().parse(
      await invoke("material_import", {
        classId,
        chapterId,
        language,
        transcribe,
      }),
    ),
  addText: async (
    classId: string,
    chapterId: string | null,
    title: string,
    text: string,
  ) =>
    studySchema.parse(
      await invoke("material_add_text", { classId, chapterId, title, text }),
    ),
  transcript: async (classId: string, sourceId: string, text: string) =>
    studySchema.parse(
      await invoke("material_set_transcript", { classId, sourceId, text }),
    ),
  jobs: async (classId: string | null = null) =>
    jobSchema.array().parse(await invoke("ingestion_status", { classId })),
  cancel: async (id: string) => {
    await invoke("ingestion_cancel", { id });
  },
  retry: async (
    classId: string,
    sourceId: string,
    language: string,
    transcribe = true,
  ) => {
    await invoke("ingestion_retry", {
      classId,
      sourceId,
      language,
      transcribe,
    });
  },
  syllabus: async (classId: string, sourceId: string) =>
    z
      .array(z.string())
      .parse(await invoke("syllabus_preview", { classId, sourceId })),
  applySyllabus: async (classId: string, titles: string[]) =>
    studySchema.parse(await invoke("syllabus_apply", { classId, titles })),
  search: async (query: string, scope: SearchScope, classId: string | null) =>
    citationSchema
      .array()
      .parse(await invoke("memory_search", { query, scope, classId })),
  ask: async (input: SendInput, onEvent: (e: ChatEvent) => void) => {
    const channel = new Channel<unknown>();
    channel.onmessage = (value) => onEvent(eventSchema.parse(value));
    return sessionSchema.parse(
      await invoke("memory_ask", { input, onEvent: channel }),
    );
  },
  idea: async (
    classId: string,
    input: {
      id: string | null;
      expectedRevision: string | null;
      title: string;
      body: string;
      citations: Citation[];
    },
  ) => studySchema.parse(await invoke("proposition_save", { classId, input })),
  /** Replaces an idea's prerequisites; Rust rejects edges that form a cycle. */
  links: async (
    classId: string,
    input: {
      id: string;
      expectedRevision: string;
      prerequisites: string[];
      masteryTier: "primer" | "core" | "mastery" | null;
    },
  ) =>
    studySchema.parse(
      await invoke("proposition_links_save", { classId, input }),
    ),
  setMilestone: async (
    classId: string,
    sessionId: string,
    expectedRevision: string,
    milestoneId: string,
    covered: boolean,
  ) =>
    sessionSchema.parse(
      await invoke("session_milestone_set", {
        classId,
        sessionId,
        expectedRevision,
        milestoneId,
        covered,
      }),
    ),
  chain: async (
    classId: string,
    input: {
      id: string | null;
      expectedRevision: string | null;
      title: string;
      explanation: string;
      steps: string[];
      citations: Citation[];
    },
  ) =>
    studySchema.parse(await invoke("reasoning_chain_save", { classId, input })),
  layout: async (
    classId: string,
    positions: Record<string, [number, number]>,
  ) => {
    await invoke("graph_layout_save", { classId, positions });
  },
  source: async (citation: Citation) =>
    sourceViewSchema.parse(await invoke("source_open", { citation })),
  setStudy: async (
    classId: string,
    sessionId: string,
    expectedRevision: string,
    chapterId: string | null,
    phase: Phase,
  ) =>
    sessionSchema.parse(
      await invoke("session_set_study", {
        classId,
        sessionId,
        expectedRevision,
        chapterId,
        phase,
      }),
    ),
  startChapter: async (classId: string, chapterId: string) =>
    sessionSchema.parse(
      await invoke("session_start_from_chapter", { classId, chapterId }),
    ),
};
