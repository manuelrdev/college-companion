/**
 * FSRS-6 spaced repetition with metacognitive calibration.
 *
 * Each proposition becomes a card with a memory stability (days until recall
 * probability falls to 90%) and a difficulty (1–10). After every review the card
 * is rescheduled from the learner's rating. Confidence is captured before the
 * answer is revealed so confident errors can be corrected first
 * (hypercorrection; Butterfield & Metcalfe, 2001). See docs/learning-science.md.
 */
export type Rating = "again" | "hard" | "good" | "easy";
export type Confidence = "low" | "medium" | "high";
export interface ReviewCard {
  schemaVersion: 1;
  propositionId: string;
  chapterId: string | null;
  stability: number;
  difficulty: number;
  due: string;
  lastReview: string | null;
  reps: number;
  lapses: number;
  lastRating: Rating | null;
  lastConfidence: Confidence | null;
  hypercorrectionFlag: boolean;
  confidentReviews: number;
  confidentCorrect: number;
  updatedAt: string;
  writerDeviceId: string;
}

/**
 * FSRS-6 default parameters (open-spaced-repetition, 21 weights). FSRS-6 adds
 * a trainable forgetting-curve decay (w20) and a same-day stability damping
 * term (w19). Stability and difficulty keep their FSRS-5 meaning, so cards
 * saved by earlier versions are rescheduled without migration.
 */
export const W = [
  0.212, 1.2931, 2.3065, 8.2956, 6.4133, 0.8334, 3.0194, 0.001, 1.8722, 0.1666,
  0.796, 1.4835, 0.0614, 0.2629, 1.6483, 0.6014, 1.8729, 0.5425, 0.0912, 0.0658,
  0.1542,
] as const;
const DECAY = -W[20];
/** Chosen so retrievability is exactly 90% when elapsed days equal stability. */
const FACTOR = Math.pow(0.9, 1 / DECAY) - 1;
export const TARGET_RETENTION = 0.9;
const DAY = 86_400_000;
const grade: Record<Rating, 1 | 2 | 3 | 4> = {
  again: 1,
  hard: 2,
  good: 3,
  easy: 4,
};
const clamp = (v: number, lo: number, hi: number) =>
  Math.min(hi, Math.max(lo, v));

/** Probability of recall after `days` with stability `stability`. */
export function retrievability(days: number, stability: number) {
  return Math.pow(1 + (FACTOR * Math.max(0, days)) / stability, DECAY);
}
/** Days until recall probability falls to `retention`. */
export function intervalDays(stability: number, retention = TARGET_RETENTION) {
  const days = (stability / FACTOR) * (Math.pow(retention, 1 / DECAY) - 1);
  return clamp(Math.round(days), 1, 36_500);
}
function initialDifficulty(g: number) {
  return clamp(W[4] - Math.exp(W[5] * (g - 1)) + 1, 1, 10);
}
function nextDifficulty(d: number, g: number) {
  const delta = -W[6] * (g - 3);
  const damped = d + (delta * (10 - d)) / 9;
  return clamp(W[7] * initialDifficulty(4) + (1 - W[7]) * damped, 1, 10);
}
function recallStability(d: number, s: number, r: number, g: number) {
  const hard = g === 2 ? W[15] : 1;
  const easy = g === 4 ? W[16] : 1;
  return (
    s *
    (1 +
      Math.exp(W[8]) *
        (11 - d) *
        Math.pow(s, -W[9]) *
        (Math.exp(W[10] * (1 - r)) - 1) *
        hard *
        easy)
  );
}
function forgetStability(d: number, s: number, r: number) {
  const next =
    W[11] *
    Math.pow(d, -W[12]) *
    (Math.pow(s + 1, W[13]) - 1) *
    Math.exp(W[14] * (1 - r));
  return Math.min(next, s / Math.exp(W[17] * W[18]));
}
/** FSRS-6 same-day stability: damped for already-stable cards. */
function shortTermStability(s: number, g: number) {
  const increase = Math.exp(W[17] * (g - 3 + W[18])) * Math.pow(s, -W[19]);
  return s * (g >= 3 ? Math.max(increase, 1) : increase);
}

