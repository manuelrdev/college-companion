import { useCallback, useEffect, useState } from "react";
import {
  ArrowDown,
  ArrowRight,
  BookOpen,
  ChevronDown,
  ChevronRight,
  CircleHelp,
  FolderOpen,
  GitBranch,
  GraduationCap,
  HardDrive,
  Layers3,
  Library,
  LoaderCircle,
  LockKeyhole,
  MessageSquare,
  Network,
  Paperclip,
  Plus,
  RefreshCw,
  Search,
  Settings2,
  ShieldCheck,
  Sparkles,
  X,
} from "lucide-react";
import { Brand, Constellation } from "../components/Brand";
import { Onboarding } from "../features/onboarding/Onboarding";
import {
  ModelsDialog,
  NewClassDialog,
  ProfileDialog,
} from "../features/workspace/WorkspaceDialogs";
import {
  type Bootstrap,
  type ClassSummary,
  levelLabels,
} from "../lib/contracts";
import { api, errorMessage, nativeAvailable } from "../lib/ipc";

const preview: Bootstrap = {
  profile: null,
  rootPath: null,
  classes: [],
  activeClassId: null,
  warnings: [],
  appVersion: "0.1.0",
};

export default function App() {
  const [data, setData] = useState<Bootstrap | null>(
    nativeAvailable ? null : preview,
  );
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<"library" | "graph">("graph");
  const [dialog, setDialog] = useState<"class" | "profile" | "models" | null>(
    null,
  );
  const [query, setQuery] = useState("");
  const refresh = useCallback(async () => {
    try {
      setData(await api.bootstrap());
    } catch (err) {
      setError(errorMessage(err));
    }
  }, []);
  useEffect(() => {
    if (nativeAvailable) void refresh();
  }, [refresh]);
  useEffect(() => {
    const onFocus = () => {
      if (nativeAvailable && !busy && !dialog) void refresh();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [busy, dialog, refresh]);

  async function run(
    action: () => Promise<Bootstrap | null | void>,
  ): Promise<boolean> {
    setBusy(true);
    setError("");
    try {
      const result = await action();
      if (result) setData(result);
      return result !== null;
    } catch (err) {
      setError(errorMessage(err));
      return false;
    } finally {
      setBusy(false);
    }
  }
  async function openClass() {
    if (await run(api.openClass)) setView("graph");
  }
  async function selectClass(id: string) {
    if (await run(() => api.selectClass(id))) setView("graph");
  }
  const active = data?.classes.find((item) => item.id === data.activeClassId);

  if (!data)
    return (
      <div className="boot-screen">
        <Brand />
        <div>
          {error ? (
            <>
              <p className="notice error" role="alert">
                {error}
              </p>
              <button
                className="button primary"
                onClick={() => {
                  setError("");
                  void refresh();
                }}
              >
                Try again
              </button>
            </>
          ) : (
            <>
              <LoaderCircle className="spin" size={22} />
              <p>Opening your library…</p>
            </>
          )}
        </div>
      </div>
    );
  if (!data.profile)
    return (
      <>
        <Onboarding warnings={data.warnings} onComplete={setData} />
        {error && <ErrorToast message={error} onClose={() => setError("")} />}
      </>
    );

  const profile = data.profile;
  const visibleClasses = data.classes.filter((item) =>
    `${item.title} ${item.courseCode}`
      .toLowerCase()
      .includes(query.toLowerCase()),
  );
  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="sidebar-titlebar" data-tauri-drag-region />
        <Brand compact />
        <div className="workspace-label">
          <span className="workspace-avatar">
            {profile.name.charAt(0).toUpperCase()}
          </span>
          <span>
            {profile.name.split(" ")[0]}’s workspace
            <small>Personal library</small>
          </span>
          <ChevronDown size={14} />
        </div>
        <nav className="main-nav" aria-label="Workspace">
          <button
            className={view === "library" || !active ? "active" : ""}
            onClick={() => setView("library")}
          >
            <Library size={17} />
            Class library
            <span className="nav-count">{data.classes.length}</span>
          </button>
          <button
            className={view === "graph" && active ? "active" : ""}
            onClick={() => setView("graph")}
            disabled={!active}
          >
            <Network size={17} />
            Knowledge graph
          </button>
          <button
            disabled
            title="Consult Memory arrives with the tutoring engine"
          >
            <MessageSquare size={17} />
            Consult memory<span className="soon">Soon</span>
          </button>
        </nav>
        <div className="sidebar-section-heading">
          <span>YOUR CLASSES</span>
          <button
            className="icon-button"
            aria-label="Create a class"
            onClick={() => setDialog("class")}
            disabled={busy}
          >
            <Plus size={15} />
          </button>
        </div>
        <div className="class-nav">
          {data.classes.map((item) => (
            <button
              key={item.id}
              className={
                item.id === active?.id && view === "graph" ? "selected" : ""
              }
              onClick={() => void selectClass(item.id)}
              disabled={busy}
            >
              <span className={`class-dot ${item.accent}`} />
              <span>{item.title}</span>
              {item.id === active?.id && view === "graph" && (
                <ChevronRight size={12} />
              )}
            </button>
          ))}
          {data.classes.length === 0 && (
            <p className="no-classes">
              Your next chapter starts
              <br />
              with your first class.
            </p>
          )}
        </div>
        <button
          className="sidebar-open"
          onClick={() => void openClass()}
          disabled={busy}
        >
          <FolderOpen size={15} />
          Open a class folder
        </button>
        <div className="sidebar-bottom">
          <button className="settings-link" onClick={() => setDialog("models")}>
            <Settings2 size={16} />
            Models & providers
            <span className="unconfigured-dot" />
          </button>
          <button
            className="profile-button"
            onClick={() => setDialog("profile")}
          >
            <span className="profile-avatar">
              {profile.name.charAt(0).toUpperCase()}
            </span>
            <span>
              {profile.name}
              <small>{levelLabels[profile.academicLevel]}</small>
            </span>
            <ChevronRight size={14} />
          </button>
        </div>
      </aside>

      <main className="workspace-main">
        <header className="workspace-topbar">
          <div className="breadcrumbs" data-tauri-drag-region>
            <GraduationCap size={17} />
            <span>Workspace</span>
            <ChevronRight size={13} />
            <strong>
              {view === "library" || !active
                ? "Class library"
                : active.courseCode || active.title}
            </strong>
          </div>
          <div className="topbar-status">
            <span>
              <span className="status-dot" />
              Local library
            </span>
            <div className="topbar-divider" />
            <button
              className={`icon-button ${busy ? "spinning" : ""}`}
              aria-label="Refresh library"
              title="Rescan saved class folders"
              disabled={busy}
              onClick={() => void run(api.bootstrap)}
            >
              <RefreshCw size={15} />
            </button>
            <button
              className="icon-button"
              title="Show library in Finder"
              aria-label="Show library in Finder"
              onClick={() => void run(() => api.revealFolder())}
            >
              <FolderOpen size={16} />
            </button>
          </div>
        </header>
        {data.warnings.length > 0 && (
          <div className="workspace-warning notice warning" role="status">
            {data.warnings.join(" ")}
          </div>
        )}
        {view === "library" || !active ? (
          <section className="library-view">
            <div className="page-heading">
              <div>
                <span className="section-kicker">YOUR PERSONAL CAMPUS</span>
                <h1>
                  Class library<span className="heading-period">.</span>
                </h1>
                <p>A little structure for everything you’re curious about.</p>
              </div>
              <button
                className="button primary"
                onClick={() => setDialog("class")}
                disabled={busy}
              >
                <Plus size={16} />
                New class
              </button>
            </div>
            {data.classes.length > 0 ? (
              <>
                <div className="library-toolbar">
                  <span>
                    {data.classes.length}{" "}
                    {data.classes.length === 1 ? "class" : "classes"} in your
                    workspace
                  </span>
                  <label className="search-box">
                    <Search size={15} />
                    <input
                      placeholder="Find a class…"
                      aria-label="Find a class"
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                    />
                  </label>
                </div>
                <div className="class-grid">
                  {visibleClasses.map((item) => (
                    <ClassCard
                      key={item.id}
                      item={item}
                      busy={busy}
                      onOpen={() => void selectClass(item.id)}
                    />
                  ))}
                  <button
                    className="new-class-card"
                    onClick={() => setDialog("class")}
                    disabled={busy}
                  >
                    <span>
                      <Plus size={22} />
                    </span>
                    <strong>Make room for more</strong>
                    <small>Add a class or explore something new.</small>
                  </button>
                </div>
                {visibleClasses.length === 0 && (
                  <p className="muted">No classes match “{query}”.</p>
                )}
              </>
            ) : (
              <div className="library-empty">
                <div className="empty-illustration">
                  <BookOpen size={42} strokeWidth={1} />
                  <span className="little-star one">✧</span>
                  <span className="little-star two">✦</span>
                  <span className="little-star three">✧</span>
                </div>
                <span className="eyebrow">
                  EVERY CONNECTION STARTS SOMEWHERE
                </span>
                <h2>Room for your next big idea.</h2>
                <p>
                  Create a class to give your learning a home.
                  <br />
                  Already have one? Open its folder and pick up where you left
                  off.
                </p>
                <div className="empty-actions">
                  <button
                    className="button primary"
                    onClick={() => setDialog("class")}
                  >
                    <Plus size={16} />
                    Create your first class
                  </button>
                  <button
                    className="button secondary"
                    onClick={() => void openClass()}
                    disabled={busy}
                  >
                    <FolderOpen size={16} />
                    Open class folder
                  </button>
                </div>
                <div className="empty-values">
                  <span>
                    <Layers3 size={16} />
                    One space per class
                  </span>
                  <span>
                    <GitBranch size={16} />
                    Ideas that connect
                  </span>
                  <span>
                    <HardDrive size={16} />
                    Files you control
                  </span>
                </div>
              </div>
            )}
            <div className="library-note">
              <ShieldCheck size={16} />
              <span>
                At home on your Mac.
                <small>
                  Your library is stored in your chosen folder. No AI providers
                  are connected yet.
                </small>
              </span>
              <button
                className="text-link"
                onClick={() => void run(() => api.revealFolder())}
              >
                View folder
                <ArrowRight size={14} />
              </button>
            </div>
          </section>
        ) : (
          <section className="graph-view">
            <div className="class-heading">
              <div>
                <div className="class-overline">
                  <span className={`class-dot ${active.accent}`} />
                  {active.courseCode || "YOUR CLASS"}
                </div>
                <h1>{active.title}</h1>
                {active.description && <p>{active.description}</p>}
              </div>
              <button
                className="button secondary small"
                onClick={() => void run(() => api.revealFolder(active.id))}
              >
                <FolderOpen size={15} />
                Class folder
              </button>
            </div>
            <div className="graph-toolbar">
              <div className="graph-tab">
                <Network size={15} />
                Knowledge graph
                <span className="tab-count">{active.propositionCount}</span>
              </div>
              <div className="graph-tools">
                <button
                  className="button ghost small"
                  disabled
                  title="Chain exploration arrives with the graph engine"
                >
                  <GitBranch size={14} />
                  Chains
                </button>
                <button
                  className="button secondary small"
                  disabled
                  title="Note importing arrives in the ingestion batch"
                >
                  <Plus size={14} />
                  Import notes
                </button>
              </div>
            </div>
            <div className="graph-canvas">
              <div className="graph-canvas-top">
                <span>
                  <span className="status-dot" /> {active.propositionCount}{" "}
                  ideas <span className="dot-separator">·</span>{" "}
                  {active.chainCount} reasoning chains
                </span>
                <span className="cost-label" title="No providers are connected">
                  API spend <strong>—</strong>
                </span>
              </div>
              <div className="graph-empty">
                <Constellation />
                <span className="section-kicker">
                  BUILD UNDERSTANDING, ONE CONNECTION AT A TIME
                </span>
                <h2>Knowledge graph</h2>
                <p>
                  {active.propositionCount ? (
                    "Your saved ideas are preserved. Interactive graph exploration is coming in a later build."
                  ) : (
                    <>
                      Start a session to begin learning. Attach your material
                      <br />
                      with the paperclip or drag and drop.
                    </>
                  )}
                </p>
                <div className="learning-loop">
                  <span>Measure</span>
                  <ArrowRight size={11} />
                  <span>Plan</span>
                  <ArrowRight size={11} />
                  <span>Teach</span>
                  <ArrowRight size={11} />
                  <span>Practice</span>
                </div>
              </div>
              <div className="composer-area">
                <div className="setup-gate">
                  <div>
                    <LockKeyhole size={14} />
                    <span>Choose your models before your first session.</span>
                  </div>
                  <button onClick={() => setDialog("models")}>
                    Set up your models
                    <ArrowRight size={13} />
                  </button>
                </div>
                <div className="composer">
                  <textarea
                    aria-label="Learning prompt"
                    disabled
                    placeholder="What do you want to learn?"
                    rows={1}
                  />
                  <div className="composer-controls">
                    <button
                      className="icon-button"
                      disabled
                      aria-label="Attach material"
                      title="Attachments arrive with ingestion"
                    >
                      <Paperclip size={17} />
                    </button>
                    <span className="auto-pill">
                      <Sparkles size={11} />
                      Auto
                      <ChevronDown size={11} />
                    </span>
                    <span className="composer-hint">
                      Your curiosity goes here.
                    </span>
                    <button
                      className="send-button"
                      disabled
                      aria-label="Start session"
                      title="Set up your models before starting a session"
                    >
                      <ArrowDown size={16} />
                    </button>
                  </div>
                </div>
                <p className="composer-caption">
                  <ShieldCheck size={11} />
                  Your files stay in your library. AI starts with a provider you
                  choose.
                </p>
              </div>
            </div>
            <footer className="class-footer">
              <span>
                <HardDrive size={12} />
                {active.indexReady
                  ? "Local index ready"
                  : "Local index unavailable"}
              </span>
              <span>
                {active.chapterCount} chapters
                <span className="dot-separator">·</span>
                {active.sessionCount} sessions
              </span>
              <button onClick={() => setDialog("models")}>
                <CircleHelp size={12} />
                Getting started
              </button>
            </footer>
          </section>
        )}
      </main>
      {dialog === "class" && (
        <NewClassDialog
          busy={busy}
          nativeError={error}
          rootPath={data.rootPath}
          onClose={() => setDialog(null)}
          onSubmit={async (input, parentHandle) => {
            const success = await run(() =>
              api.createClass(input, parentHandle),
            );
            if (success) setView("graph");
            return success;
          }}
        />
      )}
      {dialog === "models" && <ModelsDialog onClose={() => setDialog(null)} />}
      {dialog === "profile" && (
        <ProfileDialog
          profile={profile}
          rootPath={data.rootPath}
          busy={busy}
          nativeError={error}
          onClose={() => setDialog(null)}
          onReveal={() => void run(() => api.revealFolder())}
          onSubmit={(input) =>
            run(() => api.updateProfile(input, profile.revisionId))
          }
        />
      )}
      {error && !dialog && (
        <ErrorToast message={error} onClose={() => setError("")} />
      )}
    </div>
  );
}

function ClassCard({
  item,
  onOpen,
  busy,
}: {
  item: ClassSummary;
  onOpen: () => void;
  busy: boolean;
}) {
  return (
    <button
      className={`class-card ${item.accent}`}
      onClick={onOpen}
      disabled={busy}
    >
      <div className="class-card-top">
        <span className="class-card-icon">
          <BookOpen size={22} strokeWidth={1.5} />
        </span>
        <ArrowRight size={17} />
      </div>
      <span className="class-code">{item.courseCode || "SELF-STUDY"}</span>
      <h2>{item.title}</h2>
      <p>
        {item.description ||
          "A space for questions, ideas, and new connections."}
      </p>
      <div className="class-card-footer">
        <span>
          <Network size={13} />
          {item.propositionCount} ideas
        </span>
        <span>{item.sessionCount} sessions</span>
      </div>
    </button>
  );
}
function ErrorToast({
  message,
  onClose,
}: {
  message: string;
  onClose: () => void;
}) {
  return (
    <div className="error-toast" role="alert">
      <span>{message}</span>
      <button
        className="icon-button"
        onClick={onClose}
        aria-label="Dismiss error"
      >
        <X size={16} />
      </button>
    </div>
  );
}
