import { useState, type ReactNode } from "react";
import {
  Code2,
  FlaskConical,
  Layers,
  NotebookPen,
  PenTool,
  Settings2,
  TriangleAlert,
} from "lucide-react";
import { usePlugins } from "../plugins/PluginsContext";
import { pluginsApi, type PluginId } from "../../lib/plugins";
import { errorMessage } from "../../lib/ipc";

const plugins: {
  id: PluginId;
  title: string;
  icon: ReactNode;
  description: string;
}[] = [
  {
    id: "codingQuestions",
    title: "Coding questions",
    icon: <Code2 size={17} />,
    description:
      "Coding practice questions with syntax-highlighted code, plus optional Run buttons that test JavaScript, Python, or Rust snippets with tools installed on this computer.",
  },
  {
    id: "drawingPad",
    title: "Drawing Pad",
    icon: <PenTool size={17} />,
    description:
      "Draw or annotate over a question with pen, highlighter, and eraser, then attach the drawing to your answer. Drawings go to your Vision model.",
  },
  {
    id: "flashcards",
    title: "Flashcards (FSRS-6)",
    icon: <Layers size={17} />,
    description:
      "Generate atomic fact-recall cards from your Knowledge graph and schedule them with FSRS-6 in the Review queue. Generation uses your configured Cheap model.",
  },
  {
    id: "richCodeBlocks",
    title: "Rich code blocks",
    icon: <FlaskConical size={17} />,
    description:
      "Render smiles (chemical structures), abc (music notation), and tikz (technical diagrams) blocks locally, with a toggle to view the source.",
  },
  {
    id: "sessionNotes",
    title: "Session Notes",
    icon: <NotebookPen size={17} />,
    description:
      "A Markdown notes panel beside each learning session, saved in the class folder so it syncs and exports with the class.",
  },
];

function Toggle({
  label,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <button
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className={`plugin-switch ${checked ? "on" : ""}`}
      disabled={disabled}
      onClick={() => onChange(!checked)}
    >
      <span />
    </button>
  );
}

export function CorePluginsPanel() {
  const { status, update } = usePlugins();
  const [open, setOpen] = useState<PluginId | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [confirmRuns, setConfirmRuns] = useState(false);
  async function act(work: () => ReturnType<typeof pluginsApi.status>) {
    setBusy(true);
    setError("");
    try {
      update(await work());
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  const settingsFor = (id: PluginId): ReactNode => {
    switch (id) {
      case "codingQuestions":
        return (
          <>
            <p>
              Tools found on this computer:{" "}
              {status.tools
                .map((t) => `${t.program} ${t.available ? "✓" : "(not found)"}`)
                .join(" · ") || "checking…"}
            </p>
            <div className="plugin-warning" role="note">
              <TriangleAlert size={15} />
              <div>
                <strong>Local runs are not sandboxed.</strong> Code runs with
                your own user permissions and can read or change your files.
                Each run asks you to confirm the exact code first, stops after
                10 seconds, and is allowed only on this computer.
              </div>
            </div>
            <label className="plugin-option">
              <Toggle
                label="Allow running code on this computer"
                checked={status.localCodeRuns}
                disabled={busy || !status.plugins.codingQuestions}
                onChange={(value) =>
                  value
                    ? setConfirmRuns(true)
                    : void act(() => pluginsApi.setCodeRuns(false))
                }
              />
              Allow running code on this computer
            </label>
            {confirmRuns && (
              <div className="plugin-confirm">
                <span>
                  Allow College Companion to run code snippets you confirm,
                  unsandboxed, with your permissions on this computer?
                </span>
                <button
                  className="button secondary small"
                  onClick={() => setConfirmRuns(false)}
                >
                  Cancel
                </button>
                <button
                  className="button primary small"
                  disabled={busy}
                  onClick={() => {
                    setConfirmRuns(false);
                    void act(() => pluginsApi.setCodeRuns(true));
                  }}
                >
                  I understand, allow
                </button>
              </div>
            )}
          </>
        );
      case "drawingPad":
        return (
          <p>
            Open it from the pencil button in the chat composer. Attached
            drawings are stored with the class like other images and are sent
            only to the model you chose for Vision.
          </p>
        );
      case "flashcards":
        return (
          <p>
            Use “Generate flashcards” in the Review queue. Each card you keep
            becomes an idea linked to the ideas it came from, so it appears in
            the Knowledge graph and is scheduled with FSRS-6. Generation is one
            call to your Cheap model under your existing plan; nothing is
            imported from or sent to other flashcard apps.
          </p>
        );
      case "richCodeBlocks":
        return (
          <p>
            Fenced blocks labeled <code>smiles</code>, <code>abc</code>, or{" "}
            <code>tikz</code> render as pictures inside the app. TikZ supports
            common <code>\draw</code>, <code>\fill</code>, and{" "}
            <code>\node</code> commands; anything else shows its source.
          </p>
        );
      case "sessionNotes":
        return (
          <p>
            Notes are saved next to each session in the class folder
            (sessions/notes). If two computers edit the same notes before
            syncing, the newer save is refused instead of overwriting.
          </p>
        );
    }
  };
  return (
    <section className="core-plugins" aria-labelledby="core-plugins-title">
      <span className="section-kicker" id="core-plugins-title">
        CORE PLUGINS
      </span>
      {error && (
        <p className="notice error" role="alert">
          {error}
        </p>
      )}
      <ul>
        {plugins.map((plugin) => {
          const on = status.plugins[plugin.id];
          return (
            <li key={plugin.id} className={on ? "enabled" : ""}>
              <div className="plugin-row">
                <span className="plugin-icon">{plugin.icon}</span>
                <div className="plugin-text">
                  <div>
                    <strong>{plugin.title}</strong>
                    <span className={`plugin-status ${on ? "on" : ""}`}>
                      {on ? "Enabled" : "Disabled"}
                    </span>
                  </div>
                  <p>{plugin.description}</p>
                </div>
                <button
                  className="icon-button"
                  aria-label={`${plugin.title} settings`}
                  aria-expanded={open === plugin.id}
                  onClick={() =>
                    setOpen((o) => (o === plugin.id ? null : plugin.id))
                  }
                >
                  <Settings2 size={15} />
                </button>
                <Toggle
                  label={`Enable ${plugin.title}`}
                  checked={on}
                  disabled={busy}
                  onChange={(value) =>
                    void act(() =>
                      pluginsApi.save({
                        ...status.plugins,
                        [plugin.id]: value,
                      }),
                    )
                  }
                />
              </div>
              {open === plugin.id && (
                <div className="plugin-settings">{settingsFor(plugin.id)}</div>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
