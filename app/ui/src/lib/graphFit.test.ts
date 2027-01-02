// The layout fit rule on every demo trace: read whole at 1440 px, and captions never on each other.

import { describe, expect, it } from "vitest";
import { type AnyTrace, buildDisplay, defaultMinShareBp } from "./graph";
import {
  type Box,
  type CaptionItem,
  type FitEdge,
  type FitNode,
  FEW_NODES,
  MIN_READABLE_ZOOM,
  NARROW_CANVAS,
  PAD,
  type Positions,
  REFERENCE_CANVAS,
  SMALL_GRAPH_NODES,
  USUAL,
  extentOf,
  fitZoom,
  fitsReadable,
  layoutToFit,
  amountOn,
  lineNeeds,
  maxFitZoom,
  placeBar,
  lineMeets,
  emptyPlace,
  placeCaptions,
  pointBox,
  tiltedMeet,
  untilted,
} from "./graphFit";

const traces = Object.entries(import.meta.glob("../../fixtures/*_trace_*.json", { import: "default", eager: true }) as Record<string, AnyTrace>).map(
  ([path, t]) => [path.replace(/^.*\//, ""), t] as const,
);

/** About as wide as the text is drawn (Atkinson Hyperlegible at 13 px), wrapped at 112 px. */
function caption(label: string): { w: number; h: number } {
  const CHAR = 6.9;
  const most = Math.floor(112 / CHAR);
  let wide = 0;
  let lines = 0;
  for (const line of label.split("\n")) {
    let at = 0;
    lines++;
    for (const word of line.split(" ")) {
      if (at > 0 && at + 1 + word.length > most) {
        lines++;
        at = 0;
      }
      at += (at > 0 ? 1 : 0) + word.length;
      wide = Math.max(wide, at);
    }
  }
  return { w: wide * CHAR + 4, h: lines * 16 + 4 };
}

function drawn(t: AnyTrace) {
  const d = buildDisplay(t, { minShareBp: defaultMinShareBp(t), simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
  const nodes: FitNode[] = [];
  const edges: FitEdge[] = [];
  const captions = new Map<string, string>();
  const labels: string[] = [];
  for (const { data, classes, group } of d.elements) {
    if (group === "nodes") {
      const size = Number(data.size) + 6;
      const c = caption(String(data.label));
      labels.push(String(data.label));
      captions.set(String(data.id), String(data.short ?? data.label));
      nodes.push({ id: String(data.id), size, w: Math.max(size, c.w), h: size + 6 + c.h });
    } else
      edges.push({
        id: String(data.id),
        source: String(data.source),
        target: String(data.target),
        weight: Number(data.weight),
        label: /\bminor\b/.test(String(classes)) ? "" : String(data.label),
        labelDy: Number(data.labelDy),
        ...(typeof data.turn === "number" ? { turn: data.turn } : {}),
      });
  }
  return { nodes, edges, captions, labels };
}

const hit = (a: Box, b: Box) => a.x1 < b.x2 && b.x1 < a.x2 && a.y1 < b.y2 && b.y1 < a.y2;

/** Pairs of points drawn on each other, captions included. */
function overlaps(nodes: FitNode[], at: Positions): string[] {
  const boxes = nodes.map((n) => [n.id, pointBox(n, at.get(n.id)!)] as const);
  return boxes.flatMap(([a, x], i) => boxes.slice(i + 1).flatMap(([b, y]) => (hit(x, y) ? [`${a} / ${b}`] : [])));
}

describe("the graph's spacing", () => {
  it("has every demo trace", () => expect(traces.length).toBeGreaterThan(15));

  it.each(traces)("%s: nothing on anything else, every amount clear on its line", (_file, t) => {
    const { nodes, edges } = drawn(t);
    const at = layoutToFit(nodes, edges);
    expect(overlaps(nodes, at)).toEqual([]);
    const of = new Map(nodes.map((n) => [n.id, n]));
    const x = (id: string) => Math.round(at.get(id)!.x);
    const columns = [...new Set(nodes.map((n) => x(n.id)))].sort((a, b) => a - b);
    // Only where the columns were moved: the usual spacing is dagre's own.
    const tightened = fitZoom(extentOf(nodes, at), REFERENCE_CANVAS) < MIN_READABLE_ZOOM + 0.001 && nodes.length <= SMALL_GRAPH_NODES;
    for (const e of tightened ? edges : []) {
      if (Math.abs(columns.indexOf(x(e.source)) - columns.indexOf(x(e.target))) !== 1) continue;
      const [s, g] = [at.get(e.source)!, at.get(e.target)!];
      if (e.turn !== undefined || Math.abs(s.y - g.y) <= 16) expect(Math.abs(g.x - s.x)).toBeGreaterThanOrEqual(lineNeeds(e, of.get(e.source)!, of.get(e.target)!) - 0.01);
      // At a slope the amount may reach beside a caption, never over one, nor over a point.
      else if (e.label) {
        const amount = amountOn(e.label, e.labelDy!, s, g);
        const over = nodes.filter((n) => {
          const [p, all] = [at.get(n.id)!, pointBox(n, at.get(n.id)!)];
          const under = p.y + n.size / 2;
          return tiltedMeet(amount, untilted({ ...all, y1: under })) || tiltedMeet(amount, untilted({ x1: p.x - n.size / 2, x2: p.x + n.size / 2, y1: all.y1, y2: under }));
        });
        expect(over.map((n) => `${e.label} over ${n.id}`)).toEqual([]);
      }
    }
  });

  // A batch's many payments stand in one column: no window shows every one of its captions.
  const small = traces.filter(([file, t]) => file !== "btc_trace_alloutputs.json" && drawn(t).nodes.length <= SMALL_GRAPH_NODES);
  it.each(small)("%s: whole at 1440 px with every name to read, or with the main ones over it", (_file, t) => {
    const { nodes, edges, captions } = drawn(t);
    const at = layoutToFit(nodes, edges);
    const zoom = fitZoom(extentOf(nodes, at), REFERENCE_CANVAS);
    if (zoom >= MIN_READABLE_ZOOM) return;
    const { items, points } = onCanvas(nodes, captions, at, zoom);
    expect(placeCaptions(items, points, REFERENCE_CANVAS).length).toBeGreaterThanOrEqual(nodes.length - 2);
  });

  it("sets the amounts of sloping lines beside the captions, not a caption's width further apart", () => {
    // Four pairs in a row, each point paying two: with every amount past both captions' widths the
    // graph would be too wide for the canvas at a readable size.
    const node = (id: string): FitNode => ({ id, size: 30, w: 110, h: 70 });
    const line = (source: string, target: string): FitEdge => ({ id: `${source}${target}`, source, target, weight: 1, label: "1,092,592.59", labelDy: -10 });
    const ids = ["s", "a1", "a2", "b1", "b2", "c1", "c2", "d1", "d2"];
    const edges = [line("s", "a1"), line("s", "a2"), line("a1", "b1"), line("a2", "b2"), line("b1", "c1"), line("b2", "c2"), line("c1", "d1"), line("c1", "d2")];
    const at = layoutToFit(ids.map(node), edges, NARROW_CANVAS, false);
    const long = lineNeeds(edges[0]!, node("s"), node("a1"), true);
    expect(fitZoom(extentOf(ids.map(node), at), NARROW_CANVAS)).toBeGreaterThanOrEqual(MIN_READABLE_ZOOM - 0.005);
    expect(at.get("a1")!.x - at.get("s")!.x).toBeLessThan(long - 20);
  });

  it("keeps the usual spacing where the graph is read whole with it, and where no spacing would show it whole", () => {
    const node = (id: string): FitNode => ({ id, size: 30, w: 100, h: 70 });
    const line = (source: string, target: string): FitEdge => ({ id: `${source}${target}`, source, target, weight: 1, label: "1.00" });
    const row = (n: number) => {
      const ids = Array.from({ length: n }, (_, i) => `n${i}`);
      const at = layoutToFit(ids.map(node), ids.slice(1).map((id, i) => line(ids[i]!, id)));
      return at.get("n1")!.x - at.get("n0")!.x;
    };
    // A few points move apart to use the canvas, at most 1.6 times (the test below).
    expect(row(3)).toBeGreaterThan(100 + USUAL.rankSep);
    expect(row(3)).toBeLessThanOrEqual((100 + USUAL.rankSep) * 1.6);
    expect(row(6)).toBeLessThan(100 + USUAL.rankSep);
    expect(row(6)).toBeGreaterThan(100);
    expect(row(30)).toBe(100 + USUAL.rankSep);
  });

  it("uses the canvas for a graph of a few points, whole and at a larger zoom than a big one's", () => {
    expect(maxFitZoom(3)).toBeGreaterThan(maxFitZoom(FEW_NODES + 1));
    const few = traces.filter(([, t]) => drawn(t).nodes.length <= 4);
    expect(few.length).toBeGreaterThan(0);
    for (const [file, t] of few) {
      const { nodes, edges } = drawn(t);
      const e = extentOf(nodes, layoutToFit(nodes, edges));
      const zoom = Math.min(fitZoom(e, REFERENCE_CANVAS), maxFitZoom(nodes.length));
      expect(zoom * 13, file).toBeGreaterThan(14);
      expect(e.w * zoom, file).toBeLessThanOrEqual(REFERENCE_CANVAS.width);
      // One point alone has no line to draw out.
      if (nodes.length > 1) expect((e.w * zoom) / REFERENCE_CANVAS.width, file).toBeGreaterThan(0.5);
    }
  });

  it("says an address once in every point's caption, the start's too", () => {
    for (const [file, t] of traces)
      for (const n of t.graph.nodes.length > 80 ? [] : drawn(t).labels) {
        const ids = n.match(/\S{2,8}…\S{4,6}/g) ?? [];
        const heads = ids.map((x) => x.slice(0, 4));
        expect(new Set(heads).size, `${file}: ${n}`).toBe(heads.length);
      }
  });

  it("is the same whatever is asked of it twice", () => {
    const { nodes, edges } = drawn(traces[0]![1]);
    expect([...layoutToFit(nodes, edges)]).toEqual([...layoutToFit(nodes, edges)]);
  });
});

/** The points and their short captions as they stand on the canvas at a zoom. */
function onCanvas(nodes: FitNode[], captions: Map<string, string>, at: Positions, zoom: number) {
  const boxes = nodes.map((n) => pointBox(n, at.get(n.id)!));
  const [x0, y0] = [Math.min(...boxes.map((b) => b.x1)), Math.min(...boxes.map((b) => b.y1))];
  const place = (n: FitNode) => ({ x: PAD.left + (at.get(n.id)!.x - x0) * zoom, y: PAD.top + (at.get(n.id)!.y - y0) * zoom });
  const items: CaptionItem[] = nodes.map((n) => {
    const text = captions.get(n.id)!.split("\n");
    return { id: n.id, ...place(n), r: (n.size / 2) * zoom, w: Math.min(170, Math.max(...text.map((l) => l.length * 6.9))) + 8, h: text.length * 16 + 2 };
  });
  const points = items.map((c) => ({ id: c.id, box: { x1: c.x - c.r, x2: c.x + c.r, y1: c.y - c.r, y2: c.y + c.r } }));
  return { items, points };
}

describe("captions in a view too small for all of them", () => {
  it.each(traces.flatMap(([file, t]) => ([[956, 619], [990, 470], [720, 300]] as const).map(([width, height]) => [file, width, height, t] as const)))(
    "%s at %i × %i: none on another, on a point or cut",
    (_file, width, height, t) => {
      const { nodes, edges, captions } = drawn(t);
      const at = layoutToFit(nodes, edges);
      const canvas = { width, height };
      const zoom = Math.min(fitZoom(extentOf(nodes, at), canvas), 14 / 13);
      const { items, points } = onCanvas(nodes, captions, at, zoom);
      const placed = placeCaptions(items, points, canvas).map((p) => {
        const c = items.find((i) => i.id === p.id)!;
        return { id: p.id, x1: p.x, y1: p.y, x2: p.x + c.w, y2: p.y + c.h };
      });
      // The first (the start, or what is chosen) has its caption, but in a column of points packed on each other.
      if (nodes.length < 20) expect(placed[0]?.id).toBe(items[0]!.id);
      placed.forEach((a, i) => {
        expect(a.x1 >= 0 && a.y1 >= 0 && a.x2 <= width && a.y2 <= height).toBe(true);
        for (const b of placed.slice(i + 1)) expect(hit(a, b)).toBe(false);
        for (const q of points) if (q.id !== a.id) expect(hit(a, q.box)).toBe(false);
      });
    },
  );

  const point = (id: string, x: number, y: number): CaptionItem => ({ id, x, y, r: 10, w: 80, h: 30 });
  const box = (c: CaptionItem) => ({ id: c.id, box: { x1: c.x - c.r, x2: c.x + c.r, y1: c.y - c.r, y2: c.y + c.r } });
  const on = (items: CaptionItem[], avoid: Box[] = []) => placeCaptions(items, items.map(box), { width: 400, height: 200 }, avoid);

  it("goes under its point, over it at the bottom edge, and moves in from the side", () => {
    expect(on([point("a", 200, 100)])).toEqual([{ id: "a", x: 160, y: 114 }]);
    expect(on([point("a", 200, 180)])).toEqual([{ id: "a", x: 160, y: 136 }]);
    expect(on([point("a", 12, 100)])).toEqual([{ id: "a", x: 4, y: 114 }]);
  });
  it("keeps a gap beside it, so two captions never read as one line, and moves to one side for it", () => {
    const [a, b] = on([point("a", 150, 100), point("b", 235, 100)]);
    expect(b!.x - (a!.x + 80)).toBeGreaterThanOrEqual(8);
    expect(b).toEqual({ id: "b", x: 225, y: 114 });
  });
  it("ties the later of two that have no room to its point by a line, and leaves out one whose point is out of view", () => {
    const crowd = [point("a", 200, 60), point("b", 225, 60), point("c", 175, 60), point("d", 200, 130), point("e", 225, 130)];
    const set = on(crowd);
    expect(set[0]).toMatchObject({ id: "a" });
    expect(set[0]!.line).toBeUndefined();
    expect(set.some((p) => p.line)).toBe(true);
    expect(on([point("a", -5, 100)])).toEqual([]);
  });
  it("keeps clear of what it is told to avoid", () => {
    expect(on([point("a", 200, 100)], [{ x1: 150, y1: 110, x2: 250, y2: 200 }])).toEqual([{ id: "a", x: 160, y: 56 }]);
  });
});

describe("a caption away from under its own point", () => {
  it("never stands right under another point, where it would be read as that point's name", () => {
    const canvas = { width: 400, height: 400 };
    const box = (x: number, y: number) => ({ x1: x - 10, y1: y - 10, x2: x + 10, y2: y + 10 });
    // Two points one above the other; under the lower one the legend takes the room, so its
    // caption has to go elsewhere: over it would be right under the upper point.
    const upper = { id: "upper", box: box(200, 150) };
    const lower = { id: "lower", box: box(200, 210) };
    const legend = { x1: 100, y1: 240, x2: 300, y2: 400 };
    const [placed] = placeCaptions([{ id: "lower", x: 200, y: 210, r: 10, w: 80, h: 30 }], [upper, lower], canvas, [legend]);
    expect(placed).toBeDefined();
    // Beside its point, not between the two.
    expect(placed!.x >= 210 || placed!.x + 80 <= 190).toBe(true);
  });
});

describe("a caption near another point", () => {
  const box = (x: number, y: number, rx = 10) => ({ x1: x - rx, y1: y - 10, x2: x + rx, y2: y + 10 });
  // No room under, over or right of the point: only the left is free.
  const walls = [
    { x1: 0, y1: 112, x2: 400, y2: 200 },
    { x1: 0, y1: 0, x2: 400, y2: 80 },
    { x1: 212, y1: 0, x2: 400, y2: 200 },
  ];
  const own = { id: "own", x: 200, y: 97, r: 10, w: 80, h: 16 };

  it("stands beside its own point, but never right at another one", () => {
    const alone = placeCaptions([own], [{ id: "own", box: box(200, 97) }], { width: 400, height: 200 }, walls);
    expect(alone).toHaveLength(1);
    expect(alone[0]!.x + 80).toBeLessThanOrEqual(190);
    // Eight pixels under where it would stand.
    const other = { id: "other", box: box(146, 123) };
    const [off] = placeCaptions([own], [{ id: "own", box: box(200, 97) }, other], { width: 400, height: 200 }, walls);
    // Clear of it, with a line that says whose it is.
    expect(off!.x + 80 <= 136 - 12 && off!.line !== undefined).toBe(true);
    // The start's caption says "Start": it is always named.
    expect(placeCaptions([{ ...own, start: true }], [{ id: "own", box: box(200, 97) }, other], { width: 400, height: 200 }, walls)).toHaveLength(1);
  });

  it("does not cover its own point where that is wider than high", () => {
    const [placed] = placeCaptions([own], [{ id: "own", box: box(200, 97, 12) }], { width: 400, height: 200 }, walls.slice(0, 2).concat([{ x1: 214, y1: 0, x2: 400, y2: 200 }]));
    expect(placed!.x + 80).toBeLessThanOrEqual(188);
  });
});

describe("two captions one over the other", () => {
  it("keep a clear gap where one of them is not under its own point", () => {
    // The upper point's caption is under it; the lower point sits at the bottom edge, so its
    // caption goes over it, into the room right under the first caption.
    const canvas = { width: 400, height: 204 };
    const cap = (id: string, x: number, y: number): CaptionItem => ({ id, x, y, r: 10, w: 80, h: 30 });
    const pts = (c: CaptionItem) => ({ id: c.id, box: { x1: c.x - c.r, x2: c.x + c.r, y1: c.y - c.r, y2: c.y + c.r } });
    const items = [cap("upper", 200, 90), cap("lower", 230, 182)];
    const placed = placeCaptions(items, items.map(pts), canvas);
    const upper = placed.find((p) => p.id === "upper")!;
    const lower = placed.find((p) => p.id === "lower");
    expect(upper.y).toBe(104);
    // Over its point it would start at 138, four pixels under the first caption's end at 134.
    if (lower) expect(lower.y >= upper.y + 30 + 12 || lower.x >= upper.x + 80 || lower.x + 80 <= upper.x).toBe(true);
    expect(lower).toBeDefined();
  });
});

describe("a caption with no room by its point", () => {
  // A dense column: forty points four pixels apart, no place for a name between them.
  const points = Array.from({ length: 40 }, (_, i) => ({ id: `p${i}`, box: { x1: 299, y1: 100 + i * 4, x2: 301, y2: 102 + i * 4 } }));
  const item = (i: number, key: boolean) => ({ id: `p${i}`, x: 300, y: 101 + i * 4, r: 1, w: 80, h: 34, ...(key ? { key } : { plain: true }) });
  const canvas = { width: 600, height: 400 };

  it("stands further off, tied to its point by a line that meets no other caption", () => {
    const set = placeCaptions([item(20, true), ...[0, 5, 10, 15, 25, 30, 35].map((i) => item(i, false))], points, canvas, []);
    expect(set.length).toBeGreaterThanOrEqual(6);
    const own = set.find((s) => s.id === "p20")!;
    expect(own.line).toMatchObject({ y2: 181 });
    for (const a of set) for (const b of set) if (a !== b && a.line) expect(lineMeets(a.line, { x1: b.x, y1: b.y, x2: b.x + 80, y2: b.y + 34 })).toBe(false);
  });

  it("keeps clear of what it is told to avoid, its line too", () => {
    const mark = { x1: 305, y1: 0, x2: 600, y2: 400 };
    const [own] = placeCaptions([item(20, true)], points, canvas, [mark]);
    expect(own!.x + 80).toBeLessThan(300);
    expect(lineMeets(own!.line!, mark)).toBe(false);
  });
});

describe("the bar beside a point", () => {
  const canvas = { width: 600, height: 400 };
  const size = { w: 200, h: 34 };
  const own = { x1: 280, y1: 180, x2: 320, y2: 260 };
  const boxOf = (p: { x: number; y: number }) => ({ x1: p.x, y1: p.y, x2: p.x + size.w, y2: p.y + size.h });

  it("stands clear of its point, its name and the neighbours, inside the canvas", () => {
    const over = { x1: 260, y1: 100, x2: 340, y2: 178 };
    const at = placeBar(size, own, canvas, [over]);
    for (const b of [own, over]) expect(hit(boxOf(at), b)).toBe(false);
    for (const corner of [{ x1: 0, y1: 0, x2: 40, y2: 60 }, { x1: 560, y1: 340, x2: 600, y2: 400 }]) {
      const p = placeBar(size, corner, canvas, []);
      expect(p.x).toBeGreaterThanOrEqual(0);
      expect(p.y).toBeGreaterThanOrEqual(0);
      expect(p.x + size.w).toBeLessThanOrEqual(canvas.width);
      expect(p.y + size.h).toBeLessThanOrEqual(canvas.height);
      expect(hit(boxOf(p), corner)).toBe(false);
    }
  });

  it("keeps the side it is on while that is clear, and leaves it for a neighbour", () => {
    expect(placeBar(size, own, canvas, []).side).toBe("above");
    expect(placeBar(size, own, canvas, [], "below").side).toBe("below");
    const neighbour = { x1: 180, y1: 130, x2: 250, y2: 175 };
    const at = placeBar(size, own, canvas, [neighbour], "above");
    expect(hit(boxOf(at), neighbour)).toBe(false);
  });
});

describe("the fit at its very limit", () => {
  it("takes a graph as wide as the canvas allows, a rounding error over it too", () => {
    const usable = (NARROW_CANVAS.width - PAD.left - PAD.right) / MIN_READABLE_ZOOM - 4;
    const node = (id: string): FitNode => ({ id, size: 20, w: 40, h: 40 });
    const at = (w: number): Positions => new Map([["a", { x: 0, y: 0 }], ["b", { x: w - 40, y: 0 }]]);
    const fits = (w: number) => fitsReadable([node("a"), node("b")], at(w), NARROW_CANVAS);
    expect(fits(usable + 1e-9)).toBe(true);
    expect(fits(usable + 0.5)).toBe(false);
  });
});

describe("a caption and the graph's lines", () => {
  const canvas = { width: 500, height: 300 };
  const p = { id: "a", x: 250, y: 150, r: 10 };
  const points = [{ id: "a", box: { x1: 240, y1: 140, x2: 260, y2: 160 } }];
  const covered = (l: { x1: number; y1: number; x2: number; y2: number }[], set: { x: number; y: number }, w: number, h: number) =>
    l.filter((k) => lineMeets(k, { x1: set.x, y1: set.y, x2: set.x + w, y2: set.y + h })).length;
  // A line down through the place under the point, one up through the place over it, one out to each side.
  const cross = [
    { x1: 250, y1: 160, x2: 250, y2: 300 },
    { x1: 250, y1: 140, x2: 250, y2: 0 },
    { x1: 260, y1: 150, x2: 500, y2: 150 },
    { x1: 240, y1: 150, x2: 0, y2: 150 },
  ];
  it("stands off the lines, tied to its point, where every place beside the point is over one", () => {
    const [set] = placeCaptions([{ ...p, w: 120, h: 34, key: true }], points, canvas, [], cross);
    expect(covered(cross, set!, 120, 34)).toBe(0);
  });
  it("takes its words the other way where only that is clear of them", () => {
    // Under the point there is room for one line between it and a line across.
    const across = [...cross.slice(1), { x1: 0, y1: 185, x2: 500, y2: 185 }];
    const [set] = placeCaptions([{ ...p, w: 90, h: 50, other: { w: 150, h: 18 } }], points, canvas, [], across);
    expect(set).toMatchObject({ other: true });
    expect(covered(across, set!, 150, 18)).toBe(0);
  });
});

describe("an empty place for the open legend", () => {
  const canvas = { width: 400, height: 300 };
  const size = { w: 100, h: 80 };
  it("is the bottom left corner where nothing is there, else the nearest clear one", () => {
    expect(emptyPlace(size, canvas, [], [])).toEqual({ x: 12, y: 208 });
    const at = emptyPlace(size, canvas, [{ x1: 0, y1: 200, x2: 90, y2: 260 }], [])!;
    expect(at.x).toBeGreaterThanOrEqual(98);
    expect(at.y).toBe(208);
  });
  it("is none where a line or a point is in every one", () => {
    expect(emptyPlace(size, canvas, [], [60, 130, 200, 270].map((y) => ({ x1: 0, y1: y, x2: 400, y2: y })))).toBeNull();
    expect(emptyPlace({ w: 500, h: 80 }, canvas, [], [])).toBeNull();
  });
});
