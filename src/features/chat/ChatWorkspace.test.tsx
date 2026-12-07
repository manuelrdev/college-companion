// @vitest-environment jsdom
import { beforeEach, afterEach, it, expect, vi } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ChatWorkspace } from "./ChatWorkspace";
import {
  aiFixture,
  sessionFixture,
  zeroSpend,
  uuid,
} from "../../test-fixtures/ai";
import type { ChatEvent, SendInput, Session } from "../../lib/ai";
const mocks = vi.hoisted(() => ({
  sessions: vi.fn(),
  spend: vi.fn(),
  send: vi.fn(),
  cancel: vi.fn(),
  loadSession: vi.fn(),
  openLink: vi.fn(),
}));
vi.mock("../../lib/ai", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../lib/ai")>()),
  aiApi: mocks,
}));
const classroom = {
  id: uuid(6),
  title: "Physics",
  courseCode: "PHY 101",
  description: "",
  accent: "indigo" as const,
  displayPath: "/synthetic/class",
  chapterCount: 0,
  propositionCount: 0,
  chainCount: 0,
  sessionCount: 0,
  indexReady: true,
  semesterId: null,
  readOnly: false,
};
beforeEach(() => {
  vi.resetAllMocks();
  localStorage.clear();
  mocks.sessions.mockResolvedValue({ sessions: [], warnings: [] });
  mocks.spend.mockResolvedValue(zeroSpend);
});
afterEach(cleanup);
it("keeps an unsent prompt when native setup rejects the request", async () => {
  mocks.send.mockRejectedValue({
    code: "setup_required",
    message: "Reconnect your provider.",
  });
  render(
    <ChatWorkspace
      classroom={classroom}
      status={aiFixture(true)}
      onSetup={vi.fn()}
      onBusyChange={vi.fn()}
      onSaved={vi.fn()}
    />,
  );
  const user = userEvent.setup();
  const prompt = await screen.findByRole("textbox", {
    name: "Learning prompt",
  });
  await user.type(prompt, "Explain momentum");
  await user.click(screen.getByRole("button", { name: "Send message" }));
  expect((prompt as HTMLTextAreaElement).value).toBe("Explain momentum");
  expect(await screen.findByRole("alert")).toHaveProperty(
    "textContent",
    expect.stringContaining("Reconnect"),
  );
  expect(mocks.send).toHaveBeenCalledTimes(1);
});
it("streams an attributed response and stops without duplicating the learner turn", async () => {
  let finish: () => void = () => {};
  mocks.send.mockImplementation(
    (input: SendInput, onEvent: (event: ChatEvent) => void) =>
      new Promise<Session>((resolve) => {
        const session = sessionFixture(input.prompt);
        session.messages.forEach((m) => (m.requestId = input.requestId));
        onEvent({ type: "started", session: structuredClone(session) });
        onEvent({
          type: "delta",
          text: "Momentum is **mass times velocity**.",
        });
        session.messages[1].content = "Momentum is **mass times velocity**.";
        finish = () => {
          session.messages[1].status = "canceled";
          session.messages[1].error = "Generation stopped.";
          onEvent({
            type: "finished",
            session,
            spend: zeroSpend,
            warning: null,
          });
          resolve(session);
        };
      }),
  );
  mocks.cancel.mockImplementation(async () => finish());
  render(
    <ChatWorkspace
      classroom={classroom}
      status={aiFixture(true)}
      onSetup={vi.fn()}
      onBusyChange={vi.fn()}
      onSaved={vi.fn()}
    />,
  );
  const user = userEvent.setup();
  await user.type(
    await screen.findByRole("textbox", { name: "Learning prompt" }),
    "Explain momentum",
  );
  await user.click(screen.getByRole("button", { name: "Send message" }));
  expect(await screen.findByText("Strong · Gemini 4 Carbon")).toBeDefined();
  expect(await screen.findByText("mass times velocity")).toBeDefined();
  await user.click(screen.getByRole("button", { name: "Stop response" }));
  expect(await screen.findByText("Generation stopped.")).toBeDefined();
  expect(
    screen.getAllByText("Explain momentum", { selector: ".learner-message" }),
  ).toHaveLength(1);
  expect(mocks.cancel).toHaveBeenCalledTimes(1);
  expect(mocks.send).toHaveBeenCalledTimes(1);
});
