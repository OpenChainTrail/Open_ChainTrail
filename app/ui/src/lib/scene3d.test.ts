import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import btcForward from "../../fixtures/btc_trace_forward.json";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import btcLarge from "../../fixtures/btc_trace_large.json";
import btcFanin from "../../fixtures/btc_trace_fanin.json";
import btcChain from "../../fixtures/btc_trace_chain.json";
import btcAllOutputs from "../../fixtures/btc_trace_alloutputs.json";
import ethBridge from "../../fixtures/eth_trace_bridge.json";
import ethWeth from "../../fixtures/eth_trace_weth.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import { levelViews, parseBoardView } from "./boardView";
import { type Trace, fromAccount, fromBtc } from "./model";
import { SCENE_SHAPES, TOWER_BASE, TOWER_FULL, boardLayout, orbitsLayout, parseSceneKind, sceneGraph, timeAt, towerHeight, wayToStart } from "./scene3d";

const btc = (v: unknown) => fromBtc(v as TraceView);
const account = (v: unknown) => fromAccount(v as AccountTraceView);
const traces: [string, Trace][] = [
  ["Bitcoin forward", btc(btcForward)],
  ["Bitcoin backward", btc(btcBackward)],
  ["Bitcoin large fan-out", btc(btcLarge)],
  ["Bitcoin fan-in", btc(btcFanin)],
  ["Bitcoin long chain", btc(btcChain)],
  ["Bitcoin all outputs", btc(btcAllOutputs)],
  ["Ethereum bridge", account(ethBridge)],
  ["Ethereum WETH", account(ethWeth)],
  ["Ethereum forward (swap)", account(ethForward)],
  ["Ethereum backward", account(ethBackward)],
  ["Tron", account(tronSdny)],
];

describe("sceneGraph", () => {
  it.each(traces)("%s: every point is drawn once, on a tree that leads back to a start", (_, t) => {
    const g = sceneGraph(t);
    expect(g.points.length).toBe(t.graph.nodes.length);
    expect(g.left).toBe(0);
    expect(g.starts.length).toBeGreaterThan(0);
    expect(g.rows.flat().sort((a, b) => a - b)).toEqual(g.points.map((_, k) => k));
    g.points.forEach((p, k) => {
      if (g.starts.includes(k)) {
        expect(p.step).toBe(0);
        expect(p.parent).toBe(-1);
      } else {
        expect(p.step).toBeGreaterThan(0);
        expect(p.parent).toBeGreaterThanOrEqual(0);
        const way = wayToStart(g, k);
        expect(g.starts).toContain(way.points[way.points.length - 1]);
      }
      expect(p.share).toBeGreaterThanOrEqual(0);
      expect(p.share).toBeLessThanOrEqual(1);
      expect(p.shape).toBe(SCENE_SHAPES[p.style]);
    });
  });

  it.each(traces)("%s: a parent is a step nearer the start, joined by a line of the graph", (_, t) => {
    const g = sceneGraph(t);
    g.points.forEach((p, k) => {
      if (p.parentLine < 0) return;
      const l = g.lines[p.parentLine]!;
      expect([l.source, l.target].sort()).toEqual([k, p.parent].sort());
      expect(g.points[p.parent]!.step).toBeLessThan(p.step);
    });
  });

  it("only the start stands at step 0 where the report puts a transaction's outputs at hop 0", () => {
    const g = sceneGraph(btc(btcAllOutputs));
    expect(g.rows[0]).toEqual(g.starts);
    expect(g.rows[1]!.length).toBeGreaterThan(1);
  });

  it("draws dashed what is not a transfer read from the chain: change and cross-chain links", () => {
    for (const [, t] of traces) {
      for (const l of sceneGraph(t).lines) expect(l.dashed).toBe(l.edge.role.role === "change" || l.edge.role.role === "bridge");
    }
    expect(sceneGraph(btc(btcAllOutputs)).lines.some((l) => l.dashed)).toBe(true);
    expect(sceneGraph(account(ethBridge)).lines.some((l) => l.edge.role.role === "bridge")).toBe(true);
  });

  it("over the limit, keeps the largest points with their way back to the start, and counts the rest", () => {
    const t = btc(btcFanin);
    const g = sceneGraph(t, 60);
    expect(g.points.length).toBeLessThan(t.graph.nodes.length);
    expect(g.points.length).toBeGreaterThanOrEqual(60);
    expect(g.left).toBe(t.graph.nodes.length - g.points.length);
    g.points.forEach((p, k) => {
      if (!g.starts.includes(k)) expect(p.parent).toBeGreaterThanOrEqual(0);
    });
    const full = sceneGraph(t);
    const smallestKept = Math.min(...g.points.filter((p) => g.kids[g.index.get(p.id)!]!.length === 0).map((p) => p.share));
    const dropped = full.points.filter((p) => !g.index.has(p.id));
    for (const p of dropped) expect(p.share).toBeLessThanOrEqual(smallestKept);
  });

  it("times: a point's time is its earliest transfer, and the player runs from the first to the last", () => {
    const g = sceneGraph(btc(btcChain));
    expect(g.from).not.toBeNull();
    expect(timeAt(g, 0)).toBe(g.from);
    expect(timeAt(g, 1)).toBe(g.to);
    expect(timeAt(g, 2)).toBe(g.to);
    for (const l of g.lines) if (l.time !== null) expect(g.points[l.source]!.time).toBeLessThanOrEqual(l.time);
  });
});

