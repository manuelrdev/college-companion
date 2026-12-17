/**
 * A small, local TikZ subset renderer: \draw, \fill, \filldraw with straight
 * paths (--), cycle, circle, rectangle, and \node at (x,y) {text}. It produces
 * plain SVG markup (no scripts, no fonts fetched). Anything outside the subset
 * throws, so the caller shows the source instead.
 */
type Point = [number, number];
type Shape =
  | { kind: "path"; points: Point[]; closed: boolean; style: Style }
  | { kind: "circle"; center: Point; r: number; style: Style }
  | { kind: "rect"; a: Point; b: Point; style: Style }
  | { kind: "text"; at: Point; text: string; color: string };
type Style = {
  stroke: string | null;
  fill: string | null;
  width: number;
  dashed: boolean;
  arrow: "none" | "end" | "start" | "both";
};

const COLORS = new Set([
  "black",
  "white",
  "red",
  "green",
  "blue",
  "cyan",
  "magenta",
  "yellow",
  "gray",
  "grey",
  "orange",
  "purple",
  "brown",
  "teal",
  "violet",
  "pink",
  "lime",
  "olive",
  "darkgray",
  "lightgray",
]);
const SCALE = 40;
const NUMBER = String.raw`-?\d*\.?\d+`;
const POINT = new RegExp(
  String.raw`\(\s*(${NUMBER})\s*,\s*(${NUMBER})\s*\)`,
  "y",
);

function style(options: string, command: string): Style {
  const parts = options
    .split(",")
    .map((p) => p.trim().toLowerCase())
    .filter(Boolean);
  const color = parts.find((p) => COLORS.has(p.replace(/!.*/, ""))) ?? null;
  const fillOpt = parts.find((p) => p.startsWith("fill="))?.slice(5) ?? null;
  const drawOpt = parts.find((p) => p.startsWith("draw="))?.slice(5) ?? null;
  const safe = (c: string | null) =>
    c && COLORS.has(c) ? (c === "grey" ? "gray" : c) : null;
  const filling = command === "fill" || command === "filldraw";
  return {
    stroke:
      command === "fill"
        ? null
        : (safe(drawOpt) ?? safe(color) ?? "currentColor"),
    fill: filling
      ? (safe(fillOpt) ?? safe(color) ?? "currentColor")
      : safe(fillOpt),
    width: parts.includes("ultra thick")
      ? 3
      : parts.includes("very thick")
        ? 2.2
        : parts.includes("thick")
          ? 1.6
          : parts.includes("thin")
            ? 0.6
            : 1,
    dashed: parts.includes("dashed") || parts.includes("dotted"),
    arrow: parts.includes("<->")
      ? "both"
      : parts.includes("->")
        ? "end"
        : parts.includes("<-")
          ? "start"
          : "none",
  };
}

function parseStatement(statement: string, shapes: Shape[]) {
  const head = /^\\(draw|fill|filldraw|node)\s*(?:\[([^\]]*)\])?\s*/.exec(
    statement,
  );
  if (!head)
    throw new Error(`Unsupported TikZ command: ${statement.slice(0, 40)}`);
  const [, command, options = ""] = head;
  let rest = statement.slice(head[0].length);
  if (command === "node") {
    const m = new RegExp(
      String.raw`^at\s*\(\s*(${NUMBER})\s*,\s*(${NUMBER})\s*\)\s*\{([^{}]*)\}$`,
    ).exec(rest);
    if (!m)
      throw new Error("Unsupported \\node form; use \\node at (x,y) {text};");
    const color =
      options
        .split(",")
        .map((s) => s.trim())
        .find((c) => COLORS.has(c)) ?? "currentColor";
    shapes.push({ kind: "text", at: [+m[1], +m[2]], text: m[3].trim(), color });
    return;
  }
  const s = style(options, command);
  const points: Point[] = [];
  let closed = false;
  const read = (): Point => {
    POINT.lastIndex = 0;
    const m = POINT.exec(rest);
    if (!m)
      throw new Error(`Expected a coordinate (x,y) near: ${rest.slice(0, 30)}`);
    rest = rest.slice(m[0].length).trim();
    return [+m[1], +m[2]];
  };
  points.push(read());
  while (rest.length) {
    if (rest.startsWith("--")) {
      rest = rest.slice(2).trim();
      if (rest.startsWith("cycle")) {
        closed = true;
        rest = rest.slice(5).trim();
      } else points.push(read());
    } else if (rest.startsWith("circle")) {
      rest = rest.slice(6).trim();
      const r = new RegExp(String.raw`^\(\s*(${NUMBER})(?:cm)?\s*\)`).exec(
        rest,
      );
      if (!r) throw new Error("Expected circle (radius).");
      rest = rest.slice(r[0].length).trim();
      shapes.push({
        kind: "circle",
        center: points[points.length - 1],
        r: +r[1],
        style: s,
      });
      return;
    } else if (rest.startsWith("rectangle")) {
      rest = rest.slice(9).trim();
      shapes.push({
        kind: "rect",
        a: points[points.length - 1],
        b: read(),
        style: s,
      });
      return;
    } else
      throw new Error(
        `Unsupported TikZ path element near: ${rest.slice(0, 30)}`,
      );
  }
  if (points.length < 2) throw new Error("A path needs at least two points.");
  shapes.push({ kind: "path", points, closed, style: s });
}

