import { usePlugins } from "../features/plugins/PluginsContext";
import { WindowControls } from "../components/WindowControls";
import { useCallback, useEffect, useState } from "react";
import { Avatar } from "../components/Avatar";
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
  Trash2,
  X,
} from "lucide-react";
import {
  ExportButton,
  useSyncStatus,
} from "../features/settings/TransferPanels";
import { transferApi } from "../lib/transfer";
import { Brand } from "../components/Brand";
import { Modal } from "../components/Modal";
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
import { ChaptersWorkspace } from "../features/study/ChaptersWorkspace";
import { GraphWorkspace } from "../features/study/GraphWorkspace";
import { MemoryWorkspace } from "../features/study/MemoryWorkspace";
import { SourceViewer } from "../features/study/SourceViewer";
import {
  LearningGuide,
  type GuideAction,
} from "../features/guide/LearningGuide";
import type { Citation } from "../lib/study-contracts";
import { listen } from "@tauri-apps/api/event";
import { ChatWorkspace } from "../features/chat/ChatWorkspace";
import {
  ReviewWorkspace,
  type FixInChat,
} from "../features/study/ReviewWorkspace";
import { fixInChatPrompt, type ChatSeed } from "../features/chat/seed";
import { ResumeBanner, useRecordPlace } from "../features/sync/ResumeBanner";
import type { ResumeState, WorkspaceTab } from "../lib/transfer";
import type { Phase } from "../lib/study-contracts";
import { useAppearance } from "../features/themes/ThemeProvider";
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
  appVersion: "0.12.0",
  libraryId: null,
  semesters: [],
  activeSemesterId: null,
  selfStudy: false,
  migrationRequired: false,
  workspacePath: null,
};

