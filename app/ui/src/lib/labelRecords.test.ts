// A label's own record travels with the trace (ADR-0083): who stands behind it and its caution
// reach the lead's details, the Story's lines, the reports and the exports.
import { describe, expect, it } from "vitest";
import type { LabelView, TraceView } from "../api/types";
import colonial from "../../fixtures/earlier/btc_trace_colonial.json";
import backward from "../../fixtures/btc_trace_backward.json";
import { leadsTable } from "./export";
import { labelRecord, toTrace, traceLabels } from "./model";
import { type Block, traceReport } from "./report";
import { storyRoute } from "./story";
import { labelsTable } from "./workbook";

const DARKSIDE = "bc1q7eqww9dmm9p48hx5yz5gcvmncu65w43wfytpsf";
const BITFINEX = "1Kr6QSydW9bFQG1mXiPNNu6WpJGmUa9i1g";
const CAUTION = "Reported by a victim or a researcher to a public tracker: not checked by anyone else.";

function label(over: Partial<LabelView>): LabelView {
  return {
    entity: "",
    category: "ransomware",
    category_name: "ransomware",
    confidence: "low",
    pack: "",
    source: "https://example.org/",
    as_of: null,
    note: null,
    basis: null,
    role: null,
    listed_from: null,
    listed_to: null,
    caution: null,
    ...over,
  };
}

/** The Colonial trace as the app now returns it: DarkSide's Low label with its caution. */
const colonialWith = {
  ...(colonial as unknown as TraceView),
  label_notes: {
    start: [],
    listings: [],
    labels: [{ address: DARKSIDE, label: label({ entity: "DarkSide", pack: "gs-ransomwhere", basis: "research", caution: CAUTION }) }],
  },
} as TraceView;

/** A trace back to a Bitcoin exchange's reserve: an end its record lists only as a lead. */
const backwardWith = {
  ...(backward as unknown as TraceView),
  label_notes: {
    start: [],
    listings: [],
    labels: [
      {
        address: BITFINEX,
        label: label({ entity: "Bitfinex", category: "exchange", category_name: "exchange", confidence: "high", pack: "gs-bitfinex-reserves", basis: "entity_published" }),
      },
    ],
  },
} as TraceView;

function text(blocks: Block[]): string {
  return blocks
    .map((b) => {
      switch (b.kind) {
        case "fields":
          return b.rows.map((r) => `${r.label}: ${r.value}`).join("\n");
        case "place":
          return [`${b.n}. ${b.title}`, b.figure, b.address ?? "", b.meta, ...b.lines.map((l) => `${l.label}: ${l.text}`)].join("\n");
        case "table":
          return b.rows.map((r) => r.join(" | ")).join("\n");
        case "heading":
        case "text":
          return b.text;
        default:
          return "";
      }
    })
    .join("\n");
}

describe("a label's record with the trace (ADR-0083)", () => {
  it("is found by the address and the pack the claim names, and only then", () => {
    const t = toTrace(colonialWith);
    const seen = t.labelsSeen.find((l) => l.address === DARKSIDE)!;
    expect(labelRecord(t, DARKSIDE, seen.claim)?.caution).toBe(CAUTION);
    // Another pack's claim, an inference, no address, a trace saved before: no record.
    expect(labelRecord(t, DARKSIDE, { ...seen.claim, source: "another-pack" } as typeof seen.claim)).toBeNull();
    expect(labelRecord(t, DARKSIDE, { kind: "fact" })).toBeNull();
    expect(labelRecord(t, null, seen.claim)).toBeNull();
    expect(labelRecord(toTrace(colonial as unknown as TraceView), DARKSIDE, seen.claim)).toBeNull();
  });

  it("lists every label the trace shows, its ends' too (a Bitcoin record lists only those passed)", () => {
    const t = toTrace(backwardWith);
    expect(t.labelsSeen.some((l) => l.address === BITFINEX)).toBe(false);
    const all = traceLabels(t);
    const end = all.find((l) => l.address === BITFINEX);
    expect(end?.entity).toBe("Bitfinex");
    expect(end?.category).toBe("exchange");
    // Once each.
    expect(new Set(all.map((l) => `${l.address} ${l.claim.kind === "attribution" ? l.claim.source : ""}`)).size).toBe(all.length);
  });

  it("says a Low label as a label in the Story's lines, never the name alone", () => {
    const t = toTrace(colonialWith);
    const steps = t.leads.flatMap((_, i) => storyRoute(t, i)?.steps ?? []);
    const step = steps.find((s) => s.text.includes(DARKSIDE.slice(0, 8)));
    expect(step).toBeDefined();
    expect(step!.text).toContain("an address labelled “DarkSide” (Low, ");
    expect(step!.text).not.toMatch(/from DarkSide \(/);
    expect(step!.line).toContain("DarkSide (Low)");
  });

  it("puts who stands behind a lead's label in the report, and its caution", () => {
    const doc = text(traceReport(backwardWith).blocks);
    expect(doc).toContain("Bitfinex lists this address as its own");
    expect(doc).toMatch(/Labelled addresses the trace met/);
    expect(doc).toMatch(new RegExp(`${BITFINEX} \\| stopped here \\| Label from gs-bitfinex-reserves, high confidence.* \\(own list\\)`));
    const withCaution = text(traceReport(colonialWith).blocks);
    expect(withCaution).toContain(`Caution: ${CAUTION}`);
  });

  it("gives the Excel labels sheet its ends, and a caution column in it and the leads' table", () => {
    const sheet = labelsTable(backwardWith);
    expect(sheet.header.slice(-2)).toEqual(["stated_by", "caution"]);
    const row = sheet.rows.find((r) => r[0] === BITFINEX);
    expect(row?.[3]).toBe("stopped here");
    expect(String(row?.[9])).toContain("Bitfinex lists this address as its own");
    const dark = labelsTable(colonialWith).rows.find((r) => r[0] === DARKSIDE);
    expect(dark?.[10]).toBe(CAUTION);
    const leads = leadsTable(backwardWith);
    const at = leads.header.indexOf("label_stated_by");
    expect(leads.header[at + 1]).toBe("label_caution");
    const lead = leads.rows.find((r) => r[leads.header.indexOf("address")] === BITFINEX);
    expect(String(lead?.[at])).toContain("Bitfinex lists this address as its own");
  });
});
