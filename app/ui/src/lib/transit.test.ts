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
import { leadPath } from "./graph";
import { TRANSIT_LINE_MAX, TRANSIT_LINE_MIN, TRANSIT_MAX_LINES, transitGeometry, transitLayout } from "./transit";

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

describe("transit map (ADR-0056)", () => {
  it.each(traces)("%s: a line's share is its end point's, and says how many leads are in it", (_, t) => {
    const forward = t.direction === "forward";
    const byId = new Map(t.graph.nodes.map((n) => [n.id, n]));
    for (const line of transitLayout(t).lines) {
      const at = byId.get(line.stations[forward ? line.stations.length - 1 : 0]!)!.lead!;
      const own = t.leads[line.lead]!.equiv;
      // Review 5: two coins at one address read as "16.90%" on the map and "10.00%" below.
      expect(line.leads).toBe(at.equiv > own ? at.others.length + 1 : 1);
      expect(line.equiv).toBe(at.equiv > own ? at.equiv : own);
    }
  });
  it("counts the two coins at rest at one address of the large fan-out", () => {
    expect(transitLayout(btc(btcLarge)).lines.some((l) => l.leads === 2)).toBe(true);
  });

  it.each(traces)("%s: each line is one lead's own way between the start and its end", (_, t) => {
    const l = transitLayout(t);
    expect(l.lines.length).toBeLessThanOrEqual(TRANSIT_MAX_LINES);
    const forward = t.direction === "forward";
    const byId = new Map(t.graph.nodes.map((n) => [n.id, n]));
    const edges = new Map(t.graph.edges.map((e) => [e.id, e]));
    const ends = new Set<string>();
    for (const line of l.lines) {
      const end = line.stations[forward ? line.stations.length - 1 : 0]!;
      const lead = byId.get(end)!.lead!;
      expect(lead.index === line.lead || lead.others.includes(line.lead)).toBe(true);
      // The other end of the line is the start of the trace.
      expect(byId.get(line.stations[forward ? 0 : line.stations.length - 1]!)!.seed).toBe(true);
      expect(ends.has(end)).toBe(false);
      ends.add(end);
      expect(line.width).toBeGreaterThanOrEqual(TRANSIT_LINE_MIN);
      expect(line.width).toBeLessThanOrEqual(TRANSIT_LINE_MAX);
      expect(new Set(line.stations).size).toBe(line.stations.length);
      // Every stretch is a transfer of the trace on the lead's way, in the direction the money moved.
      const way = leadPath(t, line.lead);
      expect(line.edges.length).toBe(line.stations.length - 1);
      line.edges.forEach((id, i) => {
        const e = edges.get(id)!;
        expect(way.edges.has(id)).toBe(true);
        expect([e.source, e.target]).toEqual([line.stations[i], line.stations[i + 1]]);
      });
      for (const s of line.stations) expect(l.stations.has(s)).toBe(true);
    }
    // Lines are in the order of what they carried, and the leads not drawn are counted.
    for (let i = 1; i < l.lines.length; i++) expect(l.lines[i - 1]!.equiv >= l.lines[i]!.equiv).toBe(true);
    expect(l.more.count).toBeLessThanOrEqual(t.leads.length);
    if (t.leads.length > 0 && l.lines.length === 0) expect(l.more.count).toBe(t.leads.length);
  });

  it.each(traces)("%s: drawn inside its box, shared stretches side by side", (_, t) => {
    const l = transitLayout(t);
    const g = transitGeometry(l, { main: 800, cross: 400 });
    expect(g.tracks.length).toBe(l.lines.length);
    g.tracks.forEach((track) => {
      expect(track.length).toBeGreaterThanOrEqual(1);
      for (const [m, c] of track) {
        expect(m).toBeGreaterThanOrEqual(-0.001);
        expect(m).toBeLessThanOrEqual(800.001);
        expect(c).toBeGreaterThanOrEqual(-TRANSIT_LINE_MAX * TRANSIT_MAX_LINES);
        expect(c).toBeLessThanOrEqual(400 + TRANSIT_LINE_MAX * TRANSIT_MAX_LINES);
      }
      // A line never runs back against the money's way.
      for (let i = 1; i < track.length; i++) expect(track[i]![0]).toBeGreaterThanOrEqual(track[i - 1]![0] - 0.001);
    });
    for (const [id, s] of g.stations) {
      expect(l.stations.has(id)).toBe(true);
      expect(s.hi).toBeGreaterThan(s.lo);
    }
  });

  it("starts every line of a forward trace at the start, and ends every line of a backward one there", () => {
    const f = transitLayout(btc(btcForward));
    expect(f.lines.length).toBeGreaterThan(0);
    for (const line of f.lines) expect(f.stations.get(line.stations[0]!)!.seed).toBe(true);
    const b = transitLayout(account(tronSdny));
    expect(b.lines.length).toBeGreaterThan(1);
    for (const line of b.lines) expect(b.stations.get(line.stations.at(-1)!)!.seed).toBe(true);
  });

  it("gives the largest line the middle lane and the full width", () => {
    const l = transitLayout(account(tronHamas));
    expect(l.stations.get(l.lines[0]!.stations.at(-1)!)!.lane).toBe(0);
    expect(l.lines[0]!.width).toBe(TRANSIT_LINE_MAX);
  });
});
