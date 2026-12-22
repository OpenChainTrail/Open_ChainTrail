import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import btcForward from "../../fixtures/btc_trace_forward.json";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import btcLarge from "../../fixtures/btc_trace_large.json";
import btcFanin from "../../fixtures/btc_trace_fanin.json";
import btcChain from "../../fixtures/btc_trace_chain.json";
import btcAllOutputs from "../../fixtures/btc_trace_alloutputs.json";
import ethBridge from "../../fixtures/eth_trace_bridge.json";
import ethExchange from "../../fixtures/eth_trace_exchange10.json";
import ethWeth from "../../fixtures/eth_trace_weth.json";
import ethWethPoison from "../../fixtures/eth_trace_weth_poison.json";
import opWithdrawal from "../../fixtures/op_trace_withdrawal.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import ethForwardPoison from "../../fixtures/synthetic-eth_trace_forward_poison.json";
import tronBackward from "../../fixtures/synthetic-tron_trace_backward.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronHamas from "../../fixtures/tron_trace_hamas.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import { type Trace, fromAccount, fromBtc } from "./model";
import { levelViews, parseBoardView, shownView } from "./boardView";
import {
  MAIN_ROUTES_FROM,
  RIVER_BITS_MOST,
  RIVER_MAIN_ROUTES,
  RIVER_MAX_ENDS,
  RIVER_MAX_PER_COLUMN,
  type Box,
  bandBoxes,
  bandCentre,
  bandPath,
  FRAME_OUT,
  fitName,
  mainRouteNodes,
  opensOnMainRoutes,
  placeLabels,
  smallForPictures,
  riverBitCount,
  riverCrossings,
  riverEnds,
  riverLayout,
} from "./river";

const btc = (v: unknown) => fromBtc(v as TraceView);
const account = (v: unknown) => fromAccount(v as AccountTraceView);
const traces: [string, Trace][] = [
  ["Bitcoin forward", btc(btcForward)],
  ["Bitcoin backward", btc(btcBackward)],
  ["Bitcoin large fan-out", btc(btcLarge)],
  ["Bitcoin fan-in", btc(btcFanin)],
  ["Bitcoin long chain", btc(btcChain)],
  ["Bitcoin all outputs", btc(btcAllOutputs)],
  ["Ethereum bridges", account(ethBridge)],
  ["Ethereum exchange", account(ethExchange)],
  ["Ethereum WETH", account(ethWeth)],
  ["Ethereum WETH, Poison", account(ethWethPoison)],
  ["OP Mainnet withdrawal", account(opWithdrawal)],
  ["Ethereum backward (synthetic)", account(ethBackward)],
  ["Ethereum forward (synthetic)", account(ethForward)],
  ["Ethereum forward, Poison (synthetic)", account(ethForwardPoison)],
  ["Tron backward (synthetic)", account(tronBackward)],
  ["Tron forward (synthetic)", account(tronForward)],
  ["Tron Hamas", account(tronHamas)],
  ["Tron SDNY", account(tronSdny)],
];

describe("a trace too small for the River and the 3D view", () => {
  it("is one of three points or fewer, or of one step", () => {
    const why = Object.fromEntries(traces.map(([n, t]) => [n, smallForPictures(t)]));
    expect(why["Tron Hamas"]).toBe("This trace is one step long");
    expect(why["Tron SDNY"]).toBeNull();
    expect(why["Bitcoin forward"]).toBeNull();
    for (const [n, t] of traces) if (t.graph.nodes.length <= 3) expect(why[n]).toMatch(/^This trace has only \d points?$/);
  });
});

