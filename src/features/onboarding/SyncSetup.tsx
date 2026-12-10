import { useState, type FormEvent } from "react";
import {
  ArrowLeft,
  ArrowRight,
  FolderOpen,
  Laptop,
  ShieldCheck,
} from "lucide-react";
import { api, errorMessage, nativeAvailable } from "../../lib/ipc";
import { transferApi, type SetupProgress } from "../../lib/transfer";
import type { Bootstrap, RootSelection } from "../../lib/contracts";

const stageLabels: Record<SetupProgress["stage"], string> = {
  connecting: "Connecting securely…",
  preparing: "The other computer is preparing your library…",
  downloading: "Copying your library…",
  verifying: "Verifying documents and saved records…",
  opening: "Opening your library and rebuilding search…",
  pairing: "Finishing automatic sync…",
};
export function SyncSetup({
  onComplete,
  onBack,
}: {
  onComplete: (data: Bootstrap) => void;
  onBack: () => void;
}) {
  const [code, setCode] = useState("");
  const [root, setRoot] = useState<RootSelection | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [progress, setProgress] = useState<SetupProgress | null>(null);
  async function chooseFolder() {
    setBusy(true);
    setError("");
    try {
      const selected = await api.chooseRoot();
      if (selected) {
        setRoot(selected);
        if (selected.existingProfile)
          setError(
            "This folder already has a library. Choose a different local folder; sync setup preserves existing files.",
          );
      }
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!root || root.existingProfile || busy) return;
    setBusy(true);
    setError("");
    setProgress({ stage: "connecting", received: 0, total: null });
    try {
      const data = await transferApi.setupReceive(
        code.trim(),
        root.handle,
        setProgress,
      );
      setCode("");
      localStorage.removeItem("college-companion-onboarding-v1");
      onComplete(data);
    } catch (error) {
      setError(errorMessage(error));
      setProgress(null);
    } finally {
      setBusy(false);
    }
  }
  return (
    <form className="setup-form sync-setup" onSubmit={submit}>
      <div className="setup-copy">
        <span className="section-kicker">
          <Laptop size={15} /> BRING YOUR LEARNING WITH YOU
        </span>
        <h2>Sync from other computer</h2>
        <p>
          Your profile, school theme, classes, documents, notes, chats, and
          learning history come with you.
        </p>
      </div>
      <ol className="sync-setup-steps">
        <li>
          Open College Companion on your MacBook. Go to{" "}
          <strong>Settings → Sync → Show setup code</strong>.
        </li>
        <li>
          Keep both apps open on the same private Wi-Fi or wired network. Allow
          local-network access if asked.
        </li>
        <li>
          Enter the full code below and choose where to keep your local library.
        </li>
      </ol>
      <label className="sync-code-field">
        Setup code from your other computer
        <input
          value={code}
          onChange={(event) => setCode(event.target.value)}
          placeholder="192.168.1.20:54321/123456"
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="none"
          spellCheck={false}
          maxLength={80}
          disabled={busy}
          required
        />
      </label>
      <button
        type="button"
        className="folder-picker"
        disabled={busy || !nativeAvailable}
        onClick={() => void chooseFolder()}
      >
        <FolderOpen size={22} />
        <strong>
          {root
            ? "Local library folder selected"
            : "Choose a local library folder"}
        </strong>
        <span className="folder-path">
          {root?.displayPath ?? "Choose a folder on this computer"}
        </span>
      </button>
      <p className="muted">
        <ShieldCheck size={15} /> No cloud account, storage purchase, or AI
        charge. Provider sign-ins stay on each computer; reconnect your existing
        plan after setup.
      </p>
      {progress && (
        <div
          className="notice sync-transfer-progress"
          role="status"
          aria-live="polite"
        >
          <strong>{stageLabels[progress.stage]}</strong>
          {progress.total !== null && (
            <>
              <progress
                value={progress.received}
                max={progress.total}
                aria-label="Library transfer"
              />
              <small>
                {(progress.received / 1024 / 1024).toFixed(1)} /{" "}
                {(progress.total / 1024 / 1024).toFixed(1)} MB
              </small>
            </>
          )}
          <small>Keep both apps open until setup finishes.</small>
        </div>
      )}
      {error && (
        <div className="notice error" role="alert">
          {error}
        </div>
      )}
      <div className="setup-actions">
        <button
          type="button"
          className="button ghost"
          disabled={busy}
          onClick={onBack}
        >
          <ArrowLeft size={16} /> Back
        </button>
        <button
          type="submit"
          className="button primary"
          disabled={
            busy ||
            !nativeAvailable ||
            !code.trim() ||
            !root ||
            !!root.existingProfile
          }
        >
          {busy ? "Syncing your library…" : "Sync my library"}
          <ArrowRight size={16} />
        </button>
      </div>
    </form>
  );
}
