import { describe, expect, it } from "vitest";
import type { AccountTraceView, PaysIntoView } from "../api/types";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronBackward from "../../fixtures/synthetic-tron_trace_backward.json";
import { fromAccount } from "./model";
import { paysIntoAt, paysIntoNotes, paysIntoReading } from "./paysInto";
import { paysIntoBlocks, traceBlocks } from "./report";
import { requestBlocks } from "./reportParts";
import { shortReport } from "./reportShort";
import { GLOSSARY } from "./glossary";
import { ruleFor } from "./rules";

// The made-up Tron trace with its second end (a deposit address there) as a busy wallet no
// label names, and the note the service gives for it.
const base = tronForward as unknown as AccountTraceView;
const BUSY = 1;
const view: AccountTraceView = (() => {
  const v = structuredClone(base);
  const l = v.report.leads[BUSY]!;
  l.title = "Likely service (busy wallet)";
  l.claim = { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: ["address has 2400 transactions and 5100 token transfers (busy wallet)"] };
  return v;
})();
const found: PaysIntoView = {
  address: view.report.leads[BUSY]!.address!.value,
  entity: "Binance",
  asset: { symbol: "USDT", decimals: 6, contract: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" },
  payments: 51,
  payments_to: 50,
  wallets: 2,
  amount: "15791549000000",
  amount_to: "15700000000000",
  first_time: 1_700_000_000,
  last_time: 1_702_000_000,
  more: true,
  leads: [BUSY],
  claim: {
    kind: "inference",
    heuristic: "service.pays_into",
    confidence: "low",
    evidence: ["of the first 51 payments of USDT this address made, 50 went to 2 wallets Binance lists as its own"],
  },
};
const noted = { ...view, pays_into: [found] } as AccountTraceView;
const text = (blocks: ReturnType<typeof paysIntoBlocks>) => blocks.map((b) => ("text" in b ? b.text : "")).join("\n");

describe("possibly an address at a named exchange (ADR-0100)", () => {
  it("says nothing without the note, backward, or for a lead that is not at the wallet", () => {
    expect(paysIntoNotes(fromAccount(view))).toEqual([]);
    expect(paysIntoNotes(fromAccount({ ...(tronBackward as unknown as AccountTraceView), pays_into: [found] }))).toEqual([]);
    expect(paysIntoNotes(fromAccount({ ...view, pays_into: [{ ...found, leads: [0] }] }))).toEqual([]);
    expect(paysIntoNotes(fromAccount({ ...view, pays_into: [{ ...found, leads: [99] }] }))).toEqual([]);
  });

  it("says it as a possibility, with the counts, the other reading and what to do", () => {
    const t = fromAccount(noted);
    const [n] = paysIntoNotes(t);
    expect(n!.short).toContain("is possibly an address at Binance (inferred)");
    expect(n!.short).toContain("50 of its first 51 payments of USDT went to 2 wallets Binance lists as its own");
    expect(n!.short).toContain("Ask Binance first.");
    expect(n!.cell).toBe("possibly an address at Binance (inferred, low confidence): ask Binance first");
    const all = n!.means.join(" ");
    expect(all).toContain("15,700,000.00 of 15,791,549.00 USDT");
    expect(all).toContain("between 2023-11-14 and 2023-12-08");
    expect(all).toContain("its history goes on after it");
    expect(all).toContain("a person's own wallet that forwards everything to their account at Binance looks the same");
    expect(all).toContain("No amount and no end in this result was changed");
    // Never a fact about the holder, and never without "possibly".
    expect(`${n!.short} ${all}`).not.toMatch(/\bis Binance's\b|belongs to|is owned by|\bis a Binance\b/);
    expect(paysIntoReading("OKX")).toBe("possibly an address at OKX");
    expect(paysIntoAt([n!], BUSY)).toBe(n);
    expect(paysIntoAt([n!], 0)).toBeNull();
  });

  it("all payments are said as all, and one wallet as one", () => {
    const t = fromAccount({ ...view, pays_into: [{ ...found, payments_to: 51, wallets: 1, more: false, first_time: null }] });
    const [n] = paysIntoNotes(t);
    expect(n!.short).toContain("all 51 of its first payments of USDT went to 1 wallet Binance lists as its own");
    expect(n!.means[0]).not.toContain("goes on after");
    expect(n!.means[0]).not.toContain("between");
  });

  it("changes no lead: the end keeps its name, kind and amount", () => {
    const plain = fromAccount(view);
    const t = fromAccount(noted);
    expect(t.leads.map((l) => [l.title, l.kind.kind, l.amount, l.category])).toEqual(plain.leads.map((l) => [l.title, l.kind.kind, l.amount, l.category]));
    expect(t.leads[BUSY]!.title).not.toContain("Binance");
  });

  it("is in the full report after the answer, in the records table, and in the short report in one sentence", () => {
    const t = fromAccount(noted);
    const blocks = paysIntoBlocks(t);
    expect(blocks[0]).toEqual({ kind: "heading", level: 2, text: "Possibly at Binance: a busy wallet the trace ended at" });
    expect(text(blocks)).toContain("confidence low");
    const full = traceBlocks(noted);
    const at = full.findIndex((b) => b.kind === "heading" && b.text.startsWith("Possibly at Binance"));
    const answer = full.findIndex((b) => b.kind === "heading" && b.text === "The answer");
    expect(answer).toBeGreaterThan(-1);
    expect(at).toBeGreaterThan(answer);
    const table = requestBlocks(t).find((b) => b.kind === "table");
    const cells = table && table.kind === "table" ? table.rows.map((r) => r[0]) : [];
    expect(cells.some((c) => c!.includes("Likely service (busy wallet)") && c!.includes("possibly an address at Binance (inferred, low confidence): ask Binance first"))).toBe(true);
    expect(requestBlocks(fromAccount(view)).some((b) => b.kind === "table" && b.rows.some((r) => r[0]!.includes("possibly an address at")))).toBe(false);
    const short = shortReport(noted).blocks;
    expect(short.some((b) => b.kind === "text" && b.text.includes("is possibly an address at Binance (inferred)"))).toBe(true);
    expect(traceBlocks(view).some((b) => b.kind === "heading" && b.text.startsWith("Possibly at"))).toBe(false);
  });

  it("has its rule and its glossary word", () => {
    expect(ruleFor("service.pays_into")?.name).toBe("Possibly an address at a named exchange");
    expect(GLOSSARY.some((g) => g.rules?.includes("service.pays_into"))).toBe(true);
  });
});

// The note on a Bitcoin trace (ADR-0100, addendum): the recorded trace's first busy end, with
// the note the service gives for an address whose latest payments went to a published wallet.
import btcLarge from "../../fixtures/btc_trace_large.json";
import type { TraceView } from "../api/types";
import { fromBtc } from "./model";

describe("the note on a Bitcoin trace", () => {
  const b = btcLarge as unknown as TraceView;
  const at = b.report.leads.findIndex((l) => l.claim.kind === "inference" && l.claim.heuristic === "service.busy_address" && l.address);
  const address = b.report.leads[at]!.address!.value;
  const note: PaysIntoView = {
    ...found,
    address,
    asset: { symbol: "BTC", decimals: 8, contract: null },
    payments: 11,
    payments_to: 11,
    wallets: 1,
    amount: "3970363248",
    amount_to: "3970363248",
    newest: true,
    leads: [at],
  };

  it("is said with the latest payments and the published wallets, never as the end's name", () => {
    expect(at).toBeGreaterThanOrEqual(0);
    const t = fromBtc({ ...b, pays_into: [note] });
    const [n] = paysIntoNotes(t);
    expect(n!.short).toContain("possibly an address at Binance (inferred)");
    expect(n!.short).toContain("all 11 of its latest payments of BTC went to 1 wallet Binance publishes as its own");
    expect(n!.means[0]).toContain("the newest page");
    expect(n!.means.some((m) => m.includes("does not spend from"))).toBe(true);
    expect(t.leads[at]!.title).not.toContain("Binance");
    expect(paysIntoAt([n!], at)).toBe(n);
    expect(paysIntoBlocks(t).length).toBeGreaterThan(0);
  });

  it("is not said without the service's note or without the lead it speaks of", () => {
    expect(paysIntoNotes(fromBtc(b))).toEqual([]);
    expect(paysIntoNotes(fromBtc({ ...b, pays_into: [{ ...note, leads: [9999] }] }))).toEqual([]);
  });
});
