import { describe, expect, it } from "vitest";
import type { AccountTraceView, FeePayerView } from "../api/types";
import demo from "../../fixtures/synthetic-tron_trace_fee_payer.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import { feePayerAt, feePayerNotes, feePayerReading } from "./feePayer";
import { GLOSSARY } from "./glossary";
import { fromAccount } from "./model";
import { feePayerBlocks, traceBlocks } from "./report";
import { requestBlocks } from "./reportParts";
import { shortReport } from "./reportShort";
import { ruleFor } from "./rules";

// The made-up payment that still lies at an address an exchange's wallet lent energy to, as the service answers.
const view = demo as unknown as AccountTraceView;
const found = view.fee_payer![0]!;
const withNote = (f: Partial<FeePayerView>) => fromAccount({ ...view, fee_payer: [{ ...found, ...f }] });

// The made-up trace whose second end is a likely deposit address no label names.
const moved = structuredClone(tronForward) as unknown as AccountTraceView;
moved.fee_payer = [{ ...found, address: moved.report.leads[1]!.address!.value, leads: [1] }];

describe("possibly a deposit address, by who pays its fees (ADR-0150)", () => {
  it("says that the money still lies there, why, and to ask soon", () => {
    const t = fromAccount(view);
    const [n] = feePayerNotes(t);
    expect(n!.resting).toBe(true);
    expect(n!.title).toBe("Possibly a deposit address of Example Exchange");
    expect(n!.short).toContain("still lies at");
    expect(n!.short).toContain("possibly a customer's deposit address at Example Exchange (inferred)");
    expect(n!.short).toContain("Its fees are paid by a wallet that serves only Example Exchange's addresses.");
    expect(n!.short).toContain("It has not been moved on yet. Ask Example Exchange soon.");
    expect(n!.cell).toBe("possibly a deposit address of Example Exchange (inferred, medium confidence): ask Example Exchange soon");
    expect(n!.means.join(" ")).toContain("in 19 periods between 2025-06-03 and 2026-12-23. It lent to 41,250 addresses");
    // Never a fact about the holder, never the customer, never that the company has the money.
    expect(`${n!.short} ${n!.means.join(" ")}`).not.toMatch(/\bis Example Exchange's\b|belongs to Example|has the money|is a deposit address/);
    expect(feePayerAt([n!], 0)).toBe(n);
    expect(feePayerAt([n!], 1)).toBeNull();
  });

  it("names a payment processor as the one who can say, not as the holder", () => {
    for (const category of ["payment_processor", "wallet_service"] as const) {
      const [n] = feePayerNotes(withNote({ category, entity: "Example Pay" }));
      expect(n!.title).toBe("Possibly a payment address run with Example Pay");
      expect(n!.short).toContain("The shop or service behind it is not known. Example Pay can say who it is.");
      expect(n!.short).not.toContain("deposit address");
    }
    expect(feePayerReading(found)).toBe("possibly a deposit address of Example Exchange");
  });

  it("at an end the money moved on from, it does not say the money is there", () => {
    const [n] = feePayerNotes(fromAccount(moved));
    expect(n!.resting).toBe(false);
    expect(n!.short).not.toContain("still lies");
    expect(n!.short).toContain("is possibly a deposit address of Example Exchange (inferred)");
    expect(n!.short).toContain("Ask Example Exchange first.");
  });

  it("says nothing without the note, or for a lead that is not at the address", () => {
    expect(feePayerNotes(fromAccount({ ...view, fee_payer: undefined }))).toEqual([]);
    expect(feePayerNotes(withNote({ leads: [7] }))).toEqual([]);
    expect(feePayerNotes(withNote({ address: found.lender }))).toEqual([]);
  });

  it("changes no lead: the end keeps its name, kind and amount", () => {
    const what = (v: AccountTraceView) => fromAccount(v).leads.map((l) => [l.title, l.kind.kind, l.amount, l.category]);
    expect(what(view)).toEqual(what({ ...view, fee_payer: undefined }));
    expect(fromAccount(view).leads[0]!.title).not.toContain("Example Exchange");
  });

  it("stands in every report with the lender, the loan and the level", () => {
    const blocks = feePayerBlocks(fromAccount(view));
    const said = JSON.stringify(blocks);
    for (const x of [found.lender, found.loan_tx, found.address, "Inferred, confidence medium"]) expect(said).toContain(x);
    const full = traceBlocks(view);
    const at = full.findIndex((b) => b.kind === "heading" && b.text === "Possibly a deposit address of Example Exchange");
    expect(at).toBeGreaterThan(full.findIndex((b) => b.kind === "heading" && b.text === "The answer"));
    const short = JSON.stringify(shortReport(view).blocks);
    expect(short).toContain("Ask Example Exchange soon.");
    expect(short).toContain(found.loan_tx);
    const cells = JSON.stringify(requestBlocks(fromAccount(moved)));
    expect(cells).toContain("possibly a deposit address of Example Exchange (inferred, medium confidence)");
  });

  it("has its rule and its glossary word", () => {
    expect(ruleFor("service.fee_payer")?.name).toBe("Fees paid by a wallet that serves one company");
    expect(GLOSSARY.some((g) => g.term === "Energy lender" && g.rules?.includes("service.fee_payer"))).toBe(true);
  });
});
