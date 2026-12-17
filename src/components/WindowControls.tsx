import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { nativeAvailable } from "../lib/ipc";
import { isWindows } from "../lib/platform";

/**
 * Minimize / maximize-restore / close for the frameless Windows window.
 * macOS keeps its native Overlay traffic lights, so this renders nothing there.
 */
export function WindowControls() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!isWindows || !nativeAvailable) return;
    const win = getCurrentWindow();
    let unlisten: (() => void) | undefined;
    const sync = () =>
      void win.isMaximized().then(setMaximized, () => undefined);
    sync();
    void win.onResized(sync).then((fn) => (unlisten = fn));
    return () => unlisten?.();
  }, []);
  if (!isWindows || !nativeAvailable) return null;
  const win = () => getCurrentWindow();
  return (
    <div className="window-controls" role="group" aria-label="Window">
      <button
        aria-label="Minimize"
        title="Minimize"
        onClick={() => void win().minimize()}
      >
        <svg viewBox="0 0 10 10" aria-hidden="true">
          <path d="M0 5h10" />
        </svg>
      </button>
      <button
        aria-label={maximized ? "Restore" : "Maximize"}
        title={maximized ? "Restore" : "Maximize"}
        onClick={() => void win().toggleMaximize()}
      >
        <svg viewBox="0 0 10 10" aria-hidden="true">
          {maximized ? (
            <path d="M2 0.5h7.5v7.5M0.5 2.5h7v7h-7z" />
          ) : (
            <path d="M0.5 0.5h9v9h-9z" />
          )}
        </svg>
      </button>
      <button
        className="close"
        aria-label="Close"
        title="Close"
        onClick={() => void win().close()}
      >
        <svg viewBox="0 0 10 10" aria-hidden="true">
          <path d="M0 0l10 10M10 0L0 10" />
        </svg>
      </button>
    </div>
  );
}
