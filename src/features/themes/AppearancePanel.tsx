import { useEffect, useState } from "react";
import { Check, Palette, RefreshCw, Trash2 } from "lucide-react";
import { useAppearance } from "./ThemeProvider";
import { featureApi, type Appearance, type Theme } from "../../lib/features";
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
    sidebar: "#15171d",
    action: "#b4a1dc",
  },
};
function mixHex(color: string, target: number, amount: number) {
  return (
    "#" +
    [1, 3, 5]
      .map((i) =>
        Math.round(
          parseInt(color.slice(i, i + 2), 16) * (1 - amount) + target * amount,
        )
          .toString(16)
          .padStart(2, "0"),
      )
      .join("")
  );
}
function canvasMode(color: string): "light" | "dark" {
  const linear = [1, 3, 5].map((i) => {
    const c = parseInt(color.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return linear[0] * 0.2126 + linear[1] * 0.7152 + linear[2] * 0.0722 >= 0.35
    ? "light"
    : "dark";
}
function withBase(theme: Theme, mode: "light" | "dark"): Theme {
  if (theme.preferredMode === mode) return theme;
  const primary = /^#[0-9a-f]{6}$/i.test(theme.colors.primary)
    ? theme.colors.primary
    : blank.colors.primary;
  return {
    ...theme,
    preferredMode: mode,
    colors: {
      ...theme.colors,
      canvas: mode === "light" ? "#ffffff" : mixHex(primary, 6, 0.94),
      surface:
        mode === "light"
          ? mixHex(primary, 255, 0.98)
          : mixHex(primary, 18, 0.93),
    },
  };
}
function editableTheme(state: Appearance): Theme {
  const selected = state.themes.find((t) => t.id === state.activeId) ?? blank;
  const mode =
    state.mode === "system"
      ? window.matchMedia?.("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light"
      : state.mode;
  return {
    ...selected,
    id: selected.id.startsWith("custom-") ? selected.id : "custom-new",
    name: selected.id.startsWith("custom-")
      ? selected.name
      : (selected.name + " custom").slice(0, 60),
    preferredMode: mode,
    colors: {
      ...selected.colors,
      canvas: state[mode]["--bg-canvas"],
      surface: state[mode]["--bg-surface"],
      sidebar: selected.colors.sidebar ?? state[mode]["--bg-sidebar"],
      action:
        selected.colors.action ??
        state[mode]["--action-bg"] ??
        selected.colors.primary,
    },
  };
}
export function Swatches({ theme }: { theme: Theme }) {
  return (
    <span className="theme-swatches">
      {Object.values(theme.colors)
        .filter((color): color is string => typeof color === "string")
        .map((color, i) => (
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
      <p className="muted">
        School colors style the whole app: pages, sidebar, panels, forms, and
        dialogs. The primary school color fills the sidebar, the second brand
        color highlights buttons and selected navigation, and the workspace
        stays white.
      </p>
      {current && (
        <label className="check-row school-theme-toggle">
          <input
            type="checkbox"
            checked={appearance.state?.activeId === current.id}
            disabled={busy}
            onChange={(e) => {
              setBusy(true);
              void appearance
                .apply(
                  e.target.checked ? current.id : "midnight-indigo",
                  e.target.checked ? current.preferredMode : "dark",
                )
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
  const [draft, setDraft] = useState<Theme>(() =>
    appearance.state ? editableTheme(appearance.state) : blank,
  );
  const [dirty, setDirty] = useState(false);
  const [url, setUrl] = useState(appearance.state?.school?.sourceUrl ?? "");
  const [urlEdited, setUrlEdited] = useState(false);
  useEffect(() => {
    if (!urlEdited && appearance.state?.school?.sourceUrl)
      setUrl(appearance.state.school.sourceUrl);
  }, [appearance.state, urlEdited]);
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
    if (!dirty && appearance.state) setDraft(editableTheme(appearance.state));
  }, [appearance.state, dirty]);
  useEffect(() => {
    if (!dirty) return;
    const timer = setTimeout(() => {
      if (
        !Object.values(draft.colors).every(
          (value) => value == null || /^#[0-9a-f]{6}$/i.test(value),
        )
      )
        return;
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
    const base =
      key === "canvas" && /^#[0-9a-f]{6}$/i.test(value)
        ? withBase(draft, canvasMode(value))
        : draft;
    setDraft({ ...base, colors: { ...base.colors, [key]: value } });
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
            onClick={() => {
              setDirty(false);
              void run(() => appearance.apply(state.activeId, mode));
            }}
          >
            {mode[0].toUpperCase() + mode.slice(1)}
          </button>
        ))}
      </div>
      <SchoolThemeCard
        url={url}
        onUrlChange={(value) => {
          setUrlEdited(true);
          setUrl(value);
        }}
        onApplied={() => {
          setDirty(false);
          void appearance.preview(null);
        }}
      />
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
          Set the sidebar, workspace, and action colors independently. Colors
          preview across the app; save to keep your changes.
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
              setDraft(withBase(draft, e.target.value as "dark" | "light"));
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
              ["canvas", "Workspace background"],
              ["surface", "Surface / card"],
              ["sidebar", "Sidebar background"],
              ["action", "Buttons / selected navigation"],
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
                    /^#[0-9a-f]{6}$/i.test(draft.colors[key] ?? "")
                      ? (draft.colors[key] ?? "#000000")
                      : "#000000"
                  }
                  onChange={(e) => change(key, e.target.value)}
                />
                <input
                  aria-label={label + " hex"}
                  value={draft.colors[key] ?? ""}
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
