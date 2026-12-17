import { useState } from "react";
import {
  Download,
  ExternalLink,
  LoaderCircle,
  RefreshCw,
  ShieldCheck,
  SlidersHorizontal,
} from "lucide-react";
import { PortabilityPanel, SyncPanel } from "./TransferPanels";
import type { Bootstrap } from "../../lib/contracts";
import { AppearancePanel } from "../themes/AppearancePanel";
import { CorePluginsPanel } from "./CorePluginsPanel";
import { Modal } from "../../components/Modal";
import { errorMessage, nativeAvailable } from "../../lib/ipc";
import { platformName } from "../../lib/platform";
import {
  updateApi,
  type UpdateProgress,
  type UpdateResult,
} from "../../lib/updates";

export function Settings({
  version,
  data,
  onChanged,
  initialTab = "updates",
  onClose,
  onModels,
  onBusyChange,
}: {
  version: string;
  data?: Bootstrap;
  onChanged?: () => void;
  initialTab?: string;
  onClose: () => void;
  onModels: () => void;
  onBusyChange: (busy: boolean) => void;
}) {
  const [tab, setTab] = useState(initialTab);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [result, setResult] = useState<UpdateResult | null>(null);
  const [progress, setProgress] = useState<UpdateProgress | null>(null);
  async function check() {
    setBusy(true);
    onBusyChange(true);
    setError("");
    setResult(null);
    setProgress(null);
    try {
      setResult(await updateApi.check());
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
      onBusyChange(false);
    }
  }
  async function install() {
    if (!result?.available) return;
    setBusy(true);
    onBusyChange(true);
    setError("");
    try {
      await updateApi.install(result.available.version, setProgress);
    } catch (error) {
      setError(errorMessage(error));
      setProgress(null);
    } finally {
      setBusy(false);
      onBusyChange(false);
    }
  }
  const stage = progress?.stage;
  const label =
    stage === "downloading"
      ? "Downloading update…"
      : stage === "verifying"
        ? "Verifying update…"
        : stage === "installing"
          ? "Replacing previous version…"
          : stage === "restarting"
            ? "Restarting College Companion…"
            : "Checking GitHub…";
  const percent = progress?.total
    ? Math.min(100, Math.floor((progress.downloaded / progress.total) * 100))
    : null;
  return (
    <Modal title="Settings" onClose={onClose} busy={busy} wide>
      <nav className="settings-tabs" aria-label="Settings sections">
        <button
          aria-pressed={tab === "updates"}
          disabled={busy}
          onClick={() => setTab("updates")}
        >
          App updates
        </button>
        <button
          aria-pressed={tab === "portability"}
          disabled={busy}
          onClick={() => setTab("portability")}
        >
          Export & Import
        </button>
        <button
          aria-pressed={tab === "sync"}
          disabled={busy}
          onClick={() => setTab("sync")}
        >
          Sync & Recovery
        </button>
        <button
          aria-pressed={tab === "appearance"}
          disabled={busy}
          onClick={() => setTab("appearance")}
        >
          Appearance & Themes
        </button>
        <button
          aria-pressed={tab === "plugins"}
          disabled={busy}
          onClick={() => setTab("plugins")}
        >
          Core plugins
        </button>
      </nav>
      {tab === "portability" ? (
        <PortabilityPanel
          data={data}
          onChanged={onChanged}
          onBusy={(value) => {
            setBusy(value);
            onBusyChange(value);
          }}
        />
      ) : tab === "sync" ? (
        <SyncPanel
          onChanged={onChanged}
          onBusy={(value) => {
            setBusy(value);
            onBusyChange(value);
          }}
        />
      ) : tab === "appearance" ? (
        <AppearancePanel />
      ) : tab === "plugins" ? (
        <CorePluginsPanel />
      ) : (
        <>
          <section className="app-settings-section">
            <div className="settings-version">
              <span className="section-kicker">COLLEGE COMPANION</span>
              <strong>Version {version}</strong>
              <span>{platformName}</span>
            </div>
            <div className="settings-update-card">
              <div className="settings-update-heading">
                <RefreshCw size={18} />
                <div>
                  <h3>App updates</h3>
                  <p>Get the latest College Companion release from GitHub.</p>
                </div>
              </div>
              <p>
                The update replaces your previous app version and restarts
                automatically. Your library, provider keys, and settings stay in
                place.
              </p>
              <p className="muted">
                No installer to download or run yourself. Choose Check update,
                then Update &amp; restart. New changes appear here after their
                signed GitHub release finishes building.
              </p>
              <button
                className="button secondary"
                onClick={() => void check()}
                disabled={busy || !nativeAvailable}
              >
                {busy && !progress ? (
                  <LoaderCircle className="spin" size={15} />
                ) : (
                  <RefreshCw size={15} />
                )}{" "}
                Check update
              </button>
              {!nativeAvailable && (
                <p className="muted">
                  Open the installed desktop app to check for updates.
                </p>
              )}
              {result && !result.available && (
                <div className="notice success" role="status">
                  You’re up to date. Version {result.currentVersion} is the
                  latest release.
                </div>
              )}
              {result?.available && (
                <div className="available-update">
                  <strong>
                    Version {result.available.version} is available
                  </strong>
                  <span>
                    {(result.available.bytes / 1024 / 1024).toFixed(1)} MB
                  </span>
                  {result.available.notes && (
                    <p className="release-notes">{result.available.notes}</p>
                  )}
                  <button
                    className="button primary"
                    disabled={busy}
                    onClick={() => void install()}
                  >
                    <Download size={15} /> Update & restart
                  </button>
                </div>
              )}
              {busy && (
                <div className="update-progress" role="status">
                  <LoaderCircle className="spin" size={15} />
                  <span>
                    {label}
                    {stage === "downloading" && percent !== null
                      ? ` ${percent}%`
                      : ""}
                  </span>
                  {stage === "downloading" && (
                    <progress
                      max={100}
                      value={percent ?? undefined}
                      aria-label="Update download progress"
                    />
                  )}
                </div>
              )}
              {error && (
                <div className="notice error" role="alert">
                  {error}
                </div>
              )}
              <small className="settings-security">
                <ShieldCheck size={13} /> Signed updates · Public GitHub
                releases · Checked only when you ask
              </small>
            </div>
            <button
              className="settings-models-link"
              disabled={busy}
              onClick={onModels}
            >
              <SlidersHorizontal size={16} />
              <span>
                Models & providers
                <small>Connections and your four model roles</small>
              </span>
              <ExternalLink size={14} />
            </button>
          </section>
        </>
      )}
      <div className="modal-actions">
        <button className="button secondary" disabled={busy} onClick={onClose}>
          Done
        </button>
      </div>
    </Modal>
  );
}
