import { describe, expect, it } from "vitest";
import { normalizeMath } from "./math";

describe("normalizeMath", () => {
  it("rewrites LaTeX delimiters to remark-math dollars", () => {
    expect(normalizeMath("Impulse \\(J = \\Delta p\\) holds.")).toBe(
      "Impulse $J = \\Delta p$ holds.",
    );
    expect(normalizeMath("So\n\\[ F = ma \\]\ndone")).toBe(
      "So\n$$\nF = ma\n$$\ndone",
    );
  });
  it("leaves fenced and inline code untouched", () => {
    const fenced = "```latex\n\\(x\\) and \\[y\\]\n```\nthen \\(z\\)";
    expect(normalizeMath(fenced)).toBe(
      "```latex\n\\(x\\) and \\[y\\]\n```\nthen $z$",
    );
    expect(normalizeMath("use `\\(a\\)` not \\(b\\)")).toBe(
      "use `\\(a\\)` not $b$",
    );
  });
  it("keeps existing dollar math and plain text", () => {
    expect(normalizeMath("Already $a^2$ and $$b$$.")).toBe(
      "Already $a^2$ and $$b$$.",
    );
    expect(normalizeMath("No math here.")).toBe("No math here.");
  });
});
