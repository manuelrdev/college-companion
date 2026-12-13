import { useEffect, useState } from "react";
import {
  Check,
  ExternalLink,
  LoaderCircle,
  Settings2,
  Unplug,
  X,
} from "lucide-react";
import {
  aiApi,
  cleanClientId,
  githubSetupErrorCodes,
  isClientIdShape,
  type AiStatus,
  type SubscriptionMethod,
  type SubscriptionSetup,
  type SignInEvent,
} from "../../lib/ai";
import { errorMessage } from "../../lib/ipc";
const rows = [
  {
    name: "ChatGPT",
    method: "chatgpt" as const,
    manage: "chatgpt-usage",
    caption: "Authorize eligible ChatGPT plan use without an API key.",
  },
  {
    name: "GitHub Copilot",
    method: "copilot" as const,
    manage: "copilot",
    caption: "Authorize access through your GitHub Copilot subscription.",
  },
  {
    name: "Google Gemini",
    method: "google" as const,
    manage: "gemini-subscription",
    caption:
      "Authorize your Google account. Google Cloud API billing and Google One limits are separate.",
  },
];
export function Subscriptions({
  status,
  busy,
  onChange,
  onBusyChange,
  onError,
  manage,
  onModels,
}: {
  status: AiStatus;
  busy: boolean;
  onChange: (status: AiStatus) => void;
  onBusyChange: (busy: boolean) => void;
  onError: (error: string) => void;
  manage: (destination: string) => Promise<void>;
  onModels: () => void;
}) {
  const [setup, setSetup] = useState<SubscriptionSetup | null>(null);
  const [panel, setPanel] = useState<"google" | "copilot" | null>(null);
  const [githubClientId, setGithubClientId] = useState("");
  const [pending, setPending] = useState<SubscriptionMethod | null>(null);
  const [event, setEvent] = useState<SignInEvent | null>(null);
  const [welcome, setWelcome] = useState(false);
  useEffect(() => {
    let alive = true;
    void aiApi
      .subscriptionSetup()
      .then((value) => {
        if (alive) {
          setSetup(value);
          setGithubClientId(value.githubClientId ?? "");
        }
      })
      .catch((e) => {
        if (alive) onError(errorMessage(e));
      });
    return () => {
      alive = false;
    };
  }, []);
  async function authorize(method: SubscriptionMethod) {
    setPending(method);
    setPanel(null);
    setEvent({
      label: "Opening your browser for authorization…",
      deviceCode: null,
    });
    onBusyChange(true);
    onError("");
    try {
      onChange(await aiApi.connectSubscription(method, setEvent));
      if (method === "chatgpt") {
        try {
          setWelcome(
            localStorage.getItem("college-companion-chatgpt-welcome") !==
              "seen",
          );
        } catch {
          setWelcome(true);
        }
      }
    } catch (e) {
      onError(errorMessage(e));
      const code =
        e && typeof e === "object" && "code" in e ? String(e.code) : "";
      if (
        method === "copilot" &&
        (githubSetupErrorCodes as readonly string[]).includes(code)
      )
        setPanel("copilot");
    } finally {
      setPending(null);
      setEvent(null);
      onBusyChange(false);
    }
  }
  function connect(method: SubscriptionMethod) {
    if (method === "google" && !setup?.googleConfigured) {
      setPanel("google");
      return;
    }
    if (method === "copilot" && !setup?.githubClientId) {
      setPanel("copilot");
      return;
    }
    void authorize(method);
  }
  async function importGoogle() {
    onBusyChange(true);
    onError("");
    let configured = false;
    try {
      const value = await aiApi.importGoogle();
      if (value) {
        setSetup(value);
        configured = true;
      }
    } catch (e) {
      onError(errorMessage(e));
    } finally {
      onBusyChange(false);
    }
    if (configured) void authorize("google");
  }
  async function saveGithub() {
    onBusyChange(true);
    onError("");
    let configured = false;
    try {
      const value = await aiApi.configureGithub(cleanClientId(githubClientId));
      setSetup(value);
      setGithubClientId(value.githubClientId ?? "");
      configured = true;
    } catch (e) {
      onError(errorMessage(e));
    } finally {
      onBusyChange(false);
    }
    if (configured) void authorize("copilot");
  }
  async function disconnect(id: string) {
    onBusyChange(true);
    onError("");
    try {
      onChange(await aiApi.disconnect(id));
    } catch (e) {
      onError(errorMessage(e));
    } finally {
      onBusyChange(false);
    }
  }
  return (
    <>
      <div className="hub-section-title subscriptions-title">
        <span>SUBSCRIPTIONS & ACCOUNT SIGN-IN</span>
      </div>
      {welcome && (
        <div className="notice success oauth-welcome">
          <div>
            <strong>You’re using your ChatGPT plan</strong>
            <p>
              Eligible requests use your plan or credits. Review access and
              limits in ChatGPT settings.
            </p>
          </div>
          <button
            className="text-link"
            onClick={() => {
              setWelcome(false);
              try {
                localStorage.setItem(
                  "college-companion-chatgpt-welcome",
                  "seen",
                );
              } catch {}
            }}
          >
            Got it
          </button>
        </div>
      )}
      {pending && (
        <div className="oauth-pending" role="status">
          <LoaderCircle className="spin" size={17} />
          <div>
            <strong>{event?.label ?? "Waiting for authorization…"}</strong>
            {event?.deviceCode && (
              <code className="oauth-device-code">{event.deviceCode}</code>
            )}
            <small>
              Complete authorization in your browser, then return here.
            </small>
          </div>
          <button
            className="text-link"
            onClick={() =>
              void aiApi.cancelSignIn().catch((e) => onError(errorMessage(e)))
            }
          >
            Cancel sign-in
          </button>
        </div>
      )}
      <div className="subscription-rows">
        {rows.map((row) => {
          const connection = status.connections.find(
            (c) => c.authMethod === row.method,
          );
          return (
            <div className="subscription-row" key={row.method}>
              <div>
                <strong>{row.name}</strong>
                <small>
                  {row.method === "google" && status.planOnly
                    ? "This connection uses separate API billing. Use Gemini directly with your Google plan."
                    : connection
                      ? (connection.accountName ?? connection.label)
                      : row.caption}
                </small>
                {connection && (
                  <span className="connected-label">
                    <Check size={11} /> Connected
                  </span>
                )}
              </div>
              <button
                className="button secondary small"
                disabled={busy || (row.method === "google" && status.planOnly)}
                aria-label={`${connection ? "Reconnect" : "Connect"} ${row.name}`}
                title={
                  row.method === "chatgpt" ? "Continue with ChatGPT" : undefined
                }
                onClick={() => connect(row.method)}
              >
                {connection ? "Reconnect" : "Connect"}
              </button>
              <button
                className="text-link"
                onClick={() =>
                  void manage(
                    row.method === "google" && status.planOnly
                      ? "gemini-app"
                      : connection && row.method === "google"
                        ? "google-account-access"
                        : connection && row.method === "copilot"
                          ? "github-account-access"
                          : row.manage,
                  )
                }
              >
                {row.method === "chatgpt"
                  ? "Manage usage"
                  : row.method === "google" && status.planOnly
                    ? "Open Gemini"
                    : "Manage…"}
              </button>
              {connection && (
                <button
                  className="icon-button"
                  disabled={busy}
                  aria-label={`Disconnect ${row.name}`}
                  title="Disconnect this account. Use Manage to revoke provider access."
                  onClick={() => void disconnect(connection.id)}
                >
                  <Unplug size={13} />
                </button>
              )}
              {row.method !== "chatgpt" && (
                <button
                  className="icon-button"
                  disabled={
                    busy || (row.method === "google" && status.planOnly)
                  }
                  aria-label={`Configure ${row.name} authorization`}
                  onClick={() => setPanel(row.method as "google" | "copilot")}
                >
                  <Settings2 size={13} />
                </button>
              )}
            </div>
          );
        })}
      </div>
      {status.connections.some((c) => c.authMethod !== "api-key") &&
        !pending && (
          <button
            className="button secondary small"
            disabled={busy}
            onClick={onModels}
          >
            Choose models for your connected account
          </button>
        )}
      {panel && (
        <section className="oauth-registration">
          <div className="oauth-registration-heading">
            <h3>
              {panel === "google" ? "Google" : "GitHub Copilot"} authorization
              setup
            </h3>
            <button
              className="icon-button"
              disabled={busy}
              aria-label="Close authorization setup"
              onClick={() => setPanel(null)}
            >
              <X size={14} />
            </button>
          </div>
          {panel === "google" ? (
            <>
              <ol>
                <li>
                  Create a Google Cloud project and enable the Generative
                  Language API.
                </li>
                <li>
                  Configure the consent screen for{" "}
                  <strong>College Companion</strong> and add your Google account
                  as a test user.
                </li>
                <li>
                  Create a <strong>Desktop app</strong> OAuth client and
                  download its JSON credentials.
                </li>
              </ol>
              <p>
                This connects the Gemini API for your Cloud project. It does not
                transfer a Google One subscription allowance.
              </p>
              {setup?.googleProject && (
                <p>
                  Configured project: <strong>{setup.googleProject}</strong>
                </p>
              )}
              <div className="oauth-setup-actions">
                <button
                  className="text-link"
                  onClick={() => void manage("google-oauth-registration")}
                >
                  Open Google Cloud <ExternalLink size={12} />
                </button>
                <button
                  className="text-link"
                  onClick={() => void manage("google-oauth-help")}
                >
                  Setup guide <ExternalLink size={12} />
                </button>
                <button
                  className="button primary small"
                  disabled={busy}
                  onClick={() => void importGoogle()}
                >
                  Import JSON & connect
                </button>
              </div>
            </>
          ) : (
            <>
              <ol>
                <li>
                  Register a GitHub OAuth app named{" "}
                  <strong>College Companion</strong>.
                </li>
                <li>
                  Use{" "}
                  <code>https://github.com/manuelrdev/college-companion</code>{" "}
                  as the homepage and{" "}
                  <code>http://127.0.0.1:1455/auth/callback</code> as its
                  callback.
                </li>
                <li>
                  Enable <strong>Device flow</strong> in the app settings, then
                  copy its public Client ID.
                </li>
              </ol>
              <label>
                GitHub OAuth Client ID
                <input
                  value={githubClientId}
                  maxLength={160}
                  placeholder="Client ID from your OAuth app"
                  onChange={(event) => setGithubClientId(event.target.value)}
                  onBlur={() =>
                    setGithubClientId(cleanClientId(githubClientId))
                  }
                  spellCheck={false}
                  autoCapitalize="off"
                />
              </label>
              {setup?.githubClientIdBuiltIn && (
                <p className="optional">
                  This build includes a default Client ID. Saving your own
                  overrides it on this computer.
                </p>
              )}
              <div className="oauth-setup-actions">
                <button
                  className="text-link"
                  onClick={() => void manage("github-oauth-registration")}
                >
                  Register GitHub app <ExternalLink size={12} />
                </button>
                <button
                  className="button primary small"
                  disabled={
                    busy || !isClientIdShape(cleanClientId(githubClientId))
                  }
                  onClick={() => void saveGithub()}
                >
                  Save & connect
                </button>
              </div>
            </>
          )}
        </section>
      )}
    </>
  );
}
