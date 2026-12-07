import { useCallback, useEffect, useState } from "react";
import {
  Archive,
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
  MessageSquare,
  Network,
  Plus,
  RefreshCw,
  Search,
  Settings2,
  Settings as SettingsIcon,
  ShieldCheck,
  X,
} from "lucide-react";
import { Brand } from "../components/Brand";
import { Onboarding } from "../features/onboarding/Onboarding";
import {
  NewClassDialog,
  ProfileDialog,
} from "../features/workspace/WorkspaceDialogs";
import {
  type Bootstrap,
  type ClassSummary,
  levelLabels,
} from "../lib/contracts";
import { api, errorMessage, nativeAvailable } from "../lib/ipc";
import { aiApi, type AiStatus } from "../lib/ai";
import { ProviderHub } from "../features/providers/ProviderHub";
import { ChatWorkspace } from "../features/chat/ChatWorkspace";
import { Settings } from "../features/settings/Settings";
import {
  SemesterSwitcher,
  WorkspaceSwitcher,
  NewSemesterDialog,
  MigrationPreview,
  SemesterArchive,
  SearchWorkspace,
} from "../features/library/LibraryControls";

const preview: Bootstrap = {
  profile: null,
  rootPath: null,
  classes: [],
  activeClassId: null,
  warnings: [],
  appVersion: "0.5.0",
  libraryId: null,
  semesters: [],
  activeSemesterId: null,
  selfStudy: false,
  migrationRequired: false,
  workspacePath: null,
};

