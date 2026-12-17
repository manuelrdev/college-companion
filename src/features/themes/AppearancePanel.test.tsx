// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useEffect } from "react";
import { AppearancePanel } from "./AppearancePanel";
import { ThemeProvider, useAppearance } from "./ThemeProvider";
import MarkdownMessage from "../chat/MarkdownMessage";
import type { Appearance, Theme } from "../../lib/features";

const api = vi.hoisted(() => ({
  appearance: vi.fn(),
  applyTheme: vi.fn(),
  saveTheme: vi.fn(),
  deleteTheme: vi.fn(),
  extractPalette: vi.fn(),
  applySchool: vi.fn(),
  previewTheme: vi.fn(),
}));
const mermaid = vi.hoisted(() => ({ initialize: vi.fn(), render: vi.fn() }));
const events = vi.hoisted(() => ({ listen: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => events);
vi.mock("mermaid", () => ({ default: mermaid }));
vi.mock("../../lib/features", () => ({ featureApi: api }));
vi.mock("../../lib/ipc", () => ({
  nativeAvailable: true,
  errorMessage: (e: Error) => e.message,
}));
const school: Theme = {
  id: "school",
  name: "School colors",
  preferredMode: "light",
  colors: {
    primary: "#cc0c2f",
    secondary: "#fcd116",
    canvas: "#ffffff",
    surface: "#ffffff",
    graphGlow: "#cc0c2f",
    sidebar: "#cc0c2f",
    action: "#fcd116",
  },
  sourceUrl: "https://www.example.edu/",
};
const dark = {
  "--bg-canvas": "#101319",
  "--bg-sidebar": "#15171d",
  "--bg-surface": "#181c25",
  "--bg-elevated": "#20232c",
  "--accent-primary": "#f58a8a",
};
const light = {
  "--bg-canvas": "#ffffff",
  "--bg-sidebar": "#cc0c2f",
  "--bg-surface": "#ffffff",
  "--bg-elevated": "#f4efef",
  "--accent-primary": "#b10000",
  "--action-bg": "#fcd116",
  "--sidebar-branded": "1",
};
const initial: Appearance = {
  activeId: "school",
  mode: "dark",
  school,
  themes: [school],
  dark,
  light,
};
function Harness({ race = false }: { race?: boolean }) {
  const appearance = useAppearance();
  useEffect(() => {
    void appearance.refresh();
  }, []);
  return race ? (
    <>
      <button
        onClick={() =>
          void appearance.preview({ ...school, preferredMode: "dark" })
        }
      >
        Old preview
      </button>
      <button onClick={() => void appearance.school(school)}>
        Apply school
      </button>
    </>
  ) : (
    <>
      <AppearancePanel />
      <MarkdownMessage
        content={"```mermaid\nflowchart LR\nA --> B\n```"}
        onError={vi.fn()}
      />
    </>
  );
}
beforeEach(() => {
  vi.resetAllMocks();
  events.listen.mockResolvedValue(vi.fn());
  mermaid.render.mockResolvedValue({
    svg: '<svg xmlns="http://www.w3.org/2000/svg"><text>Study</text></svg>',
  });
  document.documentElement.style.cssText = "";
  vi.stubGlobal(
    "matchMedia",
    vi.fn(() => ({
      matches: true,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  );
  api.appearance.mockResolvedValue(initial);
  api.extractPalette.mockResolvedValue(school);
  api.applySchool.mockResolvedValue({ ...initial, mode: "light" });
  api.previewTheme.mockImplementation((theme: Theme) =>
    Promise.resolve({
      dark,
      light: {
        ...light,
        "--bg-canvas": theme.colors.canvas,
        "--bg-surface": theme.colors.surface,
        "--bg-sidebar": theme.colors.sidebar ?? light["--bg-sidebar"],
        "--action-bg": theme.colors.action ?? light["--action-bg"],
      },
    }),
  );
  api.saveTheme.mockResolvedValue({ ...initial, mode: "light" });
});

it("applies an incoming library theme without reopening the app", async () => {
  render(
    <ThemeProvider>
      <Harness />
    </ThemeProvider>,
  );
  await waitFor(() =>
    expect(document.documentElement.dataset.mode).toBe("dark"),
  );
  api.appearance.mockResolvedValue({ ...initial, mode: "light" });
  const listener = events.listen.mock.calls.find(
    ([name]) => name === "library://changed",
  )?.[1];
  expect(listener).toBeDefined();
  await act(async () => {
    listener();
  });
  await waitFor(() =>
    expect(document.documentElement.dataset.mode).toBe("light"),
  );
  expect(document.documentElement.style.getPropertyValue("--bg-sidebar")).toBe(
    "#cc0c2f",
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
it("applying school colors keeps a white workspace with a crimson sidebar and gold actions", async () => {
  render(
    <ThemeProvider>
      <Harness />
    </ThemeProvider>,
  );
  await waitFor(() =>
    expect(document.documentElement.style.getPropertyValue("--bg-canvas")).toBe(
      dark["--bg-canvas"],
    ),
  );
  await userEvent
    .setup()
    .click(await screen.findByRole("button", { name: "Apply school colors" }));
  await waitFor(() =>
    expect(document.documentElement.dataset.mode).toBe("light"),
  );
  for (const [key, color] of Object.entries(light))
    expect(document.documentElement.style.getPropertyValue(key)).toBe(color);
  expect(document.documentElement.style.colorScheme).toBe("light");
  expect(document.documentElement.dataset.sidebar).toBe("brand");
  await waitFor(() =>
    expect(mermaid.initialize).toHaveBeenLastCalledWith(
      expect.objectContaining({
        securityLevel: "strict",
        themeVariables: expect.objectContaining({
          background: "#ffffff",
          primaryBorderColor: "#b10000",
        }),
      }),
    ),
  );
});
it("the custom builder starts from the active colors and a white canvas changes the base and saved palette", async () => {
  render(
    <ThemeProvider>
      <Harness />
    </ThemeProvider>,
  );
  const primary = await screen.findByRole("textbox", {
    name: "Primary accent hex",
  });
  await waitFor(() =>
    expect((primary as HTMLInputElement).value).toBe("#cc0c2f"),
  );
  const user = userEvent.setup();
  const canvas = screen.getByRole("textbox", {
    name: "Workspace background hex",
  });
  await user.clear(canvas);
  await user.type(canvas, "#ffffff");
  expect(
    (screen.getByRole("combobox", { name: "Base mode" }) as HTMLSelectElement)
      .value,
  ).toBe("light");
  await waitFor(() =>
    expect(document.documentElement.style.getPropertyValue("--bg-canvas")).toBe(
      "#ffffff",
    ),
  );
  expect(api.previewTheme).toHaveBeenLastCalledWith(
    expect.objectContaining({
      preferredMode: "light",
      colors: expect.objectContaining({
        canvas: "#ffffff",
        primary: "#cc0c2f",
        surface: "#fefafb",
      }),
    }),
  );
  await user.click(screen.getByRole("button", { name: "Save custom theme" }));
  await waitFor(() =>
    expect(api.saveTheme).toHaveBeenCalledWith(
      expect.objectContaining({
        preferredMode: "light",
        colors: expect.objectContaining({ canvas: "#ffffff" }),
      }),
    ),
  );
});
it("changing the button fill keeps the sidebar and canvas in their separate colors", async () => {
  api.appearance.mockResolvedValue({ ...initial, mode: "light" });
  render(
    <ThemeProvider>
      <Harness />
    </ThemeProvider>,
  );
  const action = await screen.findByRole("textbox", {
    name: "Buttons / selected navigation hex",
  });
  await waitFor(() =>
    expect((action as HTMLInputElement).value).toBe("#fcd116"),
  );
  const user = userEvent.setup();
  await user.clear(action);
  await user.type(action, "#ffcc26");
  await waitFor(() =>
    expect(api.previewTheme).toHaveBeenLastCalledWith(
      expect.objectContaining({
        colors: expect.objectContaining({
          sidebar: "#cc0c2f",
          canvas: "#ffffff",
          surface: "#ffffff",
          action: "#ffcc26",
        }),
      }),
    ),
  );
  // The preview repaints asynchronously; slow CI runners need to wait for it.
  await waitFor(() => {
    const style = document.documentElement.style;
    expect(style.getPropertyValue("--action-bg")).toBe("#ffcc26");
    expect(style.getPropertyValue("--bg-canvas")).toBe("#ffffff");
    expect(style.getPropertyValue("--bg-sidebar")).toBe("#cc0c2f");
  });
});
it("a slow old custom preview cannot repaint an applied school theme", async () => {
  let finish!: (value: { dark: typeof dark; light: typeof light }) => void;
  api.previewTheme.mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  );
  render(
    <ThemeProvider>
      <Harness race />
    </ThemeProvider>,
  );
  await waitFor(() =>
    expect(document.documentElement.dataset.mode).toBe("dark"),
  );
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Old preview" }));
  await user.click(screen.getByRole("button", { name: "Apply school" }));
  await waitFor(() =>
    expect(document.documentElement.dataset.mode).toBe("light"),
  );
  await act(async () => finish({ dark, light }));
  await waitFor(() =>
    expect(
      document.documentElement.style.getPropertyValue("--bg-sidebar"),
    ).toBe(light["--bg-sidebar"]),
  );
});
