import { describe, expect, it } from "vitest";
import cytoscape from "cytoscape";
import { alongPieces, halfAt, meetsAt, pieceBox, ptsOf, runTogether, wayStyle } from "./ways";

const cy = cytoscape({
  headless: true,
  layout: { name: "preset" },
  styleEnabled: true,
  style: [
    { selector: "node", style: { width: 50, height: 50, "border-width": 0, shape: "data(shape)" as never } },
    { selector: "edge", style: { width: 4 } },
  ],
  elements: [
    { data: { id: "a", main: 1, shape: "diamond" }, position: { x: 0, y: 0 } },
    { data: { id: "b", main: 1, shape: "ellipse" }, position: { x: 200, y: 0 } },
    { data: { id: "c", shape: "ellipse" }, position: { x: 200, y: 100 } },
    { data: { id: "d", shape: "ellipse" }, position: { x: 0, y: 180 } },
    { data: { id: "ab", source: "a", target: "b", main: 1, width: 8 } },
    { data: { id: "ac", source: "a", target: "c", width: 4 } },
    { data: { id: "dc", source: "d", target: "c", width: 4 } },
  ],
});
const node = (id: string) => cy.$id(id).nodes()[0]!;
const edge = (id: string) => cy.$id(id).edges()[0]!;

describe("a side line meets a point on the point itself (ADR-0116)", () => {
  it("under the main line on a main point, never on its level", () => {
    const at = meetsAt(node("a"), edge("ac"), false);
    // Clear of half the main line and half its own.
    expect(at).toBeGreaterThan((8 + 4) / 2);
    expect(at).toBeLessThan(25);
    expect(halfAt(node("a"), at)).toBeCloseTo(25 - at);
    expect(halfAt(node("b"), at)).toBeCloseTo(Math.sqrt(25 * 25 - at * at));
  });
  it("beside another line that reaches the same side, from where it comes; a comb shares its way", () => {
    expect(meetsAt(node("c"), edge("dc"), false)).toBeGreaterThan(0);
    expect(meetsAt(node("c"), edge("ac"), false)).toBeLessThan(0);
    expect(meetsAt(node("c"), edge("ac"), true)).toBe(0);
    expect(meetsAt(node("d"), edge("dc"), false)).toBe(0);
  });
  it("gives Cytoscape the corners along and off the line between the two points", () => {
    const way = { from: { x: 15, y: 10 }, corners: [{ x: 100, y: 10 }, { x: 100, y: 100 }], to: { x: 175, y: 100 } };
    const s = wayStyle(edge("ac"), way);
    expect(s["source-endpoint"]).toBe("15px 10px");
    expect(s["target-endpoint"]).toBe("-25px 0px");
    const [w, d] = [String(s["segment-weights"]).split(" ").map(Number), String(s["segment-distances"]).split(" ").map(Number)];
    const len = Math.hypot(200, 100);
    way.corners.forEach((p, i) => {
      expect(w[i]! * 200 - (d[i]! * 100) / len).toBeCloseTo(p.x);
      expect(w[i]! * 100 + (d[i]! * 200) / len).toBeCloseTo(p.y);
    });
    expect(ptsOf(way)).toHaveLength(4);
  });
});

describe("pieces of lines", () => {
  const p = (x: number, y: number) => ({ x, y });
  it("tells two that run along each other from two that cross or only meet", () => {
    expect(runTogether([p(0, 0), p(100, 0)], [p(50, 3), p(150, 3)])).toBe(true);
    expect(runTogether([p(0, 0), p(100, 0)], [p(50, 17), p(150, 17)])).toBe(false);
    expect(runTogether([p(0, 0), p(100, 0)], [p(100, 0), p(200, 0)])).toBe(false);
    expect(runTogether([p(0, 0), p(100, 0)], [p(50, -50), p(50, 50)])).toBe(false);
  });
  it("walks along them and boxes them", () => {
    expect(alongPieces([p(0, 0), p(20, 0), p(20, 20)], 10)).toEqual([p(10, 0), p(20, 0), p(20, 10)]);
    expect(pieceBox(p(0, 0), p(0, 10), 4)).toMatchObject({ x: 0, y: 5, hw: 5, hh: 2 });
  });
});
