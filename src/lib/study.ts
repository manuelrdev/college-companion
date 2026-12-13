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
export const studyApi = {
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
