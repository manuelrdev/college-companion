// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { TrajectoryPanel, contextLabel, extendPrompt } from "./TrajectoryPanel";
import type { Trajectory } from "../../lib/ai";

afterEach(cleanup);
const id = (n: number) => `00000000-0000-4000-8000-00000000000${n}`;
const trajectory: Trajectory = {
  title: "Mechanics masterclass",
  updatedAt: "2026-12-17T00:00:00Z",
  milestones: [
    {
      id: id(1),
      title: "Kinematics",
      stage: "primer",
      focus: "",
      covered: true,
    },
    {
      id: id(2),
      title: "Momentum",
      stage: "core",
      focus: "p = mv",
      covered: false,
    },
    {
      id: id(3),
      title: "Collisions",
      stage: "mastery",
      focus: "",
      covered: false,
    },
  ],
};

describe("TrajectoryPanel", () => {
  it("shows progress by stage and toggles milestones", () => {
    const onToggle = vi.fn();
    const onExtend = vi.fn();
    render(
      <TrajectoryPanel
        trajectory={trajectory}
        busy={false}
        readOnly={false}
        onToggle={onToggle}
        onExtend={onExtend}
      />,
    );
    expect(screen.getByText(/1\/3 covered · Now: Momentum/)).toBeTruthy();
    expect(screen.getByText("Core mechanics")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Momentum"));
    expect(onToggle).toHaveBeenCalledWith(id(2), true);
    fireEvent.click(screen.getByText("Modify / Extend trajectory"));
    expect(onExtend).toHaveBeenCalled();
  });
  it("pre-fills an extension prompt that keeps covered milestones", () => {
    const text = extendPrompt(trajectory);
    expect(text).toContain("same session");
    expect(text).toContain("Keep what I've covered: Kinematics.");
    expect(text).toContain("Add these missing areas");
    expect(extendPrompt()).toContain("primer through core mechanics");
  });
  it("summarizes the context budget", () => {
    expect(
      contextLabel({
        budgetTokens: 20000,
        approxTokens: 14321,
        dagNodes: 5,
        sourceChunks: 1,
        recentTurns: 12,
        summarizedTurns: 40,
        trajectoryMilestones: 3,
      }),
    ).toBe(
      "12 recent turns · 40 summarized · 5 graph ideas · 1 source · ~14.3k/20k tokens",
    );
  });
});
