import { describe, expect, it } from "vitest";
import { dependents, layeredPositions, layers, wouldCycle } from "./dag";

const ideas = [
  { id: "v", title: "Velocity" },
  { id: "m", title: "Mass" },
  { id: "p", title: "Momentum", prerequisites: ["v", "m"] },
  { id: "j", title: "Impulse", prerequisites: ["p", "gone"] },
];

describe("prerequisite DAG", () => {
  it("layers prerequisites before the ideas that need them", () => {
    const depth = layers(ideas);
    expect(depth.get("v")).toBe(0);
    expect(depth.get("p")).toBe(1);
    expect(depth.get("j")).toBe(2);
    const pos = layeredPositions(ideas);
    expect(pos.v[0]).toBeLessThan(pos.p[0]);
    expect(pos.p[0]).toBeLessThan(pos.j[0]);
  });
  it("detects loops and lists dependents", () => {
    expect(wouldCycle(ideas, "v", ["j"])).toBe(true);
    expect(wouldCycle(ideas, "p", ["p"])).toBe(true);
    expect(wouldCycle(ideas, "j", ["v"])).toBe(false);
    expect(dependents(ideas, "p").map((i) => i.id)).toEqual(["j"]);
  });
  it("tolerates cycles left by a sync merge", () => {
    const looped = [
      { id: "a", title: "A", prerequisites: ["b"] },
      { id: "b", title: "B", prerequisites: ["a"] },
    ];
    expect(layers(looped).size).toBe(2);
    expect(Object.keys(layeredPositions(looped))).toHaveLength(2);
  });
});
