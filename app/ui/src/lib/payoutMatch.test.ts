import { describe, expect, it } from "vitest";
import type { AccountTraceView, PayoutFound, PayoutMatchView } from "../api/types";
import trace from "../../fixtures/synthetic-eth_trace_payout_match.json";
import listedTrace from "../../fixtures/synthetic-eth_trace_payout_listed.json";
import { shortId } from "./format";
import { fromAccount } from "./model";
import { MATCHED_START_TITLE, followRoute, listedText, payoutMatchAt, payoutMatchNotes } from "./payoutMatch";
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
    expect(means).toContain('not among the facts "Check secondary source" checks');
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
      expect(n.paid).toBeNull();
      expect(n.claim).toBeNull();
      expect(n.short).not.toContain("possibly");
      expect(n.means.join(" ")).toContain("Only SideShift's records say where it paid out");
    }
  });

  it("says why the service's own list did not tell, wherever it was asked", () => {
    const why = { several: "more than one of this amount", absent: "none of this amount", hole: "was not saved without a gap", not_read: "could not be read just now" } as const;
    for (const [list_silent, words] of Object.entries(why) as [keyof typeof why, string][]) {
      const v = { ...found, list_silent };
      const at = (o: PayoutFound) => only({ ...view, payout_matches: [{ ...v, found: o }] }).means.join(" ");
      expect(at(named)).toContain(words);
      expect(at(named)).toContain("singled out by amount and time instead");
      expect(at({ status: "nothing" })).toContain(words);
      expect(at({ status: "not_read", reason: "Tron did not answer." })).toContain(words);
      const untold = only({ ...view, payout_matches: [{ ...v, found: { status: "not_listed" } }] });
      expect(untold.short).toContain("What it paid out could not be told.");
      expect(untold.means.join(" ")).toContain(words);
      expect(untold.means.join(" ")).not.toContain("What was compared");
      expect(untold.follow).toBeNull();
    }
    expect(only(view).means.join(" ")).not.toContain("own list of finished swaps");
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

describe("a payment found in SideShift's own list of swaps by its exact amount (ADR-0143)", () => {
  const listedView = listedTrace as unknown as AccountTraceView;
  const match = listedView.payout_matches![0]!;
  const listed = match.found as Extract<PayoutFound, { status: "listed" }>;
  const paid = listed.paid as Extract<typeof listed.paid, { seen: "found" }>;
  const withPaid = (more: Partial<typeof listed>, part: Partial<PayoutMatchView> = {}) =>
    payoutMatchNotes(fromAccount({ ...listedView, payout_matches: [{ ...match, ...part, found: { ...listed, ...more } }] }))[0]!;

  it("says possibly and inferred, and on whose word", () => {
    const n = withPaid({});
    expect(n.short).toBe(
      `0.1739 ETH went into SideShift, which swaps one coin for another. It was possibly paid out as 260 USDT on Ethereum, 84 seconds later, to ${shortId(paid.recipient)} (inferred): SideShift's own list of swaps has one of exactly this amount at that time.`,
    );
    // On Tron the list may count a unit that lay at the address before.
    const near = withPaid({ over: "2" }, { asset: { ...match.asset, symbol: "TRX", decimals: 6 } });
    expect(near.short).toContain("has one of this amount, give or take 0.000002 TRX, at that time.");
    expect(near.short).not.toContain("exactly");
    expect(n.cell).toMatch(/^possibly paid out as 260 USDT .*\(inferred from SideShift's own list\)$/);
    const means = n.means.join("\n");
    expect(means).toContain("worked out, not recorded");
    expect(means).toContain("The list names no address and no transaction");
    expect(means).toContain(`The payment out to ask about is ${paid.tx}.`);
    expect(n.claim).toMatchObject({ kind: "inference", heuristic: "service.payout_listed" });
    expect(n.follow).toMatchObject({ page: "atrace", chain: "ethereum", params: { hash: paid.tx, to: paid.recipient, matched: true } });
  });

  it("says what came out where the payment itself is not seen, and follows nothing", () => {
    const sol = withPaid({ coin: "SOL", network: "solana", amount: "1012.5", paid: { seen: "not_looked_for" } });
    expect(sol.short).toContain("It was possibly paid out as 1,012.5 SOL on Solana (inferred): SideShift's own list");
    expect(sol.means[0]).toContain("The payment itself was not looked for");
    const many = withPaid({ paid: { seen: "unclear", chain: "ethereum", payments: 3 } });
    expect(many.means[0]).toContain("made 3 payments of exactly that amount in that time, so which one it was cannot be told");
    const none = withPaid({ paid: { seen: "unclear", chain: "ethereum", payments: 0 } });
    expect(none.means[0]).toContain("made no payment of exactly that amount");
    const unread = withPaid({ paid: { seen: "not_read", reason: "reading Ethereum needs the free Alchemy key (Settings)" } });
    expect(unread.means[0]).toContain("could not be looked up: reading Ethereum needs the free Alchemy key");
    for (const n of [sol, many, none, unread]) {
      expect(n.short).toMatch(/possibly paid out as .* \(inferred\)/);
      expect(n.follow).toBeNull();
      expect(n.paid).toBeNull();
      expect(n.means.join(" ")).toContain(`Give it the payment into it: ${match.deposit_tx}`);
    }
  });

  it("follows and states only the traced part", () => {
    const part = { traced: (BigInt(match.amount) / 2n).toString() };
    const n = withPaid({ paid: { ...paid, traced: "130000000" } }, part);
    expect(n.follow).toMatchObject({ params: { share: "130000000" } });
    expect(n.means.join(" ")).toContain("only that part of what came out stands for the traced money");
  });

  it("writes the list's amounts and networks for a reader", () => {
    expect(listedText({ coin: "USDT", network: "bsc", amount: "1436.546048" })).toBe("1,436.546048 USDT on BNB Smart Chain");
    expect(listedText({ coin: "LTC", network: "litecoin", amount: "0.5" })).toBe("0.5 LTC on Litecoin");
    expect(listedText({ coin: "USDE", network: "ethereum", amount: "11278.92200669155699402" })).toBe("11,278.92 USDE on Ethereum");
    expect(listedText({ coin: "BTC", network: "bitcoin", amount: "0.00015772" })).toBe("0.00015772 BTC on Bitcoin");
    expect(listedText({ coin: "X", network: "somewhere", amount: "7" })).toBe("7 X on somewhere");
  });

  it("is in both reports, with the payment out where it is known", () => {
    const full = text(traceBlocks(listedView));
    expect(full).toContain("Possibly paid out by SideShift");
    expect(full).toContain("possibly paid out as 260 USDT on Ethereum");
    expect(JSON.stringify(shortReport(listedView, {}).blocks)).toContain(paid.tx);
  });
});
