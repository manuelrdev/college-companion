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
import { listen } from "@tauri-apps/api/event";
type Tokens = {
  mode?: "dark" | "light";
  dark: Record<string, string>;
  light: Record<string, string>;
};
type ThemeContext = {
  state: Appearance | null;
  tokens: Record<string, string> | null;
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
    ++previewRequest.current;
    setDraft(null);
    if (nativeAvailable) setState(await featureApi.appearance());
  }, []);
  useEffect(() => {
    if (!nativeAvailable) return;
    const release = listen("library://changed", () => {
      void refresh().catch(() => {});
    }).catch(() => () => {});
    return () => {
      void release.then((dispose) => dispose());
    };
  }, [refresh]);
  useEffect(() => {
    const query = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!query) return;
    const change = () => setSystemDark(query.matches);
    query.addEventListener("change", change);
    return () => query.removeEventListener("change", change);
  }, []);
  const mode =
    draft?.mode ??
    (state?.mode === "system"
      ? systemDark
        ? "dark"
        : "light"
      : (state?.mode ?? "dark"));
  const activeTokens = (draft ?? state)?.[mode] ?? null;
  useEffect(() => {
    if (!state) return;
    for (const [key, value] of Object.entries(activeTokens ?? {})) {
      if (key.startsWith("--"))
        document.documentElement.style.setProperty(key, value);
    }
    document.documentElement.style.colorScheme = mode;
    document.documentElement.dataset.mode = mode;
    document.documentElement.dataset.theme = state.activeId;
    document.documentElement.dataset.sidebar =
      activeTokens?.["--sidebar-branded"] === "1" ? "brand" : "neutral";
  }, [state, activeTokens, mode]);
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
    ++previewRequest.current;
    setState(await featureApi.deleteTheme(id));
    setDraft(null);
  }
  async function school(theme: Theme) {
    ++previewRequest.current;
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
      value={{
        state,
        tokens: activeTokens,
        refresh,
        apply,
        save,
        remove,
        school,
        preview,
      }}
    >
      {children}
    </Context.Provider>
  );
}
export function useThemeTokens() {
  return useContext(Context)?.tokens ?? null;
}
export function useAppearance() {
  const context = useContext(Context);
  if (!context) throw new Error("ThemeProvider is required");
  return context;
}
