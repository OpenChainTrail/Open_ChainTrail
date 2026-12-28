// What the reports and the copied text say about a name's confidence, whom to write to and who asks for money.
import { describe, expect, it } from "vitest";
import type { TraceView, Verification } from "../api/types";
import ethSeveral from "../../fixtures/synthetic-eth_trace_several.json";
import colonial from "../../fixtures/btc_trace_colonial.json";
import alloutputs from "../../fixtures/btc_trace_alloutputs.json";
import silkroad from "../../fixtures/btc_trace_silkroad.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronInPart from "../../fixtures/tron_trace_in_part.json";
import { isBusyOnly } from "./leadNames";
import { csvCell } from "./format";
import { buildDisplay } from "./graph";
import { saysConfidence, toTrace, weakLabelled } from "./model";
import { transferBlocks } from "./reportParts";
import { transfersTable } from "./workbook";
import { RECOVERY_SCAM, nextSteps, recordsFrom, requestLetter, warnsOfRecovery, whoToTell } from "./nextSteps";
import { nameNotChecked, traceReport } from "./report";
import { namesNobody, storyAnswer } from "./story";
import { OWN_NOTES, REPORT_SECTIONS } from "./reportSections";
import { COMPACT_SERVICES, shortReport, shortRequestBlocks } from "./reportShort";
import { routeTable } from "./routeTable";
import { leadMarks } from "./spoken";

const ten = toTrace(exchange10 as never);
const tron = toTrace(tronForward as never);
const passed = { passed: true, findings: [], gaps: [], transactions: { checked: 5, agreed: 5, wrong: 0, unverified: 0 } } as unknown as Verification;

describe("a name's own confidence", () => {
  it("is not the low confidence of another label at the same address", () => {
    const weak = weakLabelled(ten);
    const end = ten.leads[0]!.address!;
    expect(weak.has(end)).toBe(true);
    const names = routeTable(ten, 0)!.rows.flatMap((r) => [r.from, r.to]);
    expect(names.filter((x) => x.address === end).some((x) => x.weak)).toBe(false);
    expect(names.some((x) => x.seed && x.weak)).toBe(true);
    const labels = buildDisplay(ten, { minShareBp: 0, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() }).elements.filter((e) => e.group === "nodes").map((e) => String(e.data.label));
    expect(labels.find((l) => l.includes("ProBit"))).not.toContain("(Low)");
    expect(labels.find((l) => l.startsWith("Start"))).toContain("(Low)");
  });

  it("is said beside a check that passed, which never covers it", () => {
    expect(nameNotChecked(ten, {})).toBeNull();
    const ctx = { recorded: { outcome: "passed", at: 1_797_000_000 } } as never;
    expect(nameNotChecked(ten, ctx)).toMatch(/^The name ProBit is an inference \(\w+ confidence\), not a fact this check covers\.$/);
    for (const doc of [shortReport(exchange10 as never, ctx, new Date(0)), traceReport(exchange10 as never, ctx, new Date(0))]) expect(JSON.stringify(doc.blocks)).toContain("The name ProBit is an inference");
    // A stop at an address a label names is a name too, and an answer that names nobody has none.
    expect(nameNotChecked(toTrace(colonial as never), { verification: passed })).toMatch(/^The name “.+” is a label \(\w+ confidence\), not a fact this check covers\.$/);
  });
});

describe("whom to ask for records", () => {
  it("stays a table however tight the page, with the three largest", () => {
    const three = shortRequestBlocks(tron, 0).find((b) => b.kind === "table");
    const services = tron.leads.filter((l) => recordsFrom(l) !== null).length;
    expect(three?.kind === "table" && three.rows.length).toBe(Math.min(COMPACT_SERVICES, services));
    const one = shortRequestBlocks(tron, 0, true).find((b) => b.kind === "table");
    expect(one?.kind === "table" && one.rows).toEqual(three?.kind === "table" ? three.rows.slice(0, 1) : null);
  });

  it("is a message to the service, not the steps written to the person", () => {
    const l = ten.leads[0]!;
    const n = nextSteps(ten, l);
    const text = requestLetter(ten, l, n, recordsFrom(l)!, ["Transaction: x"]);
    expect(text).toMatch(/^To ProBit:\n\nI am reporting a payment\./);
    expect(text).toContain("likely ProBit's");
    expect(text).toContain("Transaction: x");
    expect(text).toContain("not proof");
    for (const s of n.steps) expect(text).not.toContain(s);
    for (const d of n.give) expect(text).toContain(`${d.label}: ${d.value}`);
  });
});

