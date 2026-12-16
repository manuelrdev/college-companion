import { useState } from "react";
import { Check, LoaderCircle, Sparkles, X } from "lucide-react";
import { studyApi, type Extraction } from "../../lib/study";
import { errorMessage } from "../../lib/ipc";

/**
 * Proposed atomic ideas (and links) from the last Teach or Measure answer.
 * Nothing is saved until the learner chooses Save selected; saved ideas become
 * review cards and knowledge-graph nodes with their citations.
 */
export function ExtractionStrip({
  classId,
  value,
  onDone,
}: {
  classId: string;
  value: Extraction;
  onDone: (saved: boolean) => void;
}) {
  const [concepts, setConcepts] = useState(value.concepts.map(() => true));
  const [links, setLinks] = useState(value.links.map(() => true));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function save() {
    setBusy(true);
    setError("");
    try {
      const known = new Set(
        (await studyApi.status(classId)).propositions.map((p) => p.id),
      );
      const created: (string | null)[] = [];
      for (const [i, concept] of value.concepts.entries()) {
        if (!concepts[i]) {
          created.push(null);
          continue;
        }
        const status = await studyApi.idea(classId, {
          id: null,
          expectedRevision: null,
          title: concept.title,
          body: concept.body,
          citations: concept.citations,
        });
        const id = status.propositions.find((p) => !known.has(p.id))?.id;
        if (id) known.add(id);
        created.push(id ?? null);
      }
      for (const [i, link] of value.links.entries()) {
        if (!links[i]) continue;
        const steps = link.steps.map((s) =>
          s.kind === "existing" ? s.id : created[s.index],
        );
        if (steps.some((s) => !s)) continue;
        await studyApi.chain(classId, {
          id: null,
          expectedRevision: null,
          title: link.title,
          explanation: link.explanation,
          steps: steps as string[],
          citations: [],
        });
      }
      onDone(true);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  const linkUsable = (i: number) =>
    value.links[i].steps.every(
      (s) => s.kind === "existing" || concepts[s.index],
    );
  const any = concepts.some(Boolean);
  return (
    <section className="extraction-strip" aria-label="Extracted concepts">
      <header>
        <Sparkles size={13} />
        Save extracted concepts to Review queue &amp; Knowledge graph?
        <button
          className="icon-button"
          aria-label="Dismiss extracted concepts"
          disabled={busy}
          onClick={() => onDone(false)}
        >
          <X size={12} />
        </button>
      </header>
      <ul>
        {value.concepts.map((c, i) => (
          <li key={`c${i}`}>
            <label>
              <input
                type="checkbox"
                checked={concepts[i]}
                disabled={busy}
                onChange={(e) =>
                  setConcepts(
                    concepts.map((v, j) => (j === i ? e.target.checked : v)),
                  )
                }
              />
              <span>
                <strong>{c.title}</strong> {c.body}
                {c.citations.length > 0 && (
                  <small> · {c.citations.map((x) => x.label).join(", ")}</small>
                )}
              </span>
            </label>
          </li>
        ))}
        {value.links.map((l, i) => (
          <li key={`l${i}`} className="extraction-link">
            <label>
              <input
                type="checkbox"
                checked={links[i] && linkUsable(i)}
                disabled={busy || !linkUsable(i)}
                onChange={(e) =>
                  setLinks(
                    links.map((v, j) => (j === i ? e.target.checked : v)),
                  )
                }
              />
              <span>
                <strong>Chain: {l.title}</strong> {l.explanation}
              </span>
            </label>
          </li>
        ))}
      </ul>
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
      <div className="extraction-actions">
        <button
          className="button primary small"
          disabled={busy || !any}
          onClick={() => void save()}
        >
          {busy ? (
            <LoaderCircle size={12} className="spin" />
          ) : (
            <Check size={12} />
          )}
          Save selected
        </button>
      </div>
    </section>
  );
}