describe("money river", () => {
  it.each(traces)("%s: every point and line is drawn once or counted, within the box", (_, t) => {
    const r = riverLayout(t, { width: 900, height: 500 });
    const members = r.nodes.flatMap((n) => n.members).sort();
    expect(members).toEqual(t.graph.nodes.map((n) => n.id).sort());
    const drawn = r.bands.flatMap((b) => b.edges);
    expect(new Set(drawn).size).toBe(drawn.length);
    expect(drawn.length + r.skipped).toBe(t.graph.edges.length);
    const byId = new Map(t.graph.edges.map((e) => [e.id, e]));
    for (const b of r.bands) {
      expect(b.value).toBe(b.edges.reduce((s, id) => s + byId.get(id)!.equiv, 0n));
      expect(b.x1).toBeGreaterThan(b.x0);
      expect(bandPath(b)).toMatch(/^M[\d.-]+ [\d.-]+ C.* Z$/);
    }
    for (const n of r.nodes) {
      expect(n.x).toBeGreaterThanOrEqual(0);
      expect(n.x).toBeLessThanOrEqual(900);
      expect(n.y + n.h).toBeLessThanOrEqual(500 + 1);
    }
    // At most so many points of their own per column, besides the start and its smaller flows.
    for (let c = 0; c < r.columns; c++) {
      const own = r.nodes.filter((n) => n.column === c && n.style !== "other" && n.style !== "seed");
      expect(own.length).toBeLessThanOrEqual(RIVER_MAX_PER_COLUMN);
    }
    // At most so many ends of leads with points of their own; a group of ends says how many.
    expect(r.nodes.filter((n) => n.style !== "other" && n.style !== "seed" && n.lead !== null && t.graph.nodes.find((m) => m.id === n.id)?.lead).length).toBeLessThanOrEqual(RIVER_MAX_ENDS);
    for (const n of r.nodes.filter((n) => n.style === "other")) expect(n.name).toMatch(/^(Smaller flows|\d+ other endings?)$/);
  });

  it("keeps the largest ends of a busy trace and groups the others as other endings", () => {
    const busy = traces
      .map(([, t]) => t)
      .find((t) => t.graph.nodes.filter((n) => n.lead && !n.seed && n.equivIn * 100n >= t.seedAmount).length > RIVER_MAX_ENDS);
    expect(busy).toBeDefined();
    const r = riverLayout(busy!, { width: 900, height: 500 });
    const ownEnds = r.nodes.filter((n) => n.style !== "other" && n.style !== "seed" && busy!.graph.nodes.find((m) => m.id === n.id)?.lead);
    expect(ownEnds.length).toBeLessThanOrEqual(RIVER_MAX_ENDS);
    expect(ownEnds.length).toBeGreaterThan(RIVER_MAX_ENDS / 2);
    expect(r.nodes.some((n) => /^\d+ other endings?$/.test(n.name) || (n.style === "other" && n.members.some((m) => busy!.graph.nodes.find((x) => x.id === m)?.lead)))).toBe(true);
  });

  it("draws a forward trace from the start on the left, and a backward one towards the start on the right", () => {
    const f = riverLayout(btc(btcForward), { width: 800, height: 400 });
    expect(f.nodes.find((n) => n.style === "seed")!.column).toBe(0);
    const b = riverLayout(btc(btcBackward), { width: 800, height: 400 });
    expect(b.nodes.find((n) => n.style === "seed")!.column).toBe(b.columns - 1);
  });

  it("draws the bands of a backward trace too, towards the start", () => {
    for (const t of [btc(btcBackward), btc(btcFanin), btc(btcChain), account(tronSdny), account(ethBackward), account(tronBackward)]) {
      const r = riverLayout(t, { width: 800, height: 400 });
      expect(r.bands.length).toBeGreaterThan(0);
      const seed = r.nodes.find((n) => n.style === "seed")!;
      expect(r.bands.some((b) => b.target === seed.id)).toBe(true);
      expect(r.bands.some((b) => b.source === seed.id)).toBe(false);
    }
  });

  it("gives the largest path the widest band (Colonial Pipeline demo)", () => {
    const r = riverLayout(btc(btcForward), { width: 800, height: 400 });
    const fromSeed = r.bands.filter((b) => r.nodes.find((n) => n.id === b.source)!.style === "seed").sort((a, b) => b.h - a.h);
    expect(fromSeed.length).toBeGreaterThanOrEqual(2);
    expect(fromSeed[0]!.h / fromSeed[1]!.h).toBeGreaterThan(5);
  });
});

describe("board views", () => {
  it("keeps the river as a chosen view", () => {
    expect(parseBoardView("river")).toBe("river");
    expect(parseBoardView("sankey")).toBeNull();
  });

  it("orders the tabs Story, Graph, Route, River, 3D, keeping an Advanced choice for later", () => {
    expect(levelViews("standard")).toEqual(["story", "graph", "route", "river", "space"]);
    expect(levelViews("advanced")).toEqual(["story", "graph", "route", "river", "space", "timeline"]);
    expect(shownView("standard", "graph")).toBe("graph");
    expect(shownView("standard", "timeline")).toBe("story");
    expect(shownView("standard", "river")).toBe("river");
    expect(shownView("advanced", "graph")).toBe("graph");
  });
});

