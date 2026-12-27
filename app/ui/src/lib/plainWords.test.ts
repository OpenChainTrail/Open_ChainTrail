// What the reports and the copied text say about a name's confidence, whom to write to and who asks for money.
import { describe, expect, it } from "vitest";
import type { TraceView, Verification } from "../api/types";
import ethSeveral from "../../fixtures/synthetic-eth_trace_several.json";
import colonial from "../../fixtures/btc_trace_colonial.json";
import silkroad from "../../fixtures/btc_trace_silkroad.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronInPart from "../../fixtures/tron_trace_in_part.json";
import { csvCell } from "./format";
import { buildDisplay } from "./graph";
import { saysConfidence, toTrace, weakLabelled } from "./model";
import { RECOVERY_SCAM, nextSteps, recordsFrom, requestLetter, warnsOfRecovery, whoToTell } from "./nextSteps";
import { nameNotChecked, traceReport } from "./report";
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
    expect(nameNotChecked(toTrace(colonial as never), { verification: passed })).toBeNull();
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
  it("count 1, 2, 3 without a gap, rows side by side sharing one", () => {
    const table = routeTable(toTrace(silkroad as unknown as TraceView), 0)!;
    expect(table.skipped.length).toBeGreaterThan(0);
    const steps = [...new Set(table.rows.map((r) => r.step))].sort((a, b) => a - b);
    expect(steps).toEqual(steps.map((_, i) => i + 1));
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

describe("whom to tell", () => {
  it("is said where the trace names no exchange, and not beside one, in a documented case or going backward", () => {
    const inPart = toTrace(tronInPart as never);
    expect(whoToTell(inPart)).toContain("report the theft where thefts are reported in your country");
    expect(whoToTell(ten)).toBeNull();
    expect(whoToTell(toTrace(colonial as never))).toBeNull();
    expect(whoToTell({ ...inPart, direction: "backward" })).toBeNull();
    expect(whoToTell(inPart, "service")).toBeNull();
  });
  it("an end not followed carries no mark of how sure it is", () => {
    const several = toTrace(ethSeveral as never);
    const ends = several.leads.filter((l) => l.kind.kind === "unexplored" && l.claim.kind === "fact");
    expect(ends.length).toBeGreaterThan(0);
    for (const l of ends) {
      expect(saysConfidence(l)).toBe(false);
      expect(leadMarks(several, l).join(" ")).not.toMatch(/Certain|On-chain fact/);
    }
  });
});
