import { usePlugins } from "../plugins/PluginsContext";
import { DrawingPad } from "../plugins/DrawingPad";
import { SessionNotesPanel } from "../plugins/SessionNotesPanel";
import {
  ContextBudget,
  TrajectoryPanel,
  extendPrompt,
} from "./TrajectoryPanel";
import {
  lazy,
  Suspense,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type FormEvent,
  type ReactNode,
} from "react";
import {
  ArrowUp,
  Check,
  ChevronDown,
  Copy,
  History,
  ImagePlus,
  NotebookPen,
  PenTool,
  LoaderCircle,
  LockKeyhole,
  MessageSquare,
  Paperclip,
  Plus,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Square,
  X,
} from "lucide-react";
import { Constellation } from "../../components/Brand";
import {
  aiApi,
  tierLabels,
  providerNames,
  type AiStatus,
  type Session,
  type SessionSummary,
  type Spend,
  type RoutingMode,
  type ChatMessage,
  type ImageAttachment,
} from "../../lib/ai";
import { errorMessage, nativeAvailable } from "../../lib/ipc";
import { studyApi, type Extraction } from "../../lib/study";
import type { Citation, Chapter, Phase } from "../../lib/study-contracts";
import type { SearchScope } from "../../lib/contracts";
import {
  LearningStepper,
  StudyChips,
  PlanStatus,
  ConfidencePills,
  PhaseTransition,
  type Confidence,
} from "../study/LearningControls";
import { ExtractionStrip } from "./ExtractionStrip";
import { MessageImages } from "./MessageImages";
import type { ChatSeed } from "./seed";
import { SourceViewer, CitationButtons } from "../study/SourceViewer";
import { ScopePills } from "../library/LibraryControls";
import { Modal } from "../../components/Modal";
import type { ClassSummary } from "../../lib/contracts";

const MarkdownMessage = lazy(() => import("./MarkdownMessage"));

