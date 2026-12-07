import {
  createContext,
  useContext,
  useEffect,
  useState,
  useCallback,
  useRef,
  type ReactNode,
} from "react";
import { featureApi, type Appearance, type Theme } from "../../lib/features";
import { nativeAvailable } from "../../lib/ipc";
type Tokens = {
  mode?: "dark" | "light";
  dark: Record<string, string>;
  light: Record<string, string>;
};
type ThemeContext = {
  state: Appearance | null;
  refresh: () => Promise<void>;
  apply: (id: string, mode?: "dark" | "light" | "system") => Promise<void>;
  save: (theme: Theme) => Promise<void>;
  remove: (id: string) => Promise<void>;
  school: (theme: Theme) => Promise<void>;
  preview: (theme: Theme | null) => Promise<void>;
};
const Context = createContext<ThemeContext | null>(null);
export function ThemeProvider({ children }: { children: ReactNode }) {
  const previewRequest = useRef(0);
  const [state, setState] = useState<Appearance | null>(null);
  const [draft, setDraft] = useState<Tokens | null>(null);
  const [systemDark, setSystemDark] = useState(
    () => window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true,
  );
  const refresh = useCallback(async () => {
    if (nativeAvailable) setState(await featureApi.appearance());
  }, []);
  useEffect(() => {
    const query = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!query) return;
    const change = () => setSystemDark(query.matches);
    query.addEventListener("change", change);
    return () => query.removeEventListener("change", change);
  }, []);
  useEffect(() => {
    if (!state) return;
    const mode =
      draft?.mode ??
      (state.mode === "system" ? (systemDark ? "dark" : "light") : state.mode);
    const tokens = draft ?? state;
    for (const [key, value] of Object.entries(tokens[mode])) {
      if (key.startsWith("--"))
        document.documentElement.style.setProperty(key, value);
    }
    document.documentElement.style.colorScheme = mode;
    document.documentElement.dataset.mode = mode;
    document.documentElement.dataset.theme = state.activeId;
  }, [state, draft, systemDark]);
  async function apply(id: string, mode = state?.mode ?? "dark") {
    ++previewRequest.current;
    setState(await featureApi.applyTheme(id, mode));
    setDraft(null);
  }
  async function save(theme: Theme) {
    ++previewRequest.current;
    setState(await featureApi.saveTheme(theme));
    setDraft(null);
  }
  async function remove(id: string) {
    setState(await featureApi.deleteTheme(id));
    setDraft(null);
  }
  async function school(theme: Theme) {
    setState(await featureApi.applySchool(theme));
    setDraft(null);
  }
  async function preview(theme: Theme | null) {
    const request = ++previewRequest.current;
    if (!theme) {
      setDraft(null);
      return;
    }
    const tokens = await featureApi.previewTheme(theme);
    if (request === previewRequest.current)
      setDraft({ ...tokens, mode: theme.preferredMode });
  }
  return (
    <Context.Provider
      value={{ state, refresh, apply, save, remove, school, preview }}
    >
      {children}
    </Context.Provider>
  );
}
export function useAppearance() {
  const context = useContext(Context);
  if (!context) throw new Error("ThemeProvider is required");
  return context;
}
