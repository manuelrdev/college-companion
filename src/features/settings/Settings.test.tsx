// @vitest-environment jsdom
import { beforeAll, beforeEach, afterEach, expect, it, vi } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Settings } from "./Settings";
const mocks = vi.hoisted(() => ({ check: vi.fn(), install: vi.fn() }));
vi.mock("../../lib/updates", () => ({ updateApi: mocks }));
vi.mock("../../lib/ipc", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../lib/ipc")>()),
  nativeAvailable: true,
}));
beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute("open", "");
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute("open");
  };
});
beforeEach(() => vi.resetAllMocks());
afterEach(cleanup);
const show = () =>
  render(
    <Settings
      version="0.3.0"
      onClose={vi.fn()}
      onModels={vi.fn()}
      onBusyChange={vi.fn()}
    />,
  );
it("checks only on request and displays the installed version when current", async () => {
  mocks.check.mockResolvedValue({
    currentVersion: "0.3.0",
    checkedAt: "2026-12-06T06:00:00Z",
    available: null,
  });
  show();
  expect(mocks.check).not.toHaveBeenCalled();
  expect(screen.getByText("Version 0.3.0")).toBeDefined();
  await userEvent
    .setup()
    .click(screen.getByRole("button", { name: "Check update" }));
  expect(await screen.findByText(/You’re up to date/)).toBeDefined();
  expect(mocks.install).not.toHaveBeenCalled();
});
it("requires a separate install click and allows retry after a download error", async () => {
  mocks.check.mockResolvedValue({
    currentVersion: "0.3.0",
    checkedAt: "2026-12-06T06:00:00Z",
    available: {
      version: "0.3.1",
      notes: "A useful fix",
      publishedAt: null,
      bytes: 1000,
    },
  });
  mocks.install.mockImplementation(async (_version, progress) => {
    progress({ stage: "downloading", downloaded: 500, total: 1000 });
    throw new Error("Download interrupted. Try again.");
  });
  show();
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Check update" }));
  expect(await screen.findByText("A useful fix")).toBeDefined();
  expect(mocks.install).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Update & restart" }));
  expect(await screen.findByRole("alert")).toHaveProperty(
    "textContent",
    "Download interrupted. Try again.",
  );
  expect(mocks.install).toHaveBeenCalledWith("0.3.1", expect.any(Function));
  expect(
    screen
      .getByRole("button", { name: "Check update" })
      .hasAttribute("disabled"),
  ).toBe(false);
});
it("shows GitHub errors without incorrectly claiming the app is up to date", async () => {
  mocks.check.mockRejectedValue(new Error("GitHub sign-in unavailable."));
  show();
  await userEvent
    .setup()
    .click(screen.getByRole("button", { name: "Check update" }));
  expect(await screen.findByRole("alert")).toHaveProperty(
    "textContent",
    "GitHub sign-in unavailable.",
  );
  expect(screen.queryByText(/You’re up to date/)).toBeNull();
  expect(mocks.install).not.toHaveBeenCalled();
});
