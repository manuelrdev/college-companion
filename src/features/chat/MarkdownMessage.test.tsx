// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import MarkdownMessage, { safeSvg } from "./MarkdownMessage";
const diagram = vi.hoisted(() => ({
  initialize: vi.fn(),
  render: vi.fn().mockResolvedValue({
    svg: '<svg xmlns="http://www.w3.org/2000/svg"><style>@import url(https://example.com/track)</style><g><rect width="120" height="40"/><text>NAND</text></g><foreignObject><p>unsafe</p></foreignObject></svg>',
  }),
}));
vi.mock("mermaid", () => ({ default: diagram }));
vi.mock("../../lib/ai", () => ({ aiApi: { openLink: vi.fn() } }));
afterEach(cleanup);
it("renders math, truth tables, and highlighted code while discarding raw HTML", () => {
  const { container } = render(
    <MarkdownMessage
      onError={vi.fn()}
      content={
        'The result is $V=IR$.\n\n| A | B | Q |\n|---|---|---|\n| 1 | 1 | 0 |\n\n```python\ndef nand(a, b):\n    return not (a and b)\n```\n\n<script>alert(1)</script><img src="https://example.com/track" onerror="alert(2)">'
      }
    />,
  );
  expect(container.querySelector(".katex")).not.toBeNull();
  expect(container.querySelector("math")).not.toBeNull();
  expect(container.querySelectorAll("tbody tr")).toHaveLength(1);
  expect(container.querySelector(".hljs-keyword")).not.toBeNull();
  expect(container.querySelector("script,img")).toBeNull();
});
it("strips executable SVG, CSS imports, external resources, events and escaped CSS URLs", () => {
  const clean = safeSvg(
    '<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"><style>@import url(https://example.com)</style><script>alert(1)</script><foreignObject><p>bad</p></foreignObject><image href="https://example.com/pixel"/><use href="https://example.com/x.svg#y"/><rect fill="url(https://example.com/x)" onclick="alert(2)"/><path stroke="u\\72l(https://example.com/x)" d="M0 0L2 2"/><text>safe text</text></svg>',
  );
  expect(clean).toContain("safe text");
  expect(clean).not.toMatch(
    /onload|onclick|script|foreignObject|https:|<image|<use|<style|\\72/,
  );
  expect(safeSvg("x".repeat(250001))).toBe("");
});
it("renders diagrams using strict Mermaid settings and sanitizes the result", async () => {
  const { container } = render(
    <MarkdownMessage
      onError={vi.fn()}
      content={"```mermaid\nflowchart LR\n A --> B\n```"}
    />,
  );
  await waitFor(() =>
    expect(container.querySelector(".study-diagram svg")).not.toBeNull(),
  );
  expect(diagram.initialize).toHaveBeenCalledWith(
    expect.objectContaining({ securityLevel: "strict", maxEdges: 200 }),
  );
  expect(container.querySelector("style,foreignObject")).toBeNull();
  expect(container.textContent).toContain("NAND");
});
it("opens only a saved native citation when the reply uses its source label", async () => {
  const source = {
    id: "a",
    classId: "b",
    sourceId: null,
    relativePath: "notes/test.md",
    title: "Logic note",
    sourceHash: "0".repeat(64),
    page: null,
    startSeconds: null,
    endSeconds: null,
    excerpt: "NAND",
    label: "S1",
  };
  const open = vi.fn();
  render(
    <MarkdownMessage
      content="NAND is negated conjunction [S1]. Unknown [S2]."
      onError={vi.fn()}
      onSource={open}
      citations={[source]}
    />,
  );
  await userEvent.setup().click(screen.getByRole("button", { name: "S1" }));
  expect(open).toHaveBeenCalledWith(source);
  expect(screen.queryByRole("button", { name: "S2" })).toBeNull();
});