const emptySpend: Spend = {
  knownEstimatedUsd: 0,
  unknownCostOperations: 0,
  operationCount: 0,
  inputTokens: 0,
  outputTokens: 0,
};
export function ChatWorkspace({
  classroom,
  status,
  onSetup,
  onBusyChange,
  onSaved,
  onSource,
  seed,
  onSeedUsed,
  onOpenReview,
  onPlace,
  resume,
  onResumeApplied,
}: {
  classroom: ClassSummary;
  status: AiStatus | null;
  onSetup: () => void;
  onBusyChange: (busy: boolean) => void;
  onSaved: () => void;
  onSource?: (c: Citation) => void;
  seed?: ChatSeed | null;
  onSeedUsed?: () => void;
  /** Opens the Review queue (for confident errors). */
  onOpenReview?: () => void;
  /** Reports the open session, chapter, and phase for "start where I stopped". */
  onPlace?: (place: {
    sessionId: string | null;
    chapterId: string | null;
    phase: Phase;
  }) => void;
  /** A place recorded on another computer to restore once the session loads. */
  resume?: {
    sessionId: string | null;
    chapterId: string | null;
    phase: Phase;
  } | null;
  onResumeApplied?: () => void;
}) {
  const [session, setSession] = useState<Session | null>(null);
  const plugins = usePlugins().status.plugins;
  const [drawing, setDrawing] = useState(false);
  const [notesOpen, setNotesOpen] = useState(false);
  const [phase, setPhase] = useState<Phase>("measure");
  const [chapterId, setChapterId] = useState<string | null>(null);
  const [chapters, setChapters] = useState<Chapter[]>([]);
  const [scope, setScope] = useState<SearchScope>("class");
  const [source, setSource] = useState<Citation | null>(null);
  const [pin, setPin] = useState<{
    text: string;
    citations: Citation[];
  } | null>(null);
  const [pinTitle, setPinTitle] = useState("");
  const [pinBusy, setPinBusy] = useState(false);
  const [pinError, setPinError] = useState("");
  const consumedSeed = useRef<string | null>(null);
  const [flagged, setFlagged] = useState(0);
  const [confidence, setConfidence] = useState<Confidence | null>(null);
  const [images, setImages] = useState<
    { attachment: ImageAttachment; url: string }[]
  >([]);
  const [addingImage, setAddingImage] = useState(false);
  const imagePicker = useRef<HTMLInputElement>(null);
  const [extraction, setExtraction] = useState<{
    messageId: string;
    value: Extraction;
  } | null>(null);
  function loadStudy() {
    if (nativeAvailable)
      void studyApi
        .status(classroom.id)
        .then((s) => {
          setChapters(s.chapters);
          setFlagged(s.reviews.filter((r) => r.hypercorrectionFlag).length);
        })
        .catch(() => {});
  }
  useEffect(loadStudy, [classroom.id, classroom.chapterCount]);
  function openSource(c: Citation) {
    if (onSource) onSource(c);
    else setSource(c);
  }

  const [history, setHistory] = useState<SessionSummary[]>([]);
  const [busy, setBusy] = useState(false);
  const [attaching, setAttaching] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [warning, setWarning] = useState("");
  const [statusText, setStatusText] = useState("");
  const [prompt, setPrompt] = useState("");
  const [reasoning, setReasoning] = useState("");
  const [showReasoning, setShowReasoning] = useState(false);
  const [mode, setMode] = useState<RoutingMode>("auto");
  const [classSpend, setClassSpend] = useState<Spend | null>(null);
  const [sessionSpend, setSessionSpend] = useState<Spend>(emptySpend);
  const activeRequest = useRef<string | null>(null);
  const currentSession = useRef<Session | null>(null);
  const scroll = useRef<HTMLDivElement>(null);
  const atBottom = useRef(true);
  const textarea = useRef<HTMLTextAreaElement>(null);
  const selectionKey = `college-companion-active-session:${classroom.id}`;
  function chooseDraft(value: Session | null) {
    currentSession.current = value;
    setSession(value);
    setPhase(value?.phase ?? "measure");
    setChapterId(value?.chapterId ?? null);
    try {
      localStorage.setItem(selectionKey, value?.id ?? "new");
      const key = `college-companion-prompt:${classroom.id}:${value?.id ?? "new"}`;
      const draft = JSON.parse(localStorage.getItem(key) ?? "{}");
      setPrompt(typeof draft.prompt === "string" ? draft.prompt : "");
      setReasoning(typeof draft.reasoning === "string" ? draft.reasoning : "");
    } catch {
      setPrompt("");
      setReasoning("");
    }
    setError("");
    setWarning("");
    setExtraction(null);
    setImages([]);
    setConfidence(null);
    atBottom.current = true;
  }
  async function refreshHistory() {
    const result = await aiApi.sessions(classroom.id);
    setHistory(result.sessions);
    if (result.warnings.length) setWarning(result.warnings.join(" "));
  }
  async function updateSpend(id: string | null) {
    const [total, current] = await Promise.all([
      aiApi.spend(classroom.id),
      id ? aiApi.spend(classroom.id, id) : Promise.resolve(emptySpend),
    ]);
    setClassSpend(total);
    setSessionSpend(current);
  }
  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        const result = await aiApi.sessions(classroom.id);
        if (!alive) return;
        setHistory(result.sessions);
        if (result.warnings.length) setWarning(result.warnings.join(" "));
        let chosen: string | null = null;
        try {
          chosen = localStorage.getItem(selectionKey);
        } catch {}
        const id =
          chosen === "new"
            ? null
            : (result.sessions.find((s) => s.id === chosen)?.id ??
              result.sessions[0]?.id ??
              null);
        const value = id ? await aiApi.loadSession(classroom.id, id) : null;
        if (!alive) return;
        chooseDraft(value);
        await updateSpend(id);
      } catch (e) {
        if (alive) setError(errorMessage(e));
      } finally {
        if (alive) setLoading(false);
      }
    })();
    return () => {
      alive = false;
      const request = activeRequest.current;
      if (request) void aiApi.cancel(request).catch(() => {});
      onBusyChange(false);
    };
  }, [classroom.id]);
  useEffect(() => {
    if (loading) return;
    try {
      localStorage.setItem(
        `college-companion-prompt:${classroom.id}:${session?.id ?? "new"}`,
        JSON.stringify({ prompt, reasoning }),
      );
    } catch {}
  }, [prompt, reasoning, session?.id, loading, classroom.id]);
  useLayoutEffect(() => {
    if (atBottom.current && scroll.current)
      scroll.current.scrollTop = scroll.current.scrollHeight;
  }, [session?.messages.at(-1)?.content, session?.messages.length, statusText]);
  useLayoutEffect(() => {
    if (textarea.current) {
      textarea.current.style.height = "auto";
      textarea.current.style.height = `${Math.min(textarea.current.scrollHeight, 130)}px`;
    }
  }, [prompt]);
  async function openSession(id: string) {
    if (busy) return;
    setLoading(true);
    setError("");
    try {
      const value = id ? await aiApi.loadSession(classroom.id, id) : null;
      chooseDraft(value);
      await updateSpend(id || null);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoading(false);
    }
  }
  function setCurrent(value: Session) {
    currentSession.current = value;
    setSession(value);
    setPhase(value.phase ?? "measure");
    setChapterId(value.chapterId ?? null);
  }
  async function send(
    retryId: string | null = null,
    override: RoutingMode = mode,
    options?: ChatSeed,
  ) {
    const attached = options || retryId ? [] : images;
    const question =
      options?.text ??
      (prompt.trim() ||
        (attached.length ? "Explain what is in this image." : ""));
    if (
      classroom.readOnly ||
      attaching ||
      busy ||
      loading ||
      !status?.ready ||
      (!retryId && !question.trim())
    )
      return;
    if (question.length > 16_000 || reasoning.length > 4_000) {
      setError(
        "Keep your question under 16,000 characters and your reasoning under 4,000 characters.",
      );
      return;
    }
    const requestId = options?.id ?? crypto.randomUUID();
    activeRequest.current = requestId;
    setBusy(true);
    onBusyChange(true);
    setError("");
    setWarning("");
    setStatusText("Preparing your session…");
    atBottom.current = true;
    const existing = options ? null : currentSession.current;
    const turnPhase = options ? (options.phase ?? "teach") : phase;
    const turnConfidence =
      !options &&
      !retryId &&
      (turnPhase === "measure" || turnPhase === "practice")
        ? confidence
        : null;
    let started = false;
    setExtraction(null);
    try {
      const value = await (
        options && !options.propositionId ? studyApi.ask : aiApi.send
      )(
        {
          classId: classroom.id,
          sessionId: existing?.id ?? null,
          expectedRevision: existing?.revisionId ?? null,
          requestId,
          prompt: retryId ? "" : question,
          thinkOutLoud: retryId ? null : reasoning.trim() || null,
          mode: override,
          retryMessageId: retryId,
          chapterId: options ? null : chapterId,
          phase: turnPhase,
          memoryScope: options?.scope ?? scope,
          confidence: turnConfidence,
          attachmentIds: attached.map((i) => i.attachment.id),
          propositionId: options?.propositionId ?? null,
        },
        (event) => {
          if (activeRequest.current !== requestId) return;
          if (event.type === "started") {
            started = true;
            setCurrent(event.session);
            try {
              localStorage.removeItem(
                `college-companion-prompt:${classroom.id}:${existing?.id ?? "new"}`,
              );
              localStorage.setItem(selectionKey, event.session.id);
            } catch {}
            setPrompt("");
            setReasoning("");
            setConfidence(null);
            if (attached.length) setImages([]);
            setStatusText("Connecting to your model…");
          } else if (event.type === "status") setStatusText(event.label);
          else if (event.type === "routed") {
            setSession((old) => {
              if (!old) return old;
              const messages = old.messages.map((m, i) =>
                i === old.messages.length - 1
                  ? { ...m, attribution: event.attribution }
                  : m,
              );
              return { ...old, messages };
            });
            setStatusText(
              `${tierLabels[event.attribution.tier]} · ${event.attribution.modelName}`,
            );
          } else if (event.type === "delta") {
            setSession((old) => {
              if (!old) return old;
              const messages = old.messages.map((m, i) =>
                i === old.messages.length - 1
                  ? { ...m, content: m.content + event.text }
                  : m,
              );
              return { ...old, messages };
            });
          } else if (event.type === "finished") {
            setCurrent(event.session);
            setSessionSpend(event.spend);
            setWarning(event.warning ?? "");
          }
        },
      );
      setCurrent(value);
      await refreshHistory();
      await updateSpend(value.id);
      onSaved();
      void proposeConcepts(value, turnPhase);
    } catch (e) {
      setError(errorMessage(e));
      if (started) {
        try {
          const latest = currentSession.current;
          if (latest) {
            const restored = await aiApi.loadSession(classroom.id, latest.id);
            setCurrent(restored);
          }
        } catch {
          /* Keep received text visible if the native session cannot be reloaded. */
        }
      }
    } finally {
      activeRequest.current = null;
      setBusy(false);
      onBusyChange(false);
      setStatusText("");
    }
  }
  /**
   * After a Teach or Measure answer, ask the Cheap model for 2–4 atomic ideas
   * worth keeping. Silent on any failure: this is optional help.
   */
  async function proposeConcepts(value: Session, turnPhase: Phase) {
    const answer = value.messages.at(-1);
    if (
      classroom.readOnly ||
      !answer ||
      answer.role !== "assistant" ||
      answer.status !== "complete" ||
      (turnPhase !== "teach" && turnPhase !== "measure")
    )
      return;
    try {
      const result = await studyApi.extractConcepts(
        classroom.id,
        value.id,
        answer.id,
      );
      if (
        result.concepts.length &&
        currentSession.current?.id === value.id &&
        currentSession.current.messages.at(-1)?.id === answer.id
      )
        setExtraction({ messageId: answer.id, value: result });
    } catch {
      /* Optional help: the conversation is already saved. */
    }
  }
  async function attachDrawing(url: string) {
    if (images.length >= 4) {
      setError("Attach at most four images to one message.");
      return;
    }
    if (url.length > 7_000_000) {
      setError(
        "This drawing is larger than 5 MB. Clear some strokes and try again.",
      );
      return;
    }
    try {
      const attachment = await aiApi.addImage(classroom.id, url);
      setImages((list) => [...list, { attachment, url }]);
    } catch (e) {
      setError(errorMessage(e));
    }
  }
  async function addImages(files: File[]) {
    const accepted = files.filter((f) =>
      ["image/png", "image/jpeg", "image/gif", "image/webp"].includes(f.type),
    );
    if (!accepted.length) return;
    if (images.length + accepted.length > 4) {
      setError("Attach at most four images to one message.");
      return;
    }
    setAddingImage(true);
    setError("");
    try {
      for (const file of accepted) {
        if (file.size > 5 * 1024 * 1024)
          throw new Error(`${file.name || "This image"} is larger than 5 MB.`);
        const url = await new Promise<string>((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(String(reader.result));
          reader.onerror = () =>
            reject(new Error("The image could not be read."));
          reader.readAsDataURL(file);
        });
        const attachment = await aiApi.addImage(classroom.id, url);
        setImages((list) => [...list, { attachment, url }]);
      }
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setAddingImage(false);
    }
  }
  const answered =
    session?.messages.filter(
      (m) => m.role === "assistant" && m.status === "complete",
    ).length ?? 0;
  async function stop() {
    const id = activeRequest.current;
    if (!id) return;
    setStatusText("Stopping and saving received text…");
    try {
      await aiApi.cancel(id);
    } catch (e) {
      setError(errorMessage(e));
    }
  }
  async function submit(e: FormEvent) {
    e.preventDefault();
    await send();
  }
  useEffect(() => {
    if (
      !seed ||
      loading ||
      busy ||
      !status?.ready ||
      consumedSeed.current === seed.id
    )
      return;
    consumedSeed.current = seed.id;
    chooseDraft(null);
    setPrompt(seed.text);
    setScope(seed.scope);
    if (seed.phase) setPhase(seed.phase);
    onSeedUsed?.();
    void send(null, mode, seed);
  }, [seed, loading, status?.ready]);
  async function attachMaterial() {
    setAttaching(true);
    onBusyChange(true);
    setError("");
    try {
      const result = await studyApi.import(classroom.id, chapterId);
      if (result) {
        setChapters(result.chapters);
        setWarning(
          "Material saved locally. Extraction is queued; review its status in Chapters before asking about it.",
        );
        onSaved();
      }
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setAttaching(false);
      onBusyChange(false);
    }
  }
  async function toggleMilestone(milestoneId: string, covered: boolean) {
    const current = currentSession.current;
    if (!current || busy || loading || classroom.readOnly) return;
    setLoading(true);
    onBusyChange(true);
    try {
      setCurrent(
        await studyApi.setMilestone(
          classroom.id,
          current.id,
          current.revisionId,
          milestoneId,
          covered,
        ),
      );
      onSaved();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoading(false);
      onBusyChange(false);
    }
  }
  async function extendTrajectory() {
    setPrompt(extendPrompt(currentSession.current?.trajectory));
    if (phase !== "plan") await studySettings("plan");
    textarea.current?.focus();
  }
  async function studySettings(nextPhase: Phase, nextChapter = chapterId) {
    if (busy || attaching || loading || classroom.readOnly) return;
    const previousPhase = phase,
      previousChapter = chapterId;
    setPhase(nextPhase);
    setChapterId(nextChapter);
    const current = currentSession.current;
    if (!current) return;
    setLoading(true);
    onBusyChange(true);
    try {
      setCurrent(
        await studyApi.setStudy(
          classroom.id,
          current.id,
          current.revisionId,
          nextChapter,
          nextPhase,
        ),
      );
      onSaved();
    } catch (e) {
      setPhase(previousPhase);
      setChapterId(previousChapter);
      setError(errorMessage(e));
    } finally {
      setLoading(false);
      onBusyChange(false);
    }
  }
  useEffect(() => {
    if (!loading)
      onPlace?.({ sessionId: session?.id ?? null, chapterId, phase });
  }, [session?.id, chapterId, phase, loading]);
  useEffect(() => {
    if (!resume || loading) return;
    onResumeApplied?.();
    if ((session?.id ?? null) !== resume.sessionId) return;
    if (resume.phase !== phase || resume.chapterId !== chapterId) {
      if (session) void studySettings(resume.phase, resume.chapterId);
      else {
        setPhase(resume.phase);
        setChapterId(resume.chapterId);
      }
    }
  }, [resume, loading, session?.id]);
  const last = session?.messages.at(-1);
  const lastFailed =
    last &&
    last.role === "assistant" &&
    ["failed", "canceled", "interrupted"].includes(last.status);
  const needsChoice = lastFailed && last.errorCode === "intent_required";
  return (
    <div className="chat-shell">
      <div className="chat-workspace">
        {drawing && (
          <DrawingPad
            reference={images[0]?.url}
            onAttach={attachDrawing}
            onClose={() => setDrawing(false)}
          />
        )}
        {source && (
          <SourceViewer citation={source} onClose={() => setSource(null)} />
        )}
        {pin && (
          <Modal
            title="Save an idea"
            busy={pinBusy}
            onClose={() => setPin(null)}
            wide
          >
            <form
              onSubmit={(e) => {
                e.preventDefault();
                setPinBusy(true);
                setPinError("");
                void studyApi
                  .idea(classroom.id, {
                    id: null,
                    expectedRevision: null,
                    title: pinTitle,
                    body: pin.text,
                    citations: pin.citations,
                  })
                  .then(() => {
                    setPin(null);
                    onSaved();
                  })
                  .catch((e) => setPinError(errorMessage(e)))
                  .finally(() => setPinBusy(false));
              }}
            >
              <label>
                Idea title
                <input
                  required
                  value={pinTitle}
                  maxLength={200}
                  onChange={(e) => setPinTitle(e.target.value)}
                />
              </label>
              <label>
                Proposition
                <textarea
                  value={pin.text}
                  maxLength={16000}
                  rows={8}
                  onChange={(e) => setPin({ ...pin, text: e.target.value })}
                />
              </label>
              {pinError && (
                <p role="alert" className="notice error">
                  {pinError}
                </p>
              )}
              <div className="modal-actions">
                <button className="button primary" disabled={pinBusy}>
                  Save to knowledge graph
                </button>
              </div>
            </form>
          </Modal>
        )}

        {status?.testMode && (
          <div className="test-chat-banner">
            ISOLATED TEST SERVER · Responses are synthetic test fixtures
          </div>
        )}
        <div className="session-toolbar">
          <div className="session-history">
            <History size={14} />
            <select
              aria-label="Saved sessions"
              value={session?.id ?? ""}
              disabled={busy || attaching || loading}
              onChange={(e) => void openSession(e.target.value)}
            >
              <option value="">New learning session</option>
              {history.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.title}
                </option>
              ))}
            </select>
            <ChevronDown size={12} />
          </div>
          <div className="session-toolbar-right">
            <PlanStatus
              status={status}
              spend={classSpend}
              detail="this class · this device"
            />
            {plugins.sessionNotes && (
              <button
                className="button secondary small"
                aria-pressed={notesOpen}
                onClick={() => setNotesOpen((v) => !v)}
              >
                <NotebookPen size={13} />
                Notes
              </button>
            )}
            <button
              className="button secondary small"
              disabled={classroom.readOnly || busy || attaching || loading}
              onClick={() => void openSession("")}
            >
              <Plus size={13} />
              New session
            </button>
          </div>
        </div>
        <div className="stepper-row">
          <LearningStepper
            phase={phase}
            busy={busy || attaching || loading || classroom.readOnly}
            onChange={(p) => void studySettings(p)}
          />
          {!classroom.readOnly && (
            <PhaseTransition
              phase={phase}
              flagged={flagged}
              answered={answered}
              busy={busy || attaching || loading}
              onReview={onOpenReview}
              onPhase={(p) => void studySettings(p)}
            />
          )}
        </div>
        {session?.trajectory && (
          <TrajectoryPanel
            trajectory={session.trajectory}
            busy={busy || attaching || loading}
            readOnly={classroom.readOnly}
            onToggle={(id, covered) => void toggleMilestone(id, covered)}
            onExtend={() => void extendTrajectory()}
          />
        )}
        <div className="chat-source-controls">
          <label>
            Chapter focus
            <select
              aria-label="Chapter focus"
              value={chapterId ?? ""}
              disabled={busy || attaching || loading || classroom.readOnly}
              onChange={(e) =>
                void studySettings(phase, e.target.value || null)
              }
            >
              <option value="">Whole class</option>
              {chapters.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.title}
                </option>
              ))}
            </select>
          </label>
          <ScopePills
            scope={scope}
            onChange={setScope}
            hasClass={true}
            selfStudy={classroom.semesterId === null}
          />
        </div>
        {loading ? (
          <div className="chat-loading">
            <LoaderCircle className="spin" size={19} />
            Opening saved sessions…
          </div>
        ) : (
          <div
            className={`conversation-scroll ${session?.messages.length ? "has-conversation" : ""}`}
            ref={scroll}
            onScroll={() => {
              const el = scroll.current;
              if (el)
                atBottom.current =
                  el.scrollHeight - el.scrollTop - el.clientHeight < 80;
            }}
          >
            {session?.messages.length ? (
              <div
                className="conversation"
                role="log"
                aria-label="Learning conversation"
              >
                {session.messages.map((message) => (
                  <Message
                    key={message.id}
                    classId={classroom.id}
                    message={message}
                    extraction={
                      extraction?.messageId === message.id ? (
                        <ExtractionStrip
                          classId={classroom.id}
                          value={extraction.value}
                          onDone={(saved) => {
                            setExtraction(null);
                            if (saved) {
                              loadStudy();
                              onSaved();
                            }
                          }}
                        />
                      ) : null
                    }
                    onError={setError}
                    citations={session.citationMap?.[message.id] ?? []}
                    onSource={openSource}
                    onPin={
                      classroom.readOnly
                        ? undefined
                        : (text, citations) => {
                            setPin({ text: text.slice(0, 16000), citations });
                            setPinTitle(
                              text
                                .split("\n")[0]
                                .replace(/^[#* ]+/, "")
                                .slice(0, 160),
                            );
                            setPinError("");
                          }
                    }
                  />
                ))}
              </div>
            ) : (
              <div className="graph-empty chat-empty">
                <Constellation />
                <span className="section-kicker">
                  BUILD UNDERSTANDING, ONE CONNECTION AT A TIME
                </span>
                <h2>Learning sessions</h2>
                <p>
                  Start a session to begin learning.
                  <br />
                  Your conversations are saved in this class folder.
                </p>
              </div>
            )}
          </div>
        )}
        <div className="chat-composer-area">
          {status?.connections.some((c) => c.authMethod === "chatgpt") && (
            <div className="chat-plan-status">
              ChatGPT plan connected{" "}
              <button
                className="text-link"
                onClick={() =>
                  void aiApi
                    .manage("chatgpt-usage")
                    .catch((e) => setError(errorMessage(e)))
                }
              >
                Manage usage
              </button>
            </div>
          )}
          {warning && (
            <div className="notice warning" role="status">
              {warning}
            </div>
          )}
          {error && (
            <div className="notice error" role="alert">
              <span>{error}</span>
              <button
                className="icon-button"
                aria-label="Dismiss chat error"
                onClick={() => setError("")}
              >
                <X size={13} />
              </button>
              {session && !busy && (
                <button
                  className="text-link"
                  onClick={() => void openSession(session.id)}
                >
                  Reload session
                </button>
              )}
            </div>
          )}
          {classroom.readOnly ? (
            <div className="notice archive-chat-notice">
              Archived semester · Browse saved conversations here. Reopen the
              semester from Past semesters to start or continue a session.
            </div>
          ) : (
            <>
              {needsChoice && !busy ? (
                <div className="intent-choice">
                  <span>
                    Does this question need code or conceptual theory?
                  </span>
                  <button
                    className="button secondary small"
                    onClick={() => void send(last.id, "force-coding")}
                  >
                    Use Coding
                  </button>
                  <button
                    className="button secondary small"
                    onClick={() => void send(last.id, "conceptual")}
                  >
                    Conceptual
                  </button>
                </div>
              ) : lastFailed && !busy ? (
                <div className="retry-row">
                  <span>
                    {last.status === "canceled"
                      ? "Reply stopped. Received text is saved."
                      : "Your question is saved. You can retry the reply."}
                  </span>
                  <button
                    className="text-link"
                    disabled={!status?.ready}
                    onClick={() => void send(last.id)}
                  >
                    <RefreshCw size={12} />
                    Retry reply
                  </button>
                </div>
              ) : null}
              {!status?.ready && (
                <div className="setup-gate">
                  <div>
                    <LockKeyhole size={14} />
                    <span>
                      {status?.connections.length
                        ? "Assign all four models before starting a session."
                        : "Connect a provider and choose your models to start chatting."}
                    </span>
                  </div>
                  <button onClick={onSetup}>
                    Set up your models
                    <ArrowRightIcon />
                  </button>
                </div>
              )}
              {busy && (
                <div className="generation-status" role="status">
                  <LoaderCircle size={12} className="spin" />
                  {statusText || "Your companion is writing…"}
                </div>
              )}
              <StudyChips
                busy={busy || attaching || loading}
                onChoose={(text, p, past) => {
                  setPrompt(text);
                  setPhase(p);
                  if (past) setScope("include-past");
                  textarea.current?.focus();
                }}
              />
              <form
                className={`composer live-composer ${busy ? "generating" : ""}`}
                onSubmit={submit}
                onDragOver={(e) => {
                  if (e.dataTransfer.types.includes("Files"))
                    e.preventDefault();
                }}
                onDrop={(e) => {
                  if (!e.dataTransfer.files.length) return;
                  e.preventDefault();
                  if (!busy && status?.ready)
                    void addImages([...e.dataTransfer.files]);
                }}
              >
                {(phase === "measure" || phase === "practice") && (
                  <ConfidencePills
                    value={confidence}
                    disabled={busy || !status?.ready}
                    onChange={setConfidence}
                  />
                )}
                {images.length > 0 && (
                  <div className="composer-images" aria-label="Attached images">
                    {images.map((image) => (
                      <figure key={image.attachment.id}>
                        <img src={image.url} alt="Attached" />
                        <button
                          type="button"
                          className="icon-button"
                          aria-label="Remove image"
                          disabled={busy}
                          onClick={() =>
                            setImages((list) =>
                              list.filter(
                                (i) => i.attachment.id !== image.attachment.id,
                              ),
                            )
                          }
                        >
                          <X size={11} />
                        </button>
                      </figure>
                    ))}
                    <span className="muted">Sent to your Vision model</span>
                  </div>
                )}
                {showReasoning && (
                  <label className="think-out-loud">
                    Think Out Loud{" "}
                    <span>Your reasoning, in your own words</span>
                    <textarea
                      aria-label="Think Out Loud reasoning"
                      disabled={busy}
                      value={reasoning}
                      maxLength={4000}
                      placeholder="Here’s why I think that…"
                      rows={2}
                      onChange={(e) => setReasoning(e.target.value)}
                    />
                  </label>
                )}
                <textarea
                  ref={textarea}
                  aria-label="Learning prompt"
                  disabled={!status?.ready || busy || attaching || loading}
                  value={prompt}
                  maxLength={16000}
                  onChange={(e) => setPrompt(e.target.value)}
                  onPaste={(e) => {
                    const files = [...e.clipboardData.items]
                      .filter(
                        (i) => i.kind === "file" && i.type.startsWith("image/"),
                      )
                      .map((i) => i.getAsFile())
                      .filter((f): f is File => !!f);
                    if (files.length) {
                      e.preventDefault();
                      void addImages(files);
                    }
                  }}
                  onKeyDown={(e) => {
                    if (
                      e.key === "Enter" &&
                      !e.shiftKey &&
                      !e.nativeEvent.isComposing
                    ) {
                      e.preventDefault();
                      void send();
                    }
                  }}
                  placeholder="What do you want to learn?"
                  rows={1}
                />
                <div className="composer-controls">
                  <button
                    type="button"
                    className="icon-button"
                    disabled={
                      busy || attaching || loading || classroom.readOnly
                    }
                    onClick={() => void attachMaterial()}
                    aria-label="Attach material"
                    title="Attach local material to this chapter or class"
                  >
                    <Paperclip size={16} />
                  </button>
                  <button
                    type="button"
                    className="icon-button"
                    disabled={
                      busy ||
                      addingImage ||
                      !status?.ready ||
                      classroom.readOnly
                    }
                    onClick={() => imagePicker.current?.click()}
                    aria-label="Add image"
                    title="Add an image for the Vision model (you can also paste or drop one)"
                  >
                    {addingImage ? (
                      <LoaderCircle size={16} className="spin" />
                    ) : (
                      <ImagePlus size={16} />
                    )}
                  </button>
                  {plugins.drawingPad && (
                    <button
                      type="button"
                      className="icon-button"
                      disabled={busy || addingImage || images.length >= 4}
                      onClick={() => setDrawing(true)}
                      aria-label="Open Drawing Pad"
                      title="Draw or annotate, then attach the drawing (Vision model)"
                    >
                      <PenTool size={16} />
                    </button>
                  )}
                  <input
                    ref={imagePicker}
                    type="file"
                    hidden
                    multiple
                    accept="image/png,image/jpeg,image/gif,image/webp"
                    onChange={(e) => {
                      const files = [...(e.target.files ?? [])];
                      e.target.value = "";
                      void addImages(files);
                    }}
                  />
                  <label className="routing-select">
                    <Sparkles size={11} />
                    <select
                      aria-label="Routing mode"
                      disabled={busy}
                      value={mode}
                      onChange={(e) => setMode(e.target.value as RoutingMode)}
                    >
                      <option value="auto">Auto</option>
                      <option value="force-coding">Force Coding</option>
                    </select>
                    <ChevronDown size={10} />
                  </label>
                  <button
                    type="button"
                    className={`reasoning-toggle ${showReasoning ? "active" : ""}`}
                    aria-pressed={showReasoning}
                    onClick={() => setShowReasoning(!showReasoning)}
                  >
                    Think Out Loud
                  </button>
                  <span className="composer-shortcut">
                    ↵ Send · ⇧↵ New line
                  </span>
                  {busy ? (
                    <button
                      className="stop-button"
                      type="button"
                      onClick={() => void stop()}
                      aria-label="Stop response"
                    >
                      <Square size={12} fill="currentColor" />
                    </button>
                  ) : (
                    <button
                      className="chat-send-button"
                      type="submit"
                      disabled={
                        !status?.ready ||
                        loading ||
                        attaching ||
                        addingImage ||
                        (!prompt.trim() && !images.length)
                      }
                      aria-label="Send message"
                    >
                      <ArrowUp size={16} />
                    </button>
                  )}
                </div>
              </form>
              <div className="chat-caption">
                <span>
                  <ShieldCheck size={10} />
                  Your question, conversation, and selected local excerpts go to
                  your provider.
                </span>
                {session && (
                  <PlanStatus
                    status={status}
                    spend={sessionSpend}
                    detail="this session"
                  />
                )}
              </div>
            </>
          )}
        </div>
      </div>
      {plugins.sessionNotes && notesOpen && (
        <SessionNotesPanel
          classId={classroom.id}
          sessionId={session?.id ?? null}
          readOnly={classroom.readOnly}
          onClose={() => setNotesOpen(false)}
        />
      )}
    </div>
  );
}
function ArrowRightIcon() {
  return <span aria-hidden="true">→</span>;
}
function Message({
  classId,
  message,
  extraction,
  onError,
  citations,
  onSource,
  onPin,
}: {
  classId: string;
  message: ChatMessage;
  extraction?: ReactNode;
  citations: Citation[];
  onSource: (c: Citation) => void;
  onPin?: (text: string, citations: Citation[]) => void;
  onError: (message: string) => void;
}) {
  const [copied, setCopied] = useState(false);
  async function copy() {
    try {
      await navigator.clipboard.writeText(message.content);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      onError(
        "The clipboard is unavailable. You can select and copy the response text.",
      );
    }
  }
  const assistant = message.role === "assistant";
  return (
    <article
      className={`chat-message ${assistant ? "assistant" : "learner"} ${message.status}`}
    >
      <div className="message-avatar">
        {assistant ? <Sparkles size={16} /> : <MessageSquare size={15} />}
      </div>
      <div className="message-main">
        <div className="message-heading">
          <strong>{assistant ? "College Companion" : "You"}</strong>
          {message.attribution && (
            <span
              className={`response-tier ${message.attribution.tier}`}
              title={message.attribution.reason}
            >
              {tierLabels[message.attribution.tier]} ·{" "}
              {message.attribution.modelName}
            </span>
          )}
          <time dateTime={message.createdAt}>
            {new Date(message.createdAt).toLocaleTimeString(undefined, {
              hour: "numeric",
              minute: "2-digit",
            })}
          </time>
        </div>
        {message.content ? (
          <div className={assistant ? "markdown-message" : "learner-message"}>
            {assistant ? (
              <Suspense
                fallback={
                  <span style={{ whiteSpace: "pre-wrap" }}>
                    {message.content}
                  </span>
                }
              >
                <MarkdownMessage
                  content={message.content}
                  onError={onError}
                  citations={citations}
                  onSource={onSource}
                />
              </Suspense>
            ) : (
              message.content
            )}
          </div>
        ) : message.status === "pending" ? (
          <div className="waiting-dots" aria-label="Waiting for response">
            <span />
            <span />
            <span />
          </div>
        ) : null}
        {assistant && citations.length > 0 && (
          <CitationButtons citations={citations} onOpen={onSource} />
        )}
        {!assistant && !!message.attachments?.length && (
          <MessageImages classId={classId} attachments={message.attachments} />
        )}
        {!assistant && message.confidence && (
          <span className={`confidence-tag ${message.confidence}`}>
            {
              { low: "Guessing", medium: "Fairly sure", high: "Certain" }[
                message.confidence
              ]
            }
          </span>
        )}
        {message.thinkOutLoud && (
          <details className="student-reasoning">
            <summary>My reasoning</summary>
            <p>{message.thinkOutLoud}</p>
          </details>
        )}
        {message.error && (
          <div className="message-error" role="status">
            {message.error}
          </div>
        )}
        {assistant && message.content && message.status !== "pending" && (
          <div className="message-footer">
            {onPin && (
              <button
                className="text-link"
                onClick={() => onPin(message.content, citations)}
              >
                Save idea
              </button>
            )}
            <button className="text-link" onClick={() => void copy()}>
              {copied ? <Check size={11} /> : <Copy size={11} />}{" "}
              {copied ? "Copied" : "Copy"}
            </button>
            {message.usage && (
              <span>
                {message.usage.inputTokens?.toLocaleString() ?? "?"} in ·{" "}
                {message.usage.outputTokens?.toLocaleString() ?? "?"} out
                {message.attribution?.authMethod === "chatgpt" ||
                message.attribution?.authMethod === "copilot"
                  ? ` · ${message.attribution.authMethod === "chatgpt" ? "Using ChatGPT plan" : "Using Copilot subscription"}`
                  : message.estimatedUsd !== null
                    ? ` · ~$${message.estimatedUsd.toFixed(4)}`
                    : " · cost unavailable"}
              </span>
            )}
            {message.attribution && (
              <span title={message.attribution.modelId}>
                {providerNames[message.attribution.provider]}
              </span>
            )}
            {message.context && <ContextBudget stats={message.context} />}
          </div>
        )}
        {extraction}
      </div>
    </article>
  );
}