describe("the Stream (ADR-0056)", () => {
  it.each(traces)("%s: the strip's ends are the leads, each once, with their own amounts", (_, t) => {
    const r = riverLayout(t, { width: 900, height: 500 });
    const ends = riverEnds(t, r);
    expect(ends.flatMap((e) => e.leads).sort((a, b) => a - b)).toEqual(t.leads.map((_, i) => i));
    expect(ends.reduce((s, e) => s + e.equiv, 0n)).toBe(t.leads.reduce((s, l) => s + l.equiv, 0n));
    for (const e of ends) {
      expect(e.equiv).toBe(e.leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n));
      if (e.node) expect(r.nodes.some((n) => n.id === e.node)).toBe(true);
    }
    for (let i = 1; i < ends.length; i++) expect(ends[i - 1]!.equiv >= ends[i]!.equiv).toBe(true);
  });

  it("gives a band more bits the more it carries, within the limits", () => {
    expect(riverBitCount(0n, 100n)).toBe(1);
    expect(riverBitCount(1n, 0n)).toBe(1);
    expect(riverBitCount(100n, 100n)).toBe(RIVER_BITS_MOST);
    let before = 0;
    for (const v of [1n, 5n, 25n, 50n, 100n]) {
      const c = riverBitCount(v, 100n);
      expect(c).toBeGreaterThanOrEqual(Math.max(1, before));
      expect(c).toBeLessThanOrEqual(RIVER_BITS_MOST);
      before = c;
    }
  });

  it("runs the bits along the middle of a band, from where it leaves to where it arrives", () => {
    const r = riverLayout(btc(btcForward), { width: 800, height: 400 });
    for (const b of r.bands) {
      const c = bandCentre(b);
      expect(c[0]).toEqual([b.x0, b.y0 + b.h / 2]);
      expect(c.at(-1)![0]).toBeCloseTo(b.x1);
      expect(c.at(-1)![1]).toBeCloseTo(b.y1 + b.h / 2);
      for (let i = 1; i < c.length; i++) expect(c[i]![0]).toBeGreaterThanOrEqual(c[i - 1]![0]);
    }
  });
});

describe("main routes only", () => {
  it("a large trace opens on its main routes, a small one on every point", () => {
    expect(btc(btcLarge).graph.nodes.length).toBeGreaterThan(MAIN_ROUTES_FROM);
    expect(opensOnMainRoutes(btc(btcLarge))).toBe(true);
    expect(opensOnMainRoutes(btc(btcForward))).toBe(false);
  });
  it.each(traces)("%s: the start and the largest leads' ends are kept, and only they and their ways are drawn", (_, t) => {
    const only = mainRouteNodes(t);
    for (const n of t.graph.nodes.filter((x) => x.seed)) expect(only.has(n.id)).toBe(true);
    const largest = t.leads
      .map((l, i) => ({ l, i }))
      .sort((a, b) => (b.l.equiv > a.l.equiv ? 1 : b.l.equiv < a.l.equiv ? -1 : a.i - b.i))
      .slice(0, RIVER_MAIN_ROUTES);
    for (const { i } of largest) {
      const end = t.graph.nodes.find((n) => n.lead && (n.lead.index === i || n.lead.others.includes(i)));
      if (end) expect(only.has(end.id)).toBe(true);
    }
    const r = riverLayout(t, { width: 900, height: 500, only });
    for (const n of r.nodes) for (const m of n.members) expect(only.has(m)).toBe(true);
  });
  it("draws fewer points than the whole river on the large trace", () => {
    const t = btc(btcLarge);
    const all = riverLayout(t, { width: 900, height: 500 });
    const main = riverLayout(t, { width: 900, height: 500, only: mainRouteNodes(t) });
    const members = (r: typeof all) => r.nodes.reduce((k, n) => k + n.members.length, 0);
    expect(members(main)).toBeLessThan(members(all));
  });
});

