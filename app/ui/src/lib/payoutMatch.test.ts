import { describe, expect, it } from "vitest";
import type { AccountTraceView, PayoutFound, PayoutMatchView } from "../api/types";
import trace from "../../fixtures/synthetic-eth_trace_payout_match.json";
import { shortId } from "./format";
import { fromAccount } from "./model";
import { MATCHED_START_TITLE, followRoute, payoutMatchAt, payoutMatchNotes } from "./payoutMatch";
import { payoutMatchBlocks, traceBlocks } from "./report";
import { shortReport } from "./reportShort";
import { href, parseRoute } from "./route";

// The service's own output for a payment of ether into SideShift that was possibly paid out as
// USDT on Tron (crates/ct-service/src/payout_match/tests.rs writes the file).
const view = trace as unknown as AccountTraceView;
const found = view.payout_matches![0]!;
const named = found.found as Extract<PayoutFound, { status: "named" }>;
const withFound = (f: PayoutFound, more: Partial<PayoutMatchView> = {}): AccountTraceView => ({ ...view, payout_matches: [{ ...found, ...more, found: f }] });
const only = (v: AccountTraceView) => payoutMatchNotes(fromAccount(v))[0]!;
const text = (blocks: ReturnType<typeof payoutMatchBlocks>) => blocks.map((b) => ("text" in b ? b.text : "")).join("\n");

describe("the payment out possibly made for a payment into a swap service (ADR-0134)", () => {
  it("says nothing without a match, backward, or where no lead is at the service", () => {
    expect(payoutMatchNotes(fromAccount({ ...view, payout_matches: undefined }))).toEqual([]);
    expect(payoutMatchNotes(fromAccount({ ...view, report: { ...view.report, direction: "backward" } }))).toEqual([]);
    expect(payoutMatchNotes(fromAccount(withFound(named, { leads: [99] })))).toEqual([]);
  });

  it("says possibly, inferred and the chance wherever a payment out is named", () => {
    const n = only(view);
    expect(n.short).toBe(
      `0.9625 ETH went into SideShift, which swaps one coin for another. It was possibly paid out as 1,436.55 USDT on Tron, 82 seconds later, to ${shortId(named.recipient)} (inferred, 99% likely): the amount, the time and SideShift's fee fit.`,
    );
    for (const said of [n.short, n.cell]) {
      expect(said).toMatch(/possibly paid out/);
      expect(said).toContain("(inferred, 99% likely)");
    }
    const means = n.means.join("\n");
    expect(means).toContain("worked out, not recorded");
    expect(means).toContain("It can be another customer's");
    expect(means).toContain("No ledger joins the two payments");
    expect(means).toContain(`Give it the payment into it: ${found.deposit_tx}`);
    expect(means).toContain('not among the facts "Verify facts" checks');
    expect(payoutMatchAt([n], 0)).toBe(n);
    expect(payoutMatchAt([n], 1)).toBeNull();
  });

  it("says the payment in as likely too where only the contract's code names the service", () => {
    const claim = { kind: "inference" as const, heuristic: "account.deposit_code", confidence: "medium" as const, evidence: [] };
    const leads = view.report.leads.map((l) => ({ ...l, claim }));
    expect(only({ ...view, report: { ...view.report, leads } }).short).toMatch(/^0\.9625 ETH likely went into SideShift, /);
  });

  it("follows the payment out only by a link that marks where the new trace comes from", () => {
    const route = followRoute(found)!;
    expect(route).toMatchObject({ page: "atrace", chain: "tron", params: { hash: named.tx, to: named.recipient, token: named.asset.contract, share: undefined, matched: true } });
    expect(href(route)).toContain("via=payout");
    expect(parseRoute(href(route))).toMatchObject({ page: "atrace", params: { matched: true, through: undefined } });
    // A part of the payment in: the same part of the payment out.
    const part = { ...found, traced: (BigInt(found.amount) / 4n).toString(), found: { ...named, traced: "359136512" } };
    expect(followRoute(part)).toMatchObject({ params: { share: "359136512" } });
    expect(followRoute({ ...part, found: { ...named, traced: "0" } })).toBeNull();
    const btc = { ...part, found: { ...named, chain: "bitcoin" as const, traced: "5000" } };
    expect(followRoute(btc)).toMatchObject({ page: "trace", params: { txid: named.tx, share: 5000, matched: true } });
    expect(parseRoute(href(followRoute(btc)!))).toMatchObject({ page: "trace", params: { matched: true } });
  });

  it("says so where none stands out, it is too soon, or a chain was not read", () => {
    const nothing = only(withFound({ status: "nothing" }));
    expect(nothing.short).toContain("None of its payments out stands out as the one made for it.");
    const soon = only(withFound({ status: "too_soon", from: 1_798_033_979 }));
    expect(soon.short).toContain("trace again after 2026-12-23 13:52 UTC");
    const unread = only(withFound({ status: "not_read", reason: "Tron did not answer." }));
    expect(unread.short).toContain("could not be told: Tron did not answer.");
    for (const n of [nothing, soon, unread]) {
      expect(n.follow).toBeNull();
      expect(n.named).toBeNull();
      expect(n.short).not.toContain("possibly");
      expect(n.means.join(" ")).toContain("Only SideShift's records say where it paid out");
    }
  });

  it("prints the same in both reports, with the ids to ask about", () => {
    const t = fromAccount(view);
    const n = payoutMatchNotes(t)[0]!;
    const full = text(traceBlocks(view));
    expect(full).toContain("Possibly paid out by SideShift");
    expect(full).toContain(n.short);
    expect(JSON.stringify(payoutMatchBlocks(t))).toContain(named.tx);
    const short = shortReport(view, {});
    expect(text(short.blocks)).toContain(n.short);
    expect(JSON.stringify(short.blocks)).toContain(named.tx);
    expect(text(traceBlocks(view, { past: "service" }))).not.toContain("Possibly paid out by");
  });

  it("marks the reports of a trace that starts at such a payment", () => {
    expect(text(traceBlocks(view, { matched: true }))).toContain(MATCHED_START_TITLE);
    expect(text(shortReport(view, { matched: true }).blocks)).toContain(MATCHED_START_TITLE);
    expect(text(traceBlocks(view))).not.toContain(MATCHED_START_TITLE);
  });
});
