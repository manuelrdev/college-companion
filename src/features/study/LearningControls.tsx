import { usePlugins } from "../plugins/PluginsContext";
import { ArrowRight, Check } from "lucide-react";
import type { Phase } from "../../lib/study-contracts";
import type { AiStatus, Spend } from "../../lib/ai";
import { spendLabel } from "../../lib/ai";
export function LearningStepper({
  phase,
  busy,
  onChange,
}: {
  phase: Phase;
  busy: boolean;
  onChange: (p: Phase) => void;
}) {
  const phases = ["measure", "plan", "teach", "practice"] as const;
  return (
    <nav className="learning-stepper" aria-label="Learning phase">
      {phases.map((value, i) => (
        <button
          key={value}
          disabled={busy}
          aria-current={phase === value ? "step" : undefined}
          onClick={() => onChange(value)}
        >
          <span>{i + 1}</span>
          {value[0].toUpperCase() + value.slice(1)}
          {i < 3 && <ArrowRight size={13} />}
        </button>
      ))}
    </nav>
  );
}
export function StudyChips({
  busy,
  onChoose,
}: {
  busy: boolean;
  onChoose: (text: string, phase: Phase, past?: boolean) => void;
}) {
  const coding = usePlugins().status.plugins.codingQuestions;
  return (
    <div className="study-chips">
      {(
        [
          [
            "Quiz my weak spots",
            "Quiz me on weak spots supported by my answers in this conversation. If you do not have evidence yet, begin with a short diagnostic instead of assuming weaknesses.",
            "measure",
            false,
          ],
          [
            "Interleaved retrieval drill",
            "Run an interleaved retrieval drill: ask me one question at a time that mixes the current chapter with earlier chapters, without telling me which chapter each comes from. Ask for my answer and my confidence (low, medium, or high) before giving feedback. Prioritize anything I answered confidently but wrongly. Ask which chapters to include if you lack material.",
            "practice",
            true,
          ],
          [
            "Feynman self-explanation",
            "Help me do a Feynman self-explanation: ask me to explain the current concept in plain words, as if to someone new to it. Do not explain it first. Then point out gaps, vague words, or jumps in my explanation with why and how questions, and have me refine it until it is accurate. Ask which concept if none is selected.",
            "teach",
            false,
          ],
          [
            "Explain with a diagram",
            "Explain the topic I am studying using a clear Mermaid diagram, a small example, and one check question. Ask which topic if none is selected.",
            "teach",
            false,
          ],
          [
            "Connect an older chapter",
            "Connect the current topic to a prerequisite in the older chapter sources available to you. Cite those sources; ask which concept if you have insufficient context.",
            "teach",
            true,
          ],
          [
            "Modify / extend trajectory",
            "Modify and extend my learning trajectory here, in this same session: keep the milestones I've covered, add these missing areas: … and go deeper on: … Then show the full updated trajectory. If there is no trajectory yet, build one from a primer through core mechanics to mastery and edge cases, covering everything I want to learn.",
            "plan",
            false,
          ],
          [
            "Build a chapter study sheet",
            "Build a concise study sheet from the available chapter material, with key ideas, equations, examples, and a short practice section. Cite the sources and state any gaps.",
            "plan",
            false,
          ],
          ...(coding
            ? ([
                [
                  "Coding practice question",
                  "Give me one coding practice question on what I am studying: a short problem statement, starter code in a fenced block labeled with its language (JavaScript, Python, or Rust), and a separate fenced test block in the same language that prints PASS or FAIL for each case so I can run it locally. Do not show the solution until I have attempted it.",
                  "practice",
                  false,
                ],
              ] as const)
            : []),
        ] as const
      ).map(([label, text, phase, past]) => (
        <button
          key={label}
          disabled={busy}
          onClick={() => onChoose(text, phase, past)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
export function PlanStatus({
  status,
  spend,
  detail,
}: {
  status: AiStatus | null;
  spend: Spend | null;
  detail: string;
}) {
  const connection =
    status?.connections.find((c) => c.authMethod === "chatgpt") ??
    status?.connections.find((c) => c.authMethod === "copilot");
  if (!connection)
    return (
      <span>
        {spendLabel(spend)}
        <small>{detail}</small>
      </span>
    );
  return (
    <div className="plan-status">
      <span>
        <Check size={12} />
        {connection.authMethod === "chatgpt"
          ? "ChatGPT"
          : "GitHub Copilot"}{" "}
        plan · active
      </span>
      <small>{detail}</small>
      {spend && spend.operationCount > 0 && (
        <details>
          <summary>Usage history</summary>
          <p>
            {spendLabel(spend)} · {spend.inputTokens.toLocaleString()} input /{" "}
            {spend.outputTokens.toLocaleString()} output tokens
          </p>
          <p>
            Historical estimates are preserved. Separately billed API access
            remains disabled.
          </p>
        </details>
      )}
    </div>
  );
}

export type Confidence = "low" | "medium" | "high";
const confidenceLabels: [Confidence, string][] = [
  ["low", "Guessing"],
  ["medium", "Fairly sure"],
  ["high", "Certain"],
];
/**
 * Structured confidence for Measure and Practice answers, sent with the turn
 * so learners don't have to type it, and so confident errors can be caught.
 */
export function ConfidencePills({
  value,
  disabled,
  onChange,
}: {
  value: Confidence | null;
  disabled: boolean;
  onChange: (value: Confidence | null) => void;
}) {
  return (
    <div className="confidence-pills" role="group" aria-label="Your confidence">
      <span>How sure are you?</span>
      {confidenceLabels.map(([id, label]) => (
        <button
          key={id}
          type="button"
          disabled={disabled}
          aria-pressed={value === id}
          onClick={() => onChange(value === id ? null : id)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

/**
 * A single suggested next step beside the stepper: fix confident errors first,
 * otherwise move on once the current phase has had a couple of exchanges.
 */
export function PhaseTransition({
  phase,
  flagged,
  answered,
  busy,
  onReview,
  onPhase,
}: {
  phase: Phase;
  flagged: number;
  answered: number;
  busy: boolean;
  onReview?: () => void;
  onPhase: (p: Phase) => void;
}) {
  const next = transition(phase, flagged, answered, !!onReview);
  if (!next) return null;
  return (
    <button
      className="phase-transition"
      disabled={busy}
      title={next.hint}
      onClick={() => (next.phase ? onPhase(next.phase) : onReview?.())}
    >
      {next.label}
      <ArrowRight size={12} />
    </button>
  );
}
export function transition(
  phase: Phase,
  flagged: number,
  answered: number,
  canReview: boolean,
): { label: string; hint: string; phase?: Phase } | null {
  if (flagged > 0 && canReview && phase !== "teach")
    return {
      label: `Fix ${flagged} confident ${flagged === 1 ? "error" : "errors"}`,
      hint: "Answers you were sure of but got wrong are the most valuable to repair.",
    };
  if (answered < 2) return null;
  if (phase === "measure")
    return {
      label: "Move to Teach",
      hint: "The diagnostic has enough answers. Learn the shaky parts next.",
      phase: "teach",
    };
  if (phase === "plan")
    return { label: "Start teaching", hint: "Begin the plan.", phase: "teach" };
  if (phase === "teach")
    return {
      label: "Move to Practice",
      hint: "Try problems yourself before seeing answers.",
      phase: "practice",
    };
  if (canReview)
    return {
      label: "Review weak spots",
      hint: "Spaced review of saved ideas, confident errors first.",
    };
  return null;
}