const nobody = toTrace(tronInPart as never);

describe("an answer that names nobody", () => {
  it("is known as one, and stops being one where a real part is at a named end", () => {
    const a = storyAnswer(nobody);
    expect(namesNobody(nobody, a)).toBe(true);
    const [busy, open, ...rest] = a.outcomes;
    const named = { ...open!, group: "exchange" as const, equiv: a.total / 5n };
    expect(namesNobody(nobody, { ...a, outcomes: [busy!, named, ...rest] })).toBe(false);
    expect(namesNobody(ten, storyAnswer(ten))).toBe(false);
    // Nor may a small part at a mixer, a swap or a flagged address go unsaid, named or not.
    const small = (group: "mixer" | "flagged" | "swapped" | "contract") => ({ ...a, outcomes: [busy!, { ...open!, group, equiv: a.total / 50n }] });
    for (const group of ["mixer", "flagged", "swapped"] as const) expect(namesNobody(nobody, small(group)), group).toBe(false);
    expect(namesNobody(nobody, small("contract"))).toBe(true);
    // However small its share, an end with a name is somebody to ask or to warn of.
    const at = nobody.leads.findIndex((l) => l.kind.kind === "unexplored" && !isBusyOnly(l));
    const renamed = (change: object) => ({ ...nobody, leads: nobody.leads.map((l, i) => (i === at ? { ...l, ...change } : l)) });
    const label = { entity: "Binance", category: "exchange" as const, claim: { ...nobody.leads[at]!.claim, kind: "attribution" as const } };
    for (const change of [label, { restLabel: label }, { ...label, category: "sanctioned" as const }, { possiblySays: "possibly Binance" }]) {
      const t = renamed(change) as typeof nobody;
      expect(namesNobody(t, storyAnswer(t)), JSON.stringify(change)).toBe(false);
    }
  });

  it("writes no letter without a recipient at its ends", () => {
    const l = nobody.leads.find((x) => isBusyOnly(x) && recordsFrom(x) !== null)!;
    const n = nextSteps(nobody, l);
    const text = requestLetter(nobody, l, n, recordsFrom(l)!, ["Transaction: x"]);
    expect(text).toMatch(/^A payment I am reporting:/);
    expect(text).not.toMatch(/^To |whoever runs|this address is yours/m);
    expect(text).toContain("Please find out who runs that address.");
    for (const d of n.give) expect(text).toContain(`${d.label}: ${d.value}`);
  });
});

describe("the warning about paying again", () => {
  it("is in both reports of a person's own payment, never in a documented case or a backward trace", () => {
    expect(warnsOfRecovery(tron)).toBe(true);
    for (const doc of [shortReport(tronForward as never, {}, new Date(0)), traceReport(tronForward as never, {}, new Date(0))]) expect(JSON.stringify(doc.blocks)).toContain(RECOVERY_SCAM);
    expect(warnsOfRecovery(toTrace(colonial as never))).toBe(false);
    expect(warnsOfRecovery({ ...tron, direction: "backward" })).toBe(false);
    expect(warnsOfRecovery(tron, "service")).toBe(false);
  });
});

describe("the route's steps at Standard", () => {
  it("traced back, are the trace's own numbers in the Story, the Route tab, the reports and the workbook", () => {
    const t = toTrace(silkroad as unknown as TraceView);
    const table = routeTable(t, 0)!;
    const numbers = new Map(transfersTable(t).rows.map((r) => [`${r[1]} ${r[3]}`, r[0]]));
    for (const r of table.rows) {
      const own = t.flows.filter((f) => f.txid === r.txid && f.hop === r.hop);
      expect(own.length).toBeGreaterThan(0);
      for (const f of own) expect(numbers.get(`${f.txid} ${f.from ?? ""}`)).toBe(r.step);
    }
    const printed = JSON.stringify(transferBlocks(t));
    expect(printed).toContain("which is step 1");
    expect(printed).not.toContain('["0"');
    // The payment asked about is 1, and what the table leaves out is said.
    expect(table.rows.at(-1)!.step).toBe(1);
    expect(table.skipped.length).toBeGreaterThan(0);
    for (const a of table.rows) for (const b of table.rows) expect(Math.sign(a.step - b.step)).toBe(Math.sign(a.hop - b.hop));
  });
});

