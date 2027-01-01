import { describe, expect, it } from "vitest";
import payout from "../../fixtures/earlier/btc_trace_payout_chain.json";
import exchange from "../../fixtures/eth_trace_exchange10.json";
import type { AccountTraceView, TraceView } from "../api/types";
import { toTrace } from "./model";
import hamas from "../../fixtures/tron_trace_hamas.json";
import { leadsTable } from "./export";
import { groupedNamesNote, nameQualityNote, nameFromText, groupName, namedByCell } from "./namedBy";
import { senderText } from "./labelNotes";
import { nameOffer } from "./nextSteps";
import { traceReport } from "./report";
import { paperReport } from "./reportPaper";
import { payerField } from "./reportPayment";
import { answerBlocks } from "./reportParts";
import { shortReport } from "./reportShort";
import { ALL_SECTIONS } from "./reportSections";

/** A deposit address named after the wallet it paid into, whose own name a third party's grouping gives: the
 * record is on that other address, as the service sends it (`label_notes.names`). */
const LABELLED = "TDqSquXBgUCLYvYC4XZgrprLK589dkhSCf";
const viaNeighbour = (() => {
  const v = structuredClone(hamas) as unknown as AccountTraceView;
  const end = v.report.leads.find((l) => l.claim.kind === "inference" && l.category === "exchange")!;
  v.label_notes = {
    ...v.label_notes!,
    names: [
      {
        of: end.address!.value,
        address: LABELLED,
        label: { entity: "Binance", category: "exchange", category_name: "exchange", confidence: "medium", pack: "grouped", source: "https://example.org/ledger", as_of: null, note: null, basis: "third_party", role: null, listed_from: null, listed_to: null, caution: "The service has not confirmed it.", named_by: "Example Intelligence" },
      },
    ],
  };
  return toTrace(v);
})();

describe("a name that rests on another address's label", () => {
  const i = viaNeighbour.leads.findIndex((l) => l.claim.kind === "inference" && l.category === "exchange");
  const l = viaNeighbour.leads[i]!;

  it("says which address it is on and what it does not establish, in every place that uses the name", () => {
    expect(groupName(viaNeighbour, l)).toBe(true);
    expect(nameFromText(viaNeighbour, l)?.says).toContain(LABELLED);
    const { blocks } = traceReport(viaNeighbour, { sections: ALL_SECTIONS });
    const rows = blocks.flatMap((b) => (b.kind === "place" ? b.lines : []));
    expect(rows.some((r) => r.text.includes(LABELLED))).toBe(true);
    expect(rows.some((r) => r.label === "Caution" && r.text.includes("has not confirmed"))).toBe(true);
    const { header, rows: csv } = leadsTable(viaNeighbour);
    expect(String(csv[i]![header.indexOf("label_says")])).toContain(LABELLED);
    expect(String(csv[i]![header.indexOf("label_caution")])).toContain("has not confirmed");
    for (const r of [traceReport(viaNeighbour), shortReport(viaNeighbour)]) expect(JSON.stringify(r.blocks)).not.toMatch(/Example Intelligence|example\.org/);
  });

  it("never calls the end itself unlabelled without saying where the name is from", () => {
    expect(nameOffer(viaNeighbour, l)?.line).toMatch(/^No label is on this address itself: a label names another address Binance/);
  });
});

describe("a sender a label names", () => {
  const h = toTrace(hamas as unknown as AccountTraceView);
  it("is said beside From in the reports and in one line for the Story", () => {
    const said = senderText(h)!;
    expect(said).toMatch(/^Sent from an address labelled “.*seizure warrant.*”.*A lead, not proof of who holds it\.$/);
    expect(shortReport(h).blocks.some((b) => b.kind === "text" && b.text.includes(said))).toBe(true);
    // The report on one trace says it over the page, with how sure the label is.
    expect(paperReport(h).blocks[0]).toMatchObject({ kind: "lead", chip: { bad: true, text: expect.stringMatching(/^From an address labelled “.*seizure warrant.*” \(.*, unsure\)$/) } });
    expect(payerField(h, h.starts[0]!).field.label).toBe("From");
  });
  it("is not said backward, nor where no label names one", () => {
    expect(senderText({ ...h, direction: "backward" })).toBeNull();
    expect(senderText(toTrace(exchange as unknown as AccountTraceView))).toBeNull();
  });
});

const t = toTrace(payout as unknown as TraceView);

describe("a name of a grouping of addresses", () => {
  it("is said as a group's name, not confirmed, under the answer, in the Story and in both reports", () => {
    // Every lead at a group's name, made the whole answer: the headline then names them.
    const leads = t.leads.filter((l) => groupName(t, l));
    expect(leads.length).toBeGreaterThan(1);
    const total = leads.reduce((s, l) => s + l.equiv, 0n);
    const only = { ...t, leads, shareBase: total };
    const said = groupedNamesNote(only)!;
    expect(said).toMatch(/of a group of addresses, not confirmed by the service/);
    expect(said).toMatch(/Ask the service to confirm/);
    expect(answerBlocks(only).some((b) => b.kind === "text" && b.text.length > 20 && said.startsWith(b.text.slice(0, -1)) && b.text.endsWith("not confirmed by the service."))).toBe(true);
    const short = shortReport(only as never).blocks;
    const points = short.flatMap((b) => (b.kind === "points" ? b.items : []));
    expect(points.some((x) => x.line.includes("not confirmed this address is its own"))).toBe(true);
    // An address at another company says it for itself.
    const places = short.flatMap((b) => (b.kind === "place" ? [b.meta] : []));
    expect(places.length).toBeGreaterThan(0);
  });

  it("an unconfirmed name on the largest end is said with the first line of its caution", () => {
    // The same trace with names of a third party that did not group addresses.
    const plain = (basis: string) =>
      toTrace(JSON.parse(JSON.stringify(payout), (k, v) => (k === "named_by" ? null : k === "basis" && v ? basis : v)) as TraceView);
    const said = nameQualityNote(plain("third_party"));
    expect(said).toMatch(/^How sure the name “HitBTC” is.*: .+ A lead, not proof\.$/);
    // The service's own published address needs no such line.
    expect(nameQualityNote(plain("entity_published"))).toBeNull();
  });

  it("is not said of a small part, nor of any other name", () => {
    const small = t.leads.filter((l) => groupName(t, l));
    expect(groupedNamesNote({ ...t, leads: small, shareBase: small.reduce((s, l) => s + l.equiv, 0n) * 1000n })).toBeNull();
    const e = toTrace(exchange as unknown as AccountTraceView);
    expect(groupedNamesNote(e)).toBeNull();
    for (const l of e.leads) expect(namedByCell(e, l)).toBe("");
  });
});
