import type { Idea } from "./study-contracts";

type Node = Pick<Idea, "id" | "title"> & { prerequisites?: string[] };

/** Prerequisite edges, keeping only edges to ideas that exist. */
export function edges(ideas: Node[]): Map<string, string[]> {
  const known = new Set(ideas.map((i) => i.id));
  return new Map(
    ideas.map((i) => [
      i.id,
      (i.prerequisites ?? []).filter((p) => known.has(p) && p !== i.id),
    ]),
  );
}

/**
 * Layer of each idea: 0 without prerequisites, else one more than its deepest
 * prerequisite. Ideas on a cycle (only possible after an unreviewed sync
 * merge) are placed after everything else instead of looping.
 */
export function layers(ideas: Node[]): Map<string, number> {
  const graph = edges(ideas);
  const depth = new Map<string, number>();
  const visiting = new Set<string>();
  const visit = (id: string): number => {
    const known = depth.get(id);
    if (known !== undefined) return known;
    if (visiting.has(id)) return -1;
    visiting.add(id);
    let d = 0;
    for (const p of graph.get(id) ?? []) {
      const pd = visit(p);
      if (pd >= 0) d = Math.max(d, pd + 1);
    }
    visiting.delete(id);
    depth.set(id, d);
    return d;
  };
  ideas.forEach((i) => visit(i.id));
  return depth;
}

/** Whether giving `id` these prerequisites would create a loop. */
export function wouldCycle(
  ideas: Node[],
  id: string,
  prerequisites: string[],
): boolean {
  const graph = edges(ideas);
  graph.set(id, prerequisites);
  const seen = new Set<string>();
  const stack = [...prerequisites];
  while (stack.length) {
    const next = stack.pop()!;
    if (next === id) return true;
    if (seen.has(next)) continue;
    seen.add(next);
    stack.push(...(graph.get(next) ?? []));
  }
  return false;
}

/** Ideas that list `id` as a prerequisite. */
export function dependents(ideas: Node[], id: string): Node[] {
  return ideas.filter((i) => (i.prerequisites ?? []).includes(id));
}

/** Left-to-right layered layout in a 1000×700 canvas: prerequisites first. */
export function layeredPositions(
  ideas: Node[],
): Record<string, [number, number]> {
  const depth = layers(ideas);
  const columns = new Map<number, Node[]>();
  for (const idea of ideas) {
    const d = depth.get(idea.id) ?? 0;
    columns.set(d, [...(columns.get(d) ?? []), idea]);
  }
  const count = Math.max(1, ...columns.keys()) + 1;
  const result: Record<string, [number, number]> = {};
  for (const [d, column] of columns) {
    column.sort((a, b) => a.title.localeCompare(b.title));
    column.forEach((idea, i) => {
      result[idea.id] = [
        count === 1 ? 500 : 90 + (d * 820) / (count - 1),
        ((i + 1) * 700) / (column.length + 1),
      ];
    });
  }
  return result;
}
