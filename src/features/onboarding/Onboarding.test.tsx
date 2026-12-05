// @vitest-environment jsdom
import {
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Onboarding } from "./Onboarding";
import { defaultProfile } from "../../lib/contracts";

const mocks = vi.hoisted(() => ({
  chooseRoot: vi.fn(),
  finishOnboarding: vi.fn(),
  openLibrary: vi.fn(),
}));
vi.mock("../../lib/ipc", () => ({
  nativeAvailable: true,
  api: mocks,
  errorMessage: (error: { message: string }) => error.message,
}));
const profile = {
  ...defaultProfile,
  name: "Test Learner",
  majorOrCourse: "Physics",
  schemaVersion: 1,
  id: "47bc893c-593f-441d-8620-e3c9495bea65",
  revisionId: "089d9bc7-30ca-4412-bc94-17038a530659",
  parentRevisionIds: [],
  createdAt: "2026-12-05T20:00:00Z",
  updatedAt: "2026-12-05T20:00:00Z",
  writerDeviceId: "a38433f9-4f62-4a14-97cb-88378af41b7d",
};
beforeAll(() => {
  window.HTMLElement.prototype.scrollIntoView = vi.fn();
});
beforeEach(() => {
  vi.resetAllMocks();
  localStorage.clear();
});
afterEach(cleanup);

async function reachFolder() {
  const user = userEvent.setup();
  await user.type(screen.getByLabelText("Your name"), "Test Learner");
  await user.type(screen.getByLabelText("Major or area of study"), "Physics");
  await user.click(screen.getByRole("button", { name: "Continue" }));
  await user.click(screen.getByRole("button", { name: "Continue" }));
  return user;
}

describe("native onboarding boundary", () => {
  it("preserves the form when the folder picker is canceled and never saves without a folder", async () => {
    mocks.chooseRoot.mockResolvedValue(null);
    render(<Onboarding onComplete={vi.fn()} warnings={[]} />);
    const user = await reachFolder();
    await user.click(
      screen.getByRole("button", { name: /Choose a library folder/ }),
    );
    expect(
      screen
        .getByRole("button", { name: "Create my library" })
        .hasAttribute("disabled"),
    ).toBe(true);
    expect(mocks.finishOnboarding).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Back" }));
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect((screen.getByLabelText("Your name") as HTMLInputElement).value).toBe(
      "Test Learner",
    );
  });

  it("opens an existing library without attempting to overwrite its profile", async () => {
    mocks.chooseRoot.mockResolvedValue({
      handle: "native-handle",
      displayPath: "/synthetic/library",
      existingProfile: profile,
    });
    const complete = vi.fn();
    const bootstrap = { profile, classes: [] };
    mocks.openLibrary.mockResolvedValue(bootstrap);
    render(<Onboarding onComplete={complete} warnings={[]} />);
    const user = await reachFolder();
    await user.click(
      screen.getByRole("button", { name: /Choose a library folder/ }),
    );
    await user.click(
      screen.getByRole("button", { name: "Open existing library" }),
    );
    expect(mocks.openLibrary).toHaveBeenCalledWith("native-handle");
    expect(mocks.finishOnboarding).not.toHaveBeenCalled();
    expect(complete).toHaveBeenCalledWith(bootstrap);
  });

  it("shows a native write error and keeps the selected folder available for retry", async () => {
    mocks.chooseRoot.mockResolvedValue({
      handle: "native-handle",
      displayPath: "/synthetic/library",
      existingProfile: null,
    });
    mocks.finishOnboarding.mockRejectedValue({
      message: "The selected folder is read-only.",
    });
    const complete = vi.fn();
    render(<Onboarding onComplete={complete} warnings={[]} />);
    const user = await reachFolder();
    await user.click(
      screen.getByRole("button", { name: /Choose a library folder/ }),
    );
    await user.click(screen.getByRole("button", { name: "Create my library" }));
    expect(screen.getByRole("alert").textContent).toContain("read-only");
    expect(screen.getByText("/synthetic/library")).toBeDefined();
    expect(complete).not.toHaveBeenCalled();
  });
});
