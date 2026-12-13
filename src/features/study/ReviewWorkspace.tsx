import { useMemo, useState } from "react";
import { Brain, CheckCircle2, Eye, Flame } from "lucide-react";
import { useStudy } from "./useStudy";
import { studyApi } from "../../lib/study";
import { errorMessage } from "../../lib/ipc";
import {
  buildQueue,
  calibration,
  newCard,
  review,
  type Confidence,
  type Rating,
  type ReviewCard,
} from "../../lib/fsrs";
import type { ClassSummary } from "../../lib/contracts";
import type { Study } from "../../lib/study-contracts";

const ratings: [Rating, string, string][] = [
  ["again", "Again", "I could not recall it"],
  ["hard", "Hard", "Recalled with real effort"],
  ["good", "Good", "Recalled after a moment"],
  ["easy", "Easy", "Instant and complete"],
];
const confidences: [Confidence, string][] = [
  ["low", "Guessing"],
  ["medium", "Fairly sure"],
  ["high", "Certain"],
];

/** A proposition's chapter, inferred from the materials its citations point to. */
export function chapterOf(study: Study, propositionId: string) {
  const idea = study.propositions.find((p) => p.id === propositionId);
  for (const citation of idea?.citations ?? []) {
    const material = study.materials.find((m) => m.id === citation.sourceId);
    if (material?.chapterId) return material.chapterId;
  }
  return null;
}
/** Saved cards plus a fresh card for every idea that has never been reviewed. */
export function allCards(study: Study, now = new Date()) {
  const saved = new Map(study.reviews.map((c) => [c.propositionId, c]));
  return study.propositions.map(
    (p) => saved.get(p.id) ?? newCard(p.id, chapterOf(study, p.id), now),
  );
}

/**
 * Review Queue: retrieval practice on saved ideas. The learner commits to a
 * confidence and an attempt before the answer is shown, then rates recall.
 */
export function ReviewWorkspace({ classroom }: { classroom: ClassSummary }) {
  const state = useStudy(classroom.id);
  const [now] = useState(() => new Date());
  const [index, setIndex] = useState(0);
  const [confidence, setConfidence] = useState<Confidence | null>(null);
  const [attempt, setAttempt] = useState("");
  const [revealed, setRevealed] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [done, setDone] = useState<string[]>([]);
  const cards = useMemo(() => allCards(state.data, now), [state.data, now]);
  const queue = useMemo(
    () => buildQueue(cards, now).filter((c) => !done.includes(c.propositionId)),
    [cards, now, done],
  );
  const current = queue[Math.min(index, queue.length - 1)];
  const idea = state.data.propositions.find(
    (p) => p.id === current?.propositionId,
  );
  const chapter = state.data.chapters.find((c) => c.id === current?.chapterId);
  const calibrated = calibration(cards);
  const flagged = cards.filter((c) => c.hypercorrectionFlag).length;
  async function rate(card: ReviewCard, rating: Rating) {
    if (!confidence) return;
    setSaving(true);
    setError("");
    try {
      await studyApi.saveReview(
        classroom.id,
        review(card, rating, confidence, new Date()),
      );
      setDone((d) => [...d, card.propositionId]);
      setIndex(0);
      setConfidence(null);
      setAttempt("");
      setRevealed(false);
      await state.refresh();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  }
  return (
    <section className="review-workspace">
      <header className="review-summary">
        <span>
          <Brain size={15} /> {queue.length} due now
        </span>
        <span>
          <Flame size={15} /> {flagged} confident{" "}
          {flagged === 1 ? "error" : "errors"} to fix
        </span>
        <span title="How often your 'Certain' answers were right">
          <CheckCircle2 size={15} />{" "}
          {calibrated
            ? `Calibration: ${Math.round(calibrated.accuracy * 100)}% of certain answers right`
            : "Calibration appears after your first certain answer"}
        </span>
      </header>
      {state.error && (
        <p className="notice error" role="alert">
          {state.error}
        </p>
      )}
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
      {state.loading ? (
        <p className="muted">Loading your review queue…</p>
      ) : !state.data.propositions.length ? (
        <div className="review-empty">
          <h3>No ideas to review yet</h3>
          <p>
            Pin key ideas from a learning session or the knowledge graph. Each
            one becomes a spaced-repetition card here.
          </p>
        </div>
      ) : !current || !idea ? (
        <div className="review-empty">
          <h3>All caught up</h3>
          <p>
            Nothing is due. Spaced review works best when you come back after
            some forgetting, so check in again tomorrow.
          </p>
        </div>
      ) : (
        <article className="review-card" aria-live="polite">
          <div className="review-meta">
            {current.hypercorrectionFlag && (
              <span className="review-flag">Confident error · fix first</span>
            )}
            <span>{chapter?.title ?? "Class-wide"}</span>
            <span>{current.reps ? `Review ${current.reps + 1}` : "New"}</span>
          </div>
          <h3>{idea.title}</h3>
          <p className="muted">
            Recall what this idea says and why it is true before revealing it.
          </p>
          <fieldset className="review-confidence" disabled={revealed || saving}>
            <legend>How sure are you?</legend>
            {confidences.map(([value, label]) => (
              <button
                key={value}
                type="button"
                aria-pressed={confidence === value}
                onClick={() => setConfidence(value)}
              >
                {label}
              </button>
            ))}
          </fieldset>
          <textarea
            value={attempt}
            disabled={revealed || saving}
            placeholder="Your attempt (optional, but writing it out helps)"
            onChange={(e) => setAttempt(e.target.value)}
            maxLength={4000}
          />
          {!revealed ? (
            <button
              className="button primary"
              disabled={!confidence || saving}
              onClick={() => setRevealed(true)}
            >
              <Eye size={15} />
              Reveal answer
            </button>
          ) : (
            <>
              <blockquote className="review-answer">{idea.body}</blockquote>
              <div
                className="review-ratings"
                role="group"
                aria-label="Rate recall"
              >
                {ratings.map(([value, label, hint]) => (
                  <button
                    key={value}
                    className={`button ${value === "again" ? "secondary" : "primary"} small`}
                    disabled={saving || classroom.readOnly}
                    title={hint}
                    onClick={() => void rate(current, value)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </>
          )}
        </article>
      )}
    </section>
  );
}
