import { usePlugins } from "../plugins/PluginsContext";
import { FlashcardGenerator } from "../plugins/FlashcardGenerator";
import { RichText } from "../chat/RichText";
import { useMemo, useState } from "react";
import {
  ArrowRight,
  Brain,
  CheckCircle2,
  Eye,
  Flame,
  LoaderCircle,
  Sparkles,
} from "lucide-react";
import { useStudy } from "./useStudy";
import { studyApi, type RecallCheck } from "../../lib/study";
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

/** What "Fix in chat" carries into a Teach-phase learning session. */
export type FixInChat = {
  propositionId: string;
  title: string;
  body: string;
  attempt: string;
};

/**
 * Review Queue: retrieval practice on saved ideas. The learner commits to a
 * confidence and an attempt before the answer is shown, then rates recall.
 * An optional AI check suggests a rating; the learner always chooses it.
 */
export function ReviewWorkspace({
  classroom,
  aiReady = false,
  onFixInChat,
}: {
  classroom: ClassSummary;
  aiReady?: boolean;
  onFixInChat?: (fix: FixInChat) => void;
}) {
  const state = useStudy(classroom.id);
  const flashcards = usePlugins().status.plugins.flashcards;
  const [now] = useState(() => new Date());
  const [index, setIndex] = useState(0);
  const [confidence, setConfidence] = useState<Confidence | null>(null);
  const [attempt, setAttempt] = useState("");
  const [revealed, setRevealed] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [done, setDone] = useState<string[]>([]);
  const [check, setCheck] = useState<RecallCheck | null>(null);
  const [checking, setChecking] = useState(false);
  const [missed, setMissed] = useState<FixInChat | null>(null);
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
      const missedIdea = state.data.propositions.find(
        (p) => p.id === card.propositionId,
      );
      setMissed(
        rating === "again" && missedIdea
          ? {
              propositionId: missedIdea.id,
              title: missedIdea.title,
              body: missedIdea.body,
              attempt,
            }
          : null,
      );
      setIndex(0);
      setConfidence(null);
      setAttempt("");
      setRevealed(false);
      setCheck(null);
      await state.refresh();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  }
  async function checkAttempt(propositionId: string) {
    setChecking(true);
    setError("");
    try {
      setCheck(
        await studyApi.checkRecall(
          classroom.id,
          propositionId,
          attempt,
          confidence,
        ),
      );
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setChecking(false);
    }
  }
  const fixCurrent =
    idea && current?.hypercorrectionFlag
      ? {
          propositionId: idea.id,
          title: idea.title,
          body: idea.body,
          attempt,
        }
      : null;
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
      {missed && onFixInChat && !classroom.readOnly && (
        <div className="notice review-missed" role="status">
          <span>
            You missed <strong>{missed.title}</strong>. Repair it while it is
            fresh.
          </span>
          <button
            className="button secondary small"
            onClick={() => onFixInChat(missed)}
          >
            Fix in chat <ArrowRight size={13} />
          </button>
        </div>
      )}
      {flashcards && !classroom.readOnly && !state.loading && (
        <FlashcardGenerator
          classId={classroom.id}
          study={state.data}
          aiReady={aiReady}
          onSaved={state.setData}
        />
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
          <h3>
            <RichText text={idea.title} className="inline" />
          </h3>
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
          {check && (
            <div className="review-check" role="status">
              <div className="review-check-feedback">
                <Sparkles size={13} />
                <RichText text={check.feedback} className="inline" />
              </div>
              {check.missingPoint && (
                <div className="muted review-check-feedback">
                  Missing:{" "}
                  <RichText text={check.missingPoint} className="inline" />
                </div>
              )}
              <small>
                Suggested rating:{" "}
                {ratings.find(([v]) => v === check.suggestedRating)?.[1]}. You
                choose the final rating.
              </small>
            </div>
          )}
          <div className="review-actions">
            {aiReady && attempt.trim() && !classroom.readOnly && (
              <button
                className="button secondary"
                disabled={checking || saving}
                onClick={() => void checkAttempt(current.propositionId)}
              >
                {checking ? (
                  <LoaderCircle size={15} className="spin" />
                ) : (
                  <Sparkles size={15} />
                )}
                {check ? "Check again" : "Check attempt with AI"}
              </button>
            )}
            {fixCurrent && onFixInChat && !classroom.readOnly && (
              <button
                className="button secondary"
                onClick={() => onFixInChat(fixCurrent)}
              >
                Fix in chat <ArrowRight size={13} />
              </button>
            )}
          </div>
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
              <blockquote className="review-answer">
                <RichText text={idea.body} />
              </blockquote>
              <div
                className="review-ratings"
                role="group"
                aria-label="Rate recall"
              >
                {ratings.map(([value, label, hint]) => (
                  <button
                    key={value}
                    className={`button ${value === "again" ? "secondary" : "primary"} small ${check?.suggestedRating === value ? "suggested" : ""}`}
                    disabled={saving || classroom.readOnly}
                    title={
                      check?.suggestedRating === value
                        ? `${hint} · Suggested by the AI check`
                        : hint
                    }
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
