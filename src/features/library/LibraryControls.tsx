import { ExportButton } from "../settings/TransferPanels";
import { useEffect, useState, type FormEvent } from "react";
import {
  Archive,
  ArrowRight,
  BookOpen,
  FolderOpen,
  LoaderCircle,
  Plus,
  Search,
} from "lucide-react";
import { Modal } from "../../components/Modal";
import { api, errorMessage } from "../../lib/ipc";
import {
  semesterInputSchema,
  type Bootstrap,
  type MigrationPlan,
  type SearchHit,
  type SearchScope,
  type SemesterInput,
  type RootSelection,
} from "../../lib/contracts";

export function SemesterSwitcher({
  data,
  busy,
  onSelect,
  onNew,
}: {
  data: Bootstrap;
  busy: boolean;
  onSelect: (id: string) => void;
  onNew: () => void;
}) {
  if (data.migrationRequired)
    return (
      <div className="semester-switcher">
        <small>EXISTING LIBRARY</small>
        <strong>Ready to organize</strong>
      </div>
    );
  return (
    <div className="semester-switcher">
      <label htmlFor="semester-selection">SEMESTER</label>
      <select
        id="semester-selection"
        disabled={busy}
        value={data.selfStudy ? "self-study" : (data.activeSemesterId ?? "")}
        onChange={(e) =>
          e.target.value === "new" ? onNew() : onSelect(e.target.value)
        }
      >
        {data.selfStudy && <option value="self-study">Self-Study</option>}
        {data.semesters
          .filter(
            (s) => s.status === "active" || s.id === data.activeSemesterId,
          )
          .map((s) => (
            <option key={s.id} value={s.id}>
              {s.label}
              {s.status === "archived" ? " · Read-only" : ""}
            </option>
          ))}
        <option value="new">+ New semester</option>
      </select>
    </div>
  );
}
export function WorkspaceSwitcher({
  active,
  busy,
  onSelect,
}: {
  active: boolean;
  busy: boolean;
  onSelect: () => void;
}) {
  return (
    <button
      className={"workspace-switch " + (active ? "selected" : "")}
      disabled={busy}
      onClick={onSelect}
    >
      <BookOpen size={15} />
      Self-Study <small>Learn anything</small>
    </button>
  );
}
function initialSemester(): SemesterInput {
  const date = new Date();
  return {
    label: (date.getMonth() < 6 ? "Spring" : "Fall") + " " + date.getFullYear(),
    startDate: null,
    endDate: null,
  };
}
function SemesterFields({
  value,
  onChange,
}: {
  value: SemesterInput;
  onChange: (v: SemesterInput) => void;
}) {
  return (
    <div className="form-fields">
      <label>
        Semester name
        <input
          autoFocus
          required
          maxLength={80}
          value={value.label}
          placeholder="e.g. Spring 2027"
          onChange={(e) => onChange({ ...value, label: e.target.value })}
        />
      </label>
      <div className="semester-dates">
        <label>
          Start date <span className="optional">optional</span>
          <input
            type="date"
            value={value.startDate ?? ""}
            onChange={(e) =>
              onChange({ ...value, startDate: e.target.value || null })
            }
          />
        </label>
        <label>
          End date <span className="optional">optional</span>
          <input
            type="date"
            value={value.endDate ?? ""}
            min={value.startDate ?? undefined}
            onChange={(e) =>
              onChange({ ...value, endDate: e.target.value || null })
            }
          />
        </label>
      </div>
    </div>
  );
}
export function NewSemesterDialog({
  busy,
  error,
  onClose,
  onCreate,
}: {
  busy: boolean;
  error: string;
  onClose: () => void;
  onCreate: (input: SemesterInput) => Promise<boolean>;
}) {
  const [input, setInput] = useState(initialSemester);
  const [localError, setError] = useState("");
  async function submit(e: FormEvent) {
    e.preventDefault();
    const parsed = semesterInputSchema.safeParse(input);
    if (!parsed.success) {
      setError(parsed.error.issues[0].message);
      return;
    }
    if (await onCreate(parsed.data)) onClose();
  }
  return (
    <Modal title="A fresh semester" onClose={onClose} busy={busy}>
      <p className="modal-intro">
        Keep this term’s classes together. Past semesters will stay available
        whenever you need them.
      </p>
      <form onSubmit={submit}>
        <fieldset disabled={busy}>
          <SemesterFields value={input} onChange={setInput} />
        </fieldset>
        {(error || localError) && (
          <p role="alert" className="notice error">
            {error || localError}
          </p>
        )}
        <div className="modal-actions">
          <button
            type="button"
            className="button ghost"
            disabled={busy}
            onClick={onClose}
          >
            Cancel
          </button>
          <button className="button primary" disabled={busy}>
            Create semester <Plus size={15} />
          </button>
        </div>
      </form>
    </Modal>
  );
}
export function MigrationPreview({
  onClose,
  onMigrate,
}: {
  onClose: () => void;
  onMigrate: (token: string) => Promise<boolean>;
}) {
  const [input, setInput] = useState(initialSemester);
  const [plan, setPlan] = useState<MigrationPlan | null>(null);
  const [location, setLocation] = useState<RootSelection | null>(null);
  async function chooseLocation() {
    setBusy(true);
    setError("");
    try {
      const chosen = await api.chooseRoot();
      if (chosen) setLocation(chosen);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  const [busy, setBusy] = useState(false);
  const [freshPreview, setFreshPreview] = useState(false);
  const [error, setError] = useState("");
  async function preview(restart = false) {
    setBusy(true);
    setError("");
    try {
      setPlan(
        await api.migrationPreview(
          input,
          restart || freshPreview,
          location?.handle ?? null,
        ),
      );
      setFreshPreview(false);
    } catch (e) {
      setError(errorMessage(e));
      setFreshPreview(false);
    } finally {
      setBusy(false);
    }
  }
  async function apply() {
    if (!plan) return;
    setBusy(true);
    setError("");
    try {
      if (await onMigrate(plan.token)) onClose();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Modal
      title="Organize your existing library"
      onClose={onClose}
      busy={busy}
      wide
    >
      <p className="modal-intro">
        Copy your classes into a semester inside College Companion. Your
        original folders, notes, sessions, and history will be kept.
      </p>
      {!plan ? (
        <>
          <fieldset disabled={busy}>
            <SemesterFields value={input} onChange={setInput} />
          </fieldset>
          <div className="library-location">
            <FolderOpen size={18} />
            <div>
              <span>LIBRARY DESTINATION</span>
              <p>{location?.displayPath ?? "Current library folder"}</p>
            </div>
            <button
              className="text-link"
              disabled={busy}
              onClick={() => void chooseLocation()}
            >
              Change
            </button>
          </div>
          <div className="migration-explanation">
            <Archive size={20} />
            <span>
              Review the source folders and space needed before making changes.
              Active replies must finish or be stopped first.
            </span>
          </div>
        </>
      ) : (
        <>
          <p className="migration-destination">
            Destination: {plan.destinationPath}
          </p>
          <h3>
            {plan.semesterLabel}
            {plan.resumable ? " · Prepared migration" : ""}
          </h3>
          <div className="migration-list">
            {plan.classes.map((c) => (
              <div key={c.id}>
                <strong>{c.title}</strong>
                <small>
                  {c.fileCount} files · {formatBytes(c.bytes)}
                </small>
                <p>{c.sourcePath}</p>
              </div>
            ))}
            {!plan.classes.length && (
              <p>No classes to copy. Your learner profile will be preserved.</p>
            )}
          </div>
          <p className="muted">
            Copy size: {formatBytes(plan.totalBytes)} · Free space:{" "}
            {formatBytes(plan.availableBytes)}
          </p>
          <p className="notice">
            Original folders stay intact. Future sessions will use the verified
            semester copies.
          </p>
        </>
      )}
      {error && (
        <p role="alert" className="notice error">
          {error}
        </p>
      )}
      <div className="modal-actions">
        <button className="button ghost" disabled={busy} onClick={onClose}>
          Later
        </button>
        {(error || plan) && (
          <button
            className="button secondary"
            disabled={busy}
            onClick={() => {
              setPlan(null);
              setFreshPreview(true);
              setError("");
            }}
          >
            New preview
          </button>
        )}
        <button
          className="button primary"
          disabled={
            busy || !!(plan && plan.availableBytes < plan.totalBytes + 16777216)
          }
          onClick={() => void (plan ? apply() : preview())}
        >
          {busy ? (
            <>
              <LoaderCircle className="spin" size={15} />
              Working…
            </>
          ) : plan ? (
            "Copy & organize"
          ) : (
            "Review migration"
          )}
          <ArrowRight size={15} />
        </button>
      </div>
    </Modal>
  );
}
function formatBytes(bytes: number) {
  return (
    new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 }).format(
      bytes / 1048576,
    ) + " MB"
  );
}

export function SemesterArchive({
  data,
  busy,
  onBrowse,
  onStatus,
  onReveal,
  onNew,
}: {
  data: Bootstrap;
  busy: boolean;
  onBrowse: (id: string) => void;
  onStatus: (
    id: string,
    status: "active" | "archived",
    revision: string,
  ) => void;
  onReveal: (id: string) => void;
  onNew: () => void;
}) {
  return (
    <section className="library-view">
      <div className="page-heading">
        <div>
          <span className="section-kicker">YOUR LEARNING OVER TIME</span>
          <h1>
            Past semesters<span className="heading-period">.</span>
          </h1>
          <p>
            Browse earlier work safely, or reopen a semester to continue
            learning.
          </p>
        </div>
        <button
          className="button primary"
          disabled={busy || data.migrationRequired}
          onClick={onNew}
        >
          <Plus size={15} />
          New semester
        </button>
      </div>
      {!data.semesters.length && (
        <p className="notice">
          Organize your existing library to start using semesters.
        </p>
      )}
      <div className="semester-grid">
        {data.semesters.map((s) => (
          <article className="semester-card" key={s.id}>
            <div className="semester-card-top">
              <Archive size={21} />
              <span className="semester-state">
                {s.status === "archived"
                  ? "Read-only archive"
                  : "Open for editing"}
              </span>
            </div>
            <h2>{s.label}</h2>
            <p>
              {s.classCount} {s.classCount === 1 ? "class" : "classes"}
              {s.startDate ? " · " + s.startDate : ""}
              {s.endDate ? " – " + s.endDate : ""}
            </p>
            <div className="semester-card-actions">
              <ExportButton scope="semester" id={s.id} disabled={busy} />
              <button
                className="button primary small"
                disabled={busy}
                onClick={() => onBrowse(s.id)}
              >
                Browse <ArrowRight size={14} />
              </button>
              <button
                className="button secondary small"
                disabled={busy}
                onClick={() =>
                  onStatus(
                    s.id,
                    s.status === "archived" ? "active" : "archived",
                    s.revisionId,
                  )
                }
              >
                {s.status === "archived" ? "Reopen for editing" : "Archive"}
              </button>
              <button
                className="icon-button"
                aria-label={"Reveal " + s.label + " in file manager"}
                disabled={busy}
                onClick={() => onReveal(s.id)}
              >
                <FolderOpen size={16} />
              </button>
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}
export function ScopePills({
  scope,
  onChange,
  hasClass,
  selfStudy,
}: {
  scope: SearchScope;
  onChange: (v: SearchScope) => void;
  hasClass: boolean;
  selfStudy: boolean;
}) {
  return (
    <div className="scope-pills" role="group" aria-label="Search scope">
      {(
        [
          ["class", "This class"],
          ["semester", selfStudy ? "Self-Study" : "This semester"],
          ["include-past", "Include past semesters"],
        ] as const
      ).map(([value, label]) => (
        <button
          key={value}
          disabled={value === "class" && !hasClass}
          aria-pressed={value === scope}
          onClick={() => onChange(value)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
export function SearchWorkspace({
  data,
  onOpen,
  onReveal,
}: {
  data: Bootstrap;
  onOpen: (hit: SearchHit) => void;
  onReveal: (hit: SearchHit) => void;
}) {
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<SearchScope>("semester");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    let alive = true;
    setHits([]);
    setError("");
    setBusy(!!query.trim());
    const timer = setTimeout(() => {
      if (!query.trim()) return;
      void api
        .search(query, scope, data.activeClassId)
        .then((value) => {
          if (alive) setHits(value);
        })
        .catch((e) => {
          if (alive) setError(errorMessage(e));
        })
        .finally(() => {
          if (alive) setBusy(false);
        });
    }, 220);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [query, scope, data.activeClassId, data.activeSemesterId]);
  return (
    <section className="library-view search-workspace">
      <div className="page-heading">
        <div>
          <span className="section-kicker">FROM YOUR LOCAL LIBRARY</span>
          <h1>
            Search<span className="heading-period">.</span>
          </h1>
          <p>
            Find notes and saved conversations. Search stays on this computer.
          </p>
        </div>
      </div>
      <label className="search-box library-search">
        <Search size={18} />
        <input
          autoFocus
          value={query}
          maxLength={500}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Search for a concept, question, or phrase…"
          aria-label="Search library"
        />
      </label>
      <ScopePills
        scope={scope}
        onChange={setScope}
        hasClass={!!data.activeClassId}
        selfStudy={data.selfStudy}
      />
      {error && (
        <p role="alert" className="notice error">
          {error}
        </p>
      )}
      {busy ? (
        <p className="muted" role="status">
          <LoaderCircle className="spin" size={15} />
          Searching local files…
        </p>
      ) : (
        query.trim() &&
        !error && (
          <p className="muted" role="status">
            {hits.length} results
            {hits.length === 80 ? " · refine your search for more" : ""}
          </p>
        )
      )}
      <div className="search-results">
        {hits.map((hit) => (
          <article key={hit.classId + hit.relativePath}>
            <button className="search-result-open" onClick={() => onOpen(hit)}>
              <small>
                {hit.classTitle} ·{" "}
                {data.semesters.find((s) => s.id === hit.semesterId)?.label ??
                  (data.migrationRequired ? "Existing library" : "Self-Study")}
              </small>
              <strong>
                {hit.relativePath === "class.json" ? hit.classTitle : hit.title}
              </strong>
              <p>{hit.snippet}</p>
              <span>
                {hit.sessionId ? "Open conversation" : "Open class"}{" "}
                <ArrowRight size={13} />
              </span>
            </button>
            <button
              className="icon-button"
              aria-label={"Reveal " + hit.title + " in file manager"}
              onClick={() => onReveal(hit)}
            >
              <FolderOpen size={15} />
            </button>
          </article>
        ))}
      </div>
      {!query && (
        <p className="search-hint">
          Text notes, saved sessions, and existing memory records are
          searchable. PDF, audio, and video extraction arrives with Chapters &
          Materials.
        </p>
      )}
    </section>
  );
}
