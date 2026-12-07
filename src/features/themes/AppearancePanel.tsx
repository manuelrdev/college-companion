import { useEffect, useState } from "react";
import { Check, Palette, RefreshCw, Trash2 } from "lucide-react";
import { useAppearance } from "./ThemeProvider";
import { featureApi, type Theme } from "../../lib/features";
import { errorMessage } from "../../lib/ipc";
const blank: Theme = {
  id: "custom-new",
  name: "My study theme",
  preferredMode: "dark",
  colors: {
    primary: "#b4a1dc",
    secondary: "#98b8aa",
    canvas: "#101319",
    surface: "#181c25",
    graphGlow: "#b4a1dc",
  },
};
export function Swatches({ theme }: { theme: Theme }) {
  return (
    <span className="theme-swatches">
      {Object.values(theme.colors).map((color, i) => (
        <i key={i} style={{ background: color }} title={color} />
      ))}
    </span>
  );
}
export function SchoolThemeCard({
  url,
  onUrlChange,
  onApplied,
}: {
  url: string;
  onUrlChange: (url: string) => void;
  onApplied?: () => void | Promise<void>;
}) {
  const appearance = useAppearance();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [preview, setPreview] = useState<Theme | null>(null);
  async function apply() {
    setBusy(true);
    setError("");
    try {
      const theme = await featureApi.extractPalette(url);
      setPreview(theme);
      await appearance.school(theme);
      await onApplied?.();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  const current = preview ?? appearance.state?.school;
  return (
    <section className="school-theme-card">
      <label>
        School website URL
        <input
          type="url"
          value={url}
          maxLength={2048}
          placeholder="https://www.university.edu"
          onChange={(e) => onUrlChange(e.target.value)}
        />
      </label>
      <div className="school-theme-action">
        <button
          className="button secondary small"
          type="button"
          disabled={busy || !url.trim()}
          onClick={() => void apply()}
        >
          {busy ? (
            <RefreshCw className="spin" size={14} />
          ) : (
            <Palette size={14} />
          )}{" "}
          {busy ? "Finding school colors…" : "Apply school colors"}
        </button>
        {current && <Swatches theme={current} />}
      </div>
      {current && (
        <label className="check-row school-theme-toggle">
          <input
            type="checkbox"
            checked={appearance.state?.activeId === current.id}
            disabled={busy}
            onChange={(e) => {
              setBusy(true);
              void appearance
                .apply(e.target.checked ? current.id : "midnight-indigo")
                .then(() => onApplied?.())
                .catch((e) => setError(errorMessage(e)))
                .finally(() => setBusy(false));
            }}
          />
          Use saved school theme
        </label>
      )}
      {current?.confidence === "low" && (
        <p className="muted">
          These colors came from a fallback source. You can adjust them with the
          custom color builder.
        </p>
      )}
      {error && (
        <p role="alert" className="notice error">
          {error} You can enter colors manually in Appearance & Themes.
        </p>
      )}
    </section>
  );
}
export function AppearancePanel() {
  const appearance = useAppearance();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState<Theme>(blank);
  const [dirty, setDirty] = useState(false);
  const [url, setUrl] = useState(appearance.state?.school?.sourceUrl ?? "");
  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    if (!dirty) return;
    const timer = setTimeout(() => {
      if (!/^#[0-9a-f]{6}$/i.test(draft.colors.primary)) return;
      void appearance.preview(draft).catch(() => {});
    }, 180);
    return () => clearTimeout(timer);
  }, [draft, dirty]);
  useEffect(
    () => () => {
      void appearance.preview(null);
    },
    [],
  );
  if (!appearance.state)
    return (
      <p className="notice">
        Open your learner library to choose its appearance.
      </p>
    );
  const state = appearance.state;
  function change(key: keyof Theme["colors"], value: string) {
    setDirty(true);
    setDraft({ ...draft, colors: { ...draft.colors, [key]: value } });
  }
  return (
    <div className="appearance-panel">
      <div className="panel-heading">
        <h3>Appearance & Themes</h3>
        <p>
          Keep your study space comfortable. Theme choices and custom palettes
          travel with your library.
        </p>
      </div>
      <div className="mode-selector" role="group" aria-label="Theme mode">
        {(["dark", "light", "system"] as const).map((mode) => (
          <button
            className="button secondary small"
            key={mode}
            disabled={busy}
            aria-pressed={state.mode === mode}
            onClick={() =>
              void run(() => appearance.apply(state.activeId, mode))
            }
          >
            {mode[0].toUpperCase() + mode.slice(1)}
          </button>
        ))}
      </div>
      <SchoolThemeCard url={url} onUrlChange={setUrl} />
      <div className="theme-preset-grid">
        {state.themes.map((theme) => (
          <button
            key={theme.id}
            className={
              "theme-preset " + (state.activeId === theme.id ? "selected" : "")
            }
            disabled={busy}
            onClick={() => {
              setDirty(false);
              void run(() =>
                appearance.apply(
                  theme.id,
                  state.mode === "system" ? "system" : theme.preferredMode,
                ),
              );
            }}
          >
            <Swatches theme={theme} />
            <span>
              {theme.name}
              {state.activeId === theme.id && <Check size={13} />}
            </span>
            <small>
              {theme.preferredMode === "dark" ? "Dark" : "Light"} base
            </small>
          </button>
        ))}
      </div>
      <section className="theme-builder">
        <h3>Custom color builder</h3>
        <p className="muted">
          Foreground and button text are adjusted for contrast. Changes preview
          immediately; save to keep them.
        </p>
        <label>
          Theme name
          <input
            value={draft.name}
            maxLength={60}
            onChange={(e) => setDraft({ ...draft, name: e.target.value })}
          />
        </label>
        <label>
          Base mode
          <select
            value={draft.preferredMode}
            onChange={(e) => {
              setDirty(true);
              setDraft({
                ...draft,
                preferredMode: e.target.value as "dark" | "light",
              });
            }}
          >
            <option value="dark">Dark</option>
            <option value="light">Light</option>
          </select>
        </label>
        <div className="color-fields">
          {(
            [
              ["primary", "Primary accent"],
              ["secondary", "Secondary accent"],
              ["canvas", "Canvas background"],
              ["surface", "Surface / card"],
              ["graphGlow", "Knowledge graph glow"],
            ] as const
          ).map(([key, label]) => (
            <label key={key}>
              {label}
              <div>
                <input
                  type="color"
                  aria-label={label + " color"}
                  value={
                    /^#[0-9a-f]{6}$/i.test(draft.colors[key])
                      ? draft.colors[key]
                      : "#000000"
                  }
                  onChange={(e) => change(key, e.target.value)}
                />
                <input
                  aria-label={label + " hex"}
                  value={draft.colors[key]}
                  maxLength={7}
                  onChange={(e) => change(key, e.target.value)}
                />
              </div>
            </label>
          ))}
        </div>
        <div className="theme-live-preview">
          <strong>A clear place to learn</strong>
          <p>Truth tables, notes, and ideas that connect.</p>
          <button type="button" className="button primary small">
            Readable button text
          </button>
        </div>
        <div className="panel-actions">
          <button
            className="button primary"
            disabled={busy || !draft.name.trim()}
            onClick={() => {
              setDirty(false);
              void run(() => appearance.save(draft));
            }}
          >
            Save custom theme
          </button>
          <button
            className="button secondary"
            disabled={busy}
            onClick={() => {
              setDirty(false);
              setDraft(blank);
              void run(() => appearance.apply("midnight-indigo", "dark"));
            }}
          >
            Reset to default
          </button>
          <button
            className="text-link"
            onClick={() => {
              setDirty(false);
              void appearance.preview(null);
            }}
          >
            Cancel preview
          </button>
        </div>
        {state.themes
          .filter((t) => t.id.startsWith("custom-"))
          .map((theme) => (
            <div className="saved-theme" key={theme.id}>
              <button
                className="text-link"
                onClick={() => {
                  setDirty(true);
                  setDraft(theme);
                }}
              >
                Edit {theme.name}
              </button>
              <button
                className="icon-button"
                aria-label={"Delete " + theme.name}
                disabled={busy}
                onClick={() => void run(() => appearance.remove(theme.id))}
              >
                <Trash2 size={14} />
              </button>
            </div>
          ))}
      </section>
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
