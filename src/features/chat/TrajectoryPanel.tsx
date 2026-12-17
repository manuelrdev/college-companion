import { useState } from "react";
import { ChevronDown, ChevronRight, Route, Pencil } from "lucide-react";
import type { ContextStats, MasteryTier, Trajectory } from "../../lib/ai";

export const stageLabels: Record<MasteryTier, string> = {
  primer: "Primer",
  core: "Core mechanics",
  mastery: "Mastery & edge cases",
};

/** The pre-filled prompt for Modify / Extend trajectory. */
export function extendPrompt(trajectory?: Trajectory): string {
  if (!trajectory)
    return "Plan a learning trajectory for everything I want to master in this session, from a primer through core mechanics to mastery and edge cases. Topics: ";
  const covered = trajectory.milestones.filter((m) => m.covered);
  return [
    `Modify and extend my learning trajectory "${trajectory.title}" here, in this same session.`,
    covered.length
      ? `Keep what I've covered: ${covered.map((m) => m.title).join("; ")}.`
      : "Keep the milestones that still fit.",
    "Add these missing areas: ",
    "Go deeper on: ",
    "Then show the full updated trajectory.",
  ].join("\n");
}

export function TrajectoryPanel({
  trajectory,
  busy,
  readOnly,
  onToggle,
  onExtend,
}: {
  trajectory: Trajectory;
  busy: boolean;
  readOnly: boolean;
  onToggle: (milestoneId: string, covered: boolean) => void;
  onExtend: () => void;
}) {
  const [open, setOpen] = useState(true);
  const covered = trajectory.milestones.filter((m) => m.covered).length;
  const current = trajectory.milestones.find((m) => !m.covered);
  const total = trajectory.milestones.length;
  return (
    <section className="trajectory-panel" aria-label="Learning trajectory">
      <header>
        <button
          className="trajectory-toggle"
          aria-expanded={open}
          onClick={() => setOpen((v) => !v)}
        >
          {open ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
          <Route size={13} />
          <strong>{trajectory.title}</strong>
          <span>
            {covered}/{total} covered
            {current ? ` · Now: ${current.title}` : " · Complete"}
          </span>
        </button>
        <div
          className="trajectory-progress"
          role="progressbar"
          aria-label="Trajectory progress"
          aria-valuemin={0}
          aria-valuemax={total}
          aria-valuenow={covered}
        >
          <span style={{ width: `${total ? (covered / total) * 100 : 0}%` }} />
        </div>
        {!readOnly && (
          <button
            className="button secondary small"
            disabled={busy}
            onClick={onExtend}
          >
            <Pencil size={12} />
            Modify / Extend trajectory
          </button>
        )}
      </header>
      {open && (
        <div className="trajectory-stages">
          {(["primer", "core", "mastery"] as const).map((stage) => {
            const items = trajectory.milestones.filter(
              (m) => m.stage === stage,
            );
            if (!items.length) return null;
            return (
              <div key={stage} className={`trajectory-stage ${stage}`}>
                <h4>{stageLabels[stage]}</h4>
                <ul>
                  {items.map((m) => (
                    <li
                      key={m.id}
                      className={`${m.covered ? "covered" : ""} ${m.id === current?.id ? "current" : ""}`}
                    >
                      <label title={m.focus || undefined}>
                        <input
                          type="checkbox"
                          checked={m.covered}
                          disabled={busy || readOnly}
                          onChange={(e) => onToggle(m.id, e.target.checked)}
                        />
                        <span>{m.title}</span>
                      </label>
                    </li>
                  ))}
                </ul>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}

/** One line showing what the segregated context window held for a reply. */
export function contextLabel(stats: ContextStats): string {
  const parts = [
    `${stats.recentTurns} recent ${stats.recentTurns === 1 ? "turn" : "turns"}`,
  ];
  if (stats.summarizedTurns) parts.push(`${stats.summarizedTurns} summarized`);
  if (stats.dagNodes)
    parts.push(
      `${stats.dagNodes} graph ${stats.dagNodes === 1 ? "idea" : "ideas"}`,
    );
  if (stats.sourceChunks)
    parts.push(
      `${stats.sourceChunks} ${stats.sourceChunks === 1 ? "source" : "sources"}`,
    );
  const k = (n: number) => `${Math.round(n / 100) / 10}k`;
  parts.push(`~${k(stats.approxTokens)}/${k(stats.budgetTokens)} tokens`);
  return parts.join(" · ");
}

export function ContextBudget({ stats }: { stats: ContextStats }) {
  return (
    <span
      className="context-budget"
      title="What this reply saw: the pinned learning state, related ideas from your knowledge graph with their prerequisites, source excerpts, a summary of older turns, and recent turns verbatim, all within a fixed budget."
    >
      Context: {contextLabel(stats)}
    </span>
  );
}
