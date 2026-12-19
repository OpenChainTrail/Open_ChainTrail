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
  bandCentre,
  bandPath,
  mainRouteNodes,
  opensOnMainRoutes,
  riverBitCount,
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

  it("orders the tabs Story, Graph, Route, River, 3D (review 5, m2), keeping an Advanced choice for later", () => {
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

describe("main routes only (review 5, m2)", () => {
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