export default function App() {
  const [data, setData] = useState<Bootstrap | null>(
    nativeAvailable ? null : preview,
  );
  const [error, setError] = useState("");
  const [operationBusy, setBusy] = useState(false);
  const [chatBusy, setChatBusy] = useState(false);
  const busy = operationBusy || chatBusy;
  const [aiStatus, setAiStatus] = useState<AiStatus | null>(null);
  useEffect(() => {
    if (data?.profile && nativeAvailable)
      void aiApi
        .status()
        .then(setAiStatus)
        .catch((error) => setError(errorMessage(error)));
  }, [data?.profile?.id]);
  const [view, setView] = useState<"library" | "graph" | "archive" | "search">(
    "graph",
  );
  const [dialog, setDialog] = useState<
    | "class"
    | "profile"
    | "models"
    | "settings"
    | "semester"
    | "migration"
    | null
  >(null);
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
  const workspaceClasses = data.classes.filter(
    (item) =>
      data.migrationRequired || item.semesterId === data.activeSemesterId,
  );
  const semester = data.semesters.find((s) => s.id === data.activeSemesterId);
  const readOnly = semester?.status === "archived";
  const workspaceName = data.migrationRequired
    ? "Existing library"
    : data.selfStudy
      ? "Self-Study"
      : (semester?.label ?? "Semester library");
  const visibleClasses = workspaceClasses.filter((item) =>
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
        <SemesterSwitcher
          data={data}
          busy={busy}
          onNew={() => setDialog("semester")}
          onSelect={(id) =>
            void run(() => api.selectSemester(id)).then((ok) => {
              if (ok) setView("library");
            })
          }
        />
        <WorkspaceSwitcher
          active={data.selfStudy}
          busy={busy || data.migrationRequired}
          onSelect={() =>
            void run(() => api.selectWorkspace(null)).then((ok) => {
              if (ok) setView("library");
            })
          }
        />
        <nav className="main-nav" aria-label="Workspace">
          <button
            className={
              view === "library" || (view === "graph" && !active)
                ? "active"
                : ""
            }
            onClick={() => setView("library")}
            disabled={busy}
          >
            <Library size={17} />
            Class library
            <span className="nav-count">{workspaceClasses.length}</span>
          </button>
          <button
            className={view === "graph" && active ? "active" : ""}
            onClick={() => setView("graph")}
            disabled={!active || busy}
          >
            <Network size={17} />
            Knowledge graph
          </button>
          <button
            className={view === "search" ? "active" : ""}
            disabled={busy}
            onClick={() => setView("search")}
          >
            <Search size={17} />
            Search library
          </button>
          <button
            className={view === "archive" ? "active" : ""}
            disabled={busy || data.migrationRequired}
            onClick={() => setView("archive")}
          >
            <Archive size={17} />
            Past semesters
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
            disabled={busy || readOnly}
          >
            <Plus size={15} />
          </button>
        </div>
        <div className="class-nav">
          {workspaceClasses.map((item) => (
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
          {workspaceClasses.length === 0 && (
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
          {data.migrationRequired
            ? "Open a class folder"
            : "Import a class folder"}
        </button>
        <div className="sidebar-bottom">
          <button
            className="settings-link"
            disabled={busy}
            onClick={() => setDialog("settings")}
          >
            <SettingsIcon size={16} /> Settings{" "}
            <small className="sidebar-version">v{data.appVersion}</small>
          </button>
          <button
            className="settings-link"
            disabled={busy}
            onClick={() => setDialog("models")}
          >
            <Settings2 size={16} />
            Models & providers
            {!aiStatus?.ready && <span className="unconfigured-dot" />}
          </button>
          <button
            className="profile-button"
            disabled={busy}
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
            <span>{workspaceName}</span>
            <ChevronRight size={13} />
            <strong>
              {view === "archive"
                ? "Past semesters"
                : view === "search"
                  ? "Search"
                  : view === "library" || !active
                    ? "Class library"
                    : active.courseCode || active.title}
            </strong>
          </div>
          <div className="topbar-status">
            <span>
              <span className="status-dot" />
              Local only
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
        {data.migrationRequired && (
          <div className="migration-banner">
            <Archive size={18} />
            <span>
              <strong>Your library is ready for semesters.</strong> Copy your
              existing classes safely, keeping the originals.
            </span>
            <button
              className="button secondary small"
              disabled={busy}
              onClick={() => setDialog("migration")}
            >
              Organize library <ArrowRight size={14} />
            </button>
          </div>
        )}
        {readOnly && view !== "archive" && (
          <div className="archive-banner">
            <Archive size={16} />
            <span>
              {semester?.label} is read-only. Your saved sessions and notes are
              available to browse.
            </span>
            <button
              className="text-link"
              disabled={busy}
              onClick={() => setView("archive")}
            >
              Manage semester
            </button>
          </div>
        )}
        {view === "archive" ? (
          <SemesterArchive
            data={data}
            busy={busy}
            onNew={() => setDialog("semester")}
            onBrowse={(id) =>
              void run(() => api.selectSemester(id)).then((ok) => {
                if (ok) setView("library");
              })
            }
            onStatus={(id, status, revision) =>
              void run(() => api.setSemesterStatus(id, status, revision))
            }
            onReveal={(id) => void run(() => api.revealFolder(null, id))}
          />
        ) : view === "search" ? (
          <SearchWorkspace
            data={data}
            onReveal={(hit) =>
              void run(() => api.revealSource(hit.classId, hit.relativePath))
            }
            onOpen={(hit) => {
              if (hit.sessionId) {
                try {
                  localStorage.setItem(
                    "college-companion-active-session:" + hit.classId,
                    hit.sessionId,
                  );
                } catch {}
              }
              void selectClass(hit.classId);
            }}
          />
        ) : view === "library" || !active ? (
          <section className="library-view">
            <div className="page-heading">
              <div>
                <span className="section-kicker">{workspaceName}</span>
                <h1>
                  Class library<span className="heading-period">.</span>
                </h1>
                <p>A little structure for everything you’re curious about.</p>
              </div>
              <button
                className="button primary"
                onClick={() => setDialog("class")}
                disabled={busy || readOnly}
              >
                <Plus size={16} />
                New class
              </button>
            </div>
            {workspaceClasses.length > 0 ? (
              <>
                <div className="library-toolbar">
                  <span>
                    {workspaceClasses.length}{" "}
                    {workspaceClasses.length === 1 ? "class" : "classes"} in
                    your workspace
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
                    disabled={busy || readOnly}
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
                    disabled={busy || readOnly}
                    onClick={() => setDialog("class")}
                  >
                    <Plus size={16} />
                    {readOnly
                      ? "Read-only semester"
                      : "Create your first class"}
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
                  {aiStatus?.connections.length
                    ? "Your library is in your chosen folder. Provider keys stay separately in Keychain."
                    : "Your library is stored in your chosen folder. Connect an AI provider when you’re ready."}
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
                Learning sessions
                <span className="tab-count">{active.sessionCount}</span>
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
            <ChatWorkspace
              key={active.id}
              classroom={active}
              status={aiStatus}
              onSetup={() => setDialog("models")}
              onBusyChange={setChatBusy}
              onSaved={() => void refresh()}
            />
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
              <button disabled={busy} onClick={() => setDialog("models")}>
                <CircleHelp size={12} />
                Getting started
              </button>
            </footer>
          </section>
        )}
      </main>
      {dialog === "semester" && (
        <NewSemesterDialog
          busy={busy}
          error={error}
          onClose={() => setDialog(null)}
          onCreate={(input) =>
            run(() => api.createSemester(input)).then((ok) => {
              if (ok) setView("library");
              return ok;
            })
          }
        />
      )}
      {dialog === "migration" && (
        <MigrationPreview
          onClose={() => setDialog(null)}
          onMigrate={async (token) => {
            setBusy(true);
            try {
              setData(await api.migrate(token));
              return true;
            } finally {
              setBusy(false);
            }
          }}
        />
      )}
      {dialog === "class" && (
        <NewClassDialog
          busy={busy}
          nativeError={error}
          rootPath={data.workspacePath}
          managed={!!data.libraryId}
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
      {dialog === "models" && (
        <ProviderHub
          initial={aiStatus}
          onChange={setAiStatus}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog === "settings" && (
        <Settings
          version={data.appVersion}
          onClose={() => setDialog(null)}
          onModels={() => setDialog("models")}
          onBusyChange={setBusy}
        />
      )}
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