export default function App() {
  const appearance = useAppearance();
  const syncStatus = useSyncStatus();
  const [data, setData] = useState<Bootstrap | null>(
    nativeAvailable ? null : preview,
  );
  const plugins = usePlugins();
  const refreshPlugins = plugins.refresh;
  useEffect(() => {
    // Plugin toggles live in the library settings, so reload them per library.
    void refreshPlugins();
  }, [data?.libraryId, data?.rootPath, refreshPlugins]);
  useEffect(() => {
    if (data?.profile && nativeAvailable)
      void appearance.refresh().catch(() => {});
  }, [data?.rootPath, data?.profile?.revisionId]);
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
  const [view, setView] = useState<
    "library" | "graph" | "archive" | "search" | "memory"
  >("graph");
  const [workspaceTab, setWorkspaceTab] = useState<WorkspaceTab>("sessions");
  // Where the learner is in the open class, for "start where I stopped".
  const [place, setPlace] = useState<{
    classId: string;
    sessionId: string | null;
    chapterId: string | null;
    phase: Phase;
  } | null>(null);
  const [resumeHint, setResumeHint] = useState<ResumeState | null>(null);
  const [chatNonce, setChatNonce] = useState(0);
  const [source, setSource] = useState<Citation | null>(null);
  const [guide, setGuide] = useState(false);
  const [settingsTab, setSettingsTab] = useState("updates");
  const [chatSeed, setChatSeed] = useState<ChatSeed | null>(null);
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
  const [deleting, setDeleting] = useState<ClassSummary | null>(null);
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
  useEffect(() => {
    if (!nativeAvailable) return;
    let stopped = false;
    let release: (() => void) | undefined;
    void listen("library://changed", () => {
      void refresh();
    }).then((fn) => {
      if (stopped) fn();
      else release = fn;
    });
    return () => {
      stopped = true;
      release?.();
    };
  }, [refresh]);
  useEffect(() => {
    if (!nativeAvailable) return;
    const release = listen("study://changed", () => {
      void refresh();
    });
    return () => {
      void release.then((fn) => fn());
    };
  }, [refresh]);
  function guideAction(action: GuideAction) {
    setGuide(false);
    if (action === "migration" || action === "semester" || action === "class") {
      setDialog(action);
      return;
    }
    if (["sync", "portability", "appearance"].includes(action)) {
      setSettingsTab(action);
      setDialog("settings");
      return;
    }
    if (action === "models") {
      setDialog("models");
      return;
    }
    if (action === "self-study") {
      void run(() => api.selectWorkspace(null)).then((ok) => {
        if (ok) setView("library");
      });
      return;
    }
    if (action === "memory") {
      setView("memory");
      return;
    }
    setView("graph");
    setWorkspaceTab(
      action === "chapters"
        ? "chapters"
        : action === "ideas"
          ? "ideas"
          : "sessions",
    );
    if (action === "practice")
      setChatSeed({
        id: crypto.randomUUID(),
        text: "Give me a practice exercise based on the available chapter material. Ask which topic if none is selected.",
        scope: "class",
      });
  }
  async function openClass() {
    if (await run(api.openClass)) setView("graph");
  }
  async function selectClass(id: string) {
    if (await run(() => api.selectClass(id))) {
      setView("graph");
      setWorkspaceTab("sessions");
    }
  }
  const active = data?.classes.find((item) => item.id === data.activeClassId);
  useRecordPlace(
    data && active && view === "graph" && !data.migrationRequired
      ? {
          semesterId: active.semesterId,
          classId: active.id,
          sessionId: place?.classId === active.id ? place.sessionId : null,
          chapterId: place?.classId === active.id ? place.chapterId : null,
          phase: place?.classId === active.id ? place.phase : "measure",
          workspaceTab,
        }
      : null,
  );
  /** Opens the exact class, session, chapter, phase, and tab from another computer. */
  async function resumeFrom(state: ResumeState) {
    if (!data) return;
    if (state.semesterId) {
      if (data.selfStudy || data.activeSemesterId !== state.semesterId)
        if (!(await run(() => api.selectSemester(state.semesterId!)))) return;
    } else if (!data.selfStudy) {
      if (!(await run(() => api.selectWorkspace(null)))) return;
    }
    try {
      localStorage.setItem(
        "college-companion-active-session:" + state.classId,
        state.sessionId ?? "new",
      );
    } catch {}
    if (!(await run(() => api.selectClass(state.classId)))) return;
    setView("graph");
    setWorkspaceTab(state.workspaceTab);
    setResumeHint(state.workspaceTab === "sessions" ? state : null);
    setChatNonce((n) => n + 1);
  }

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
          <Avatar
            className="workspace-avatar"
            name={profile.name}
            url={profile.avatarDataUrl}
          />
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
            onClick={() => {
              setView("graph");
              setWorkspaceTab("ideas");
            }}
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
            className={view === "memory" ? "active" : ""}
            disabled={busy}
            onClick={() => setView("memory")}
          >
            <MessageSquare size={17} />
            Consult memory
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
            onClick={() => {
              setSettingsTab("updates");
              setDialog("settings");
            }}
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
            <Avatar
              className="profile-avatar"
              name={profile.name}
              url={profile.avatarDataUrl}
            />
            <span>
              {profile.name}
              <small>{levelLabels[profile.academicLevel]}</small>
            </span>
            <ChevronRight size={14} />
          </button>
        </div>
      </aside>

      <main className="workspace-main">
        <header className="workspace-topbar" data-tauri-drag-region>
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
            <button
              className="icon-button"
              title="Learning Guide"
              aria-label="Learning Guide"
              disabled={busy}
              onClick={() => setGuide(true)}
            >
              <CircleHelp size={16} />
            </button>
            <button
              className="sync-status"
              title={syncStatus?.detail ?? "Sync settings"}
              disabled={busy}
              onClick={() => {
                setSettingsTab("sync");
                setDialog("settings");
              }}
            >
              <span className="status-dot" />
              {syncStatus?.label ?? "Local only"}
            </button>
            <div className="topbar-divider" />
            <button
              className={`icon-button ${busy ? "spinning" : ""}`}
              aria-label="Sync and refresh library"
              title="Rescan saved class folders"
              disabled={busy}
              onClick={() => {
                void transferApi.now();
                void run(api.bootstrap);
              }}
            >
              <RefreshCw size={15} />
            </button>
            <button
              className="icon-button"
              title="Show library in file manager"
              aria-label="Show library in file manager"
              onClick={() => void run(() => api.revealFolder())}
            >
              <FolderOpen size={16} />
            </button>
          </div>
          <WindowControls />
        </header>
        {!!syncStatus?.conflicts.length && (
          <div className="archive-banner">
            <span>
              {syncStatus.conflicts.length} competing edits need review.
              Recovery copies are safe.
            </span>
            <button
              className="text-link"
              disabled={busy}
              onClick={() => {
                setSettingsTab("sync");
                setDialog("settings");
              }}
            >
              Review conflicts
            </button>
          </div>
        )}
        <ResumeBanner
          libraryId={data.libraryId}
          busy={busy}
          classTitle={(id) => data.classes.find((c) => c.id === id)?.title}
          onResume={(state) => void resumeFrom(state)}
        />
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
        ) : view === "memory" ? (
          <MemoryWorkspace
            data={data}
            ready={!!aiStatus?.ready}
            onSource={setSource}
            onAsk={(text, scope) => {
              setChatSeed({ id: crypto.randomUUID(), text, scope });
              setWorkspaceTab("sessions");
              setView("graph");
            }}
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
                      onDelete={
                        readOnly || data.migrationRequired
                          ? undefined
                          : () => setDeleting(item)
                      }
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
                At home on your computer.
                <small>
                  {aiStatus?.connections.length
                    ? "Your library is in your chosen folder. Provider credentials stay separately in secure device storage."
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
              <div className="class-heading-actions">
                <button
                  className="button secondary small"
                  onClick={() => void run(() => api.revealFolder(active.id))}
                >
                  <FolderOpen size={15} />
                  Class folder
                </button>
                <ExportButton scope="class" id={active.id} disabled={busy} />
              </div>
            </div>
            <div className="graph-toolbar">
              <div className="workspace-tabs" role="tablist">
                {(
                  [
                    ["sessions", "Learning sessions"],
                    ["chapters", "Chapters"],
                    ["ideas", "Knowledge graph"],
                    ["review", "Review queue"],
                  ] as const
                ).map(([id, label]) => (
                  <button
                    role="tab"
                    key={id}
                    aria-selected={workspaceTab === id}
                    disabled={busy}
                    onClick={() => setWorkspaceTab(id)}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
            {workspaceTab === "chapters" ? (
              <ChaptersWorkspace
                classroom={active}
                onSource={setSource}
                onBusy={setBusy}
                onSaved={() => void refresh()}
                onSession={(session) => {
                  try {
                    localStorage.setItem(
                      "college-companion-active-session:" + active.id,
                      session.id,
                    );
                  } catch {}
                  setWorkspaceTab("sessions");
                  void refresh();
                }}
              />
            ) : workspaceTab === "review" ? (
              <ReviewWorkspace
                key={active.id}
                classroom={active}
                aiReady={!!aiStatus?.ready}
                onFixInChat={(fix: FixInChat) => {
                  setChatSeed({
                    id: crypto.randomUUID(),
                    text: fixInChatPrompt(fix),
                    scope: "class",
                    phase: "teach",
                    propositionId: fix.propositionId,
                  });
                  setChatNonce((n) => n + 1);
                  setWorkspaceTab("sessions");
                }}
              />
            ) : workspaceTab === "ideas" ? (
              <GraphWorkspace
                classroom={active}
                aiReady={!!aiStatus?.ready}
                onSource={setSource}
                onSaved={() => void refresh()}
              />
            ) : (
              <ChatWorkspace
                key={`${active.id}:${chatNonce}`}
                classroom={active}
                status={aiStatus}
                onSetup={() => setDialog("models")}
                onBusyChange={setChatBusy}
                onSaved={() => void refresh()}
                onSource={setSource}
                seed={chatSeed}
                onSeedUsed={() => setChatSeed(null)}
                onOpenReview={() => setWorkspaceTab("review")}
                onPlace={(value) => setPlace({ classId: active.id, ...value })}
                resume={
                  resumeHint?.classId === active.id
                    ? {
                        sessionId: resumeHint.sessionId,
                        chapterId: resumeHint.chapterId,
                        phase: resumeHint.phase,
                      }
                    : null
                }
                onResumeApplied={() => setResumeHint(null)}
              />
            )}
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
              <button disabled={busy} onClick={() => setGuide(true)}>
                <CircleHelp size={12} />
                Getting started
              </button>
            </footer>
          </section>
        )}
      </main>
      {source && (
        <SourceViewer citation={source} onClose={() => setSource(null)} />
      )}
      {guide && (
        <LearningGuide onClose={() => setGuide(false)} onAction={guideAction} />
      )}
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
      {deleting && (
        <DeleteClassDialog
          item={deleting}
          busy={busy}
          onClose={() => setDeleting(null)}
          onConfirm={async () => {
            if (await run(() => api.deleteClass(deleting.id))) {
              setDeleting(null);
              setView("library");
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
          data={data}
          onChanged={() => void refresh()}
          initialTab={settingsTab}
          onClose={() => setDialog(null)}
          onModels={() => setDialog("models")}
          onBusyChange={setBusy}
        />
      )}
      {dialog === "profile" && (
        <ProfileDialog
          profile={profile}
          onChanged={refresh}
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
  onDelete,
  busy,
}: {
  item: ClassSummary;
  onOpen: () => void;
  onDelete?: () => void;
  busy: boolean;
}) {
  return (
    <div className="class-card-shell">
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
      {onDelete && (
        <button
          className="icon-button class-card-delete"
          onClick={onDelete}
          disabled={busy}
          aria-label={`Delete ${item.title}`}
          title="Delete class"
        >
          <Trash2 size={15} />
        </button>
      )}
    </div>
  );
}
function DeleteClassDialog({
  item,
  busy,
  onClose,
  onConfirm,
}: {
  item: ClassSummary;
  busy: boolean;
  onClose: () => void;
  onConfirm: () => Promise<void>;
}) {
  return (
    <Modal title="Delete this class?" onClose={onClose} busy={busy}>
      <p className="modal-copy">
        <strong>{item.title}</strong> will be removed from your library, along
        with its {item.sessionCount} sessions and {item.propositionCount} ideas.
        Its folder is moved to <code>.history/deleted-classes</code> inside your
        library, so it can still be recovered from Finder.
      </p>
      <div className="modal-actions">
        <button
          type="button"
          className="button ghost"
          onClick={onClose}
          disabled={busy}
        >
          Cancel
        </button>
        <button
          type="button"
          className="button danger"
          onClick={() => void onConfirm()}
          disabled={busy}
        >
          <Trash2 size={15} />
          {busy ? "Deleting…" : "Delete class"}
        </button>
      </div>
    </Modal>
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
