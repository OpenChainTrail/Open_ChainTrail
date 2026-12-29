import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import backward from "../../fixtures/btc_trace_backward.json";
import large from "../../fixtures/btc_trace_large.json";
import fanin from "../../fixtures/btc_trace_fanin.json";
import chain from "../../fixtures/btc_trace_chain.json";
import alloutputs from "../../fixtures/btc_trace_alloutputs.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { type DisplayOptions, NODE_SHAPES, amountQuery, arrowScale, arrowWidth, buildDisplay, defaultMinShareBp, displayPath, findNodes, labelWidth, leanEdge, leadPath, leadSpine, nodeForLead, routeToNode, smallerThanGroup } from "./graph";
import { nodeStyleKey } from "./meaning";
import { BAR_COLOURS, NODE_COLOURS } from "./reportStyle";
import synthetic from "../../fixtures/synthetic-eth_trace_forward.json";
import { leadsCsv } from "./export";
import { formatShare, formatUnits } from "./format";
import { toTrace as toTraceForTest } from "./model";

const views: [string, TraceView][] = [
  ["forward", forward as unknown as TraceView],
  ["backward", backward as unknown as TraceView],
  ["large fan-out (270 nodes)", large as unknown as TraceView],
  ["Silk Road fan-in (58 nodes)", fanin as unknown as TraceView],
  ["long chain (125 nodes)", chain as unknown as TraceView],
  ["all outputs of a batch payout", alloutputs as unknown as TraceView],
];

const defaults = (v: TraceView, keep = new Set<string>(), keepEdges = new Set<string>()): DisplayOptions => ({
  minShareBp: defaultMinShareBp(v),
  simplify: true,
  expanded: new Set(),
  keep,
  keepEdges,
});

const ids = (d: ReturnType<typeof buildDisplay>, group: "nodes" | "edges") =>
  d.elements.filter((e) => e.group === group).map((e) => String(e.data.id));

