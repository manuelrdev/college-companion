// @vitest-environment jsdom
import { describe, expect, it, vi, beforeEach } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
  isTauri: () => true,
  Channel: class {},
}));

import { CorePluginsPanel } from "../settings/CorePluginsPanel";
import { PluginsProvider } from "./PluginsContext";
import { RunnableCode } from "./RunnableCode";
import { pluginSettingsSchema } from "../../lib/plugins";
import { paint } from "./DrawingPad";

const status = (plugins: Record<string, boolean>, localCodeRuns = false) => ({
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

describe("Core plugins", () => {
  beforeEach(() => {
    cleanup();
    invoke.mockReset();
  });
  it("are all off by default and older settings parse", () => {
    expect(pluginSettingsSchema.parse({})).toEqual({
      codingQuestions: false,
      drawingPad: false,
      flashcards: false,
      richCodeBlocks: false,
      sessionNotes: false,
    });
  });
  it("lists five plugins and saves a toggle through Rust", async () => {
    invoke.mockImplementation(
      async (command: string, args?: { plugins?: Record<string, boolean> }) =>
        command === "plugins_save" ? status(args!.plugins!) : status({}),
    );
    render(
      <PluginsProvider>
        <CorePluginsPanel />
      </PluginsProvider>,
    );
    expect(await screen.findAllByText("Disabled")).toHaveLength(5);
    await userEvent.click(
      screen.getByRole("switch", { name: "Enable Session Notes" }),
    );
    expect(invoke).toHaveBeenCalledWith("plugins_save", {
      plugins: expect.objectContaining({
        sessionNotes: true,
        codingQuestions: false,
      }),
    });
    expect(await screen.findByText("Enabled")).toBeTruthy();
  });
  it("warns that local runs are not sandboxed and asks before allowing them", async () => {
    invoke.mockImplementation(async (command: string) =>
      command === "code_runs_set"
        ? status({ codingQuestions: true }, true)
        : status({ codingQuestions: true }),
    );
    render(
      <PluginsProvider>
        <CorePluginsPanel />
      </PluginsProvider>,
    );
    await screen.findByText("Enabled");
    await userEvent.click(
      screen.getByRole("button", { name: "Coding questions settings" }),
    );
    expect(screen.getByText(/not sandboxed/i)).toBeTruthy();
    await userEvent.click(
      screen.getByRole("switch", {
        name: "Allow running code on this computer",
      }),
    );
    expect(invoke).not.toHaveBeenCalledWith("code_runs_set", expect.anything());
    await userEvent.click(
      screen.getByRole("button", { name: "I understand, allow" }),
    );
    expect(invoke).toHaveBeenCalledWith("code_runs_set", { enabled: true });
  });
  it("runs a snippet only after confirming the exact code", async () => {
    invoke.mockImplementation(async (command: string) =>
      command === "code_run"
        ? {
            program: "python3",
            exitCode: 0,
            stdout: "PASS\n",
            stderr: "",
            timedOut: false,
            truncated: false,
          }
        : status({ codingQuestions: true }, true),
    );
    render(
      <PluginsProvider>
        <RunnableCode language="python" source="print('PASS')">
          <pre>print('PASS')</pre>
        </RunnableCode>
      </PluginsProvider>,
    );
    await userEvent.click(
      await screen.findByRole("button", { name: /Run locally/ }),
    );
    expect(invoke).not.toHaveBeenCalledWith("code_run", expect.anything());
    expect(screen.getByText(/not sandboxed/)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Run" }));
    expect(invoke).toHaveBeenCalledWith("code_run", {
      language: "python",
      source: "print('PASS')",
    });
    expect(await screen.findByText("PASS")).toBeTruthy();
  });
  it("hides the Run button unless both permissions are on", async () => {
    invoke.mockResolvedValue(status({ codingQuestions: true }, false));
    render(
      <PluginsProvider>
        <RunnableCode language="python" source="print(1)">
          <pre>print(1)</pre>
        </RunnableCode>
      </PluginsProvider>,
    );
    await screen.findByText("print(1)");
    expect(screen.queryByRole("button", { name: /Run locally/ })).toBeNull();
  });
  it("paints pen, highlighter, and eraser strokes", () => {
    const calls: string[] = [];
    const ctx = new Proxy({} as Record<string, unknown>, {
      get: (_, key) =>
        key in ({} as object)
          ? undefined
          : (...a: unknown[]) => calls.push(`${String(key)}:${a.length}`),
      set: (_, key, value) => (calls.push(`${String(key)}=${value}`), true),
    }) as unknown as CanvasRenderingContext2D;
    paint(ctx, [
      {
        tool: "pen",
        color: "#000",
        width: 3,
        points: [
          [1, 1],
          [5, 5],
        ],
      },
      { tool: "highlighter", color: "#ff0", width: 18, points: [[2, 2]] },
      {
        tool: "eraser",
        color: "#000",
        width: 26,
        points: [
          [3, 3],
          [4, 4],
        ],
      },
    ]);
    expect(calls).toContain("globalAlpha=0.35");
    expect(calls).toContain("globalCompositeOperation=destination-out");
    expect(calls.filter((c) => c.startsWith("stroke:"))).toHaveLength(3);
  });
});
