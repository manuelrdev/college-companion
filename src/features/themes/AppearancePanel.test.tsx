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
    primary: "#c20000",
    secondary: "#ffffff",
    canvas: "#ffffff",
    surface: "#fffafa",
    graphGlow: "#c20000",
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
  "--bg-sidebar": "#fffcfc",
  "--bg-surface": "#fffafa",
  "--bg-elevated": "#f4efef",
  "--accent-primary": "#b10000",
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
      },
    }),
  );
  api.saveTheme.mockResolvedValue({ ...initial, mode: "light" });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
it("applying school colors replaces the entire dark palette with light surfaces", async () => {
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
    expect((primary as HTMLInputElement).value).toBe("#c20000"),
  );
  const user = userEvent.setup();
  const canvas = screen.getByRole("textbox", { name: "Canvas background hex" });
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
        primary: "#c20000",
        surface: "#fefafa",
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
