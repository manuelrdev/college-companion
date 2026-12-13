import { describe, expect, it } from "vitest";
import {
  buildQueue,
  calibration,
  intervalDays,
  newCard,
  retrievability,
  review,
  type ReviewCard,
} from "./fsrs";

const day = 86_400_000;
const t0 = new Date("2026-12-01T09:00:00Z");
const at = (days: number) => new Date(t0.getTime() + days * day);

describe("FSRS scheduling", () => {
  it("recall probability is 90% after one stability interval", () => {
    expect(retrievability(0, 5)).toBe(1);
    expect(retrievability(5, 5)).toBeCloseTo(0.9, 5);
    expect(intervalDays(5)).toBe(5);
  });
  it("first ratings set FSRS initial stability and grow with later success", () => {
    const fresh = newCard("p", null, t0);
    expect(review(fresh, "again", "low", t0).stability).toBeCloseTo(0.40255);
    const good = review(fresh, "good", "medium", t0);
    expect(good.stability).toBeCloseTo(3.173);
    expect(Date.parse(good.due)).toBe(t0.getTime() + 3 * day);
    const easy = review(fresh, "easy", "medium", t0);
    expect(easy.difficulty).toBeLessThan(good.difficulty);
    const later = review(good, "good", "medium", at(3));
    expect(later.stability).toBeGreaterThan(good.stability * 2);
    expect(later.reps).toBe(2);
    const lapse = review(later, "again", "medium", at(20));
    expect(lapse.stability).toBeLessThan(later.stability);
    expect(lapse.lapses).toBe(1);
    expect(lapse.difficulty).toBeGreaterThan(later.difficulty);
    // A lapse returns within the same study block.
    expect(Date.parse(lapse.due) - at(20).getTime()).toBe(10 * 60_000);
  });
  it("flags confident errors for hypercorrection and clears them on recall", () => {
    const wrong = review(newCard("p", null, t0), "again", "high", t0);
    expect(wrong.hypercorrectionFlag).toBe(true);
    expect(calibration([wrong])).toEqual({ reviews: 1, accuracy: 0 });
    const fixed = review(wrong, "good", "high", at(1));
    expect(fixed.hypercorrectionFlag).toBe(false);
    expect(calibration([fixed])).toEqual({ reviews: 2, accuracy: 0.5 });
    expect(calibration([newCard("q", null, t0)])).toBeNull();
  });
});

describe("review queue", () => {
  const card = (
    id: string,
    chapter: string,
    extra: Partial<ReviewCard> = {},
  ) => ({
    ...newCard(id, chapter, t0),
    ...extra,
  });
  it("puts confident errors first and interleaves chapters", () => {
    const queue = buildQueue(
      [
        card("a1", "A"),
        card("a2", "A"),
        card("a3", "A"),
        card("b1", "B"),
        card("b2", "B"),
        card("h", "B", { hypercorrectionFlag: true }),
        card("later", "A", { due: at(5).toISOString() }),
      ],
      at(1),
    );
    expect(queue.map((c) => c.propositionId)).toEqual([
      "h",
      "a1",
      "b1",
      "a2",
      "b2",
      "a3",
    ]);
  });
  it("reviews the most forgotten card in a chapter first and respects the limit", () => {
    const strong = card("strong", "A", {
      reps: 3,
      stability: 30,
      lastReview: t0.toISOString(),
    });
    const weak = card("weak", "A", {
      reps: 3,
      stability: 1,
      lastReview: t0.toISOString(),
    });
    expect(
      buildQueue([strong, weak], at(2)).map((c) => c.propositionId),
    ).toEqual(["weak", "strong"]);
    expect(buildQueue([strong, weak], at(2), 1)).toHaveLength(1);
  });
});