export function parseTikz(source: string): Shape[] {
  const body = source
    .replace(/%.*$/gm, "")
    .replace(/\\begin\{tikzpicture\}(\[[^\]]*\])?|\\end\{tikzpicture\}/g, "")
    .trim();
  const statements = body
    .split(";")
    .map((s) => s.replace(/\s+/g, " ").trim())
    .filter(Boolean);
  if (!statements.length) throw new Error("This TikZ block is empty.");
  if (statements.length > 400)
    throw new Error("This TikZ picture is too large.");
  const shapes: Shape[] = [];
  for (const statement of statements) parseStatement(statement, shapes);
  return shapes;
}

const escape = (text: string) =>
  text.replace(
    /[&<>"]/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!,
  );

export function renderTikz(source: string): string {
  const shapes = parseTikz(source);
  const xs: number[] = [];
  const ys: number[] = [];
  for (const s of shapes) {
    if (s.kind === "path")
      s.points.forEach(([x, y]) => (xs.push(x), ys.push(y)));
    if (s.kind === "circle")
      (xs.push(s.center[0] - s.r, s.center[0] + s.r),
        ys.push(s.center[1] - s.r, s.center[1] + s.r));
    if (s.kind === "rect") (xs.push(s.a[0], s.b[0]), ys.push(s.a[1], s.b[1]));
    if (s.kind === "text")
      (xs.push(s.at[0] - 0.8, s.at[0] + 0.8),
        ys.push(s.at[1] - 0.3, s.at[1] + 0.3));
  }
  const pad = 0.5;
  const [minX, maxX, minY, maxY] = [
    Math.min(...xs) - pad,
    Math.max(...xs) + pad,
    Math.min(...ys) - pad,
    Math.max(...ys) + pad,
  ];
  const X = (x: number) => ((x - minX) * SCALE).toFixed(1);
  const Y = (y: number) => ((maxY - y) * SCALE).toFixed(1);
  const attrs = (s: Style) =>
    `stroke="${s.stroke ?? "none"}" fill="${s.fill ?? "none"}" stroke-width="${s.width}"` +
    (s.dashed ? ' stroke-dasharray="5 4"' : "") +
    (s.arrow === "end" || s.arrow === "both"
      ? ' marker-end="url(#tikz-arrow)"'
      : "") +
    (s.arrow === "start" || s.arrow === "both"
      ? ' marker-start="url(#tikz-arrow-start)"'
      : "");
  const parts = shapes.map((s) => {
    switch (s.kind) {
      case "path": {
        const d =
          s.points
            .map(([x, y], i) => `${i ? "L" : "M"}${X(x)} ${Y(y)}`)
            .join(" ") + (s.closed ? " Z" : "");
        return `<path d="${d}" ${attrs(s.style)}/>`;
      }
      case "circle":
        return `<circle cx="${X(s.center[0])}" cy="${Y(s.center[1])}" r="${(s.r * SCALE).toFixed(1)}" ${attrs(s.style)}/>`;
      case "rect": {
        const [x1, x2] = [Math.min(s.a[0], s.b[0]), Math.max(s.a[0], s.b[0])];
        const [y1, y2] = [Math.min(s.a[1], s.b[1]), Math.max(s.a[1], s.b[1])];
        return `<rect x="${X(x1)}" y="${Y(y2)}" width="${((x2 - x1) * SCALE).toFixed(1)}" height="${((y2 - y1) * SCALE).toFixed(1)}" ${attrs(s.style)}/>`;
      }
      case "text":
        return `<text x="${X(s.at[0])}" y="${Y(s.at[1])}" fill="${s.color}" font-size="13" text-anchor="middle" dominant-baseline="middle">${escape(s.text.replace(/\$/g, ""))}</text>`;
    }
  });
  const w = ((maxX - minX) * SCALE).toFixed(0);
  const h = ((maxY - minY) * SCALE).toFixed(0);
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}"><defs><marker id="tikz-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0L10 5L0 10z" fill="currentColor"/></marker><marker id="tikz-arrow-start" viewBox="0 0 10 10" refX="1" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M10 0L0 5L10 10z" fill="currentColor"/></marker></defs>${parts.join("")}</svg>`;
}
