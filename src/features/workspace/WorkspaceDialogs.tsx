import { useState, type FormEvent } from "react";
import {
  ArrowRight,
  Brain,
  Code2,
  Eye,
  FolderOpen,
  KeyRound,
  Sparkles,
} from "lucide-react";
import { Modal } from "../../components/Modal";
import {
  accentValues,
  classInputSchema,
  profileInputSchema,
  type ClassInput,
  type Profile,
  type ProfileInput,
  type FolderSelection,
} from "../../lib/contracts";
import { api, errorMessage } from "../../lib/ipc";
import { ProfileFields } from "../onboarding/ProfileFields";

export function NewClassDialog({
  busy,
  nativeError,
  rootPath,
  onClose,
  onSubmit,
}: {
  busy: boolean;
  nativeError: string;
  rootPath: string | null;
  onClose: () => void;
  onSubmit: (
    input: ClassInput,
    parentHandle: string | null,
  ) => Promise<boolean>;
}) {
  const [input, setInput] = useState<ClassInput>({
    title: "",
    courseCode: "",
    description: "",
    accent: "indigo",
  });
  const [error, setError] = useState("");
  const [location, setLocation] = useState<FolderSelection | null>(null);
  const [choosing, setChoosing] = useState(false);
  async function chooseLocation() {
    setChoosing(true);
    setError("");
    try {
      const chosen = await api.chooseClassParent();
      if (chosen) setLocation(chosen);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setChoosing(false);
    }
  }
  async function submit(event: FormEvent) {
    event.preventDefault();
    const result = classInputSchema.safeParse(input);
    if (!result.success) {
      setError(result.error.issues[0].message);
      return;
    }
    if (await onSubmit(result.data, location?.handle ?? null)) onClose();
  }
  return (
    <Modal
      title="A new place to learn"
      onClose={onClose}
      busy={busy || choosing}
    >
      <p className="modal-intro">
        Give your class a home. You can add notes, sources, and sessions as your
        learning grows.
      </p>
      <form onSubmit={submit}>
        <fieldset disabled={busy || choosing}>
          <div className="form-fields">
            <label>
              Class name
              <input
                autoFocus
                required
                value={input.title}
                maxLength={100}
                placeholder="e.g. Introduction to Physics"
                onChange={(e) => setInput({ ...input, title: e.target.value })}
              />
            </label>
            <label>
              Course code <span className="optional">optional</span>
              <input
                value={input.courseCode}
                maxLength={40}
                placeholder="e.g. PHYS 101"
                onChange={(e) =>
                  setInput({ ...input, courseCode: e.target.value })
                }
              />
            </label>
            <label>
              A little context <span className="optional">optional</span>
              <textarea
                value={input.description}
                maxLength={500}
                placeholder="What will you be exploring?"
                rows={3}
                onChange={(e) =>
                  setInput({ ...input, description: e.target.value })
                }
              />
            </label>
            <div className="field-label">Class color</div>
            <div
              className="accent-picker"
              role="group"
              aria-label="Class color"
            >
              {accentValues.map((accent) => (
                <button
                  key={accent}
                  type="button"
                  className={`accent-swatch ${accent} ${input.accent === accent ? "selected" : ""}`}
                  aria-label={accent}
                  aria-pressed={input.accent === accent}
                  onClick={() => setInput({ ...input, accent })}
                >
                  <span />
                </button>
              ))}
            </div>
            <div className="class-location-picker">
              <FolderOpen size={17} />
              <div>
                <span>SAVE THIS CLASS IN</span>
                <p title={location?.displayPath ?? rootPath ?? undefined}>
                  {location?.displayPath ?? rootPath}
                </p>
              </div>
              <button
                type="button"
                className="text-link"
                onClick={() => void chooseLocation()}
              >
                Change
              </button>
            </div>
          </div>
        </fieldset>
        {(error || nativeError) && (
          <p className="notice error" role="alert">
            {error || nativeError}
          </p>
        )}
        <div className="modal-actions">
          <button
            type="button"
            className="button ghost"
            onClick={onClose}
            disabled={busy || choosing}
          >
            Cancel
          </button>
          <button
            className="button primary"
            type="submit"
            disabled={busy || choosing}
          >
            {busy ? "Creating class…" : "Create class"}
            <ArrowRight size={15} />
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function ProfileDialog({
  profile,
  rootPath,
  busy,
  nativeError,
  onClose,
  onSubmit,
  onReveal,
}: {
  profile: Profile;
  rootPath: string | null;
  busy: boolean;
  nativeError: string;
  onClose: () => void;
  onSubmit: (input: ProfileInput) => Promise<boolean>;
  onReveal: () => void;
}) {
  const [input, setInput] = useState<ProfileInput>(() =>
    profileInputSchema.parse(profile),
  );
  const [error, setError] = useState("");
  async function submit(event: FormEvent) {
    event.preventDefault();
    const result = profileInputSchema.safeParse(input);
    if (!result.success) {
      setError(result.error.issues[0].message);
      return;
    }
    if (await onSubmit(result.data)) onClose();
  }
  return (
    <Modal title="Your learner profile" busy={busy} onClose={onClose} wide>
      <p className="modal-intro">
        A little context helps your companion meet you where you are.
      </p>
      <form onSubmit={submit}>
        <fieldset disabled={busy}>
          <ProfileFields value={input} onChange={setInput} />
          <details className="preferences-details">
            <summary>Learning preferences</summary>
            <ProfileFields value={input} onChange={setInput} preferences />
          </details>
        </fieldset>
        <div className="library-location">
          <FolderOpen size={18} />
          <div>
            <span>YOUR LIBRARY</span>
            <p title={rootPath ?? undefined}>{rootPath}</p>
          </div>
          <button
            type="button"
            className="icon-button"
            onClick={onReveal}
            aria-label="Show library in Finder"
          >
            <ArrowRight size={16} />
          </button>
        </div>
        {(error || nativeError) && (
          <p className="notice error" role="alert">
            {error || nativeError}
          </p>
        )}
        <div className="modal-actions">
          <button
            className="button ghost"
            type="button"
            onClick={onClose}
            disabled={busy}
          >
            Cancel
          </button>
          <button className="button primary" disabled={busy}>
            {busy ? "Saving…" : "Save profile"}
            <ArrowRight size={15} />
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function ModelsDialog({ onClose }: { onClose: () => void }) {
  const tiers = [
    {
      icon: Brain,
      name: "Strong",
      role: "Your teacher, prober, and big-picture thinker.",
    },
    {
      icon: Sparkles,
      name: "Cheap",
      role: "Research, organization, and lightweight extraction.",
    },
    {
      icon: Eye,
      name: "Vision",
      role: "Read your pages, slides, and visual material.",
    },
    {
      icon: Code2,
      name: "Coding",
      role: "A dedicated model for every programming task.",
    },
  ];
  return (
    <Modal title="Set up your models" onClose={onClose} wide>
      <p className="modal-intro">
        All four tiers will need a model before chats can start.
      </p>
      <div className="notice">
        <KeyRound size={18} />
        <span>
          Provider connections and model selection are coming in the next build.
          Your library is ready to use now.
        </span>
      </div>
      <div className="tier-list">
        {tiers.map(({ icon: Icon, name, role }) => (
          <div className="tier-row" key={name}>
            <span className="tier-icon">
              <Icon size={19} />
            </span>
            <div>
              <strong>{name}</strong>
              <p>{role}</p>
            </div>
            <span className="needed-badge">needed</span>
          </div>
        ))}
      </div>
      <p className="modal-caption">
        No providers are connected. No AI requests have been made.
      </p>
      <div className="modal-actions">
        <button className="button primary" onClick={onClose}>
          Got it
        </button>
      </div>
    </Modal>
  );
}
