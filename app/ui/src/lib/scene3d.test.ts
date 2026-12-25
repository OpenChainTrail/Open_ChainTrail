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
import { buildDisplay } from "./graph";
import { type Trace, fromAccount, fromBtc, namedByWeak } from "./model";
import { drawnName, traceNames } from "./names";
import { traceMark } from "./join";
import { BITS_MOST, MAIN_ROUTES, ORBIT_BOB, ORBIT_SWAY, ORBIT_TURN, SCENE_SHAPES, bitCount, mainRoutes, orbitAt, orbitLayout, playMoment, sceneGraph, timeAt, tourEnds, wayToStart } from "./scene3d";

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
  it.each(traces)("%s: every point name matches the Graph tab's shared name", (_, t) => {
    const g = sceneGraph(t);
    const names = traceNames(t);
    const display = buildDisplay(t, {
      minShareBp: 0,
      simplify: false,
      expanded: new Set(),
      keep: new Set(),
      keepEdges: new Set(),
    });
    const graphNames = new Map(
      display.elements
        .filter((e) => e.group === "nodes")
        .map((e) => [String(e.data?.id), String(e.data?.label).split("\n")]),
    );
    g.points.forEach((p) => {
      const shared = names.get(p.node.id) ?? p.node.label;
      const mark = p.node.followed !== undefined ? `${traceMark(p.node.followed)} ` : "";
      const sceneName = p.node.seed ? "Start" : `${mark}${drawnName(shared, namedByWeak(g.weak, p.node))}`;
      // A shared name too long for one line: the scene's ends in the short address, the graph
      // writes that address under the name's own words.
      const [first, second] = graphNames.get(p.id)!;
      // The graph's start also says its address beside the word.
      if (first === sceneName || (p.node.seed && first!.startsWith("Start "))) return;
      // A service no label names says which one beside what it is, in place of its bracket.
      if (p.node.category === "unknown_service" && first!.startsWith(`${mark}${shared.replace(/\s*\([^)]*\)|, owner unknown/, "")}`)) return;
      expect(sceneName.endsWith(` ${second}`)).toBe(true);
      // (Beside the address the scene leaves out what the name is, in brackets.)
      expect(first!.startsWith(sceneName.slice(0, -second!.length - 1).replace(/…$/, ""))).toBe(true);
    });
  });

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

describe("Deep Orbit", () => {
  it.each(traces)("%s: each step is a wider, lower ring, and a point stands on its own step's ring", (_, t) => {
    const g = sceneGraph(t);
    const o = orbitLayout(g);
    for (const a of [o.angle, o.radius, o.height]) expect([...a].every(Number.isFinite)).toBe(true);
    for (let h = 1; h < o.ring.length; h++) expect(o.ring[h]!).toBeGreaterThan(o.ring[h - 1]!);
    g.points.forEach((p, k) => {
      if (p.step === 0) return;
      // On its ring, or in one of the lanes beside it on a crowded ring: never as far as the next ring.
      expect(Math.abs(o.radius[k]! - o.ring[p.step]!)).toBeLessThan(o.gap / 2);
      expect(Math.abs(o.height[k]! + p.step * o.drop)).toBeLessThan(2);
    });
  });

  it("no two points stand on the same spot", () => {
    for (const [, t] of traces) {
      const g = sceneGraph(t);
      const o = orbitLayout(g);
      const spots = new Set(g.points.map((_, k) => `${(Math.cos(o.angle[k]!) * o.radius[k]!).toFixed(2)},${(Math.sin(o.angle[k]!) * o.radius[k]!).toFixed(2)},${o.height[k]!.toFixed(2)}`));
      expect(spots.size).toBe(g.points.length);
    }
  });

  it("the motion keeps every point on its ring and in its order: rings turn together and only sway", () => {
    const g = sceneGraph(btc(btcAllOutputs));
    const o = orbitLayout(g);
    const at = { x: 0, y: 0, z: 0 };
    const rest = { x: 0, y: 0, z: 0 };
    for (const seconds of [0, 3.7, 60, 1234.5]) {
      g.points.forEach((_, k) => {
        orbitAt(o, g, k, seconds, at);
        expect(Math.hypot(at.x, at.z)).toBeCloseTo(o.radius[k]!, 3);
        expect(Math.abs(at.y - o.height[k]!)).toBeLessThanOrEqual(ORBIT_BOB + 1e-6);
        // Turned back by the common turn, a point is within the sway of where it stands at rest.
        const turned = Math.atan2(at.z, at.x) - seconds * ORBIT_TURN;
        rest.x = Math.cos(o.angle[k]!);
        rest.z = Math.sin(o.angle[k]!);
        const off = Math.acos(Math.min(1, Math.max(-1, Math.cos(turned) * rest.x + Math.sin(turned) * rest.z)));
        if (o.radius[k]! > 0) expect(off).toBeLessThanOrEqual(ORBIT_SWAY + 1e-4);
      });
    }
  });

  it("main routes are the largest ends with every point on their way back to the start", () => {
    for (const [, t] of traces) {
      const g = sceneGraph(t);
      const keep = mainRoutes(g);
      for (const s of g.starts) expect(keep.has(s)).toBe(true);
      for (const k of keep) for (const j of wayToStart(g, k).points) expect(keep.has(j)).toBe(true);
      const leads = g.points.map((p, k) => (p.node.lead ? k : -1)).filter((k) => k >= 0);
      if (leads.length > 0 && leads.length <= MAIN_ROUTES) for (const k of leads) expect(keep.has(k)).toBe(true);
    }
    const big = sceneGraph(btc(btcFanin));
    expect(mainRoutes(big).size).toBeLessThan(big.points.length);
  });

  it("more bits travel a line that carried more, by the square root of its share", () => {
    expect(bitCount(0)).toBe(1);
    expect(bitCount(1)).toBe(BITS_MOST);
    expect(bitCount(0.25)).toBeGreaterThan(bitCount(0.01));
    for (let s = 0; s < 1; s += 0.05) expect(bitCount(s + 0.05)).toBeGreaterThanOrEqual(bitCount(s));
  });
});

describe("the 3D tab", () => {
  it("is a view of the board at both levels, after the river", () => {
    expect(parseBoardView("space")).toBe("space");
    expect(levelViews("standard")).toEqual(["story", "graph", "route", "river", "space"]);
    expect(levelViews("advanced")).toContain("space");
  });
});

describe("Follow the money", () => {
  it("ends when its lead is no longer the one chosen", () => {
    expect(tourEnds(2, 2)).toBe(false);
    expect(tourEnds(2, 3)).toBe(true);
    expect(tourEnds(2, null)).toBe(true);
  });
});

describe("Play over time", () => {
  it("goes on from where it was paused, from the start only at the end", () => {
    expect(playMoment(400, 0, 10_000)).toBe(400);
    expect(playMoment(400, 5_000, 10_000)).toBe(900);
    expect(playMoment(400, 9_000, 10_000)).toBe(1000);
    expect(playMoment(1000, 0, 10_000)).toBe(0);
    expect(playMoment(1000, 5_000, 10_000)).toBe(500);
  });
});
