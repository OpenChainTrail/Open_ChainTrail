import { describe, expect, it } from "vitest";
import { MIN_FRAME, fitMap, frameOnMap, fromMap, panToCentre, partlyOutOfView, toMap, viewExtent } from "./minimap";

describe("minimap", () => {
  const graph = { x1: 0, y1: 0, x2: 1000, y2: 200 };

  it("fits the graph inside the overview with its padding, centred", () => {
    const f = fitMap(graph, 184, 124, 8);
    // Width limits: (184 - 16) / 1000.
    expect(f.scale).toBeCloseTo(0.168);
    const a = toMap(f, 0, 0);
    const b = toMap(f, 1000, 200);
    expect(a.x).toBeCloseTo(8);
    expect(b.x).toBeCloseTo(176);
    // Centred vertically.
    expect((a.y + b.y) / 2).toBeCloseTo(62);
  });

  it("maps there and back", () => {
    const f = fitMap({ x1: -300, y1: 40, x2: 500, y2: 900 }, 184, 124);
    const p = fromMap(f, ...(Object.values(toMap(f, 123, 456)) as [number, number]));
    expect(p.x).toBeCloseTo(123);
    expect(p.y).toBeCloseTo(456);
  });

  it("copes with a graph of one column or one point", () => {
    const f = fitMap({ x1: 50, y1: 0, x2: 50, y2: 400 }, 184, 124);
    expect(Number.isFinite(f.scale)).toBe(true);
    expect(toMap(f, 50, 200).x).toBeCloseTo(92);
  });

  it("reads the view's part of the graph from zoom and pan", () => {
    expect(viewExtent(2, { x: -100, y: 50 }, 800, 600)).toEqual({ x1: 50, y1: -25, x2: 450, y2: 275 });
  });

  it("puts a point at the centre of the view", () => {
    const pan = panToCentre(2, 300, 100, 800, 600);
    const e = viewExtent(2, pan, 800, 600);
    expect((e.x1 + e.x2) / 2).toBeCloseTo(300);
    expect((e.y1 + e.y2) / 2).toBeCloseTo(100);
  });

  it("never draws the view's frame too small to see", () => {
    const f = fitMap(graph, 184, 124);
    const r = frameOnMap(f, { x1: 500, y1: 100, x2: 501, y2: 101 });
    expect(r.x2 - r.x1).toBeCloseTo(MIN_FRAME);
    expect(r.y2 - r.y1).toBeCloseTo(MIN_FRAME);
    expect((r.x1 + r.x2) / 2).toBeCloseTo(toMap(f, 500.5, 0).x);
  });

  it("says when part of the graph is out of view", () => {
    expect(partlyOutOfView(graph, { x1: -10, y1: -10, x2: 1010, y2: 210 })).toBe(false);
    expect(partlyOutOfView(graph, { x1: 0, y1: 0, x2: 900, y2: 200 })).toBe(true);
    expect(partlyOutOfView(graph, { x1: 5, y1: 0, x2: 1000, y2: 200 }, 10)).toBe(false);
  });
});

import { MINIMAP_BOX, overviewPlace } from "./minimap";

describe("where the overview sits (review 5, M4)", () => {
  const W = 900;
  const H = 600;
  const at = (x1: number, y1: number, x2: number, y2: number) => ({ x1, y1, x2, y2 });
  it("takes the bottom right corner when no point is there", () => {
    expect(overviewPlace([at(10, 10, 200, 80)], W, H)).toBe("bottom-right");
  });
  it("moves to the top right corner when a point is under the bottom one", () => {
    expect(overviewPlace([at(W - 100, H - 60, W - 40, H - 20)], W, H)).toBe("top-right");
  });
  it("goes to the top left when both right corners have a point, and is not drawn when all three do", () => {
    const right = [at(W - 100, H - 60, W - 40, H - 20), at(W - 100, 20, W - 40, 60)];
    expect(overviewPlace(right, W, H)).toBe("top-left");
    expect(overviewPlace([...right, at(20, 20, 60, 60)], W, H)).toBeNull();
  });
  it("covers a caption before a point, and only where no corner is clear of both", () => {
    const point = [at(400, 300, 420, 320)];
    const everywhere = [at(0, 0, W, H)];
    expect(overviewPlace(point, W, H, everywhere)).toBe("bottom-right");
    expect(overviewPlace(point, W, H, [at(W - 100, H - 60, W - 40, H - 20)])).toBe("top-right");
  });
  it("counts a point just beside the box as clear", () => {
    const left = W - MINIMAP_BOX.inset - MINIMAP_BOX.w;
    expect(overviewPlace([at(left - 50, H - 60, left - 1, H - 20)], W, H)).toBe("bottom-right");
  });
});
