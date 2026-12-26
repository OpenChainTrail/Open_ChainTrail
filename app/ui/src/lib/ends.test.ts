import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import { LIST_FROM, type End, type EndFilter, endsOf, filterEnds, behind, onTheWay, routesOf } from "./ends";
import { buildDisplay, gatheredWith, isGathered, isGroupId, leadSpine, nodeForLead } from "./graph";
import { type Trace, isAtStart, leadName, toTrace } from "./model";
import { answerLead, storyAnswer } from "./story";
import { EMPTY_WORKSPACE, type Workspace, leftOut } from "./workspace";

// Every trace the demo has.
const files = import.meta.glob<{ default: unknown }>(["../../fixtures/*trace*.json"], { eager: true });
const traces: [string, Trace][] = Object.entries(files).flatMap(([path, m]) => {
  const v = m.default as { report?: { leads?: unknown[] } };
  return Array.isArray(v.report?.leads) ? [[path.replace(/.*\//, ""), toTrace(v as unknown as TraceView | AccountTraceView)] as [string, Trace]] : [];
});
const named = (name: string) => traces.find(([n]) => n === name)![1];
const all: EndFilter = { text: "", kinds: new Set(), order: "largest", within: null };
const nameIn = (t: Trace) => (e: End) => leadName(t.leads[e.leads[0]!]!, false);

const drawn = (t: Trace, w: Workspace, mainOnly: boolean, ticked: string[] = []) => {
  const lead = answerLead(t);
  const asked = routesOf(t, [...ticked, ...w.these]);
  return buildDisplay(t, {
    minShareBp: 0,
    simplify: true,
    mainOnly,
    main: lead === null ? undefined : leadSpine(t, lead),
    expanded: new Set(),
    keep: asked.nodes,
    keepEdges: asked.edges,
    leftOut: leftOut(t, w, new Set(ticked.length ? routesOf(t, ticked).nodes : [])),
    cut: new Set(w.cut),
    gone: new Set(w.gone),
    gather: w.gather,
  });
};

it("the demo's traces are all looked at", () => {
  expect(traces.length).toBeGreaterThan(25);
  expect(traces.filter(([, t]) => endsOf(t).list.length >= LIST_FROM).length).toBeGreaterThan(5);
});

describe.each(traces)("the list of ends of %s", (_, t) => {
  const ends = endsOf(t);

  it("lets go of a ticked end with every point its route goes through, and of no other", () => {
    const ids = ends.list.map((e) => e.node);
    const inner = ids.map((id) => [...routesOf(t, [id]).nodes].find((n) => n !== id && !t.graph.nodes.find((x) => x.id === n)!.seed)).find((n) => n !== undefined);
    if (inner === undefined) return;
    const gone = behind(t, ids, [inner]);
    expect(gone.length).toBeGreaterThan(0);
    const left = ids.filter((id) => !gone.includes(id));
    expect(routesOf(t, left).nodes.has(inner)).toBe(false);
    for (const id of gone) expect(routesOf(t, [id]).nodes.has(inner)).toBe(true);
  });

  it("holds every lead once, under the Story's kinds and with their sums", () => {
    const at = ends.list.flatMap((e) => e.leads).sort((a, b) => a - b);
    expect(at).toEqual(t.leads.flatMap((l, i) => (isAtStart(l) || !nodeForLead(t, i) ? [] : [i])));
    for (const k of storyAnswer(t).outcomes) {
      const own = ends.list.filter((e) => e.kind === k.key);
      if (k.leads.every((i) => nodeForLead(t, i))) expect(own.reduce((s, e) => s + e.equiv, 0n)).toBe(k.leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n));
    }
    expect(new Set(ends.list.map((e) => e.key)).size).toBe(ends.list.length);
  });

  it("is found by the start of an address, whole, and by its own amount", () => {
    for (const e of ends.list.slice(0, 5)) {
      const l = t.leads[e.leads[0]!]!;
      if (l.address) expect(filterEnds(t, ends, { ...all, text: l.address.slice(0, 12).toUpperCase() }, nameIn(t))).toContain(e);
      expect(filterEnds(t, ends, { ...all, kinds: new Set([e.kind]) }, nameIn(t))).toContain(e);
      expect(filterEnds(t, ends, { ...all, within: new Set([e.node]) }, nameIn(t)).every((x) => x.node === e.node)).toBe(true);
    }
    expect(filterEnds(t, ends, { ...all, text: "nothing is called this" }, nameIn(t))).toEqual([]);
  });

  it.each([true, false])("ticked places are drawn on their own with a whole route to the start (main route only: %s)", (mainOnly) => {
    const ids = ends.list.slice(-4).map((e) => e.node);
    const d = drawn(t, EMPTY_WORKSPACE, mainOnly, ids);
    const lines = d.elements.filter((e) => e.group === "edges").map((e) => [String(e.data.source), String(e.data.target)]);
    const starts = new Set(t.graph.nodes.filter((n) => n.seed).map((n) => d.nodeOf.get(n.id)));
    for (const id of ids) {
      expect(d.nodeOf.get(id)).toBe(id);
      const seen = new Set([id]);
      const queue = [id];
      while (queue.length) {
        const at = queue.pop()!;
        for (const [a, b] of lines) {
          const [from, to] = t.direction === "forward" ? [a!, b!] : [b!, a!];
          if (to === at && !seen.has(from)) {
            seen.add(from);
            queue.push(from);
          }
        }
      }
      expect([...seen].some((x) => starts.has(x))).toBe(true);
    }
  });

  it.each([true, false])("only the routes chosen, points hidden and points gathered add up to the whole trace (main route only: %s)", (mainOnly) => {
    const seeds = new Set(t.graph.nodes.filter((n) => n.seed).map((n) => n.id));
    const ids = [...new Set(ends.list.map((e) => e.node))].filter((id) => !seeds.has(id)).slice(0, 3);
    if (ids.length < 2) return;
    const whole = (w: Workspace) => {
      const d = drawn(t, w, mainOnly);
      const noted = [...d.noted.values()].reduce((s, x) => s + x.points, 0);
      expect(d.nodeOf.size + noted + d.hidden + d.unlinked + d.leftOut).toBe(t.graph.nodes.length);
      // Every line drawn joins two points that are drawn.
      const nodes = new Set(d.elements.filter((e) => e.group === "nodes").map((e) => String(e.data.id)));
      for (const e of d.elements) if (e.group === "edges") expect(nodes.has(String(e.data.source)) && nodes.has(String(e.data.target))).toBe(true);
      return d;
    };
    const only = whole({ ...EMPTY_WORKSPACE, these: ids });
    for (const id of ids) expect(only.nodeOf.get(id)).toBe(id);
    const gone = whole({ ...EMPTY_WORKSPACE, gone: ids });
    for (const id of ids) expect(gone.nodeOf.has(id)).toBe(false);
    expect(gone.elements.some((e) => String(e.data.label).includes("hidden by you"))).toBe(true);
    const one = whole({ ...EMPTY_WORKSPACE, gather: [ids] });
    const at = one.nodeOf.get(ids[0]!)!;
    expect(isGathered(at) && isGroupId(at)).toBe(true);
    expect(gatheredWith(at)).toBe(ids[0]);
    expect(new Set(ids.map((id) => one.nodeOf.get(id)))).toEqual(new Set([at]));
    expect(String(one.elements.find((e) => e.data.id === at)!.data.label)).toContain("gathered by you");
  });
});

describe("finding in the list", () => {
  it("an amount is found by its value, never inside another", () => {
    const t = named("btc_trace_large.json");
    const ends = endsOf(t);
    const hit = (text: string) => filterEnds(t, ends, { ...all, text }, nameIn(t)).map((e) => e.equiv);
    const some = ends.list[0]!.equiv;
    const whole = `${some / 100_000_000n}.${(some % 100_000_000n).toString().padStart(8, "0")}`;
    expect(hit(whole)).toContain(some);
    // "0.3" finds 0.30 to 0.39.
    for (const sats of hit(whole.slice(0, 3))) expect(sats / 10_000_000n).toBe(some / 10_000_000n);
  });

  it("orders by name and by date", () => {
    const t = named("btc_trace_large.json");
    const ends = endsOf(t);
    const names = filterEnds(t, ends, { ...all, order: "name" }, nameIn(t)).map(nameIn(t));
    expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b)));
    const days = filterEnds(t, ends, { ...all, order: "newest" }, nameIn(t)).map((e) => t.leads[e.leads[0]!]!.first_time ?? 0);
    expect(days[0]).toBe(Math.max(...t.leads.map((l) => l.first_time ?? 0)));
  });

  it("lists a point on the way apart from the ends", () => {
    const t = named("btc_trace_large.json");
    const ends = endsOf(t);
    const way = t.graph.nodes.find((n) => !n.lead && !n.seed && n.address)!;
    expect(onTheWay(t, ends, way.address!).map((n) => n.id)).toContain(way.id);
    const end = t.leads[ends.list[0]!.leads[0]!]!.address!;
    expect(onTheWay(t, ends, end)).toEqual([]);
  });
});
