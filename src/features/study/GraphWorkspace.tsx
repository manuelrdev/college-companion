import { useEffect, useRef, useState } from "react";
import { GitBranch, Network, Plus, Save, ZoomIn, ZoomOut } from "lucide-react";
import { Modal } from "../../components/Modal";
import { studyApi } from "../../lib/study";
import { errorMessage } from "../../lib/ipc";
import type { ClassSummary } from "../../lib/contracts";
import type { Citation, Idea, Chain } from "../../lib/study-contracts";
import { useStudy } from "./useStudy";
import { CitationButtons } from "./SourceViewer";
export function GraphWorkspace({
  classroom,
  onSource,
  onSaved,
}: {
  classroom: ClassSummary;
  onSource: (c: Citation) => void;
  onSaved: () => void;
}) {
  const state = useStudy(classroom.id);
  const [positions, setPositions] = useState<Record<string, [number, number]>>(
    {},
  );
  const [zoom, setZoom] = useState(1);
  const [selected, setSelected] = useState<Idea | null>(null);
  const [selectedChain, setSelectedChain] = useState<Chain | null>(null);
  const [dialog, setDialog] = useState<"idea" | "chain" | null>(null);
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [steps, setSteps] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const drag = useRef<{
    id: string;
    x: number;
    y: number;
    start: [number, number];
  } | null>(null);
  useEffect(() => {
    setPositions(state.data.layout?.positions ?? {});
  }, [state.data.layout]);
  function point(id: string, index: number): [number, number] {
    return (
      positions[id] ?? [
        500 +
          Math.cos(
            (index * 2 * Math.PI) / Math.max(1, state.data.propositions.length),
          ) *
            230,
        330 +
          Math.sin(
            (index * 2 * Math.PI) / Math.max(1, state.data.propositions.length),
          ) *
            230,
      ]
    );
  }
  function createIdea(existing: Idea | null = null) {
    setSelected(existing);
    setTitle(existing?.title ?? "");
    setBody(existing?.body ?? "");
    setDialog("idea");
  }
  function createChain(existing: Chain | null = null) {
    setSelectedChain(existing);
    setTitle(existing?.title ?? "");
    setBody(existing?.explanation ?? "");
    setSteps(existing?.steps ?? []);
    setDialog("chain");
  }
  async function save() {
    setBusy(true);
    state.setError("");
    try {
      const data =
        dialog === "idea"
          ? await studyApi.idea(classroom.id, {
              id: selected?.id ?? null,
              expectedRevision: selected?.revisionId ?? null,
              title,
              body,
              citations: selected?.citations ?? [],
            })
          : await studyApi.chain(classroom.id, {
              id: selectedChain?.id ?? null,
              expectedRevision: selectedChain?.revisionId ?? null,
              title,
              explanation: body,
              steps,
              citations: selectedChain?.citations ?? [],
            });
      state.setData(data);
      setDialog(null);
      onSaved();
    } catch (e) {
      state.setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="knowledge-workspace">
      <div className="knowledge-heading">
        <div>
          <h2>
            <Network size={22} />
            Knowledge graph
          </h2>
          <p>
            {state.data.propositions.length} ideas · {state.data.chains.length}{" "}
            reasoning chains
          </p>
        </div>
        <div className="panel-actions">
          <button
            className="button secondary small"
            disabled={classroom.readOnly}
            onClick={() => createIdea()}
          >
            <Plus size={14} />
            Add idea
          </button>
          <button
            className="button primary small"
            disabled={classroom.readOnly || state.data.propositions.length < 2}
            onClick={() => createChain()}
          >
            <GitBranch size={14} />
            Link a chain
          </button>
        </div>
      </div>
      {state.error && (
        <p role="alert" className="notice error">
          {state.error}
        </p>
      )}
      <div className="knowledge-layout">
        <div className="knowledge-canvas">
          <div className="graph-zoom">
            <button
              className="icon-button"
              aria-label="Zoom graph out"
              onClick={() => setZoom((z) => Math.max(0.4, z - 0.15))}
            >
              <ZoomOut size={17} />
            </button>
            <button
              className="icon-button"
              aria-label="Zoom graph in"
              onClick={() => setZoom((z) => Math.min(2.5, z + 0.15))}
            >
              <ZoomIn size={17} />
            </button>
            <button className="text-link" onClick={() => setZoom(1)}>
              Reset view
            </button>
          </div>
          {!state.data.propositions.length ? (
            <div className="graph-real-empty">
              <Network size={52} />
              <h3>Give your ideas a place to connect.</h3>
              <p>
                Save an idea from a study reply, or add one here. Then connect
                ideas into a reasoning chain.
              </p>
            </div>
          ) : (
            <svg
              role="group"
              aria-label="Local ideas and reasoning chains"
              viewBox={"0 0 " + 1000 / zoom + " " + 700 / zoom}
            >
              <defs>
                <marker
                  id="chain-arrow"
                  viewBox="0 0 10 10"
                  refX="28"
                  refY="5"
                  markerWidth="7"
                  markerHeight="7"
                  orient="auto-start-reverse"
                >
                  <path
                    d="M 0 0 L 10 5 L 0 10 z"
                    fill="var(--accent-secondary)"
                  />
                </marker>
              </defs>
              {state.data.chains.flatMap((chain) =>
                chain.steps.slice(1).map((id, i) => {
                  const a = state.data.propositions.findIndex(
                    (n) => n.id === chain.steps[i],
                  );
                  const b = state.data.propositions.findIndex(
                    (n) => n.id === id,
                  );
                  if (a < 0 || b < 0) return null;
                  const from = point(chain.steps[i], a);
                  const to = point(id, b);
                  return (
                    <line
                      key={chain.id + ":" + i}
                      x1={from[0]}
                      y1={from[1]}
                      x2={to[0]}
                      y2={to[1]}
                      className={
                        selectedChain?.id === chain.id ? "selected-chain" : ""
                      }
                      markerEnd="url(#chain-arrow)"
                    />
                  );
                }),
              )}
              {state.data.propositions.map((idea, i) => {
                const [x, y] = point(idea.id, i);
                return (
                  <g
                    key={idea.id}
                    transform={"translate(" + x + "," + y + ")"}
                    role="button"
                    tabIndex={0}
                    aria-label={"Inspect idea " + idea.title}
                    onClick={() => {
                      setSelected(idea);
                      setSelectedChain(null);
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        setSelected(idea);
                        setSelectedChain(null);
                      }
                    }}
                    onPointerDown={(e) => {
                      if (classroom.readOnly) return;
                      e.currentTarget.setPointerCapture(e.pointerId);
                      drag.current = {
                        id: idea.id,
                        x: e.clientX,
                        y: e.clientY,
                        start: [x, y],
                      };
                    }}
                    onPointerMove={(e) => {
                      if (drag.current?.id !== idea.id) return;
                      const rect =
                        e.currentTarget.ownerSVGElement?.getBoundingClientRect();
                      if (!rect) return;
                      const d = drag.current;
                      setPositions((p) => ({
                        ...p,
                        [idea.id]: [
                          d.start[0] +
                            ((e.clientX - d.x) * 1000) / rect.width / zoom,
                          d.start[1] +
                            ((e.clientY - d.y) * 700) / rect.height / zoom,
                        ],
                      }));
                    }}
                    onPointerUp={() => {
                      if (!drag.current) return;
                      drag.current = null;
                      void studyApi
                        .layout(classroom.id, positions)
                        .catch((e) => state.setError(errorMessage(e)));
                    }}
                  >
                    <circle
                      r={selected?.id === idea.id ? 22 : 17}
                      className="idea-glow"
                    />
                    <circle r={8} />
                    <text y={35} textAnchor="middle">
                      {idea.title.length > 32
                        ? idea.title.slice(0, 30) + "…"
                        : idea.title}
                    </text>
                  </g>
                );
              })}
            </svg>
          )}
        </div>
        <aside className="idea-inspector">
          {selected ? (
            <>
              <span className="section-kicker">PROPOSITION</span>
              <h3>{selected.title}</h3>
              <p className="idea-body">{selected.body}</p>
              <CitationButtons
                citations={selected.citations}
                onOpen={onSource}
              />
              <button
                className="button secondary small"
                disabled={classroom.readOnly}
                onClick={() => createIdea(selected)}
              >
                Edit idea
              </button>
            </>
          ) : selectedChain ? (
            <>
              <span className="section-kicker">REASONING CHAIN</span>
              <h3>{selectedChain.title}</h3>
              <ol>
                {selectedChain.steps.map((id, i) => (
                  <li key={id + ":" + i}>
                    {state.data.propositions.find((n) => n.id === id)?.title ??
                      "Unavailable idea"}
                  </li>
                ))}
              </ol>
              <p>{selectedChain.explanation}</p>
              <CitationButtons
                citations={selectedChain.citations}
                onOpen={onSource}
              />
              <button
                className="button secondary small"
                disabled={classroom.readOnly}
                onClick={() => createChain(selectedChain)}
              >
                Edit chain
              </button>
            </>
          ) : (
            <>
              <h3>Inspect a connection</h3>
              <p>
                Select an idea to read its proposition and sources. Drag nodes
                to arrange your graph.
              </p>
            </>
          )}
          <h4>Reasoning chains</h4>
          {state.data.chains.map((chain) => (
            <button
              className="chain-list-item"
              key={chain.id}
              onClick={() => {
                setSelected(null);
                setSelectedChain(chain);
              }}
            >
              <GitBranch size={14} />
              {chain.title}
            </button>
          ))}
        </aside>
      </div>
      {dialog && (
        <Modal
          title={
            dialog === "idea"
              ? "An idea worth keeping"
              : "Connect a reasoning chain"
          }
          onClose={() => setDialog(null)}
          busy={busy}
          wide
        >
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void save();
            }}
          >
            <fieldset disabled={busy}>
              <label>
                Title
                <input
                  required
                  autoFocus
                  value={title}
                  maxLength={200}
                  onChange={(e) => setTitle(e.target.value)}
                />
              </label>
              <label>
                {dialog === "idea" ? "Proposition" : "Explain the reasoning"}
                <textarea
                  required
                  value={body}
                  maxLength={16000}
                  rows={6}
                  onChange={(e) => setBody(e.target.value)}
                />
              </label>
              {dialog === "chain" && (
                <>
                  <p className="muted">
                    Choose ideas in reasoning order. Click a selected idea to
                    remove it.
                  </p>
                  <div className="chain-step-picker">
                    {state.data.propositions.map((idea) => (
                      <button
                        type="button"
                        key={idea.id}
                        aria-pressed={steps.includes(idea.id)}
                        onClick={() =>
                          setSteps((p) =>
                            p.includes(idea.id)
                              ? p.filter((id) => id !== idea.id)
                              : [...p, idea.id],
                          )
                        }
                      >
                        {steps.includes(idea.id)
                          ? steps.indexOf(idea.id) + 1 + ". "
                          : ""}
                        {idea.title}
                      </button>
                    ))}
                  </div>
                </>
              )}
            </fieldset>
            {state.error && (
              <p role="alert" className="notice error">
                {state.error}
              </p>
            )}
            <div className="modal-actions">
              <button
                type="button"
                className="button ghost"
                disabled={busy}
                onClick={() => setDialog(null)}
              >
                Cancel
              </button>
              <button
                className="button primary"
                disabled={busy || (dialog === "chain" && steps.length < 2)}
              >
                <Save size={14} />
                Save {dialog}
              </button>
            </div>
          </form>
        </Modal>
      )}
    </div>
  );
}
