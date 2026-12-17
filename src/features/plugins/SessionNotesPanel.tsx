import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { Eye, NotebookPen, Pencil, X } from "lucide-react";
import { pluginsApi, type SessionNotes } from "../../lib/plugins";
import { errorMessage } from "../../lib/ipc";

const MarkdownMessage = lazy(() => import("../chat/MarkdownMessage"));

/**
 * Markdown notes beside one session, saved in the class folder with a
 * revision check (a stale copy never overwrites newer notes).
 */
export function SessionNotesPanel({
  classId,
  sessionId,
  readOnly,
  onClose,
}: {
  classId: string;
  sessionId: string | null;
  readOnly: boolean;
  onClose: () => void;
}) {
  const [notes, setNotes] = useState<SessionNotes | null>(null);
  const [text, setText] = useState("");
  const [preview, setPreview] = useState(false);
  const [state, setState] = useState<"idle" | "saving" | "saved" | "error">(
    "idle",
  );
  const [error, setError] = useState("");
  const timer = useRef<number | undefined>(undefined);
  const latest = useRef({ notes, text });
  latest.current = { notes, text };
  useEffect(() => {
    setNotes(null);
    setText("");
    setError("");
    if (!sessionId) return;
    let cancelled = false;
    pluginsApi
      .loadNotes(classId, sessionId)
      .then((value) => {
        if (cancelled) return;
        setNotes(value);
        setText(value?.markdown ?? "");
      })
      .catch((e) => !cancelled && setError(errorMessage(e)));
    return () => {
      cancelled = true;
    };
  }, [classId, sessionId]);
  async function save() {
    if (!sessionId || readOnly) return;
    const { notes: current, text: markdown } = latest.current;
    if ((current?.markdown ?? "") === markdown) return;
    setState("saving");
    try {
      const saved = await pluginsApi.saveNotes(
        classId,
        sessionId,
        current?.revisionId ?? null,
        markdown,
      );
      setNotes(saved);
      setState("saved");
      setError("");
    } catch (e) {
      setState("error");
      setError(errorMessage(e));
    }
  }
  useEffect(() => () => window.clearTimeout(timer.current), []);
  return (
    <aside className="session-notes" aria-label="Session notes">
      <header>
        <NotebookPen size={14} />
        <strong>Session notes</strong>
        <span className="muted">
          {state === "saving"
            ? "Saving…"
            : state === "saved"
              ? "Saved"
              : state === "error"
                ? "Not saved"
                : ""}
        </span>
        <button
          className="icon-button"
          aria-label={preview ? "Edit notes" : "Preview notes"}
          onClick={() => setPreview((v) => !v)}
        >
          {preview ? <Pencil size={13} /> : <Eye size={13} />}
        </button>
        <button
          className="icon-button"
          aria-label="Close notes"
          onClick={() => {
            void save();
            onClose();
          }}
        >
          <X size={13} />
        </button>
      </header>
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
      {!sessionId ? (
        <p className="muted">
          Send a first message to start notes for this session.
        </p>
      ) : preview ? (
        <div className="session-notes-preview">
          <Suspense fallback={<pre>{text}</pre>}>
            <MarkdownMessage
              content={text || "_No notes yet._"}
              onError={setError}
            />
          </Suspense>
        </div>
      ) : (
        <textarea
          aria-label="Session notes (Markdown)"
          value={text}
          readOnly={readOnly}
          placeholder="Markdown and LaTeX ($...$) work here."
          onChange={(e) => {
            setText(e.target.value);
            setState("idle");
            window.clearTimeout(timer.current);
            timer.current = window.setTimeout(() => void save(), 1200);
          }}
          onBlur={() => void save()}
        />
      )}
    </aside>
  );
}
