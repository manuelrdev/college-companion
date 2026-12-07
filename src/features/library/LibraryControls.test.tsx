// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import {
  MigrationPreview,
  SearchWorkspace,
  SemesterArchive,
  SemesterSwitcher,
} from "./LibraryControls";
import type { Bootstrap } from "../../lib/contracts";
const mocks = vi.hoisted(() => ({
  migrationPreview: vi.fn(),
  search: vi.fn(),
  chooseRoot: vi.fn(),
}));
vi.mock("../../lib/ipc", () => ({
  nativeAvailable: false,
  api: mocks,
  errorMessage: (e: { message: string }) => e.message,
}));
const id = "47bc893c-593f-441d-8620-e3c9495bea65";
const data: Bootstrap = {
  profile: null,
  rootPath: "/library",
  classes: [],
  activeClassId: null,
  warnings: [],
  appVersion: "0.5.0",
  libraryId: id,
  semesters: [
    {
      id,
      label: "Spring 2027",
      startDate: null,
      endDate: null,
      status: "active",
      revisionId: id,
      classCount: 1,
      displayPath: "/library/semesters/spring",
    },
  ],
  activeSemesterId: id,
  selfStudy: false,
  migrationRequired: false,
  workspacePath: "/library/semesters/spring/classes",
};
beforeEach(() => {
  vi.resetAllMocks();
  HTMLDialogElement.prototype.showModal = vi.fn(function (
    this: HTMLDialogElement,
  ) {
    this.setAttribute("open", "");
  });
  HTMLDialogElement.prototype.close = vi.fn(function (this: HTMLDialogElement) {
    this.removeAttribute("open");
  });
});
afterEach(cleanup);
it("requires a reviewed native migration before applying and keeps the modal after failure", async () => {
  mocks.migrationPreview.mockResolvedValue({
    token: id,
    classes: [
      {
        id,
        title: "Logic Circuits",
        sourcePath: "/original/logic",
        fileCount: 5,
        bytes: 200,
      },
    ],
    semesterLabel: "Spring 2027",
    totalBytes: 200,
    availableBytes: 100000000,
    resumable: false,
    destinationPath: "/library",
  });
  const migrate = vi
    .fn()
    .mockRejectedValue({ message: "A class changed after the preview." });
  render(<MigrationPreview onClose={vi.fn()} onMigrate={migrate} />);
  expect(migrate).not.toHaveBeenCalled();
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: /Review migration/ }));
  expect(await screen.findByText("Logic Circuits")).toBeDefined();
  expect(screen.getByText("/original/logic")).toBeDefined();
  await user.click(screen.getByRole("button", { name: /Copy & organize/ }));
  expect(migrate).toHaveBeenCalledWith(id);
  expect(await screen.findByRole("alert")).toHaveProperty(
    "textContent",
    expect.stringContaining("changed after"),
  );
});
it("searches the current semester by default and sends explicit broader scope to Rust", async () => {
  mocks.search.mockResolvedValue([
    {
      classId: id,
      classTitle: "Logic Circuits",
      semesterId: id,
      relativePath: "notes/gates.md",
      title: "gates.md",
      snippet: "AND truth table",
      sessionId: null,
    },
  ]);
  const open = vi.fn();
  render(<SearchWorkspace data={data} onOpen={open} onReveal={vi.fn()} />);
  const user = userEvent.setup();
  expect(
    screen.getByRole("button", { name: "This class" }).hasAttribute("disabled"),
  ).toBe(true);
  await user.type(
    screen.getByRole("textbox", { name: "Search library" }),
    "truth",
  );
  await waitFor(() =>
    expect(mocks.search).toHaveBeenLastCalledWith("truth", "semester", null),
  );
  await user.click(
    screen.getByRole("button", { name: "Include past semesters" }),
  );
  await waitFor(() =>
    expect(mocks.search).toHaveBeenLastCalledWith(
      "truth",
      "include-past",
      null,
    ),
  );
  await user.click(
    await screen.findByRole("button", { name: /Logic Circuits.*gates.md/s }),
  );
  expect(open).toHaveBeenCalledWith(
    expect.objectContaining({ relativePath: "notes/gates.md" }),
  );
});
it("does not show archived terms in the active switcher and exposes explicit archive editing", async () => {
  const archived = { ...data.semesters[0], status: "archived" as const };
  const state = { ...data, semesters: [archived], activeSemesterId: null };
  const status = vi.fn();
  const { unmount } = render(
    <SemesterSwitcher
      data={state}
      busy={false}
      onSelect={vi.fn()}
      onNew={vi.fn()}
    />,
  );
  expect(screen.queryByRole("option", { name: "Spring 2027" })).toBeNull();
  unmount();
  render(
    <SemesterArchive
      data={{ ...data, semesters: [archived] }}
      busy={false}
      onBrowse={vi.fn()}
      onStatus={status}
      onReveal={vi.fn()}
      onNew={vi.fn()}
    />,
  );
  await userEvent
    .setup()
    .click(screen.getByRole("button", { name: "Reopen for editing" }));
  expect(status).toHaveBeenCalledWith(id, "active", id);
});
