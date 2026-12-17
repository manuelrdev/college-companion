import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react";
import { nativeAvailable } from "../../lib/ipc";
import {
  pluginsApi,
  type PluginSettings,
  type PluginStatus,
} from "../../lib/plugins";

const off: PluginStatus = {
  plugins: {
    codingQuestions: false,
    drawingPad: false,
    flashcards: false,
    richCodeBlocks: false,
    sessionNotes: false,
  },
  localCodeRuns: false,
  tools: [],
};
type Value = {
  status: PluginStatus;
  enabled: (id: keyof PluginSettings) => boolean;
  update: (status: PluginStatus) => void;
  refresh: () => Promise<void>;
};
const Context = createContext<Value>({
  status: off,
  enabled: () => false,
  update: () => undefined,
  refresh: async () => undefined,
});

export function PluginsProvider({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<PluginStatus>(off);
  const refresh = useCallback(async () => {
    if (!nativeAvailable) return;
    try {
      setStatus(await pluginsApi.status());
    } catch {
      // Without a library yet, every plugin stays off.
    }
  }, []);
  useEffect(() => {
    void refresh();
  }, [refresh]);
  return (
    <Context.Provider
      value={{
        status,
        enabled: (id) => status.plugins[id],
        update: setStatus,
        refresh,
      }}
    >
      {children}
    </Context.Provider>
  );
}
export const usePlugins = () => useContext(Context);
