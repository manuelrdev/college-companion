// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StudyChips } from "./LearningControls";

describe("study chips", () => {
  it("offer interleaved retrieval and Feynman self-explanation", async () => {
    const onChoose = vi.fn();
    render(<StudyChips busy={false} onChoose={onChoose} />);
    await userEvent.click(
      screen.getByRole("button", { name: "Interleaved retrieval drill" }),
    );
    expect(onChoose).toHaveBeenLastCalledWith(
      expect.stringMatching(/mixes the current chapter with earlier chapters/),
      "practice",
      true,
    );
    await userEvent.click(
      screen.getByRole("button", { name: "Feynman self-explanation" }),
    );
    expect(onChoose).toHaveBeenLastCalledWith(
      expect.stringMatching(/Do not explain it first/),
      "teach",
      false,
    );
  });
});

import { ConfidencePills, transition } from "./LearningControls";

describe("confidence pills", () => {
  it("toggle a structured confidence instead of prose", async () => {
    const onChange = vi.fn();
    const { rerender } = render(
      <ConfidencePills value={null} disabled={false} onChange={onChange} />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Certain" }));
    expect(onChange).toHaveBeenLastCalledWith("high");
    rerender(
      <ConfidencePills value="high" disabled={false} onChange={onChange} />,
    );
    expect(
      screen
        .getByRole("button", { name: "Certain" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
    await userEvent.click(screen.getByRole("button", { name: "Certain" }));
    expect(onChange).toHaveBeenLastCalledWith(null);
  });
});

describe("phase transitions", () => {
  it("put confident errors first, then advance after two answers", () => {
    expect(transition("measure", 2, 0, true)?.label).toBe(
      "Fix 2 confident errors",
    );
    expect(transition("teach", 2, 0, true)).toBeNull();
    expect(transition("measure", 0, 1, true)).toBeNull();
    expect(transition("measure", 0, 2, true)).toMatchObject({ phase: "teach" });
    expect(transition("teach", 0, 3, true)).toMatchObject({
      phase: "practice",
    });
    expect(transition("practice", 0, 2, true)?.label).toBe("Review weak spots");
    expect(transition("practice", 0, 2, false)).toBeNull();
  });
});
