// @vitest-environment jsdom
import { describe, expect, it, vi, beforeEach } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  isTauri: () => true,
  Channel: class {},
  convertFileSrc: (s: string) => s,
}));

import MarkdownMessage from "../chat/MarkdownMessage";
import { PluginsProvider } from "./PluginsContext";

const reply =
  String.raw`Impulse is \(J = F\,\Delta t\) and
\[ \Delta p = m v_f - m v_i \]

` +
  "```tikz\n\\draw[->] (0,0) -- (2,0);\n\\node at (1,1) {F};\n```\n\n```python\nprint('PASS')\n```\n";

const on = (plugins: Record<string, boolean>, localCodeRuns = false) => ({
  plugins: {
    codingQuestions: false,
    drawingPad: false,
    flashcards: false,
    richCodeBlocks: false,
    sessionNotes: false,
    ...plugins,
  },
  localCodeRuns,
  tools: [{ language: "python", program: "python3", available: true }],
});

describe("chat rendering with plugins", () => {
  beforeEach(() => {
    cleanup();
    invoke.mockReset();
  });
  it("renders \\( \\) and \\[ \\] math with KaTeX", async () => {
    invoke.mockResolvedValue(on({}));
    const { container } = render(
      <PluginsProvider>
        <MarkdownMessage content={reply} onError={() => {}} />
      </PluginsProvider>,
    );
    await screen.findByText(/Impulse is/);
    expect(container.querySelectorAll(".katex").length).toBeGreaterThanOrEqual(
      2,
    );
    expect(container.querySelector(".katex-display")).toBeTruthy();
    expect(container.textContent).not.toContain("\\(");
  });
  it("draws tikz blocks with a source toggle only when the plugin is on", async () => {
    invoke.mockResolvedValue(on({ richCodeBlocks: true }));
    const { container } = render(
      <PluginsProvider>
        <MarkdownMessage content={reply} onError={() => {}} />
      </PluginsProvider>,
    );
    const toggle = await screen.findByRole("button", { name: /View source/ });
    expect(container.querySelector(".rich-block-canvas svg")).toBeTruthy();
    await userEvent.click(toggle);
    expect(container.querySelector(".rich-block pre")?.textContent).toContain(
      "\\draw",
    );
  });
  it("keeps tikz as a plain code block when the plugin is off", async () => {
    invoke.mockResolvedValue(on({}));
    const { container } = render(
      <PluginsProvider>
        <MarkdownMessage content={reply} onError={() => {}} />
      </PluginsProvider>,
    );
    await screen.findByText(/Impulse is/);
    expect(container.querySelector(".rich-block")).toBeNull();
    expect(screen.queryByRole("button", { name: /Run locally/ })).toBeNull();
  });
  it("offers Run locally on python blocks when local runs are allowed", async () => {
    invoke.mockResolvedValue(on({ codingQuestions: true }, true));
    render(
      <PluginsProvider>
        <MarkdownMessage content={reply} onError={() => {}} />
      </PluginsProvider>,
    );
    expect(
      await screen.findByRole("button", { name: /Run locally/ }),
    ).toBeTruthy();
  });
});
