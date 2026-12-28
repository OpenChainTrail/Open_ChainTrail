import { describe, expect, it } from "vitest";
import hamas from "../../fixtures/tron_trace_hamas.json";
import type { AccountTraceView, CompanyLinkView } from "../api/types";
import { shortCautions } from "./reportShort";
import { askedFor, contactTeam, linkedNotes, linksAt } from "./links";
import { type MLead, type Trace, toTrace } from "./model";
import { nextSteps, requestLetter } from "./nextSteps";
import { traceReport } from "./report";
import { answerBlocks } from "./reportParts";

const link = (kind: CompanyLinkView["kind"], text: string, ask: string[] = []): CompanyLinkView => ({ kind, text, ask, sources: ["https://www.example.org/news"], checked: "2026-12-26" });

/** The recorded trace with its largest named end renamed, and that name's label carrying `links`. */
function endingAt(entity: string, links: CompanyLinkView[]): { t: Trace; l: MLead } {
  const v = structuredClone(hamas) as unknown as AccountTraceView;
  const end = [...v.report.leads].filter((l) => l.claim.kind === "inference" && l.category === "exchange").sort((a, b) => (BigInt(b.amount) > BigInt(a.amount) ? 1 : -1))[0]!;
  v.label_notes = {
    ...v.label_notes!,
    names: [
      {
        of: end.address!.value,
        address: "TDqSquXBgUCLYvYC4XZgrprLK589dkhSCf",
        label: { entity, category: "exchange", category_name: "exchange", confidence: "medium", pack: "p", source: "https://example.org", as_of: null, note: null, basis: "derived", role: null, listed_from: null, listed_to: null, links },
      },
    ],
  };
  const t = toTrace(v);
  return { t, l: t.leads.find((x) => x.address === end.address!.value)! };
}

const SHARED = link("shares_wallet", "HitBTC and Changelly appear to use this wallet together.", ["HitBTC", "Changelly"]);
const TRADES = link("trades_through", "Changelly has traded its customers' coins at HitBTC.");

describe("the short report's cautions", () => {
  it("say which company the one named has to do with", () => {
    const { t } = endingAt("Changelly", [SHARED]);
    expect(shortCautions(t, {}, null).map((x) => `${x.line} ${x.text}`.trim())).toContain(SHARED.text);
  });
});

describe("a company linked to the one an end is named after", () => {
  it("is said under the answer, in the report and at the end, with no source", () => {
    const { t, l } = endingAt("Changelly", [TRADES]);
    expect(linkedNotes(t)).toEqual([{ ...TRADES, sources: [] }]);
    const small = answerBlocks(t).flatMap((b) => (b.kind === "text" ? [b.text] : []));
    expect(small).toContain(TRADES.text);
    const rows = traceReport(t).blocks.flatMap((b) => (b.kind === "place" ? b.lines : []));
    expect(rows.find((r) => r.label === "Linked company")?.text).toContain(TRADES.text);
    // The company named is still the one to ask.
    expect(askedFor(t, l, "Changelly")).toEqual(["Changelly"]);
  });

  it("asks both where the ledger does not tell the two apart", () => {
    const { t, l } = endingAt("HitBTC or Changelly", [SHARED]);
    const n = nextSteps(t, l);
    expect(n.steps.join(" ")).toContain("Contact the compliance teams of both HitBTC and Changelly (exchanges list a contact for this on their website) and ask");
    expect(requestLetter(t, l, "exchange")).toMatch(/^To HitBTC \(send the same letter to Changelly\):/);
  });

  it("asks a renamed company under its name of today", () => {
    const { t, l } = endingAt("Huobi", [link("renamed", "Huobi is called HTX since September 2023: ask HTX.", ["HTX"])]);
    const n = nextSteps(t, l);
    expect(n.steps.join(" ")).toContain("Contact HTX's compliance team");
    expect(requestLetter(t, l, "exchange")).toMatch(/^To HTX:/);
  });

  it("says where coins go next only to somebody following them forward", () => {
    const { t, l } = endingAt("Changelly", [TRADES, SHARED]);
    expect(linksAt({ ...t, direction: "backward" }, l)).toEqual([{ ...SHARED, sources: [] }]);
  });

  it("changes nothing where nothing is on record", () => {
    const { t, l } = endingAt("Binance", []);
    expect(linkedNotes(t)).toEqual([]);
    expect(contactTeam(askedFor(t, l, "Binance"))).toBe("Contact Binance's compliance team");
  });
});
