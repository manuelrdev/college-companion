import { describe, expect, it } from "vitest";
import { allCards, chapterOf } from "./ReviewWorkspace";
import type { Study } from "../../lib/study-contracts";

const id = (n: number) => `00000000-0000-4000-8000-00000000000${n}`;
const base = {
  schemaVersion: 1 as const,
  revisionId: id(9),
  parentRevisionIds: [],
  writerDeviceId: id(8),
  createdAt: "2026-12-01T00:00:00Z",
  updatedAt: "2026-12-01T00:00:00Z",
};
const citation = {
  id: id(7),
  classId: id(6),
  sourceId: id(5),
  relativePath: "materials/x",
  title: "x",
  sourceHash: "h",
  page: 1,
  startSeconds: null,
  endSeconds: null,
  excerpt: "",
  label: "S1",
};
const study: Study = {
  chapters: [],
  materials: [
    {
      ...base,
      id: id(5),
      title: "Slides",
      chapterId: id(4),
      filename: "x.pdf",
      kind: "pdf",
      originalPath: "x.pdf",
      sha256: "h",
      size: 1,
      status: "ready",
      error: null,
      warnings: [],
      chunkCount: 1,
    },
  ],
  propositions: [
    { ...base, id: id(1), title: "Cited", body: "b", citations: [citation] },
    { ...base, id: id(2), title: "Loose", body: "b", citations: [] },
  ],
  chains: [],
  reviews: [],
};

describe("review cards", () => {
  it("infer each idea's chapter from its cited material", () => {
    expect(chapterOf(study, id(1))).toBe(id(4));
    expect(chapterOf(study, id(2))).toBeNull();
  });
  it("create new cards for unreviewed ideas and keep saved ones", () => {
    const cards = allCards(study);
    expect(cards.map((c) => [c.propositionId, c.chapterId, c.reps])).toEqual([
      [id(1), id(4), 0],
      [id(2), null, 0],
    ]);
    const saved = { ...cards[0], reps: 4 };
    expect(allCards({ ...study, reviews: [saved] })[0].reps).toBe(4);
  });
});
