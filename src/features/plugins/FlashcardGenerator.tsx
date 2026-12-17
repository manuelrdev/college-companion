import { useState } from "react";
import { Layers, LoaderCircle } from "lucide-react";
import { pluginsApi, type FlashcardProposal } from "../../lib/plugins";
import { studyApi } from "../../lib/study";
import { errorMessage } from "../../lib/ipc";
import type { Study } from "../../lib/study-contracts";
import { RichText } from "../chat/RichText";

/**
 * Generates fact-recall cards from the Knowledge graph with the learner's
 * Cheap model. Each kept card is saved as an idea whose prerequisites are the
 * ideas it came from, so it joins the graph and the FSRS-6 queue.
 */
export function FlashcardGenerator({
  classId,
  study,
  aiReady,
  onSaved,
}: {
  classId: string;
  study: Study;
  aiReady: boolean;
  onSaved: (study: Study) => void;
}) {
  const [cards, setCards] = useState<FlashcardProposal[] | null>(null);
  const [chosen, setChosen] = useState<Set<number>>(new Set());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function generate() {
    setBusy(true);
    setError("");
    try {
      const list = await pluginsApi.flashcards(classId);
      setCards(list);
      setChosen(new Set(list.map((_, i) => i)));
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  async function save() {
    if (!cards) return;
    setBusy(true);
    setError("");
    let data = study;
    try {
      for (const [i, card] of cards.entries()) {
        if (!chosen.has(i)) continue;
        const source = data.propositions.find(
          (p) => p.id === card.sourceIds[0],
        );
        const before = new Set(data.propositions.map((p) => p.id));
        data = await studyApi.idea(classId, {
          id: null,
          expectedRevision: null,
          title: card.cue,
          body: card.answer,
          citations: (source?.citations ?? []).slice(0, 12),
        });
        const created = data.propositions.find((p) => !before.has(p.id));
        if (created)
          data = await studyApi.links(classId, {
            id: created.id,
            expectedRevision: created.revisionId,
            prerequisites: card.sourceIds,
            masteryTier: null,
          });
      }
      onSaved(data);
      setCards(null);
    } catch (e) {
      setError(errorMessage(e));
      onSaved(data);
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="flashcard-generator" aria-label="Flashcards">
      {!cards ? (
        <button
          className="button secondary small"
          disabled={busy || !aiReady || !study.propositions.length}
          title={
            aiReady
              ? "Uses one call to your configured Cheap model"
              : "Set up your models first"
          }
          onClick={() => void generate()}
        >
          {busy ? (
            <LoaderCircle size={13} className="spin" />
          ) : (
            <Layers size={13} />
          )}
          Generate flashcards from Knowledge graph
        </button>
      ) : (
        <div className="flashcard-proposals">
          <strong>Proposed flashcards</strong>
          <small className="muted">
            Written by your configured Cheap model from your saved ideas. Keep
            the ones that are right.
          </small>
          {!cards.length && <p className="muted">No new cards were found.</p>}
          <ul>
            {cards.map((card, i) => (
              <li key={i}>
                <label>
                  <input
                    type="checkbox"
                    checked={chosen.has(i)}
                    onChange={(e) =>
                      setChosen((s) => {
                        const next = new Set(s);
                        if (e.target.checked) next.add(i);
                        else next.delete(i);
                        return next;
                      })
                    }
                  />
                  <span>
                    <RichText text={card.cue} className="inline" />
                    <span className="muted"> → </span>
                    <RichText text={card.answer} className="inline" />
                  </span>
                </label>
              </li>
            ))}
          </ul>
          <div className="row-actions">
            <button
              className="button secondary small"
              disabled={busy}
              onClick={() => setCards(null)}
            >
              Discard
            </button>
            <button
              className="button primary small"
              disabled={busy || !chosen.size}
              onClick={() => void save()}
            >
              {busy && <LoaderCircle size={13} className="spin" />}
              Save {chosen.size} {chosen.size === 1 ? "card" : "cards"}
            </button>
          </div>
        </div>
      )}
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
