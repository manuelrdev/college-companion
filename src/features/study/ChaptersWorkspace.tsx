import { useState } from "react";
import {
  BookOpen,
  FilePlus,
  FileText,
  LoaderCircle,
  Play,
  Plus,
  RefreshCw,
  Square,
} from "lucide-react";
import { Modal } from "../../components/Modal";
import { studyApi } from "../../lib/study";
import { errorMessage } from "../../lib/ipc";
import { isWindows } from "../../lib/platform";
import type { ClassSummary } from "../../lib/contracts";
import type { Citation, Chapter, Material } from "../../lib/study-contracts";
import type { Session } from "../../lib/ai";
import { useStudy } from "./useStudy";
export function materialCitation(
  classId: string,
  material: Material,
): Citation {
  return {
    id: material.id,
    classId,
    sourceId: material.id,
    relativePath: material.originalPath,
    title: material.title,
    sourceHash: material.sha256,
    page: ["pdf", "slides", "image"].includes(material.kind) ? 1 : null,
    startSeconds: ["audio", "video"].includes(material.kind) ? 0 : null,
    endSeconds: null,
    excerpt: material.warnings.join(" "),
    label: "Source",
  };
}
export function ChaptersWorkspace({
  classroom,
  onSession,
  onSource,
  onBusy,
  onSaved,
}: {
  classroom: ClassSummary;
  onSession: (s: Session) => void;
  onSource: (c: Citation) => void;
  onBusy: (v: boolean) => void;
  onSaved: () => void;
}) {
  const state = useStudy(classroom.id);
  const [selected, setSelected] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [dialog, setDialog] = useState<
    "chapter" | "note" | "syllabus" | "transcript" | null
  >(null);
  const [editing, setEditing] = useState<Chapter | null>(null);
  const [title, setTitle] = useState("");
  const [goal, setGoal] = useState("");
  const [text, setText] = useState("");
  const [target, setTarget] = useState<Material | null>(null);
  const [language, setLanguage] = useState("en-US");
  const [transcribe, setTranscribe] = useState(!isWindows);
  const chapter = state.data.chapters.find((c) => c.id === selected);
  const materials = state.data.materials.filter(
    (m) => m.chapterId === selected,
  );
  async function run(action: () => Promise<void>) {
    setBusy(true);
    onBusy(true);
    state.setError("");
    try {
      await action();
      onSaved();
    } catch (e) {
      state.setError(errorMessage(e));
    } finally {
      setBusy(false);
      onBusy(false);
    }
  }
  function addChapter(existing: Chapter | null = null) {
    setEditing(existing);
    setTitle(existing?.title ?? "");
    setGoal(existing?.goal ?? "");
    setDialog("chapter");
  }
  function note() {
    setTitle("");
    setText("");
    setDialog("note");
  }
  async function syllabus(material: Material) {
    await run(async () => {
      const proposals = await studyApi.syllabus(classroom.id, material.id);
      setTarget(material);
      setText(proposals.join("\n"));
      setDialog("syllabus");
    });
  }
  return (
    <div className="chapters-workspace">
      <aside className="chapter-list">
        <div>
          <h3>Chapters</h3>
          <button
            className="icon-button"
            aria-label="Add chapter"
            disabled={busy || classroom.readOnly}
            onClick={() => addChapter()}
          >
            <Plus size={16} />
          </button>
        </div>
        <button
          className={selected === null ? "selected" : ""}
          onClick={() => setSelected(null)}
        >
          <FileText size={15} />
          Class materials
          <small>
            {state.data.materials.filter((m) => m.chapterId === null).length}
          </small>
        </button>
        {state.data.chapters.map((c) => (
          <button
            key={c.id}
            className={selected === c.id ? "selected" : ""}
            onClick={() => setSelected(c.id)}
          >
            <BookOpen size={15} />
            <span>
              {c.order + 1}. {c.title}
            </span>
            <small>
              {state.data.materials.filter((m) => m.chapterId === c.id).length}
            </small>
          </button>
        ))}
      </aside>
      <section className="chapter-content">
        <div className="study-section-heading">
          <div>
            <span className="section-kicker">
              {chapter ? "FOCUSED STUDY" : "YOUR LOCAL SOURCES"}
            </span>
            <h2>{chapter?.title ?? "Class materials"}</h2>
            <p>
              {chapter?.goal ??
                "Attach your syllabus, notes, slides, recordings, and videos. Originals stay in your library."}
            </p>
          </div>
          {chapter && (
            <div className="panel-actions">
              <button
                className="button secondary small"
                disabled={busy || classroom.readOnly}
                onClick={() => addChapter(chapter)}
              >
                Edit chapter
              </button>
              <button
                className="button primary small"
                disabled={busy || classroom.readOnly}
                onClick={() =>
                  void run(async () =>
                    onSession(
                      await studyApi.startChapter(classroom.id, chapter.id),
                    ),
                  )
                }
              >
                <Play size={14} />
                Study chapter
              </button>
            </div>
          )}
        </div>
        <div className="material-controls">
          <button
            className="button primary small"
            disabled={busy || classroom.readOnly}
            onClick={() =>
              void run(async () => {
                const result = await studyApi.import(
                  classroom.id,
                  selected,
                  language,
                  transcribe,
                );
                if (result) state.setData(result);
                await state.refresh();
              })
            }
          >
            <FilePlus size={15} />
            Attach materials
          </button>
          <button
            className="button secondary small"
            disabled={busy || classroom.readOnly}
            onClick={note}
          >
            <Plus size={14} />
            Write a note
          </button>
          <label>
            Recording language
            <select
              value={language}
              onChange={(e) => setLanguage(e.target.value)}
              disabled={busy || isWindows}
            >
              {[
                ["en-US", "English"],
                ["es-ES", "Spanish"],
                ["pt-BR", "Portuguese"],
                ["fr-FR", "French"],
                ["de-DE", "German"],
                ["it-IT", "Italian"],
              ].map(([id, label]) => (
                <option key={id} value={id}>
                  {label}
                </option>
              ))}
            </select>
          </label>
          <label className="checkbox-label">
            <input
              type="checkbox"
              checked={transcribe}
              onChange={(e) => setTranscribe(e.target.checked)}
              disabled={isWindows}
            />
            On-device transcription
          </label>
        </div>
        <p className="local-extraction-note">
          {isWindows
            ? "Text, PPTX, and searchable PDF extraction run on this PC. For scans, images, audio, and video, add a text transcript. Automatic OCR and speech extraction are available on macOS."
            : "Extraction runs on this Mac. Speech needs macOS permission and on-device language support."}{" "}
          Only excerpts you ask about go to your selected AI plan.
        </p>
        {state.loading && (
          <p role="status">
            <LoaderCircle className="spin" size={16} />
            Opening materials…
          </p>
        )}
        {state.error && (
          <p role="alert" className="notice error">
            {state.error}
          </p>
        )}
        {!materials.length && !state.loading && (
          <div className="materials-empty">
            <BookOpen size={32} />
            <h3>
              {chapter
                ? "Give this chapter its sources."
                : "Start with your syllabus."}
            </h3>
            <p>
              Add a PDF or PPTX, then choose Create chapters from syllabus to
              review detected headings. You can also create chapters yourself.
            </p>
          </div>
        )}
        <div className="materials-grid">
          {materials.map((material) => {
            const job = state.jobs.find(
              (j) =>
                j.sourceId === material.id &&
                ["queued", "running", "canceling"].includes(j.status),
            );
            return (
              <article className="material-card" key={material.id}>
                <div className="material-card-top">
                  <FileText size={19} />
                  <span className="material-status">
                    {job?.status ?? material.status}
                  </span>
                </div>
                <h3>{material.title}</h3>
                <p>
                  {material.kind.toUpperCase()} ·{" "}
                  {(material.size / 1048576).toFixed(1)} MB ·{" "}
                  {material.chunkCount} text excerpts
                </p>
                {material.error && (
                  <p className="notice error">{material.error}</p>
                )}
                {material.warnings.map((warning, i) => (
                  <p key={i} className="material-warning">
                    {warning}
                  </p>
                ))}
                <div className="material-actions">
                  <button
                    className="button secondary small"
                    onClick={() =>
                      onSource(materialCitation(classroom.id, material))
                    }
                  >
                    Open source
                  </button>
                  {job ? (
                    <button
                      className="text-link"
                      disabled={job.status === "canceling"}
                      onClick={() =>
                        void studyApi
                          .cancel(job.id)
                          .then(state.refresh)
                          .catch((e) => state.setError(errorMessage(e)))
                      }
                    >
                      <Square size={12} />
                      Cancel
                    </button>
                  ) : (
                    !classroom.readOnly && (
                      <>
                        {material.status === "ready" && (
                          <button
                            className="text-link"
                            disabled={busy}
                            onClick={() => void syllabus(material)}
                          >
                            Create chapters from syllabus
                          </button>
                        )}
                        {[
                          "queued",
                          "running",
                          "failed",
                          "canceled",
                          "needs-text",
                        ].includes(material.status) && (
                          <button
                            className="text-link"
                            disabled={busy}
                            onClick={() =>
                              void run(async () => {
                                await studyApi.retry(
                                  classroom.id,
                                  material.id,
                                  language,
                                  transcribe,
                                );
                                await state.refresh();
                              })
                            }
                          >
                            <RefreshCw size={12} />
                            Retry extraction
                          </button>
                        )}
                        <button
                          className="text-link"
                          disabled={busy}
                          onClick={() => {
                            setTarget(material);
                            setText("");
                            setDialog("transcript");
                          }}
                        >
                          Add transcript
                        </button>
                      </>
                    )
                  )}
                </div>
              </article>
            );
          })}
        </div>
      </section>
      {dialog && (
        <Modal
          title={
            dialog === "chapter"
              ? editing
                ? "Edit chapter"
                : "Add a chapter"
              : dialog === "note"
                ? "A note for this chapter"
                : dialog === "syllabus"
                  ? "Review chapter titles"
                  : "Add a transcript"
          }
          busy={busy}
          onClose={() => setDialog(null)}
          wide
        >
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void run(async () => {
                if (dialog === "chapter") {
                  state.setData(
                    await studyApi.chapter(classroom.id, {
                      id: editing?.id ?? null,
                      expectedRevision: editing?.revisionId ?? null,
                      title,
                      order: editing?.order ?? state.data.chapters.length,
                      goal,
                    }),
                  );
                } else if (dialog === "note") {
                  state.setData(
                    await studyApi.addText(classroom.id, selected, title, text),
                  );
                } else if (dialog === "syllabus") {
                  state.setData(
                    await studyApi.applySyllabus(
                      classroom.id,
                      text
                        .split("\n")
                        .map((s) => s.trim())
                        .filter(Boolean),
                    ),
                  );
                } else if (target) {
                  state.setData(
                    await studyApi.transcript(classroom.id, target.id, text),
                  );
                }
                setDialog(null);
                await state.refresh();
              });
            }}
          >
            <fieldset disabled={busy}>
              {["chapter", "note"].includes(dialog) && (
                <label>
                  Title
                  <input
                    autoFocus
                    required
                    maxLength={200}
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                  />
                </label>
              )}
              {dialog === "chapter" ? (
                <label>
                  Learning goal
                  <textarea
                    value={goal}
                    maxLength={4000}
                    rows={4}
                    placeholder="What should you understand or be able to do?"
                    onChange={(e) => setGoal(e.target.value)}
                  />
                </label>
              ) : (
                <label>
                  {dialog === "syllabus"
                    ? "One chapter title per line"
                    : dialog === "transcript"
                      ? "Transcript text"
                      : "Your note"}
                  <textarea
                    required
                    value={text}
                    onChange={(e) => setText(e.target.value)}
                    maxLength={1000000}
                    rows={12}
                    placeholder={
                      dialog === "syllabus"
                        ? "Review detected headings or enter chapter titles."
                        : "Write or paste text here. Markdown and equations are supported."
                    }
                  />
                </label>
              )}
              {dialog === "syllabus" && (
                <p className="muted">
                  Detected headings are suggestions. Edit or remove them before
                  creating chapters; existing chapters are preserved.
                </p>
              )}
            </fieldset>
            {state.error && (
              <p role="alert" className="notice error">
                {state.error}
              </p>
            )}
            <div className="modal-actions">
              <button
                type="button"
                className="button ghost"
                disabled={busy}
                onClick={() => setDialog(null)}
              >
                Cancel
              </button>
              <button className="button primary" disabled={busy}>
                {busy
                  ? "Saving…"
                  : dialog === "syllabus"
                    ? "Create reviewed chapters"
                    : "Save"}
              </button>
            </div>
          </form>
        </Modal>
      )}
    </div>
  );
}
