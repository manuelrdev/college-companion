import { useEffect, useState } from "react";
import { BookOpen, LoaderCircle, Search, Sparkles } from "lucide-react";
import { ScopePills } from "../library/LibraryControls";
import { studyApi } from "../../lib/study";
import { errorMessage } from "../../lib/ipc";
import type { Bootstrap, SearchScope } from "../../lib/contracts";
import type { Citation } from "../../lib/study-contracts";
import { timeLabel } from "./SourceViewer";
export function MemoryWorkspace({
  data,
  ready,
  onSource,
  onAsk,
}: {
  data: Bootstrap;
  ready: boolean;
  onSource: (c: Citation) => void;
  onAsk: (question: string, scope: SearchScope) => void;
}) {
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<SearchScope>("semester");
  const [hits, setHits] = useState<Citation[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const active = data.classes.find((c) => c.id === data.activeClassId);
  useEffect(() => {
    let alive = true;
    setBusy(!!query.trim());
    setError("");
    setHits([]);
    const timer = setTimeout(() => {
      if (!query.trim()) return;
      void studyApi
        .search(query, scope, data.activeClassId)
        .then((hits) => {
          if (alive) setHits(hits);
        })
        .catch((e) => {
          if (alive) setError(errorMessage(e));
        })
        .finally(() => {
          if (alive) setBusy(false);
        });
    }, 250);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [query, scope, data.activeClassId, data.activeSemesterId]);
  return (
    <section className="library-view memory-workspace">
      <div className="page-heading">
        <div>
          <span className="section-kicker">YOUR SOURCES, CONNECTED</span>
          <h1>
            Consult memory<span className="heading-period">.</span>
          </h1>
          <p>
            Search notes, transcripts, propositions, chains, and saved
            conversations. Open the evidence or ask a grounded question.
          </p>
        </div>
      </div>
      <label className="search-box library-search">
        <Search size={18} />
        <input
          autoFocus
          maxLength={1000}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="What do you want to remember or connect?"
          aria-label="Consult memory question"
        />
      </label>
      <ScopePills
        scope={scope}
        onChange={setScope}
        hasClass={!!active}
        selfStudy={data.selfStudy}
      />
      <div className="memory-ask-row">
        <button
          className="button primary"
          disabled={
            busy ||
            !ready ||
            !active ||
            active.readOnly ||
            !query.trim() ||
            !hits.length
          }
          onClick={() => onAsk(query, scope)}
        >
          <Sparkles size={15} />
          Ask about these sources
        </button>
        <span>
          {!active
            ? "Choose a class to save a Q&A session."
            : active.readOnly
              ? "Browse this archive or select an active class for Q&A."
              : !ready
                ? "Connect your existing AI plan for answers. Local search is ready."
                : "Answers use selected excerpts through your existing plan."}
        </span>
      </div>
      {busy && (
        <p role="status">
          <LoaderCircle className="spin" size={16} />
          Searching local evidence…
        </p>
      )}
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
      <div className="memory-results">
        {hits.map((c) => (
          <button
            key={c.id}
            className="memory-result"
            onClick={() => onSource(c)}
          >
            <div>
              <BookOpen size={15} />
              <strong>
                {c.label} · {c.title}
              </strong>
              <small>
                {c.page !== null
                  ? "Page / slide " + c.page
                  : c.startSeconds !== null
                    ? timeLabel(c.startSeconds)
                    : "Local text source"}
              </small>
            </div>
            <p>{c.excerpt}</p>
            <span>Open cited source →</span>
          </button>
        ))}
      </div>
      {query.trim() && !busy && !hits.length && !error && (
        <p className="notice">
          No matching evidence yet. Try a specific concept, attach chapter
          material, or include past semesters. No AI request was sent.
        </p>
      )}
    </section>
  );
}
