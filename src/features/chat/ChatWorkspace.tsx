import {
  lazy,
  Suspense,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type FormEvent,
} from "react";
import {
  ArrowUp,
  Check,
  ChevronDown,
  Copy,
  History,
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
  spendLabel,
  tierLabels,
  providerNames,
  type AiStatus,
  type Session,
  type SessionSummary,
  type Spend,
  type RoutingMode,
  type ChatMessage,
} from "../../lib/ai";
import { errorMessage } from "../../lib/ipc";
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
}: {
  classroom: ClassSummary;
  status: AiStatus | null;
  onSetup: () => void;
  onBusyChange: (busy: boolean) => void;
  onSaved: () => void;
}) {
  const [session, setSession] = useState<Session | null>(null);
  const [history, setHistory] = useState<SessionSummary[]>([]);
  const [busy, setBusy] = useState(false);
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
  }
  async function send(
    retryId: string | null = null,
    override: RoutingMode = mode,
  ) {
    if (
      classroom.readOnly ||
      busy ||
      loading ||
      !status?.ready ||
      (!retryId && !prompt.trim())
    )
      return;
    if (prompt.length > 16_000 || reasoning.length > 4_000) {
      setError(
        "Keep your question under 16,000 characters and your reasoning under 4,000 characters.",
      );
      return;
    }
    const requestId = crypto.randomUUID();
    activeRequest.current = requestId;
    setBusy(true);
    onBusyChange(true);
    setError("");
    setWarning("");
    setStatusText("Preparing your session…");
    atBottom.current = true;
    const existing = currentSession.current;
    let started = false;
    try {
      const value = await aiApi.send(
        {
          classId: classroom.id,
          sessionId: existing?.id ?? null,
          expectedRevision: existing?.revisionId ?? null,
          requestId,
          prompt: retryId ? "" : prompt,
          thinkOutLoud: retryId ? null : reasoning.trim() || null,
          mode: override,
          retryMessageId: retryId,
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
  const last = session?.messages.at(-1);
  const lastFailed =
    last &&
    last.role === "assistant" &&
    ["failed", "canceled", "interrupted"].includes(last.status);
  const needsChoice = lastFailed && last.errorCode === "intent_required";
  return (
    <div className="chat-workspace">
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
            disabled={busy || loading}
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
          <span title="Estimates use standard paid API rates on this device. Free tiers, credits, discounts, and provider billing may differ.">
            {spendLabel(classSpend)}
            <small>this class · this device</small>
          </span>
          <button
            className="button secondary small"
            disabled={classroom.readOnly || busy || loading}
            onClick={() => void openSession("")}
          >
            <Plus size={13} />
            New session
          </button>
        </div>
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
                  message={message}
                  onError={setError}
                />
              ))}
            </div>
          ) : (
            <div className="graph-empty chat-empty">
              <Constellation />
              <span className="section-kicker">
                BUILD UNDERSTANDING, ONE CONNECTION AT A TIME
              </span>
              <h2>Knowledge graph</h2>
              <p>
                Start a session to begin learning.
                <br />
                Your conversations are saved in this class folder.
              </p>
              <div className="learning-loop">
                <span>Measure</span>
                <ArrowRightIcon />
                <span>Plan</span>
                <ArrowRightIcon />
                <span>Teach</span>
                <ArrowRightIcon />
                <span>Practice</span>
              </div>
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
                <span>Does this question need code or conceptual theory?</span>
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
            <form
              className={`composer live-composer ${busy ? "generating" : ""}`}
              onSubmit={submit}
            >
              {showReasoning && (
                <label className="think-out-loud">
                  Think Out Loud <span>Your reasoning, in your own words</span>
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
                disabled={!status?.ready || busy || loading}
                value={prompt}
                maxLength={16000}
                onChange={(e) => setPrompt(e.target.value)}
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
                  disabled
                  aria-label="Attach material"
                  title="Material importing is a later batch"
                >
                  <Paperclip size={16} />
                </button>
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
                <span className="composer-shortcut">↵ Send · ⇧↵ New line</span>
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
                    disabled={!status?.ready || loading || !prompt.trim()}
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
                Only this conversation and learner context go to your selected
                provider.
              </span>
              {session && (
                <span>{spendLabel(sessionSpend)} · this session</span>
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
}
function ArrowRightIcon() {
  return <span aria-hidden="true">→</span>;
}
function Message({
  message,
  onError,
}: {
  message: ChatMessage;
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
                <MarkdownMessage content={message.content} onError={onError} />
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
          </div>
        )}
      </div>
    </article>
  );
}
