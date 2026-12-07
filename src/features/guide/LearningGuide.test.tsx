// @vitest-environment jsdom
import { beforeAll, afterEach, expect, it, vi } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { LearningGuide } from "./LearningGuide";
beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute("open", "");
  };
  HTMLDialogElement.prototype.close = function () {
    this.removeAttribute("open");
  };
});
afterEach(cleanup);
it("switches learning workflows, filters topics, and opens the real feature action", async () => {
  const action = vi.fn();
  render(<LearningGuide onClose={vi.fn()} onAction={action} />);
  const user = userEvent.setup();
  await user.click(screen.getByRole("tab", { name: /Learn Anything/ }));
  const search = screen.getByRole("searchbox");
  await user.type(search, "portable");
  expect(screen.queryByText("Give each semester a home")).toBeNull();
  await user.click(screen.getByRole("button", { name: /export.*import/i }));
  expect(action).toHaveBeenCalledWith("portability");
});