describe("a case report", () => {
  it("leaves the person's own notes out until they are ticked", () => {
    expect([...OWN_NOTES].sort()).toEqual(["item_notes", "notes"]);
    for (const id of OWN_NOTES) expect(REPORT_SECTIONS.find((s) => s.id === id)!.what).toContain("left out unless ticked");
  });
});

describe("a cell that starts like a formula", () => {
  it("is plain text, in full-width signs too", () => {
    for (const c of ["=1+1", "＝1+1", " ＠SUM(A1)", "＋1", "－1"]) expect(csvCell(c)).toBe(`'${c}`);
    expect(csvCell("-0.5")).toBe("-0.5");
  });
});

describe("a busy wallet nobody has named", () => {
  it("has its own colour and its own name on the graph of every chain", () => {
    for (const v of [alloutputs, tronInPart]) {
      const t = toTrace(v as never);
      const busy = t.graph.nodes.filter((n) => !n.seed && n.lead && isBusyOnly(t.leads[n.lead.index]!));
      expect(busy.length).toBeGreaterThan(3);
      const drawn = new Map(buildDisplay(t, { minShareBp: 0, simplify: false, expanded: new Set(), keep: new Set(), keepEdges: new Set() }).elements.map((e) => [e.data.id, e]));
      const points = busy.flatMap((n) => drawn.get(n.id) ?? []);
      expect(points.length).toBeGreaterThan(3);
      for (const e of points) {
        expect(String(e.classes).split(" ")).toContain("busy");
        expect(`${e.data.label} ${e.data.said}`).toMatch(/[Bb]usy wallet/);
        expect(`${e.data.label} ${e.data.said}`).not.toMatch(/Likely service/);
      }
    }
  });
});

describe("whom to tell", () => {
  it("is said where the trace names no exchange, and not beside one, in a documented case or going backward", () => {
    const inPart = toTrace(tronInPart as never);
    expect(whoToTell(inPart)).toContain("report the theft where thefts are reported in your country");
    expect(whoToTell(ten)).toBeNull();
    expect(whoToTell(toTrace(colonial as never))).toBeNull();
    expect(whoToTell({ ...inPart, direction: "backward" })).toBeNull();
    expect(whoToTell(inPart, "service")).toBeNull();
  });
  it("is not said beside an exchange among the smaller ends either", () => {
    const inPart = toTrace(tronInPart as never);
    const last = inPart.leads.length - 1;
    const small = { ...inPart.leads[last]!, kind: { kind: "endpoint" as const }, category: "exchange" as const, title: "Reached: Kraken", claim: { kind: "attribution" as const, source: "ex-kraken", confidence: "medium" as const, url: null, as_of: null } };
    const with1 = { ...inPart, leads: [...inPart.leads.slice(0, last), small as never] };
    expect(storyAnswer(with1).way?.category).not.toBe("exchange");
    expect(whoToTell(with1)).toBeNull();
  });
  it("an end not followed carries no mark of how sure it is", () => {
    const several = toTrace(ethSeveral as never);
    const ends = several.leads.filter((l) => l.kind.kind === "unexplored" && l.claim.kind === "fact");
    expect(ends.length).toBeGreaterThan(0);
    for (const l of ends) {
      expect(saysConfidence(l)).toBe(false);
      expect(leadMarks(several, l).join(" ")).not.toMatch(/Certain|On-chain fact/);
    }
    // Nor in the report's table of leads, beside the dash for its confidence.
    const v = structuredClone(alloutputs) as unknown as TraceView;
    for (const l of v.report.leads) if (l.kind.kind === "unexplored") l.claim = { kind: "fact" };
    const table = traceReport(v).blocks.find((b) => b.kind === "table" && b.columns.some((c) => c.title === "Basis") && b.columns.some((c) => c.title === "Confidence"));
    const rows = table?.kind === "table" ? table.rows.map((r) => r.map(String)) : [];
    const open = rows.filter((r) => r.includes("–"));
    expect(open.length).toBeGreaterThan(0);
    for (const r of open) expect(r.at(-1)).toMatch(/^Amount (allocated|on-chain)$/);
  });
});
