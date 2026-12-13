import { useEffect, useState } from "react";
import { Download, Upload, RefreshCw, Link, ShieldCheck } from "lucide-react";
import {
  transferApi,
  type Inspection,
  type SyncConfig,
  type SyncStatus,
} from "../../lib/transfer";
import { errorMessage, nativeAvailable } from "../../lib/ipc";
import type { Bootstrap } from "../../lib/contracts";
import { listen } from "@tauri-apps/api/event";
import { SyncSetupSource } from "./SyncSetupSource";

export function useSyncStatus() {
  const [status, setStatus] = useState<SyncStatus | null>(null);
  useEffect(() => {
    if (!nativeAvailable) return;
    let alive = true;
    const load = () =>
      void transferApi
        .status()
        .then((s) => {
          if (alive) setStatus(s);
        })
        .catch(() => {});
    load();
    const timer = setInterval(load, 8000);
    const release = listen("sync://changed", load);
    return () => {
      alive = false;
      clearInterval(timer);
      void release.then((fn) => fn());
    };
  }, []);
  return status;
}
export function ExportButton({
  scope,
  id = null,
  disabled = false,
}: {
  scope: "class" | "semester" | "library";
  id?: string | null;
  disabled?: boolean;
}) {
  const [busy, setBusy] = useState(false),
    [message, setMessage] = useState("");
  return (
    <span className="export-control">
      <button
        className="button secondary small"
        disabled={disabled || busy || !nativeAvailable}
        onClick={() => {
          setBusy(true);
          setMessage("");
          void transferApi
            .export(scope, id)
            .then((path) => {
              if (path) setMessage("Exported to " + path);
            })
            .catch((e) => setMessage(errorMessage(e)))
            .finally(() => setBusy(false));
        }}
      >
        <Download size={14} />
        {busy ? "Exporting…" : "Export " + scope}
      </button>
      {message && <small role="status">{message}</small>}
    </span>
  );
}
export function PortabilityPanel({
  data,
  onChanged,
  onBusy,
}: {
  data?: Bootstrap;
  onChanged?: () => void;
  onBusy: (busy: boolean) => void;
}) {
  const [inspection, setInspection] = useState<Inspection | null>(null),
    [busy, setBusy] = useState(false),
    [message, setMessage] = useState("");
  const [semester, setSemester] = useState(data?.activeSemesterId ?? "");
  async function run(action: () => Promise<unknown>, success = "") {
    setBusy(true);
    onBusy(true);
    setMessage("");
    try {
      await action();
      setMessage(success);
    } catch (e) {
      setMessage(errorMessage(e));
    } finally {
      setBusy(false);
      onBusy(false);
    }
  }
  return (
    <section className="feature-panel">
      <header>
        <span className="section-kicker">PORTABLE LIBRARY</span>
        <h3>Move your learning between computers</h3>
        <p>
          Export plain files in a verified .ccbundle. Provider credentials,
          device identities, and search caches stay on this computer.
        </p>
      </header>
      <div className="transfer-grid">
        <div className="feature-card">
          <h4>Export</h4>
          <p>
            Keep a recovery copy or seed another computer with the same
            full-library identity before pairing.
          </p>
          <ExportButton
            scope="library"
            disabled={busy || data?.migrationRequired}
          />
          {data?.migrationRequired && (
            <p className="muted">
              Organize the library into semesters first. A class can be exported
              from its workspace now.
            </p>
          )}
          <label>
            Semester
            <select
              disabled={busy}
              value={semester}
              onChange={(e) => setSemester(e.target.value)}
            >
              <option value="">Self-Study / choose semester</option>
              {data?.semesters.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.label}
                </option>
              ))}
            </select>
          </label>
          {semester && (
            <ExportButton scope="semester" id={semester} disabled={busy} />
          )}
        </div>
        <div className="feature-card">
          <h4>Import</h4>
          <p>
            Inspect the contents before applying. Merge preserves IDs and
            competing edits; add a copy gives the imported records new IDs.
          </p>
          <button
            className="button secondary"
            disabled={busy}
            onClick={() =>
              void run(async () => setInspection(await transferApi.inspect()))
            }
          >
            <Upload size={15} />
            {busy ? "Working…" : "Choose .ccbundle"}
          </button>
        </div>
      </div>
      {inspection && (
        <div className="feature-card import-review">
          <span className="section-kicker">REVIEW BEFORE IMPORT</span>
          <h4>{inspection.label}</h4>
          <p>
            {inspection.classes.length} classes ·{" "}
            {inspection.semesters.join(", ") || "Self-Study"} ·{" "}
            {(inspection.bytes / 1024 / 1024).toFixed(1)} MB ·{" "}
            {inspection.collisionCount} existing class IDs
          </p>
          <ul>
            {inspection.classes.map((title, i) => (
              <li key={i}>{title}</li>
            ))}
          </ul>
          {inspection.scope === "class" && (
            <p>
              Destination:{" "}
              {semester
                ? data?.semesters.find((s) => s.id === semester)?.label
                : "Self-Study"}
              . Archived semesters cannot accept edits.
            </p>
          )}
          <div className="button-row">
            <button
              className="button primary"
              disabled={busy || data?.migrationRequired}
              onClick={() =>
                void run(async () => {
                  await transferApi.import(
                    inspection.handle,
                    "merge",
                    semester || null,
                  );
                  setInspection(null);
                  onChanged?.();
                }, "Imported and rebuilt local search.")
              }
            >
              Merge into library
            </button>
            <button
              className="button secondary"
              disabled={busy || data?.migrationRequired}
              onClick={() =>
                void run(async () => {
                  await transferApi.import(
                    inspection.handle,
                    "copy",
                    semester || null,
                  );
                  setInspection(null);
                  onChanged?.();
                }, "Added independent copies.")
              }
            >
              Add a copy
            </button>
            {inspection.canOpenLibrary && (
              <button
                className="button secondary"
                disabled={busy}
                onClick={() =>
                  void run(async () => {
                    await transferApi.import(
                      inspection.handle,
                      "new-library",
                      null,
                    );
                    setInspection(null);
                    onChanged?.();
                  }, "Opened the imported local library.")
                }
              >
                Open as a new library…
              </button>
            )}
          </div>
          <small>
            Your current profile and preferences stay when merging. Opening a
            full library uses the profile inside that bundle.
          </small>
        </div>
      )}
      {message && (
        <div className="notice" role="status">
          {message}
        </div>
      )}
      <p className="muted">
        Transfer a class, semester, or full library between macOS and Windows.
        Provider sign-ins stay on each computer; reconnect them after transfer.
      </p>
    </section>
  );
}
export function SyncPanel({
  onBusy,
  onChanged,
}: {
  onBusy: (busy: boolean) => void;
  onChanged?: () => void;
}) {
  const live = useSyncStatus();
  const [status, setStatus] = useState<SyncStatus | null>(null),
    [draft, setDraft] = useState<SyncConfig | null>(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false),
    [offer, setOffer] = useState<{
      code: string;
      port: number;
      expires: number;
    } | null>(null),
    [remaining, setRemaining] = useState(0),
    [endpoint, setEndpoint] = useState(""),
    [code, setCode] = useState("");
  const [comparison, setComparison] = useState<Awaited<
    ReturnType<typeof transferApi.compare>
  > | null>(null);
  useEffect(() => {
    if (live) {
      setStatus(live);
      setDraft(
        (old) =>
          old ?? {
            ...live.config,
            bridgePath: live.config.bridgePath ?? live.defaultBridge,
          },
      );
    }
  }, [live]);
  useEffect(() => {
    if (!offer) return;
    const tick = () =>
      setRemaining(Math.max(0, Math.ceil((offer.expires - Date.now()) / 1000)));
    tick();
    const timer = setInterval(tick, 1000);
    return () => clearInterval(timer);
  }, [offer]);
  async function run(action: () => Promise<unknown>) {
    setBusy(true);
    onBusy(true);
    setError("");
    try {
      await action();
      setStatus(await transferApi.status());
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
      onBusy(false);
    }
  }
  if (!draft || !status) return <p>Loading local sync settings…</p>;
  return (
    <section className="feature-panel">
      <header>
        <span className="section-kicker">LOCAL FIRST · OPTIONAL SYNC</span>
        <h3>{status.label}</h3>
        <p>{status.detail}</p>
      </header>
      {!status.libraryId ? (
        <div className="notice">
          Organize the library into semesters before enabling sync. Your
          existing files stay local.
        </div>
      ) : (
        <>
          <SyncSetupSource
            disabled={busy}
            onBusy={(value) => {
              setBusy(value);
              onBusy(value);
            }}
            onConfigured={async () => {
              const next = await transferApi.status();
              setStatus(next);
              setDraft(next.config);
            }}
          />
          <div className="feature-card form-fields">
            <label>
              Computer name
              <input
                maxLength={100}
                value={draft.deviceName}
                disabled={busy}
                onChange={(e) =>
                  setDraft({ ...draft, deviceName: e.target.value })
                }
              />
            </label>
            <label className="check-row">
              <input
                type="checkbox"
                checked={draft.enabled}
                disabled={busy}
                onChange={(e) =>
                  setDraft({ ...draft, enabled: e.target.checked })
                }
              />
              Enable sync for this library
            </label>
            <label className="check-row">
              <input
                type="checkbox"
                checked={draft.lanEnabled}
                disabled={busy}
                onChange={(e) =>
                  setDraft({ ...draft, lanEnabled: e.target.checked })
                }
              />
              Allow paired computers on the local network
            </label>
            <label>
              Catch-up bridge
              <span className="path-field">
                {draft.bridgePath ?? "No bridge selected"}
              </span>
            </label>
            <div className="button-row">
              <button
                className="button secondary"
                disabled={busy}
                onClick={() =>
                  void run(async () => {
                    const path = await transferApi.chooseBridge();
                    if (path) setDraft({ ...draft, bridgePath: path });
                  })
                }
              >
                Choose folder…
              </button>
              {status.defaultBridge && (
                <button
                  className="button secondary"
                  disabled={busy}
                  onClick={() =>
                    setDraft({ ...draft, bridgePath: status.defaultBridge })
                  }
                >
                  Use {status.defaultBridgeProvider ?? "cloud"} folder
                </button>
              )}
              <button
                className="button secondary"
                disabled={busy}
                onClick={() => setDraft({ ...draft, bridgePath: null })}
              >
                LAN only
              </button>
            </div>
            <p className="muted">
              College Companion looks for iCloud Drive, OneDrive, Google Drive,
              and Dropbox, preferring one that already has a “College Companion
              Sync” folder so your Mac and PC meet in the same place. You can
              also choose a Syncthing, NAS, or external-drive folder. Keep the
              working library local and separate. Files remain queued when a
              drive or download is unavailable. Existing storage limits apply;
              this app never buys storage.
            </p>
            <button
              className="button primary"
              disabled={busy}
              onClick={() =>
                void run(async () => {
                  const saved = await transferApi.configure(draft);
                  setDraft(saved.config);
                })
              }
            >
              Save sync settings
            </button>
          </div>
          {status.config.enabled && status.config.lanEnabled && (
            <div className="feature-card">
              <h4>
                <Link size={17} /> Pair another computer
              </h4>
              <p>
                Already have this library on both computers? Pair them here.
                Both computers must show the same library ID:{" "}
                <code>{status.libraryId}</code>.
              </p>
              <button
                className="button secondary"
                disabled={busy}
                onClick={() =>
                  void run(async () => {
                    const next = await transferApi.offer();
                    setOffer({
                      code: next.code,
                      port: next.port,
                      expires: Date.now() + next.expiresInSeconds * 1000,
                    });
                  })
                }
              >
                Show pairing code
              </button>
              {offer && remaining > 0 && (
                <div className="pairing-code">
                  <strong>{offer.code}</strong>
                  <span>
                    Expires in {remaining}s · this computer’s port {offer.port}
                  </span>
                  <small>
                    On the other computer, choose this computer below or enter
                    this computer’s local IP followed by :{offer.port}.
                  </small>
                </div>
              )}
              <div className="pair-inputs">
                <label>
                  Computer address
                  <input
                    placeholder="192.168.1.20:54321"
                    value={endpoint}
                    onChange={(e) => setEndpoint(e.target.value)}
                    disabled={busy}
                  />
                </label>
                <label>
                  Six-digit code
                  <input
                    inputMode="numeric"
                    autoComplete="off"
                    maxLength={6}
                    value={code}
                    onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))}
                    disabled={busy}
                  />
                </label>
                <button
                  className="button primary"
                  disabled={busy || code.length !== 6 || !endpoint}
                  onClick={() =>
                    void run(async () => {
                      await transferApi.pair(endpoint, code);
                      setCode("");
                    })
                  }
                >
                  Pair securely
                </button>
              </div>
              {status.discovered.map((peer) => (
                <button
                  key={peer.deviceId}
                  className="discovered-peer"
                  disabled={busy}
                  onClick={() => setEndpoint(peer.address)}
                >
                  {peer.name}
                  <small>{peer.address}</small>
                </button>
              ))}
              {status.peers.map((peer) => (
                <div className="peer-row" key={peer.id}>
                  <span>
                    <ShieldCheck size={15} />
                    {peer.name}
                    <small>{peer.endpoint}</small>
                  </span>
                  <button
                    className="text-link"
                    disabled={busy}
                    onClick={() => void run(() => transferApi.forget(peer.id))}
                  >
                    Unpair
                  </button>
                </div>
              ))}
            </div>
          )}
          <button
            className="button secondary"
            disabled={busy || !status.config.enabled}
            onClick={() => void run(() => transferApi.now())}
          >
            <RefreshCw size={15} />
            Sync now
          </button>
          {status.lastSuccess && (
            <small>
              Last successful check:{" "}
              {new Date(status.lastSuccess).toLocaleString()}
            </small>
          )}
          {status.conflicts.length > 0 && (
            <div className="feature-card conflict-list">
              <h4>{status.conflicts.length} competing edits need review</h4>
              {status.conflicts.map((c) => (
                <div key={c.id}>
                  <strong>{c.path}</strong>
                  <small>
                    From {c.peer} · incoming{" "}
                    {c.remote.tombstone
                      ? "deletion"
                      : (c.remote.size / 1024).toFixed(1) + " KB"}
                  </small>
                  <div className="button-row">
                    <button
                      className="button secondary small"
                      disabled={busy}
                      onClick={() =>
                        void run(async () =>
                          setComparison(await transferApi.compare(c.id)),
                        )
                      }
                    >
                      Compare
                    </button>
                    {(["local", "remote", "both"] as const).map((choice) => (
                      <button
                        key={choice}
                        className="button secondary small"
                        disabled={busy}
                        onClick={() =>
                          void run(async () => {
                            setStatus(await transferApi.resolve(c.id, choice));
                            setComparison(null);
                            onChanged?.();
                          })
                        }
                      >
                        {choice === "local"
                          ? "Keep this computer"
                          : choice === "remote"
                            ? "Use incoming"
                            : "Keep both"}
                      </button>
                    ))}
                  </div>
                </div>
              ))}
            </div>
          )}
          {comparison && (
            <div className="comparison">
              <h4>{comparison.path}</h4>
              <div>
                <section>
                  <strong>This computer</strong>
                  <pre>{comparison.local}</pre>
                </section>
                <section>
                  <strong>Incoming recovery copy</strong>
                  <pre>{comparison.remote}</pre>
                </section>
              </div>
            </div>
          )}
          {status.deleted.length > 0 && (
            <details className="feature-card">
              <summary>Deletion recovery ({status.deleted.length})</summary>
              {status.deleted.map((item) => (
                <div className="peer-row" key={item.id}>
                  <span>
                    {item.path}
                    <small>{new Date(item.deletedAt).toLocaleString()}</small>
                  </span>
                  <button
                    className="text-link"
                    disabled={busy}
                    onClick={() =>
                      void run(async () => {
                        setStatus(await transferApi.restore(item.id));
                        onChanged?.();
                      })
                    }
                  >
                    Restore
                  </button>
                </div>
              ))}
            </details>
          )}
        </>
      )}
      {error && (
        <div role="alert" className="notice error">
          {error}
        </div>
      )}
      <p className="muted">
        On Windows, keep the bridge downloaded with File Explorer → Always keep
        on this device. Missing cloud placeholders are never treated as
        deletions.
      </p>
    </section>
  );
}
