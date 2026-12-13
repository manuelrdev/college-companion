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
