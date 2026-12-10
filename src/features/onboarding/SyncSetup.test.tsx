// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Onboarding } from "./Onboarding";
const mocks = vi.hoisted(() => ({
  chooseRoot: vi.fn(),
  setupReceive: vi.fn(),
  finishOnboarding: vi.fn(),
}));
vi.mock("../../lib/ipc", () => ({
  nativeAvailable: true,
  api: mocks,
  errorMessage: (error: Error) => error.message,
}));
vi.mock("../../lib/transfer", () => ({ transferApi: mocks }));
beforeEach(() => {
  vi.resetAllMocks();
  localStorage.clear();
});
afterEach(cleanup);

async function startSetup(onComplete = vi.fn()) {
  render(<Onboarding onComplete={onComplete} warnings={[]} />);
  const user = userEvent.setup();
  await user.click(
    screen.getByRole("button", { name: /Sync from other computer/ }),
  );
  return user;
}
it("starts sync from the first page without asking for a new learner profile", async () => {
  const complete = vi.fn();
  const user = await startSetup(complete);
  expect(screen.queryByLabelText("Your name")).toBeNull();
  mocks.chooseRoot.mockResolvedValue({
    handle: "native-folder",
    displayPath: "C:\\Learning\\College Companion",
    existingProfile: null,
  });
  const bootstrap = { profile: { name: "Existing learner" }, warnings: [] };
  mocks.setupReceive.mockImplementation(async (_code, _handle, progress) => {
    progress({ stage: "downloading", received: 50, total: 100 });
    return bootstrap;
  });
  const code = "192.168.1.20:54321/123456";
  await user.type(
    screen.getByLabelText("Setup code from your other computer"),
    code,
  );
  await user.click(
    screen.getByRole("button", { name: /Choose a local library folder/ }),
  );
  await user.click(screen.getByRole("button", { name: "Sync my library" }));
  expect(mocks.setupReceive).toHaveBeenCalledWith(
    code,
    "native-folder",
    expect.any(Function),
  );
  expect(mocks.finishOnboarding).not.toHaveBeenCalled();
  expect(complete).toHaveBeenCalledWith(bootstrap);
  expect(localStorage.getItem("college-companion-onboarding-v1")).toBeNull();
});
it("preserves the destination and allows retry after a failed or expired code", async () => {
  const complete = vi.fn();
  const user = await startSetup(complete);
  mocks.chooseRoot.mockResolvedValue({
    handle: "native-folder",
    displayPath: "C:\\Learning",
    existingProfile: null,
  });
  mocks.setupReceive.mockRejectedValue(
    new Error("The code expired. Show a new code on your Mac."),
  );
  await user.type(
    screen.getByLabelText("Setup code from your other computer"),
    "192.168.1.20:54321/123456",
  );
  await user.click(
    screen.getByRole("button", { name: /Choose a local library folder/ }),
  );
  await user.click(screen.getByRole("button", { name: "Sync my library" }));
  expect(screen.getByRole("alert").textContent).toContain("code expired");
  expect(screen.getByText("C:\\Learning")).toBeDefined();
  expect(
    screen
      .getByRole("button", { name: "Sync my library" })
      .hasAttribute("disabled"),
  ).toBe(false);
  expect(complete).not.toHaveBeenCalled();
});
it("blocks setup into an existing library and keeps Back available after canceling the picker", async () => {
  const user = await startSetup();
  mocks.chooseRoot.mockResolvedValueOnce(null).mockResolvedValueOnce({
    handle: "existing",
    displayPath: "C:\\Existing",
    existingProfile: { name: "Keep me" },
  });
  await user.click(
    screen.getByRole("button", { name: /Choose a local library folder/ }),
  );
  expect(
    screen
      .getByRole("button", { name: "Sync my library" })
      .hasAttribute("disabled"),
  ).toBe(true);
  await user.click(
    screen.getByRole("button", { name: /Choose a local library folder/ }),
  );
  expect(screen.getByRole("alert").textContent).toContain(
    "already has a library",
  );
  expect(mocks.setupReceive).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "Back" }));
  expect(screen.getByLabelText("Your name")).toBeDefined();
});
