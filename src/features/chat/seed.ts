import type { SearchScope } from "../../lib/contracts";
import type { Phase } from "../../lib/study-contracts";

/** A message the app starts a new learning session with. */
export type ChatSeed = {
  id: string;
  text: string;
  scope: SearchScope;
  /** Defaults to Teach. */
  phase?: Phase;
  /** Ground the turn in this saved idea's own sources instead of a search. */
  propositionId?: string;
};

/** The opening message for repairing a missed or confidently wrong idea. */
export function fixInChatPrompt(fix: {
  title: string;
  body: string;
  attempt: string;
}) {
  const attempt = fix.attempt.trim();
  return [
    `Help me fix my understanding of "${fix.title}".`,
    `The correct idea I saved: ${fix.body.trim()}`,
    attempt
      ? `What I wrote when I tried to recall it: "${attempt}"`
      : "I could not recall it.",
    "Show me exactly where my thinking went wrong, explain the idea with an example, then ask me to explain it back in my own words.",
  ]
    .join("\n\n")
    .slice(0, 15_000);
}