export function newCard(
  propositionId: string,
  chapterId: string | null,
  now = new Date(),
): ReviewCard {
  return {
    schemaVersion: 1,
    propositionId,
    chapterId,
    stability: W[2],
    difficulty: initialDifficulty(3),
    due: now.toISOString(),
    lastReview: null,
    reps: 0,
    lapses: 0,
    lastRating: null,
    lastConfidence: null,
    hypercorrectionFlag: false,
    confidentReviews: 0,
    confidentCorrect: 0,
    updatedAt: now.toISOString(),
    writerDeviceId: "00000000-0000-0000-0000-000000000000",
  };
}

/** Applies one review. Pure: returns a new card. */
export function review(
  card: ReviewCard,
  rating: Rating,
  confidence: Confidence,
  now = new Date(),
): ReviewCard {
  const g = grade[rating];
  let stability: number;
  let difficulty: number;
  if (card.reps === 0 || !card.lastReview) {
    stability = W[g - 1];
    difficulty = initialDifficulty(g);
  } else {
    const elapsed = (now.getTime() - Date.parse(card.lastReview)) / DAY;
    const r = retrievability(elapsed, card.stability);
    difficulty = nextDifficulty(card.difficulty, g);
    if (elapsed < 1)
      // Same-day review (FSRS-6 short-term stability).
      stability = shortTermStability(card.stability, g);
    else if (g === 1)
      stability = forgetStability(card.difficulty, card.stability, r);
    else stability = recallStability(card.difficulty, card.stability, r, g);
  }
  stability = clamp(stability, 0.01, 36_500);
  // A lapse comes back within the same study block; recalled cards are spaced out.
  const due =
    g === 1
      ? new Date(now.getTime() + 10 * 60_000)
      : new Date(now.getTime() + intervalDays(stability) * DAY);
  const correct = g >= 2;
  const confident = confidence === "high";
  return {
    ...card,
    stability,
    difficulty,
    due: due.toISOString(),
    lastReview: now.toISOString(),
    reps: card.reps + 1,
    lapses: card.lapses + (g === 1 && card.reps > 0 ? 1 : 0),
    lastRating: rating,
    lastConfidence: confidence,
    // Set by a confident error; cleared once the learner recalls it again.
    hypercorrectionFlag:
      confident && !correct ? true : correct ? false : card.hypercorrectionFlag,
    confidentReviews: card.confidentReviews + (confident ? 1 : 0),
    confidentCorrect: card.confidentCorrect + (confident && correct ? 1 : 0),
    updatedAt: now.toISOString(),
  };
}

/**
 * Due cards ordered for study: confident errors first, then the rest, each group
 * interleaved round-robin across chapters, most-forgotten first within a chapter.
 */
export function buildQueue(cards: ReviewCard[], now = new Date(), limit = 30) {
  const due = cards.filter((c) => Date.parse(c.due) <= now.getTime());
  const urgency = (c: ReviewCard) =>
    c.lastReview
      ? retrievability(
          (now.getTime() - Date.parse(c.lastReview)) / DAY,
          c.stability,
        )
      : 1.01; // new cards after overdue reviews
  const interleave = (group: ReviewCard[]) => {
    const byChapter = new Map<string, ReviewCard[]>();
    for (const card of [...group].sort((a, b) => urgency(a) - urgency(b))) {
      const key = card.chapterId ?? "none";
      byChapter.set(key, [...(byChapter.get(key) ?? []), card]);
    }
    const lanes = [...byChapter.values()];
    const result: ReviewCard[] = [];
    for (let i = 0; result.length < group.length; i++)
      for (const lane of lanes) if (lane[i]) result.push(lane[i]);
    return result;
  };
  return [
    ...interleave(due.filter((c) => c.hypercorrectionFlag)),
    ...interleave(due.filter((c) => !c.hypercorrectionFlag)),
  ].slice(0, limit);
}

/** How often high-confidence answers were right; null until there is evidence. */
export function calibration(cards: ReviewCard[]) {
  const reviews = cards.reduce((n, c) => n + c.confidentReviews, 0);
  const correct = cards.reduce((n, c) => n + c.confidentCorrect, 0);
  return reviews ? { reviews, accuracy: correct / reviews } : null;
}
