import { drawnGlyph } from "./glyphs";
import { LABELLED } from "./reportStyle";
import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial.json";
import large from "../../fixtures/btc_trace_large.json";
import fanin from "../../fixtures/btc_trace_fanin.json";
import bridge from "../../fixtures/eth_trace_bridge.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { buildDisplay, defaultMinShareBp, leadSpine, opensOnMainRoute } from "./graph";
import { SMALL_GRAPH_NODES } from "./graphFit";
import { NODE_STYLES } from "./meaning";
import { toTrace } from "./model";
import { GRAPH_FONT, GRAPH_LINE, amountGap, amountLines, graphCaption, graphPicture, graphText, shapePath } from "./reportGraph";
import { TRANSFER_ROWS, graphBlocks } from "./reportParts";
import { answerLead } from "./story";

const traces: [string, TraceView | AccountTraceView][] = [
  ["Colonial (Bitcoin, forward)", colonial as unknown as TraceView],
  ["a fan-in of hundreds of addresses (Bitcoin)", fanin as unknown as TraceView],
  ["a bridge (Ethereum)", bridge as unknown as AccountTraceView],
  ["SDNY (Tron, backward)", sdny as unknown as AccountTraceView],
];

describe("the graph as a report picture (ADR-0058)", () => {
  it("draws the screen's picture in every point that has one, and beside its name in the key", () => {
    const p = graphPicture(toTrace(colonial as unknown as TraceView))!;
    const signs = new Map(p.points.map((x) => [x.key, x.sign]));
    expect(signs.get("crime")).toBeTruthy();
    const tron = graphPicture(toTrace(sdny as unknown as AccountTraceView))!.points.find((x) => x.key === "busy" || x.key === "unidentified");
    expect(tron?.sign).toBeTruthy();
    expect(tron?.sign).not.toBe(signs.get("crime"));
    for (const k of p.kinds) expect(k.sign !== null, k.name).toBe(drawnGlyph(k.colour === LABELLED ? "labelled" : k.key) !== undefined);
    // The path is the glyph's own around the middle, inside the shape.
    for (const x of p.points) for (const [, a, b] of (x.sign ?? "").matchAll(/M(-?[\d.]+) (-?[\d.]+)/g)) expect(Math.max(Math.abs(+a!), Math.abs(+b!))).toBeLessThan(x.size / 2);
  });

  it.each(traces)("draws what the Graph tab draws, no more and no less: %s", (_, view) => {
    const t = toTrace(view);
    const p = graphPicture(t)!;
    const main = leadSpine(t, answerLead(t)!);
    const mainOnly = opensOnMainRoute(t, SMALL_GRAPH_NODES);
    expect(p.mainOnly).toBe(mainOnly);
    const d = buildDisplay(t, { minShareBp: mainOnly ? 0 : defaultMinShareBp(t), main, mainOnly, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    const nodes = d.elements.filter((e) => e.group === "nodes");
    const edges = d.elements.filter((e) => e.group === "edges" && e.data.source !== e.data.target);
    expect(p.points).toHaveLength(nodes.length);
    expect(p.lines).toHaveLength(edges.length);
    // Every word of a point's label is on the picture, in order.
    const said = (lines: string[]) => lines.join(" ").replace(/\s+/g, "");
    expect(p.points.map((x) => said(x.lines)).sort()).toEqual(nodes.map((n) => String(n.data.label).replace(/\s+/g, "")).sort());
    // An amount is on a line or left off (a small flow of a busy graph), never changed.
    // The day under it, on the main route, is the only thing added.
    const bare = (label: string) => label.replace(/\n\d{4}-[\s\S]*$/, "").replace(/\s+/g, " ");
    const labels = new Set(edges.map((e) => bare(String(e.data.label))));
    for (const l of p.lines) expect(l.label === "" || labels.has(bare(l.label))).toBe(true);
    expect(p.shown).toBe(d.shown);
    expect(p.hidden).toBe(d.hidden + d.unlinked);
  });

  it.each(traces)("keeps every point inside the picture and apart from the others: %s", (_, view) => {
    const p = graphPicture(view)!;
    expect(p.width).toBeGreaterThan(0);
    expect(p.height).toBeGreaterThan(0);
    for (const a of p.points) {
      expect(a.x - a.size / 2).toBeGreaterThanOrEqual(0);
      expect(a.x + a.size / 2).toBeLessThanOrEqual(p.width);
      expect(a.y - a.size / 2).toBeGreaterThanOrEqual(0);
      expect(a.y + a.size / 2 + 5 + a.lines.length * 14.5).toBeLessThanOrEqual(p.height + 1);
      for (const b of p.points) if (a !== b) expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThan((a.size + b.size) / 2);
    }
    for (const l of p.lines) expect(l.path).toMatch(/^M [-\d. ]+( [LQ] [-\d. ]+)+$/);
  });

  it.each([...traces, ["a large Bitcoin trace", large as unknown as TraceView] as [string, TraceView]])("runs the main route straight across, everything else under it and inside the picture: %s", (_, view) => {
    const p = graphPicture(view)!;
    const route = p.lines.filter((l) => l.main);
    // In the bridge's trace most of the money is still at the start: a main route of one point.
    if (view === (bridge as unknown as AccountTraceView)) expect(graphCaption(p, true, true)[0]).not.toContain("main route");
    else expect(route.length).toBeGreaterThan(0);
    const ys = (path: string) => [...path.matchAll(/[-\d.]+ ([-\d.]+)/g)].map((m) => Number(m[1]));
    const y = route[0] ? ys(route[0].path)[0]! : p.points.find((n) => n.key === "seed")!.y;
    for (const l of route) for (const at of ys(l.path)) expect(at).toBeCloseTo(y, 0);
    for (const l of p.lines)
      for (const at of ys(l.path)) {
        expect(at).toBeGreaterThanOrEqual(y - 0.1);
        expect(at + l.width / 2).toBeLessThanOrEqual(p.height);
      }
    // Nor does a side route's amount stand over the main route, where it would read as the route's own.
    if (route.length) for (const l of p.lines) if (!l.main && l.label) expect(l.ly).toBeGreaterThan(y);
    const under = p.points.filter((n) => Math.abs(n.y - y) > 1);
    for (const n of under) expect(n.y).toBeGreaterThan(y);
  });

  it("marks what is not a plain fact as the graph does, and says so under the picture", () => {
    const t = toTrace(sdny as unknown as AccountTraceView);
    const p = graphPicture(t)!;
    // A service found by behaviour is an inference: a dashed outline, named in the caption.
    expect(p.points.some((x) => x.outline === "dashed")).toBe(true);
    const caption = graphCaption(p, false, false).join(" ");
    expect(caption).toContain("Dashed outline: identified by inference, not a fact.");
    expect(caption).toContain("from the sources on the left");
    expect(caption).toContain(`${p.shown} of its ${p.total} points`);
    const c = graphPicture(colonial as unknown as TraceView)!;
    expect(c.points.some((x) => x.ring)).toBe(true);
    expect(graphCaption(c, true, true).join(" ")).toContain("named by a third-party label, a lead and not proof of ownership");
    // A crowded trace shows its main route and groups the rest, and says so; nothing is left out.
    const big = graphPicture(fanin as unknown as TraceView)!;
    expect(big.hidden).toBe(0);
    expect(graphCaption(big, false, false)[0]).toMatch(/^The main route, straight across, with what leaves it in groups: .* \d+ standing in a group or a run of addresses\./);
  });

  it("names the transfer table where the report prints every transfer, else the workbook", () => {
    const note = (view: unknown, table?: boolean) => {
      const b = graphBlocks(toTrace(view as TraceView), null, false, table).find((x) => x.kind === "graph");
      return b?.kind === "graph" ? b.caption[0]! : "";
    };
    // The reader was sent to a file for a trace whose table is a few pages on.
    expect(note(colonial)).toMatch(/Every transfer is in the transfer table\.$/);
    expect(note(colonial)).not.toContain("Excel");
    // Past the table's length, or in a report made without its transfers part, the workbook holds them.
    expect(toTrace(fanin as unknown as TraceView).flows.length).toBeGreaterThan(TRANSFER_ROWS);
    expect(note(fanin)).toMatch(/Every transfer is in the Excel workbook\.$/);
    expect(note(colonial, false)).toMatch(/Every transfer is in the Excel workbook\.$/);
  });

  it("has a shape for every kind of point, and nothing to draw without a transfer", () => {
    for (const k of Object.keys(NODE_STYLES) as (keyof typeof NODE_STYLES)[]) expect(shapePath(k, 30)).toMatch(/^M .* Z$/);
    const t = toTrace(colonial as unknown as TraceView);
    expect(graphPicture({ ...t, graph: { nodes: t.graph.nodes.slice(0, 1), edges: [] } })).toBeNull();
  });

  // ADR-0085: the words are printed at a size that can be read, so on a large graph some would print
  // over others; those are left out and the caption says how many.
  it.each([...traces, ["a large Bitcoin trace", large as unknown as TraceView] as [string, TraceView]])(
    "prints no word over another or over a point, at the layout's size and larger: %s",
    (_, view) => {
      const p = graphPicture(view)!;
      const width = (text: string, size: number, bold: boolean) => text.length * size * (bold ? 0.6 : 0.55);
      for (const grow of [1, 1.6, 2.4]) {
        const nameSize = GRAPH_FONT * grow;
        const amountSize = GRAPH_FONT * 0.88 * grow;
        const w = graphText(p, nameSize, amountSize, width);
        type B = { x0: number; y0: number; x1: number; y1: number; who: string };
        const boxes: B[] = p.points.map((n, i) => ({ x0: n.x - n.size / 2, y0: n.y - n.size / 2, x1: n.x + n.size / 2, y1: n.y + n.size / 2, who: `point ${i}` }));
        p.points.forEach((n, i) =>
          w.lines[i]!.forEach((text, k) => {
            const tw = width(text, nameSize, k === 0);
            const base = n.y + n.size / 2 + 5 + (k + 1) * w.gap;
            boxes.push({ x0: n.x - tw / 2, y0: base - nameSize * 0.9, x1: n.x + tw / 2, y1: base + nameSize * 0.2, who: `words of ${i}` });
          }),
        );
        p.lines.forEach((l, i) => {
          if (!w.amounts[i]) return;
          const rows = amountLines(l.label);
          const tw = Math.max(...rows.map((text) => width(text, amountSize, false)));
          const h = ((rows.length - 1) * amountGap(amountSize)) / 2;
          boxes.push({ x0: l.lx - tw / 2, y0: l.ly - h - amountSize * 0.65, x1: l.lx + tw / 2, y1: l.ly + h + amountSize * 0.5, who: `amount ${i}` });
        });
        for (let a = 0; a < boxes.length; a++)
          for (let b = a + 1; b < boxes.length; b++) {
            const x = boxes[a]!;
            const y = boxes[b]!;
            const over = x.x0 < y.x1 && y.x0 < x.x1 && x.y0 < y.y1 && y.y0 < x.y1;
            if (over && x.who.startsWith("point") && y.who.startsWith("point")) continue;
            expect(over, `${x.who} and ${y.who} at ${grow}x`).toBe(false);
          }
        // Only whole lines are left out, each counted; the start keeps its name.
        p.points.forEach((n, i) => expect(n.lines.slice(0, w.lines[i]!.length)).toEqual(w.lines[i]));
        expect(w.dropped).toBe(p.points.filter((n, i) => w.lines[i]!.length < n.lines.length).length);
        const seed = p.points.findIndex((n) => n.key === "seed");
        if (seed >= 0) expect(w.lines[seed]!.length).toBeGreaterThan(0);
        expect(w.gap).toBeGreaterThanOrEqual(GRAPH_LINE);
        // A transfer's amount is only left out, never changed.
        p.lines.forEach((l, i) => expect(!w.amounts[i] || l.label !== "").toBe(true));
      }
    },
  );
});

describe("a side line of the report's graph leaves and reaches the main route at its points (ADR-0116)", () => {
  it.each(traces)("never on the main line's level: %s", (_, view) => {
    const p = graphPicture(view)!;
    const main = p.lines.filter((l) => l.main);
    if (main.length === 0) return; // two points of a bridge: nothing leaves a route
    const level = Number(/^M [-\d.]+ ([-\d.]+)/.exec(main[0]!.path)![1]);
    for (const l of p.lines.filter((x) => !x.main && x.path.includes("Q"))) {
      const pts = [...l.path.matchAll(/([-\d.]+) ([-\d.]+)/g)].map((m) => Number(m[2]));
      for (const y of [pts[0]!, pts.at(-1)!]) expect(Math.abs(y - level)).toBeGreaterThan((l.width + Math.max(...main.map((m) => m.width))) / 2);
    }
  });
});
