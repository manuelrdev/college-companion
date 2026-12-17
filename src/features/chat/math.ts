// One alternation; group numbers are fixed: 2 = fence marker, 3 = backticks.
const CODE = /((```|~~~)[^\n]*\n[\s\S]*?^\2[ \t]*$|(`+)[^`\n][\s\S]*?\3)/m;

function convert(text: string): string {
  return text
    .replace(
      /\\\[([\s\S]+?)\\\]/g,
      (_, body: string) => `$$\n${body.trim()}\n$$`,
    )
    .replace(/\\\(([\s\S]+?)\\\)/g, (_, body: string) => `$${body.trim()}$`);
}

/**
 * Rewrites `\( … \)` to `$…$` and `\[ … \]` to `$$…$$` so every model's
 * LaTeX renders with remark-math. Fenced code blocks and inline code spans
 * are left exactly as written.
 */
export function normalizeMath(markdown: string): string {
  let rest = markdown;
  let out = "";
  for (;;) {
    const match = CODE.exec(rest);
    if (!match) return out + convert(rest);
    out += convert(rest.slice(0, match.index)) + match[0];
    rest = rest.slice(match.index + match[0].length);
  }
}