describe.each(views)("display graph: %s", (_, view) => {
  const d = buildDisplay(view, defaults(view));

  it("every drawn edge connects drawn nodes", () => {
    const nodes = new Set(ids(d, "nodes"));
    for (const e of d.elements.filter((e) => e.group === "edges")) {
      expect(nodes.has(String(e.data.source))).toBe(true);
      expect(nodes.has(String(e.data.target))).toBe(true);
    }
  });

  it("accounts for every report node (drawn, grouped or hidden)", () => {
    expect(d.nodeOf.size + d.hidden + d.unlinked).toBe(d.total);
  });

  it("never draws more than the traced amount on one line (self-transfers do not add up)", () => {
    const all = buildDisplay(view, { minShareBp: 0, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    for (const e of all.elements.filter((e) => e.group === "edges")) {
      expect(Number(e.data.amount), String(e.data.id)).toBeLessThanOrEqual(view.report.seed_amount);
    }
  });

  it("lists only a combined line's own transfers", () => {
    for (const [id, members] of d.edgeMembers) {
      for (const m of members) expect(d.edgeOf.get(m)).toBe(id);
    }
  });

  it("links every report node to the start", () => {
    expect(d.unlinked).toBe(0);
  });

  it("stays small enough to read", () => {
    expect(ids(d, "nodes").length).toBeLessThanOrEqual(45);
  });

  it("every lead, when selected, is drawn on its own with its main route", () => {
    view.report.leads.forEach((lead, i) => {
      const spine = leadSpine(view, i);
      const dd = buildDisplay(view, defaults(view, spine.nodes, spine.edges));
      const node = nodeForLead(view, i)!;
      expect(node, `lead ${i} has a node`).toBeDefined();
      // The lead is drawn on its own; every address on its main route is drawn (plain
      // pass-through runs may stay collapsed)…
      expect(dd.nodeOf.get(node.id)).toBe(node.id);
      spine.nodes.forEach((id) => {
        const shown = dd.nodeOf.get(id);
        expect(shown, `lead ${i} ${lead.title}: ${id}`).toBeDefined();
        if (shown !== id) expect(dd.groups.get(shown!)?.kind).toBe("chain");
      });
      // …joined by drawn edges, back to the start.
      const drawnEdges = new Set(ids(dd, "edges"));
      spine.edges.forEach((e) => expect(drawnEdges.has(dd.edgeOf.get(e)!)).toBe(true));
      if (lead.hops > 0) expect(spine.edges.size).toBeGreaterThan(0);
      const p = displayPath(dd, leadPath(view, i));
      p.edges.forEach((e) => expect(drawnEdges.has(e)).toBe(true));
    });
    // Every lead of a 270-point graph laid out in turn: about 2 s alone, more beside a build.
  }, 60_000);

  it("revealing a route adds no other small transfers", () => {
    const i = view.report.leads.length - 1;
    const spine = leadSpine(view, i);
    const base = buildDisplay(view, defaults(view));
    const dd = buildDisplay(view, defaults(view, spine.nodes, spine.edges));
    const minBp = defaultMinShareBp(view);
    for (const e of view.graph.edges) {
      const small = (e.amount * 10000) / view.report.seed_amount < minBp;
      if (small && !spine.edges.has(e.id)) {
        expect(dd.edgeOf.has(e.id), `small edge ${e.id}`).toBe(base.edgeOf.has(e.id));
      }
    }
  });

  it("showing everything draws every node", () => {
    const all = buildDisplay(view, { minShareBp: 0, simplify: false, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    expect(ids(all, "nodes").length).toBe(view.graph.nodes.length);
    expect(all.groups.size).toBe(0);
  });

  it("accounting balances and exports one CSV row per lead, plus fees and small branches", () => {
    const r = view.report;
    const leads = r.leads.reduce((s, l) => s + l.amount, 0);
    expect(leads + r.stats.fees + r.stats.below_threshold).toBe(r.seed_amount);
    const extra = (r.stats.fees > 0 ? 1 : 0) + (r.stats.below_threshold > 0 ? 1 : 0);
    expect(leadsCsv(view).trim().split("\r\n")).toHaveLength(r.leads.length + 1 + extra);
  });
});

describe("a point kept from a followed trace that is off the board again", () => {
  it("is not drawn, and the page is not lost over it", () => {
    const view = forward as unknown as TraceView;
    const plain = buildDisplay(view, defaults(view));
    const after = buildDisplay(view, defaults(view, new Set(["t2~a:gone"]), new Set(["t2~e0"])));
    expect([...after.nodeOf.keys()]).toEqual([...plain.nodeOf.keys()]);
  });
});

describe("all-outputs traces", () => {
  const view = alloutputs as unknown as TraceView;
  it("start from the traced transaction, and draw the largest leads by default", () => {
    const seeds = view.graph.nodes.filter((n) => n.seed);
    expect(seeds).toHaveLength(1);
    expect(seeds[0]!.kind).toBe("transaction");
    const d = buildDisplay(view, defaults(view));
    for (let i = 0; i < 4; i++) {
      const n = nodeForLead(view, i)!;
      expect(d.nodeOf.get(n.id), `lead ${i} ${view.report.leads[i]!.title}`).toBeDefined();
    }
  });
});

describe("grouping and chains", () => {
  it("groups the Silk Road wallet sweeps and opens a group on request", () => {
    const view = fanin as unknown as TraceView;
    const d = buildDisplay(view, defaults(view));
    const groups = [...d.groups.values()].filter((g) => g.kind === "group");
    expect(groups.length).toBeGreaterThan(0);
    const g = groups.sort((a, b) => b.members.length - a.members.length)[0]!;
    const opened = buildDisplay(view, { ...defaults(view), expanded: new Set([g.id]) });
    for (const m of g.members) expect(opened.nodeOf.get(m)).toBe(m);
  });

  it("collapses the long single-address chain", () => {
    const view = chain as unknown as TraceView;
    const d = buildDisplay(view, defaults(view));
    const chains = [...d.groups.values()].filter((g) => g.kind === "chain");
    expect(chains.length).toBeGreaterThan(0);
    expect(Math.max(...chains.map((c) => c.members.length))).toBeGreaterThanOrEqual(10);
  });

  it("does not light up sibling branches of the same transaction", () => {
    const view = forward as unknown as TraceView;
    const i = view.report.leads.findIndex((l) => l.address?.value === "bc1qpx7vyv5tp7dm0g475ev527krg764t73dh77gls");
    expect(i).toBeGreaterThanOrEqual(0);
    const p = leadPath(view, i);
    expect(p.nodes.has("bc1qxu83k5qkj8kcqdqqenwzn7khcw4llfykeqwg45")).toBe(true);
    expect(p.nodes.has("bc1qu57hnxf0c65fsdd5kewcsfeag6sljgfhz99zwt")).toBe(false);
  });
});

describe("funds not drawn", () => {
  it("say on the node how much moves on through hidden flows, and nothing when all is drawn", () => {
    const v = large as unknown as TraceView;
    const hidden = buildDisplay(v, { ...defaults(v), minShareBp: 500 });
    const marked = hidden.elements.filter((e) => e.group === "nodes" && /BTC hidden$/.test(String(e.data.label)));
    expect(marked.length).toBeGreaterThan(0);
    const all = buildDisplay(v, { ...defaults(v), minShareBp: 0, simplify: false });
    expect(all.elements.some((e) => e.group === "nodes" && /BTC hidden$/.test(String(e.data.label)))).toBe(false);
  });
});

describe("find in graph", () => {
  it("reads an amount as typed: its value and how many decimals", () => {
    expect(amountQuery("16.9", 8)).toEqual({ units: 1_690_000_000n, typed: 1 });
    expect(amountQuery("1,000", 8)).toEqual({ units: 100_000_000_000n, typed: 0 });
    expect(amountQuery("0,25", 8)).toEqual({ units: 25_000_000n, typed: 2 });
    expect(amountQuery("1J3Jz3FN", 8)).toBeNull();
    expect(amountQuery("1.2.3", 8)).toBeNull();
  });

  it("finds a point by an amount it received or sent, to the digits typed", () => {
    const t = toTraceForTest(large as unknown as TraceView);
    const n = t.graph.nodes.find((x) => !x.seed && x.equivIn > 10_000n)!;
    const whole = formatUnits(n.equivIn, 8, 0);
    const exact = findNodes(large as unknown as TraceView, whole);
    expect(exact[0]!.equivIn === n.equivIn || exact[0]!.equivOut === n.equivIn).toBe(true);
    // Fewer digits: every point found begins with them, the one above among them.
    const typed = whole.includes(".") ? whole.slice(0, whole.indexOf(".") + 2) : whole;
    const q = amountQuery(typed, 8)!;
    const step = 10n ** BigInt(8 - q.typed);
    const hits = findNodes(large as unknown as TraceView, typed);
    expect(hits.map((h) => h.id)).toContain(n.id);
    for (const h of hits) expect([h.equivIn, h.equivOut].some((a) => a > 0n && a - (a % step) === q.units)).toBe(true);
  });

  it("draws a found node with its route from the start", () => {
    const v = large as unknown as TraceView;
    const hits = findNodes(v, "1J3Jz3FN");
    expect(hits.length).toBeGreaterThan(0);
    const n = hits[0]!;
    const route = routeToNode(v, n.id);
    let open = new Set<string>();
    let d = buildDisplay(v, { ...defaults(v), keep: route.nodes, keepEdges: route.edges });
    // As the UI does: open what still stands in for it.
    while (d.nodeOf.get(n.id) !== n.id && open.size < 4) {
      open = new Set([...open, d.nodeOf.get(n.id)!]);
      d = buildDisplay(v, { ...defaults(v), expanded: open, keep: route.nodes, keepEdges: route.edges });
    }
    expect(d.nodeOf.get(n.id)).toBe(n.id);
    expect(ids(d, "nodes")).toContain(n.id);
  });
});

describe("arrowheads", () => {
  it("are slim: a little wider than the line, whatever its thickness", () => {
    for (const w of [1.25, 2, 4, 8, 10.25]) {
      expect(arrowWidth(w)).toBeGreaterThan(w);
      expect(arrowWidth(w)).toBeLessThan(w * 2 + 10);
      // The scale Cytoscape needs shrinks as lines grow, so heavy lines do not get big heads.
      expect(arrowScale(w)).toBeGreaterThan(0);
    }
    expect(arrowScale(10)).toBeLessThan(arrowScale(2));
  });
});

describe("a line's words", () => {
  it("say how many transfers it stands for however few of them are drawn", () => {
    const d = buildDisplay(sdny as unknown as AccountTraceView, { minShareBp: 0, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    const several = d.elements.filter((e) => e.group === "edges" && Number(e.data.count) > 1 && !/bridge/.test(String(e.data.full)));
    expect(several.length).toBeGreaterThan(4);
    for (const e of several) for (const lean of [0, 1, 2] as const) expect(leanEdge(e.data, lean).label).toContain(`(${e.data.count} tx)`);
    // Under the amount, the words stand higher over the line, and are no wider than the amount.
    const [one, two] = [leanEdge(several[0]!.data, 0), leanEdge(several[0]!.data, 1)];
    expect(two.label).toBe(one.label.replace(" (", "\n("));
    expect(two.labelDy).toBeLessThan(one.labelDy);
    expect(labelWidth(two.label)).toBeLessThan(labelWidth(one.label));
  });
  it("mark the points a label names, a warning before the rest, and no plain address", () => {
    const d = buildDisplay(sdny as unknown as AccountTraceView, { minShareBp: 0, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    const named = (re: RegExp) => d.elements.filter((e) => e.group === "nodes" && re.test(String(e.data.label))).map((e) => e.data.named);
    expect(named(/^Likely service/).every((n) => n === 0)).toBe(true);
    expect(named(/^T\w+…/).every((n) => n === 0)).toBe(true);
    expect(named(/^Defendant pro/)).toEqual([2]);
    expect(d.elements.filter((e) => /^Defendant/.test(String(e.data.label))).map((e) => String(e.data.label).split("\n")[0])).toEqual([expect.stringMatching(/ \(Low\)$/)]);
  });
});

describe("the workspace on the drawn graph (ADR-0073)", () => {
  const v = large as unknown as TraceView;
  const t = toTraceForTest(v);
  const start = t.graph.nodes.find((n) => n.seed)!;
  const fwd = t.direction === "forward";
  // A drawn point with transfers on from it, not the start.
  const plain = buildDisplay(v, { ...defaults(v), simplify: false, minShareBp: 0 });
  const middle = t.graph.nodes.find(
    (n) => !n.seed && plain.nodeOf.get(n.id) === n.id && t.graph.edges.some((e) => (fwd ? e.source : e.target) === n.id && e.source !== e.target),
  )!;

  it("draws nothing left out, never on from a hidden branch, and says the branch is hidden by you", () => {
    const outIds = new Set(t.graph.edges.filter((e) => (fwd ? e.source : e.target) === middle.id).map((e) => (fwd ? e.target : e.source)));
    const d = buildDisplay(v, { ...defaults(v), simplify: false, minShareBp: 0, leftOut: outIds, cut: new Set([middle.id]) });
    const drawn = new Set(ids(d, "nodes"));
    for (const id of outIds) expect(drawn.has(id)).toBe(false);
    expect(drawn.has(middle.id)).toBe(true);
    expect(drawn.has(start.id)).toBe(true);
    expect(d.leftOut).toBe(outIds.size);
    const el = d.elements.find((e) => e.data.id === middle.id)!;
    expect(String(el.data.label)).toMatch(/\n\+[\d,.]+ \S.* hidden by you$/);
    expect(el.classes).toContain("cut");
    // No line leaves the hidden branch's point.
    for (const e of d.elements.filter((e) => e.group === "edges")) expect(fwd ? e.data.source : e.data.target).not.toBe(middle.id);
  });

  it("a point to keep that is left out is still not drawn", () => {
    const d = buildDisplay(v, { ...defaults(v), keep: new Set([middle.id]), leftOut: new Set([middle.id]) });
    expect(ids(d, "nodes")).not.toContain(middle.id);
  });
});

describe("a point's caption", () => {
  it("prints the short address once, also where it is part of the name", async () => {
    const { default: ex10 } = await import("../../fixtures/eth_trace_exchange10.json");
    const d = buildDisplay(ex10 as never, { minShareBp: 0, simplify: false, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    for (const e of d.elements.filter((x) => x.group === "nodes")) {
      const lines = String(e.data?.label).split("\n");
      const ids = lines.flatMap((l) => l.match(/0x[0-9a-f]{2,6}…[0-9a-f]{4}/g) ?? []);
      expect(new Set(ids).size, String(e.data?.label)).toBe(ids.length);
    }
  });

  it("names a labelled start under the word Start", async () => {
    const { default: colonial } = await import("../../fixtures/btc_trace_colonial.json");
    const d = buildDisplay(colonial as never, { minShareBp: 0, simplify: false, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    const start = d.elements.find((x) => x.group === "nodes" && String(x.data?.label).startsWith("Start"))!;
    // Its label under the word and its own address under that: a labelled start says which
    // address it is, as a start no label names does, without a wider column.
    const lines = String(start.data?.label).split("\n");
    expect(lines[0]).toBe("Start");
    expect(lines[1]).toContain("DarkSide");
    expect(lines[2]).toBe("bc1q…tpsf");
    // Where only the main names are drawn, the address is beside the word.
    expect(String(start.data?.short).split("\n")[0]).toBe("Start bc1q…tpsf");
  });

  it("tells points named only by what they are apart by their address", async () => {
    const { default: sdny } = await import("../../fixtures/tron_trace_sdny.json");
    const d = buildDisplay(sdny as never, { minShareBp: 0, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    const names = d.elements.filter((x) => x.group === "nodes").map((x) => String(x.data?.short).split("\n")[0]!);
    const services = names.filter((n) => n.startsWith("Busy wallet"));
    expect(services.length).toBeGreaterThan(1);
    expect(new Set(services).size).toBe(services.length);
    for (const n of services) expect(n).toMatch(/^Busy wallet T\w+…\w+$/);
  });

  it("writes the address under points that share a name, and under a start no label names", async () => {
    const { default: colonial } = await import("../../fixtures/btc_trace_colonial.json");
    const { default: silk } = await import("../../fixtures/btc_trace_silkroad.json");
    const all = { minShareBp: 0, simplify: false, expanded: new Set<string>(), keep: new Set<string>(), keepEdges: new Set<string>() };
    const captions = (v: unknown) =>
      buildDisplay(v as never, all).elements.filter((x) => x.group === "nodes").map((x) => String(x.data?.label));
    // No two points read the same, though three share a court caption's first words.
    const c = captions(colonial);
    expect(c.filter((l) => l.startsWith("Colonial Pipeline ransom")).length).toBeGreaterThan(1);
    expect(new Set(c.map((l) => l.split("\n").slice(0, -1).join("\n"))).size).toBe(c.length);
    for (const l of c.filter((x) => x.startsWith("Colonial Pipeline ransom"))) expect(l.split("\n")[1]).toMatch(/^\w{6}…\w{4}$/);
    const start = captions(silk).find((l) => l.startsWith("Start "))!;
    expect(start.split("\n")).toHaveLength(2);
    expect(start.split("\n")[0]).toMatch(/^Start bc1q…\w{4}$/);
  });
});

describe("the end a trace stopped at, at a labelled address", () => {
  it("is drawn in the amber of its bar, and only that end", async () => {
    const { toTrace } = await import("./model");
    const colonial = (await import("../../fixtures/btc_trace_colonial.json")).default as never;
    const t = toTrace(colonial);
    const d = buildDisplay(t, { minShareBp: 0, simplify: false, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    const marked = d.elements.filter((e) => e.group === "nodes" && String(e.classes).split(" ").includes("stop-labelled"));
    expect(marked).toHaveLength(1);
    expect(String(marked[0]!.data.label)).toMatch(/Subject\s+Address/);
    expect(t.leads.filter((l) => l.stopLabel)).toHaveLength(1);
  });
});

describe("who paid, beside a trace that got no further than the address paid", () => {
  const alone = () => {
    const t = toTraceForTest(forward as unknown as TraceView);
    const seed = t.graph.nodes.find((n) => n.seed)!;
    return { ...t, graph: { ...t.graph, nodes: [seed], edges: [] } };
  };
  const paid = (v: ReturnType<typeof alone>, payer = true) => buildDisplay(v, { minShareBp: 0, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set(), payer }).elements;

  it("is drawn with the payment into the start, outside the traced graph", () => {
    const t = alone();
    const one = { ...t, starts: [{ ...t.starts[0]!, payers: { tx: "a", count: 1, addresses: ["bc1qpayer000000000000000000000000wxyz"], unnamed_inputs: 0, newly_mined: false } }] };
    const els = paid(one);
    expect(els.map((e) => e.group)).toEqual(["nodes", "nodes", "edges"]);
    expect(String(els[1]!.data.label)).toMatch(/^Paid by\nbc1q…wxyz$/);
    expect(els[2]!.data).toMatchObject({ source: els[1]!.data.id, target: els[0]!.data.id });
    // Bitcoin does not say which of several addresses paid: counted, never one of them.
    const many = { ...one, starts: [{ ...one.starts[0]!, payers: { ...one.starts[0]!.payers, count: 3 } }] };
    expect(String(paid(many)[1]!.data.label)).toBe("Paid by\n3 addresses");
  });

  it("is drawn on the board only, and never beside a trace that followed something", () => {
    expect(paid(alone(), false)).toHaveLength(1);
    const whole = toTraceForTest(forward as unknown as TraceView);
    expect(paid(whole as ReturnType<typeof alone>).some((e) => String(e.classes).includes("payer"))).toBe(false);
    // Nor where nobody is known to have paid.
    const t = alone();
    expect(paid({ ...t, starts: [{ ...t.starts[0]!, from: null, payers: null }] })).toHaveLength(1);
  });
});

it("a crime label is no danger sign: no triangle and no exclamation mark", () => {
  expect(NODE_SHAPES.crime).not.toBe("triangle");
  expect(Object.values(NODE_SHAPES)).not.toContain("triangle");
});

describe("a group that holds more than the route beside it", () => {
  const t = toTraceForTest(fanin as unknown as TraceView);
  const lead = t.leads.reduce((best, l, i) => (l.equiv > t.leads[best]!.equiv ? i : best), 0);
  const path = leadPath(t, lead)!;
  const display = (mainOnly: boolean) => buildDisplay(t, { minShareBp: 0, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set(), ...(mainOnly ? { main: path, mainOnly: true } : {}) } as Parameters<typeof buildDisplay>[1]);

  it("is known by what it holds, and the picture's line says the route's own share", () => {
    const d = display(true);
    const largest = Math.max(...d.elements.map((e) => Number(e.data.mass ?? 0)));
    expect(largest).toBeGreaterThan(Number(t.leads[lead]!.equiv));
    expect(smallerThanGroup(t, d, lead)).toBe(formatShare(t.leads[lead]!.equiv, t.shareBase));
    expect(smallerThanGroup(t, d, null)).toBeNull();
  });

  it("says that a name several ends share is a weak label's, and keeps those apart from surer ones", () => {
    const captions = (confidence: (i: number) => "low" | "medium") => {
      const group = [...display(true).groups.values()].find((g) => g.kind === "group" && g.members.length >= 6)!;
      const ends = new Map(group.members.map((m, i) => [m, confidence(i)]));
      const nodes = t.graph.nodes.map((n) => {
        const c = ends.get(n.id);
        return c && n.lead ? { ...n, address: n.id, entity: "Example Exchange", category: "exchange" as const, confidence: c, lead: { ...n.lead, kind: "endpoint" as const, category: "exchange" as const, claim: { kind: "attribution" as const, source: "example", confidence: c, as_of: null, url: null } } } : n;
      });
      const labelsSeen = nodes.flatMap((n) => (ends.has(n.id) ? [{ address: n.address, entity: "Example Exchange", category: "exchange", claim: { kind: "attribution", source: "example", confidence: ends.get(n.id), as_of: null, url: null } }] : []));
      const labelled = { ...t, labelsSeen, graph: { ...t.graph, nodes } } as unknown as typeof t;
      const d = buildDisplay(labelled, { minShareBp: 0, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set(), main: path, mainOnly: true });
      return d.elements.map((e) => String(e.data.label ?? "").split("\n")[0]!).filter((x) => x.includes("× Example")).sort();
    };
    const [all] = captions(() => "medium");
    const n = Number(all!.split(" ")[0]);
    expect(all).toBe(`${n} × Example Exchange`);
    expect(captions(() => "low")).toEqual([`${n} × Example Exchange (Low)`]);
    expect(captions((i) => (i < 3 ? "low" : "medium"))).toEqual(["3 × Example Exchange (Low)", `${n - 3} × Example Exchange`].sort());
  });
});

it("points gathered into one count money once that went from one to another through a point between them", () => {
  const t = toTraceForTest(chain as unknown as TraceView);
  const { edges, nodes } = t.graph;
  const seed = new Set(nodes.filter((n) => n.seed).map((n) => n.id));
  const from = (id: string) => edges.filter((e) => e.target === id && e.source !== id);
  const drawn = new Set(nodes.filter((n) => n.address && !n.seed).map((n) => n.id));
  // start → a → c → b, where all that c got came from a.
  const [a, b, c] = edges
    .filter((e) => !seed.has(e.source) && from(e.target).length === 1)
    .flatMap((e) => edges.filter((x) => x.source === e.target && x.target !== e.source && x.target !== e.target && from(x.target).length === 1).map((x) => [e.source, x.target, e.target] as const))
    .find(([x, y]) => drawn.has(x) && drawn.has(y))!;
  const d = buildDisplay(t, { ...defaults(chain as unknown as TraceView), minShareBp: 0, gather: [[a, b]] });
  const one = [...d.groups.values()].find((g) => g.own)!;
  expect(one.members.sort()).toEqual([a, b].sort());
  expect(one.members).not.toContain(c);
  expect(one.equiv).toBe(from(a).reduce((s, e) => s + e.equiv, 0n));
  expect(one.amounts.reduce((s, x) => s + x.amount, 0n)).toBe(from(a).reduce((s, e) => s + e.amount, 0n));
});

it("a contract no label names has a kind and a colour of its own, not a swap's and not a busy wallet's", () => {
  const eth = toTraceForTest(synthetic as unknown as TraceView);
  const at = eth.leads.findIndex((l) => l.title.startsWith("Sent to a contract"));
  expect(nodeStyleKey(nodeForLead(eth, at)!)).toBe("contract");
  expect(new Set([NODE_COLOURS.contract, NODE_COLOURS.swap, NODE_COLOURS.unidentified, NODE_COLOURS.defi]).size).toBe(3);
  expect(BAR_COLOURS.contract).toBe(NODE_COLOURS.contract);
});
