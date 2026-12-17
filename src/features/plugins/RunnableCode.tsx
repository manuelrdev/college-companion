import { useState, type ReactNode } from "react";
import { LoaderCircle, Play, TriangleAlert } from "lucide-react";
import {
  pluginsApi,
  runnableLanguages,
  type RunResult,
} from "../../lib/plugins";
import { errorMessage } from "../../lib/ipc";
import { usePlugins } from "./PluginsContext";

/**
 * A highlighted code block with an optional Run button. Running needs the
 * Coding questions plugin, this computer's permission, and a confirmation of
 * the exact code every time.
 */
export function RunnableCode({
  language,
  source,
  children,
}: {
  language: string;
  source: string;
  children: ReactNode;
}) {
  const { status } = usePlugins();
  const [confirming, setConfirming] = useState(false);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<RunResult | null>(null);
  const [error, setError] = useState("");
  const kind = runnableLanguages[language.toLowerCase()];
  const tool = status.tools.find((t) => t.language === kind);
  const canRun =
    !!kind && status.plugins.codingQuestions && status.localCodeRuns;
  async function run() {
    setConfirming(false);
    setRunning(true);
    setError("");
    setResult(null);
    try {
      setResult(await pluginsApi.run(kind, source));
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setRunning(false);
    }
  }
  return (
    <div className="runnable-code">
      {children}
      {canRun && (
        <div className="run-bar">
          {confirming ? (
            <div
              className="run-confirm"
              role="alertdialog"
              aria-label="Confirm run"
            >
              <TriangleAlert size={14} />
              <span>
                Run this {kind} code with {tool?.program ?? "the local tool"} on
                your computer? It is not sandboxed and runs with your
                permissions.
              </span>
              <button
                className="button secondary small"
                onClick={() => setConfirming(false)}
              >
                Cancel
              </button>
              <button
                className="button primary small"
                onClick={() => void run()}
              >
                Run
              </button>
            </div>
          ) : (
            <button
              className="text-link"
              disabled={running || tool?.available === false}
              title={
                tool?.available === false
                  ? `${tool.program} is not installed on this computer`
                  : "Run locally after confirming"
              }
              onClick={() => setConfirming(true)}
            >
              {running ? (
                <LoaderCircle size={12} className="spin" />
              ) : (
                <Play size={12} />
              )}{" "}
              {running ? "Running…" : "Run locally"}
            </button>
          )}
        </div>
      )}
      {error && (
        <div className="run-output error" role="status">
          {error}
        </div>
      )}
      {result && (
        <div className="run-output" role="status" aria-label="Run output">
          <div className="run-meta">
            {result.program} ·{" "}
            {result.timedOut
              ? "stopped (time limit)"
              : `exit ${result.exitCode ?? "?"}`}
            {result.truncated && " · output truncated"}
          </div>
          {result.stdout && <pre>{result.stdout}</pre>}
          {result.stderr && <pre className="stderr">{result.stderr}</pre>}
          {!result.stdout && !result.stderr && <pre>(no output)</pre>}
        </div>
      )}
    </div>
  );
}
