// @vitest-environment jsdom
import { describe, expect, it, vi, beforeEach, afterEach } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

const id = (n: number) => `00000000-0000-4000-8000-00000000000${n}`;
const idea = (n: number, title: string) => ({
  schemaVersion: 1,
  id: id(n),
  revisionId: id(9),
  parentRevisionIds: [],
  writerDeviceId: id(8),
  createdAt: "2026-12-01T00:00:00Z",
  updatedAt: "2026-12-01T00:00:00Z",
  title,
  body: "b",
  citations: [],
});
const api = vi.hoisted(() => ({
  status: vi.fn(),
  idea: vi.fn(),
  chain: vi.fn(),
}));
vi.mock("../../lib/study", () => ({ studyApi: api }));
import { ExtractionStrip } from "./ExtractionStrip";
import { fixInChatPrompt } from "./seed";

afterEach(cleanup);
beforeEach(() => {
  api.status
    .mockReset()
    .mockResolvedValue({ propositions: [idea(1, "Force")] });
  api.idea
    .mockReset()
    .mockResolvedValueOnce({
      propositions: [idea(1, "Force"), idea(2, "Impulse")],
    })
    .mockResolvedValueOnce({
      propositions: [idea(1, "Force"), idea(2, "Impulse"), idea(3, "Momentum")],
    });
  api.chain.mockReset().mockResolvedValue({});
});

describe("extracted concepts", () => {
  const value = {
    concepts: [
      { title: "Impulse", body: "J = Δp.", citations: [] },
      { title: "Momentum", body: "p = mv.", citations: [] },
    ],
    links: [
      {
        title: "Force to momentum",
        explanation: "Why.",
        steps: [
          { kind: "existing" as const, id: id(1) },
          { kind: "new" as const, index: 0 },
          { kind: "new" as const, index: 1 },
        ],
      },
    ],
  };
  it("save selected ideas, then link them with the new ids", async () => {
    const onDone = vi.fn();
    render(<ExtractionStrip classId={id(6)} value={value} onDone={onDone} />);
    await userEvent.click(
      screen.getByRole("button", { name: /Save selected/ }),
    );
    expect(api.idea).toHaveBeenCalledTimes(2);
    expect(api.chain).toHaveBeenCalledWith(
      id(6),
      expect.objectContaining({ steps: [id(1), id(2), id(3)] }),
    );
    expect(onDone).toHaveBeenCalledWith(true);
  });
  it("skip a link whose new idea was unchecked", async () => {
    render(<ExtractionStrip classId={id(6)} value={value} onDone={vi.fn()} />);
    await userEvent.click(screen.getAllByRole("checkbox")[1]);
    expect(
      (screen.getAllByRole("checkbox")[2] as HTMLInputElement).disabled,
    ).toBe(true);
    await userEvent.click(
      screen.getByRole("button", { name: /Save selected/ }),
    );
    expect(api.idea).toHaveBeenCalledTimes(1);
    expect(api.chain).not.toHaveBeenCalled();
  });
});

describe("fix in chat", () => {
  it("carries the saved idea and the wrong attempt", () => {
    const text = fixInChatPrompt({
      title: "Impulse",
      body: "J = Δp",
      attempt: "It is energy",
    });
    expect(text).toMatch(/Impulse/);
    expect(text).toMatch(/J = Δp/);
    expect(text).toMatch(/"It is energy"/);
    expect(fixInChatPrompt({ title: "A", body: "B", attempt: " " })).toMatch(
      /could not recall/,
    );
  });
});
