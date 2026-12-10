import { platformName } from "../../lib/platform";
import { useState, type FormEvent } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Check,
  FolderOpen,
  HardDrive,
  ShieldCheck,
  Sparkles,
  Laptop,
} from "lucide-react";
import { Brand, Constellation } from "../../components/Brand";
import {
  defaultProfile,
  profileDraftSchema,
  profileInputSchema,
  type ProfileInput,
  type RootSelection,
  type Bootstrap,
} from "../../lib/contracts";
import { api, errorMessage, nativeAvailable } from "../../lib/ipc";
import { ProfileFields } from "./ProfileFields";
import { SyncSetup } from "./SyncSetup";

const draftKey = "college-companion-onboarding-v1";
function readDraft(): ProfileInput {
  try {
    const result = profileDraftSchema.safeParse(
      JSON.parse(localStorage.getItem(draftKey) ?? "null"),
    );
    return result.success ? result.data : defaultProfile;
  } catch {
    return defaultProfile;
  }
}

export function Onboarding({
  onComplete,
  warnings,
}: {
  onComplete: (data: Bootstrap) => void;
  warnings: string[];
}) {
  const [step, setStep] = useState(0);
  const [syncSetup, setSyncSetup] = useState(false);
  const [input, setInput] = useState<ProfileInput>(readDraft);
  const [root, setRoot] = useState<RootSelection | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const change = (value: ProfileInput) => {
    setInput(value);
    try {
      localStorage.setItem(draftKey, JSON.stringify(value));
    } catch {
      /* The form remains usable when local storage is full. */
    }
  };
  async function chooseFolder() {
    setBusy(true);
    setError("");
    try {
      const chosen = await api.chooseRoot();
      if (chosen) setRoot(chosen);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }
  async function submit(event: FormEvent) {
    event.preventDefault();
    setError("");
    if (step < 2) {
      const result = profileInputSchema.safeParse(input);
      if (!result.success) {
        setError(result.error.issues[0].message);
        return;
      }
      setStep(step + 1);
      return;
    }
    if (!root) {
      setError("Choose a folder for your library.");
      return;
    }
    setBusy(true);
    try {
      const data = root.existingProfile
        ? await api.openLibrary(root.handle)
        : await api.finishOnboarding(root.handle, input);
      localStorage.removeItem(draftKey);
      onComplete(data);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="onboarding">
      <aside className="welcome-panel">
        <div className="welcome-drag" data-tauri-drag-region />
        <Brand />
        <div className="welcome-story">
          <span className="eyebrow">A SPACE FOR YOUR CURIOSITY</span>
          <h1>
            Learn deeply.
            <br />
            Keep the
            <br />
            <em>connections.</em>
          </h1>
          <p>
            One home for your classes, your questions, and everything you learn
            along the way.
          </p>
          <Constellation large />
        </div>
        <div className="welcome-footer">
          <span className="status-dot" /> Built around you. Stored with you.
        </div>
      </aside>
      <main className="setup-panel">
        <div className="setup-top" data-tauri-drag-region>
          <span>YOUR FIRST CHAPTER</span>
          <span>
            {syncSetup ? (
              "SYNC SETUP"
            ) : (
              <>
                0{step + 1} <span className="muted">/ 03</span>
              </>
            )}
          </span>
        </div>
        {syncSetup ? (
          <SyncSetup
            onComplete={onComplete}
            onBack={() => setSyncSetup(false)}
          />
        ) : (
          <form className="setup-form" onSubmit={submit}>
            {step === 0 && (
              <button
                type="button"
                className="sync-welcome-option"
                disabled={!nativeAvailable}
                onClick={() => setSyncSetup(true)}
              >
                <Laptop size={24} />
                <span>
                  <strong>Sync from other computer</strong>
                  <small>
                    Already use College Companion? Bring your library from your
                    MacBook.
                  </small>
                </span>
                <ArrowRight size={18} />
              </button>
            )}
            <div className="step-track">
              {["About you", "Your rhythm", "Your library"].map(
                (label, index) => (
                  <div
                    key={label}
                    className={
                      index === step ? "current" : index < step ? "done" : ""
                    }
                  >
                    <span>
                      {index < step ? <Check size={12} /> : index + 1}
                    </span>
                    {label}
                  </div>
                ),
              )}
            </div>
            <div className="setup-copy">
              <span className="section-kicker">
                {
                  [
                    "LET’S GET ACQUAINTED",
                    "MAKE IT FEEL LIKE YOU",
                    "A HOME FOR YOUR KNOWLEDGE",
                  ][step]
                }
              </span>
              <h2>
                {
                  [
                    "Every learner has a story.",
                    "Find your learning rhythm.",
                    "Your library. Your folder.",
                  ][step]
                }
              </h2>
              <p>
                {
                  [
                    "Tell us a little about yours. Your companion will meet you where you are.",
                    "A few preferences to shape how you learn. You can change these anytime.",
                    "Choose a local folder on your computer. Your classes will live here as portable files.",
                  ][step]
                }
              </p>
            </div>
            {warnings.length > 0 && (
              <div className="notice warning" role="status">
                {warnings.join(" ")}
              </div>
            )}
            {!nativeAvailable && (
              <div className="notice">
                This is the interface preview. Open the desktop app to choose
                folders and save your library.
              </div>
            )}
            {step < 2 ? (
              <ProfileFields
                value={input}
                onChange={change}
                preferences={step === 1}
              />
            ) : (
              <div className="folder-step">
                <button
                  type="button"
                  className={`folder-picker ${root ? "selected" : ""}`}
                  onClick={chooseFolder}
                  disabled={busy || !nativeAvailable}
                >
                  <span className="folder-icon">
                    <FolderOpen size={25} />
                  </span>
                  <strong>
                    {root
                      ? "Library folder selected"
                      : "Choose a library folder"}
                  </strong>
                  <span className="folder-path">
                    {root?.displayPath ?? "Local folder or iCloud Drive"}
                  </span>
                  <span className="text-link">
                    {root ? "Choose another folder" : "Browse folders"}{" "}
                    <ArrowRight size={14} />
                  </span>
                </button>
                {root?.existingProfile && (
                  <div className="notice">
                    <Check size={16} />
                    <span>
                      Existing library found for{" "}
                      <strong>{root.existingProfile.name}</strong>. Opening it
                      will preserve their profile and classes.
                    </span>
                  </div>
                )}
                <div className="storage-notes">
                  <div>
                    <HardDrive size={17} />
                    <span>
                      <strong>Always yours</strong>
                      <small>Readable files in a folder you control.</small>
                    </span>
                  </div>
                  <div>
                    <ShieldCheck size={17} />
                    <span>
                      <strong>Private by default</strong>
                      <small>
                        No account or AI connection needed to begin.
                      </small>
                    </span>
                  </div>
                </div>
              </div>
            )}
            {error && (
              <div className="notice error" role="alert">
                {error}
              </div>
            )}
            <div className="setup-actions">
              {step > 0 ? (
                <button
                  className="button ghost"
                  type="button"
                  onClick={() => {
                    setStep(step - 1);
                    setError("");
                  }}
                  disabled={busy}
                >
                  <ArrowLeft size={16} /> Back
                </button>
              ) : (
                <span />
              )}
              <button
                className="button primary"
                type="submit"
                disabled={busy || (step === 2 && (!root || !nativeAvailable))}
              >
                {busy
                  ? "Opening your library…"
                  : step === 2
                    ? root?.existingProfile
                      ? "Open existing library"
                      : "Create my library"
                    : "Continue"}
                <ArrowRight size={16} />
              </button>
            </div>
            <div className="setup-footnote">
              <Sparkles size={13} />
              {step === 2
                ? "AI providers and models come next. No API calls are made during setup."
                : "A little context today. A more personal learning experience tomorrow."}
            </div>
          </form>
        )}
        <div className="setup-bottom">
          <span>COLLEGE COMPANION</span>
          <span>{platformName} · Early access</span>
        </div>
      </main>
    </div>
  );
}