describe("layouts", () => {
  it.each(traces)("%s: the board puts steps from left to right", (_, t) => {
    const g = sceneGraph(t);
    const b = boardLayout(g);
    expect([...b.at].every(Number.isFinite)).toBe(true);
    expect(Number.isFinite(b.depth)).toBe(true);
    g.points.forEach((p, k) => {
      expect(b.at[k * 3 + 1]).toBe(0);
      expect(Math.abs(b.at[k * 3]! - b.stripX[p.step]!)).toBeLessThan(b.stripWidth / 2);
    });
    for (let h = 1; h < b.stripX.length; h++) expect(b.stripX[h]!).toBeGreaterThan(b.stripX[h - 1]!);
  });

  it.each(traces)("%s: orbits puts each step on a wider, lower ring", (_, t) => {
    const g = sceneGraph(t);
    const o = orbitsLayout(g);
    expect([...o.at].every(Number.isFinite)).toBe(true);
    for (let h = 1; h < o.ring.length; h++) expect(o.ring[h]!).toBeGreaterThan(o.ring[h - 1]!);
    g.points.forEach((p, k) => {
      if (p.step === 0) return;
      expect(Math.hypot(o.at[k * 3]!, o.at[k * 3 + 2]!)).toBeCloseTo(o.ring[p.step]!, 3);
      expect(o.at[k * 3 + 1]).toBeCloseTo(-p.step * o.drop, 4);
    });
  });

  it("no two points of the board stand on the same spot", () => {
    for (const [, t] of traces) {
      const g = sceneGraph(t);
      const b = boardLayout(g);
      const spots = new Set(g.points.map((_, k) => `${b.at[k * 3]!.toFixed(2)},${b.at[k * 3 + 2]!.toFixed(2)}`));
      expect(spots.size).toBe(g.points.length);
    }
  });

  it("a tower is as tall as the square root of the share, from the base to the full height", () => {
    expect(towerHeight(0)).toBe(TOWER_BASE);
    expect(towerHeight(1)).toBe(TOWER_BASE + TOWER_FULL);
    expect(towerHeight(0.25)).toBe(TOWER_BASE + TOWER_FULL / 2);
  });
});

describe("the 3D tab", () => {
  it("is a view of the board at both levels, after the river", () => {
    expect(parseBoardView("space")).toBe("space");
    expect(levelViews("standard")).toEqual(["story", "river", "space", "graph", "route"]);
    expect(levelViews("advanced")).toContain("space");
  });

  it("opens on the skyline unless orbits was chosen", () => {
    expect(parseSceneKind("orbits")).toBe("orbits");
    expect(parseSceneKind(null)).toBe("skyline");
    expect(parseSceneKind("tunnel")).toBe("skyline");
  });
});