describe("a calmer river (ADR-0085)", () => {
  it.each(traces)("%s: points moved towards their bands cross no more than points stacked by size", (_, t) => {
    const only = opensOnMainRoutes(t) ? mainRouteNodes(t) : null;
    const stacked = riverLayout(t, { width: 600, height: 500, only, relax: false });
    const relaxed = riverLayout(t, { width: 600, height: 500, only });
    expect(riverCrossings(relaxed)).toBeLessThanOrEqual(riverCrossings(stacked));
    // Still inside the box, and apart in each column.
    for (const n of relaxed.nodes) {
      expect(n.y).toBeGreaterThanOrEqual(-0.01);
      expect(n.y + n.h).toBeLessThanOrEqual(500 + 0.01);
      for (const m of relaxed.nodes) if (m !== n && m.column === n.column) expect(m.y + m.h <= n.y + 0.01 || n.y + n.h <= m.y + 0.01).toBe(true);
    }
  });

  it("untangles the made-up Ethereum trace, whose bands crossed when stacked by size", () => {
    const t = account(ethForward);
    expect(riverCrossings(riverLayout(t, { width: 600, height: 500, relax: false }))).toBeGreaterThan(0);
    expect(riverCrossings(riverLayout(t, { width: 600, height: 500 }))).toBe(0);
  });

  it("gives a swap at the same address a column of its own, so its bands are drawn", () => {
    const t = account(ethForward);
    const r = riverLayout(t, { width: 600, height: 500 });
    const col = (prefix: string) => r.nodes.find((n) => n.members.some((m) => m.startsWith(prefix)))!.column;
    const usdt = col("0x700f5cc07be5b4e602f7a42fc236b7a0a91d3eb1#0xdac1");
    expect(col("swap:")).toBe(usdt + 1);
    expect(col("0x700f5cc07be5b4e602f7a42fc236b7a0a91d3eb1#ETH")).toBe(usdt + 2);
    expect(r.skipped).toBe(0);
    expect(r.bands.some((b) => b.target.startsWith("swap:"))).toBe(true);
  });

  const measure = (share: string, name: string) => share.length * 9 + (name ? 6 + name.length * 7.5 : 0) + 2;
  const meet = (a: Box, b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

  it.each(traces)("%s: names never cover each other or a bar, and stay inside the picture", (_, t) => {
    const width = 900;
    const r = riverLayout(t, { width: width - 390, height: 400, nodeWidth: 8, only: opensOnMainRoutes(t) ? mainRouteNodes(t) : null });
    const box = (x: number, y: number, w: number, h: number): Box => ({ x: 190 + x, y: 28 + y, w, h });
    const bars = r.nodes.map((n) => box(n.x, n.y, 8, Math.max(n.h, 2)));
    const placed = placeLabels(
      r.nodes.map((n, i) => ({ node: n.id, share: "12.34%", name: n.name, bar: bars[i]!, spots: ["right", "above", "below", "right-above", "right-below", "left"] })),
      { width, height: r.height + 56, bars, bands: r.bands.flatMap((b) => bandBoxes(b).map((k) => box(k.x, k.y, k.w, k.h))), measure, line: 20 },
    );
    expect(placed.length).toBeGreaterThan(0);
    for (const [i, a] of placed.entries()) {
      expect(a.box.x).toBeGreaterThanOrEqual(0);
      expect(a.box.y).toBeGreaterThanOrEqual(0);
      expect(a.box.x + a.box.w).toBeLessThanOrEqual(width);
      expect(a.box.y + a.box.h).toBeLessThanOrEqual(r.height + 56);
      expect(a.box.w).toBe(measure(a.share, a.name));
      for (const b of placed.slice(i + 1)) expect(meet(a.box, b.box)).toBe(false);
      for (const bar of bars) expect(meet(a.box, bar)).toBe(false);
    }
  });

  it.each(traces)("%s: a name stays clear of the frame its point gets when it is chosen", (_, t) => {
    const r = riverLayout(t, { width: 560, height: 480 });
    const box = (x: number, y: number, w: number, h: number) => ({ x: 190 + x, y: 28 + y, w, h });
    const bars = r.nodes.map((n) => box(n.x, n.y, 8, Math.max(n.h, 2)));
    const placed = placeLabels(
      r.nodes.map((n, i) => ({ node: n.id, share: "12.34%", name: n.name, bar: bars[i]!, spots: ["right", "left", "above", "below", "right-above", "right-below"] })),
      { width: 950, height: r.height + 56, bars, bands: [], measure, line: 20 },
    );
    // The frame and half its line.
    const out = FRAME_OUT + 1;
    const barOf = new Map(r.nodes.map((n, i) => [n.id, bars[i]!]));
    for (const l of placed)
      for (const b of [barOf.get(l.node)!]) expect(meet(l.box, { x: b.x - out, y: b.y - out, w: b.w + 2 * out, h: b.h + 2 * out })).toBe(false);
  });

  it("never drops only the address that tells a name from another", () => {
    const name = "Likely service (busy wallet) TR59yF…2D2S";
    for (let room = 40; room < 420; room += 7) {
      const cut = fitName("5%", name, room, measure);
      if (cut) expect(cut).toContain("TR59yF…2D2S");
    }
  });

  it("prefers a place off the bands, and shortens a name before leaving it out", () => {
    const bar = { x: 100, y: 100, w: 8, h: 30 };
    const band = { x: 108, y: 95, w: 300, h: 40 };
    const [label] = placeLabels([{ node: "a", share: "5%", name: "Likely Example Exchange", bar, spots: ["right", "above"] }], {
      width: 400,
      height: 300,
      bars: [bar],
      bands: [band],
      measure,
      line: 20,
    });
    expect(label!.box.y + label!.box.h).toBeLessThanOrEqual(bar.y);
    expect(fitName("5%", "Likely Example Exchange", 120, measure)).toMatch(/^Likely Ex.*…$/);
    expect(fitName("5%", "Likely Example Exchange", 30, measure)).toBe("");
  });
});
