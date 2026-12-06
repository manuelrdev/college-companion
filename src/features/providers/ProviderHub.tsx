import { useEffect, useState, type FormEvent } from "react";
import {
  ArrowRight,
  Brain,
  Check,
  Code2,
  ExternalLink,
  Eye,
  KeyRound,
  LoaderCircle,
  Plus,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Unplug,
} from "lucide-react";
import { Modal } from "../../components/Modal";
import { ProviderPicker } from "./ProviderPicker";
import {
  aiApi,
  availableModels,
  providerIds,
  providerNames,
  tiers,
  tierLabels,
  type AiStatus,
  type Provider,
  type ModelSettings,
  type Tier,
} from "../../lib/ai";
import { errorMessage } from "../../lib/ipc";

export function ProviderHub({
  initial,
  onChange,
  onClose,
}: {
  initial: AiStatus | null;
  onChange: (status: AiStatus) => void;
  onClose: () => void;
}) {
  const [status, setStatus] = useState(initial);
  const [tab, setTab] = useState<"providers" | "models">(
    initial?.connections.length ? "models" : "providers",
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [provider, setProvider] = useState<Provider>("openai");
  const [key, setKey] = useState("");
  const [label, setLabel] = useState("");
  const [adding, setAdding] = useState(false);
  const [picking, setPicking] = useState(false);
  const [models, setModels] = useState<ModelSettings>(
    initial?.models ?? {
      strong: null,
      cheap: null,
      vision: null,
      coding: null,
    },
  );
  useEffect(() => {
    if (!initial)
      aiApi
        .status()
        .then(update)
        .catch((e) => setError(errorMessage(e)));
  }, []);
  function update(value: AiStatus) {
    setStatus(value);
    setModels(value.models);
    onChange(value);
  }
  async function action(fn: () => Promise<AiStatus>) {
    setBusy(true);
    setError("");
    try {
      const value = await fn();
      update(value);
      return true;
    } catch (e) {
      setError(errorMessage(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  async function connect(e: FormEvent) {
    e.preventDefault();
    if (await action(() => aiApi.connect(provider, label, key.trim()))) {
      setKey("");
      setLabel("");
      setAdding(false);
      setTab("models");
    }
  }
  async function manage(destination: string) {
    try {
      await aiApi.manage(destination);
    } catch (e) {
      setError(errorMessage(e));
    }
  }
  function useKey(value: Provider) {
    setPicking(false);
    setProvider(value);
    setTab("providers");
    setAdding(true);
    setKey("");
    setError("");
  }
  const icons = { strong: Brain, cheap: Sparkles, vision: Eye, coding: Code2 };
  const roles: Record<Tier, string> = {
    strong: "Conceptual teaching, probing, and cross-chapter synthesis.",
    cheap: "Research, extraction, and the coding intent check.",
    vision: "Visual reading and faithful transcription.",
    coding: "Every programming explanation, debugging task, and code exercise.",
  };
  const complete = tiers.every((tier) => {
    const binding = models[tier];
    return (
      binding &&
      availableModels(status!, tier).some(
        (item) =>
          item.connection.id === binding.connectionId &&
          item.model.id === binding.modelId,
      )
    );
  });
  return (
    <Modal title="Models & providers" onClose={onClose} busy={busy} wide>
      <div className="hub-tabs">
        <button
          className={tab === "providers" ? "active" : ""}
          onClick={() => setTab("providers")}
          disabled={busy}
        >
          Providers<span>{status?.connections.length ?? 0}</span>
        </button>
        <button
          className={tab === "models" ? "active" : ""}
          onClick={() => setTab("models")}
          disabled={busy}
        >
          Set up your models{!status?.ready && <span className="needed-dot" />}
        </button>
      </div>
      {status?.testMode && (
        <div className="notice warning">
          Isolated test server. These are test responses, not a live provider
          account.
        </div>
      )}
      {!status ? (
        <div className="hub-loading">
          <LoaderCircle className="spin" size={20} />
          Loading local AI settings…
        </div>
      ) : tab === "providers" ? (
        <>
          <div className="hub-section-title">
            <span>MODEL API KEYS</span>
            <small>
              {providerIds.length} supported · {status.connections.length}{" "}
              connected
            </small>
          </div>
          <p className="hub-caption">
            Connect your account with an API key. Keys stay in macOS Keychain;
            connection checks send no course content.
          </p>
          <div className="provider-list">
            {status.connections.map((connection) => (
              <div className="provider-row" key={connection.id}>
                <span className={`provider-monogram ${connection.provider}`}>
                  {connection.provider === "gemini"
                    ? "✦"
                    : connection.provider === "anthropic"
                      ? "A"
                      : "◎"}
                </span>
                <div>
                  <strong>{providerNames[connection.provider]}</strong>
                  <small>
                    {connection.label} · {connection.modelIds.length} models
                    listed
                  </small>
                </div>
                <span className="connected-label">
                  <Check size={11} />
                  Connected
                </span>
                <button
                  className="icon-button"
                  title="Refresh available models"
                  aria-label={`Refresh ${providerNames[connection.provider]} models`}
                  disabled={busy}
                  onClick={() =>
                    void action(() => aiApi.refreshConnection(connection.id))
                  }
                >
                  <RefreshCw size={14} />
                </button>
                <button
                  className="icon-button"
                  title="Disconnect and remove this key"
                  aria-label={`Disconnect ${providerNames[connection.provider]}`}
                  disabled={busy}
                  onClick={() =>
                    void action(() => aiApi.disconnect(connection.id))
                  }
                >
                  <Unplug size={14} />
                </button>
              </div>
            ))}
          </div>
          <div className="add-provider-area">
            <button
              className="add-provider-list-button"
              disabled={busy}
              aria-expanded={picking}
              onClick={() => setPicking(!picking)}
            >
              <Plus size={14} />
              Add provider <span>{providerIds.length}</span>
            </button>
            {picking && (
              <ProviderPicker
                connected={status.connections.map(
                  (connection) => connection.provider,
                )}
                onSelect={useKey}
                onClose={() => setPicking(false)}
              />
            )}
          </div>
          {adding && (
            <form className="connect-form" onSubmit={connect}>
              <fieldset disabled={busy}>
                <div className="form-fields">
                  <label>
                    Provider
                    <select
                      value={provider}
                      onChange={(e) => {
                        setProvider(e.target.value as Provider);
                        setKey("");
                      }}
                    >
                      {providerIds.map((id) => (
                        <option key={id} value={id}>
                          {providerNames[id]}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Connection name <span className="optional">optional</span>
                    <input
                      value={label}
                      maxLength={80}
                      placeholder="e.g. Personal study account"
                      onChange={(e) => setLabel(e.target.value)}
                    />
                  </label>
                  <label>
                    API key
                    <input
                      type="password"
                      autoComplete="off"
                      spellCheck={false}
                      required
                      value={key}
                      maxLength={4096}
                      placeholder="Paste your provider API key"
                      onChange={(e) => setKey(e.target.value)}
                    />
                  </label>
                </div>
                <div className="connect-actions">
                  <button
                    className="text-link"
                    type="button"
                    onClick={() => void manage(provider)}
                  >
                    Get an API key
                    <ExternalLink size={11} />
                  </button>
                  <button
                    className="button primary small"
                    disabled={!key.trim() || busy}
                  >
                    {busy ? (
                      <>
                        <LoaderCircle size={14} className="spin" />
                        Checking connection…
                      </>
                    ) : (
                      <>
                        Connect & check models
                        <ArrowRight size={13} />
                      </>
                    )}
                  </button>
                </div>
              </fieldset>
            </form>
          )}
          <div className="hub-section-title subscriptions-title">
            <span>SUBSCRIPTIONS</span>
          </div>
          <div className="subscription-rows">
            {[
              {
                name: "ChatGPT",
                key: "openai" as Provider,
                manage: "chatgpt",
                caption: "Use an OpenAI API key in this build.",
              },
              {
                name: "GitHub Copilot",
                key: null,
                manage: "copilot",
                caption:
                  "Subscription connection is not available in this build.",
              },
              {
                name: "Google Gemini",
                key: "gemini" as Provider,
                manage: "gemini-subscription",
                caption: "Use a Google AI Studio API key in this build.",
              },
            ].map((row) => (
              <div className="subscription-row" key={row.name}>
                <div>
                  <strong>{row.name}</strong>
                  <small>{row.caption}</small>
                </div>
                <button
                  className="button secondary small"
                  disabled={!row.key || busy}
                  onClick={() => row.key && useKey(row.key)}
                >
                  {row.key ? "Use API key" : "Not available"}
                </button>
                <button
                  className="text-link"
                  onClick={() => void manage(row.manage)}
                >
                  Manage…
                </button>
              </div>
            ))}
          </div>
          <p className="hub-footnote">
            <ShieldCheck size={12} />
            Estimates use standard paid API rates; free tiers, credits, and
            discounts may differ. A subscription is not treated as an API
            connection.
          </p>
        </>
      ) : (
        <>
          <div className="models-title">
            <h3>Set up your models</h3>
            <p>
              Pick the model for each tier. All four are required before chats
              can start.
            </p>
          </div>
          {!status.connections.length && (
            <div className="notice">
              <KeyRound size={16} />
              <span>
                Add a provider first to see models available to your account.{" "}
                <button
                  className="text-link"
                  onClick={() => setTab("providers")}
                >
                  Connect a provider <ArrowRight size={12} />
                </button>
              </span>
            </div>
          )}
          <div className="model-setup-list">
            {tiers.map((tier) => {
              const Icon = icons[tier];
              const choices = availableModels(status, tier);
              const selected = models[tier];
              const current = choices.find(
                (c) =>
                  c.connection.id === selected?.connectionId &&
                  c.model.id === selected.modelId,
              );
              const recommended = choices.filter((c) =>
                c.model.recommendedTiers.includes(tier),
              );
              const other = choices.filter(
                (c) => !c.model.recommendedTiers.includes(tier),
              );
              const option = (item: (typeof choices)[number]) => (
                <option
                  key={`${item.connection.id}|${item.model.id}`}
                  value={`${item.connection.id}|${item.model.id}`}
                >
                  {item.model.name} · {providerNames[item.model.provider]}
                  {item.model.strengths.length
                    ? ` · ${item.model.strengths.join(", ")}`
                    : ""}
                </option>
              );
              return (
                <div className={`model-setup-row ${tier}`} key={tier}>
                  <div className="model-setup-heading">
                    <span className="tier-icon">
                      <Icon size={17} />
                    </span>
                    <strong>{tierLabels[tier]}</strong>
                    {current ? (
                      <span className="assigned-label">
                        <Check size={11} />
                        Assigned
                      </span>
                    ) : (
                      <span className="needed-badge">needed</span>
                    )}
                  </div>
                  <p>{roles[tier]}</p>
                  <div className="model-selects">
                    <select
                      aria-label={`${tierLabels[tier]} model`}
                      disabled={busy || !choices.length}
                      value={
                        current
                          ? `${selected!.connectionId}|${selected!.modelId}`
                          : ""
                      }
                      onChange={(e) => {
                        const [connectionId, modelId] =
                          e.target.value.split("|");
                        const model = choices.find(
                          (c) => c.model.id === modelId,
                        )?.model;
                        setModels({
                          ...models,
                          [tier]: {
                            connectionId,
                            modelId,
                            reasoningEffort: model?.efforts.includes("medium")
                              ? "medium"
                              : null,
                          },
                        });
                      }}
                    >
                      <option value="" disabled>
                        Pick a model…
                      </option>
                      {recommended.length > 0 && (
                        <optgroup label="Recommended for this tier">
                          {recommended.map(option)}
                        </optgroup>
                      )}
                      {other.length > 0 && (
                        <optgroup label="Other available models">
                          {other.map(option)}
                        </optgroup>
                      )}
                    </select>
                    <select
                      aria-label={`${tierLabels[tier]} reasoning effort`}
                      disabled={busy || !current?.model.efforts.length}
                      value={selected?.reasoningEffort ?? ""}
                      onChange={(e) => {
                        if (selected)
                          setModels({
                            ...models,
                            [tier]: {
                              ...selected,
                              reasoningEffort: e.target.value || null,
                            },
                          });
                      }}
                    >
                      <option value="">–</option>
                      {current?.model.efforts.map((effort) => (
                        <option value={effort} key={effort}>
                          {effort}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
              );
            })}
          </div>
          <div className="catalog-actions">
            <button
              className="text-link"
              disabled={busy}
              onClick={() => void manage("catalog")}
            >
              Edit model catalog
              <ExternalLink size={11} />
            </button>
            <button
              className="text-link"
              disabled={busy}
              onClick={() => void action(aiApi.reloadCatalog)}
            >
              <RefreshCw size={11} />
              Reload catalog
            </button>
          </div>
          <p className="hub-footnote">
            Only documented catalog models listed for your connected account are
            selectable. The same model may fill multiple roles; each request
            still obeys its tier. Vision material importing follows in a later
            batch.
          </p>
        </>
      )}
      {error && (
        <div className="notice error" role="alert">
          {error}
        </div>
      )}
      <div className="modal-actions">
        <button className="button ghost" onClick={onClose} disabled={busy}>
          Close
        </button>
        {tab === "models" && status ? (
          <button
            className="button primary"
            disabled={busy || !complete}
            onClick={async () => {
              if (
                await action(() => aiApi.saveModels(models, status.revisionId))
              )
                onClose();
            }}
          >
            {busy ? "Saving…" : "Save models"}
            <Check size={14} />
          </button>
        ) : status?.connections.length ? (
          <button
            className="button primary"
            disabled={busy}
            onClick={() => setTab("models")}
          >
            Set up your models
            <ArrowRight size={14} />
          </button>
        ) : null}
      </div>
    </Modal>
  );
}
