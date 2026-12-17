import { PluginsProvider } from "./features/plugins/PluginsContext";
import { StrictMode, Component, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import App from "./app/App";
import { ThemeProvider } from "./features/themes/ThemeProvider";
import "./styles/app.css";
import { isWindows } from "./lib/platform";
document.documentElement.dataset.platform = isWindows ? "windows" : "macos";

class ErrorBoundary extends Component<
  { children: ReactNode },
  { failed: boolean }
> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    return this.state.failed ? (
      <div className="boot-screen">
        <h1>Let’s reopen your workspace.</h1>
        <p>
          The interface could not finish loading. Your saved files are
          preserved.
        </p>
        <button className="button primary" onClick={() => location.reload()}>
          Reload workspace
        </button>
      </div>
    ) : (
      this.props.children
    );
  }
}
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ErrorBoundary>
      <ThemeProvider>
        <PluginsProvider>
          <App />
        </PluginsProvider>
      </ThemeProvider>
    </ErrorBoundary>
  </StrictMode>,
);
