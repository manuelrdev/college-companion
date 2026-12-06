// @vitest-environment jsdom
import { beforeAll, beforeEach, afterEach, it, expect, vi } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ProviderHub } from "./ProviderHub";
import { aiFixture, uuid } from "../../test-fixtures/ai";
const mocks = vi.hoisted(() => ({
  status: vi.fn(),
  connect: vi.fn(),
  saveModels: vi.fn(),
  refreshConnection: vi.fn(),
  disconnect: vi.fn(),
  reloadCatalog: vi.fn(),
  manage: vi.fn(),
}));
vi.mock("../../lib/ai", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../lib/ai")>()),
  aiApi: mocks,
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
it("requires four model assignments and submits their provider bindings", async () => {
  const initial = aiFixture();
  const saved = aiFixture(true);
  mocks.saveModels.mockResolvedValue(saved);
  const close = vi.fn();
  render(<ProviderHub initial={initial} onChange={vi.fn()} onClose={close} />);
  const user = userEvent.setup();
  const save = screen.getByRole("button", { name: "Save models" });
  expect(save.hasAttribute("disabled")).toBe(true);
  for (const [tier, model] of [
    ["Strong", "carbon"],
    ["Cheap", "hydrogen"],
    ["Vision", "neon"],
    ["Coding", "neon"],
  ])
    await user.selectOptions(
      screen.getByLabelText(`${tier} model`),
      `${uuid(1)}|gemini:gemini-4-${model}`,
    );
  await user.selectOptions(
    screen.getByLabelText("Coding reasoning effort"),
    "high",
  );
  expect(save.hasAttribute("disabled")).toBe(false);
  await user.click(save);
  expect(mocks.saveModels).toHaveBeenCalledWith(
    {
      ...saved.models,
      coding: { ...saved.models.coding, reasoningEffort: "high" },
    },
    uuid(2),
  );
  expect(close).toHaveBeenCalled();
});
it("uses Google Gemini instead of Grok and opens model setup after connecting", async () => {
  const initial = aiFixture();
  initial.connections = [];
  mocks.connect.mockResolvedValue(aiFixture());
  render(
    <ProviderHub initial={initial} onChange={vi.fn()} onClose={vi.fn()} />,
  );
  const user = userEvent.setup();
  expect(
    screen.getByText("Google Gemini", { selector: ".subscription-row strong" }),
  ).toBeDefined();
  expect(screen.queryByText("Grok")).toBeNull();
  await user.click(screen.getByRole("button", { name: /Add provider/ }));
  await user.type(
    screen.getByRole("textbox", { name: "Search providers" }),
    "google",
  );
  await user.click(screen.getByRole("button", { name: "Add Google Gemini" }));
  await user.selectOptions(screen.getByLabelText("Provider"), "gemini");
  await user.type(screen.getByLabelText("API key"), "fixture-test-key");
  await user.click(
    screen.getByRole("button", { name: /Connect & check models/ }),
  );
  expect(mocks.connect).toHaveBeenCalledWith("gemini", "", "fixture-test-key");
  expect(await screen.findByLabelText("Strong model")).toBeDefined();
  expect(
    screen
      .getByRole("button", { name: "Save models" })
      .hasAttribute("disabled"),
  ).toBe(true);
});
it("searches providers and closes the list on Escape without dismissing settings", async () => {
  render(
    <ProviderHub initial={aiFixture()} onChange={vi.fn()} onClose={vi.fn()} />,
  );
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: /^Providers/ }));
  await user.click(screen.getByRole("button", { name: /Add provider/ }));
  await user.type(
    screen.getByRole("textbox", { name: "Search providers" }),
    "unknown provider",
  );
  expect(screen.getByText(/No providers match/)).toBeDefined();
  await user.keyboard("{Escape}");
  expect(
    screen.queryByRole("textbox", { name: "Search providers" }),
  ).toBeNull();
  expect(
    screen.getByRole("heading", { name: "Models & providers" }),
  ).toBeDefined();
});
