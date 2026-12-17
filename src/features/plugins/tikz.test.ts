import { describe, expect, it } from "vitest";
import { parseTikz, renderTikz } from "./tikz";

describe("TikZ subset", () => {
  it("renders paths, circles, rectangles, and nodes", () => {
    const svg = renderTikz(String.raw`\begin{tikzpicture}
      \draw[->, thick] (0,0) -- (2,0); % x axis
      \draw[blue, dashed] (0,0) -- (1,1) -- (2,0) -- cycle;
      \fill[red] (1,1) circle (0.1);
      \draw (0,0) rectangle (2,1);
      \node at (1,-0.5) {$F = ma$};
    \end{tikzpicture}`);
    expect(svg).toContain('marker-end="url(#tikz-arrow)"');
    expect(svg).toContain('stroke="blue"');
    expect(svg).toContain("Z");
    expect(svg).toContain("<circle");
    expect(svg).toContain("<rect");
    expect(svg).toContain(">F = ma</text>");
    expect(svg).not.toContain("<script");
  });
  it("refuses anything outside the subset so the source is shown", () => {
    expect(() =>
      parseTikz(String.raw`\foreach \x in {1,2} {\draw (\x,0) -- (\x,1);}`),
    ).toThrow();
    expect(() =>
      parseTikz(String.raw`\draw (0,0) .. controls (1,1) .. (2,0);`),
    ).toThrow();
    expect(() => parseTikz("")).toThrow();
    expect(() =>
      parseTikz(String.raw`\node at (0,0) {<script>};`),
    ).not.toThrow();
    expect(renderTikz(String.raw`\node at (0,0) {<b>};`)).toContain(
      "&lt;b&gt;",
    );
  });
});
