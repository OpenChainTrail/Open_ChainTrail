import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import several from "../../fixtures/synthetic-eth_trace_several.json";
import back from "../../fixtures/synthetic-eth_trace_several_backward.json";
import one from "../../fixtures/synthetic-eth_trace_forward.json";
import btcOne from "../../fixtures/btc_trace_forward.json";
import type { AccountField } from "./accountForm";
import { fromParams as accountForm, toAccountRequest } from "./accountForm";
import { type BitcoinField, fromParams as btcForm, toRequest } from "./btcForm";
import { rerunRoute } from "./cases";
import { foldSummary } from "./formFold";
import type { FieldError } from "./formError";
import { nodeForLead } from "./graph";
import { leadKindExplanation, leadKindName, stopReasonText } from "./meaning";
import { MAX_STARTS, countedTwice, fromBtc, isAtStart, leadShare, seedAmountAt, severalStarts, toTrace } from "./model";
import { backwardSummary, endingKind, nextSteps } from "./nextSteps";
import { recentEntry } from "./recent";
import { continuationTrail, href, moreUnreadable, paramsForAccountSeed, paramsForSeed, parseRoute, sameAccountTrace, sameTrace, trailSeed } from "./route";
import { startRows, startsAnswer, startsTableBlocks } from "./starts";
import { type Block, traceBlocks } from "./report";
import { routeLeads } from "./reportSections";
import { paymentBlocks } from "./reportPayment";
import { shortReport, shortRouteLead } from "./reportShort";
import { startsTable, summaryBlocks, traceWorkbook } from "./workbook";
import { leadsTable, provenance } from "./export";
import { storyAnswer, storyRoute } from "./story";
import { fromOwnPayment, moneyAnswer } from "./storyMoney";
import { accountKey, accountPlan, bitcoinPlan, bitcoinTickable } from "./tickStarts";

const fwd = () => toTrace(several as unknown as AccountTraceView);
const USD = 1_000_000n;
const H = (c: string) => c.repeat(64);

describe("a trace from several starts (ADR-0095): the model", () => {
  it("a start point stands for its own payments only, not for all the starts together", () => {
    const b = toTrace(btcOne as unknown as TraceView);
    const s = b.starts[0]!;
    const two = { ...b, seedAmount: 100n, starts: [{ ...s, txid: H("a"), address: "bc1qone", traced: 60n }, { ...s, txid: H("b"), address: "bc1qtwo", traced: 40n }] };
    const at = (address: string | null, txid: string | null) => seedAmountAt(two, { kind: "address", address, txid });
    expect([at("bc1qone", null), at("bc1qtwo", null)]).toEqual([60n, 40n]);
    // A point drawn for the transaction itself.
    expect([at(null, H("a")), at(null, H("b"))]).toEqual([60n, 40n]);
    expect(at("bc1qelse", null)).toBe(0n);
    expect(seedAmountAt(b, { kind: "address", address: s.address, txid: null })).toBe(b.seedAmount);
  });

  it("knows its starts, what they count twice, and what shares are of", () => {
    const t = fwd();
    expect(severalStarts(t)).toBe(true);
    expect(t.starts).toHaveLength(3);
    expect(t.starts.reduce((s, x) => s + x.traced, 0n)).toBe(t.seedAmount);
    expect(t.seedAmount).toBe(65_000n * USD);
    expect(countedTwice(t)).toBe(25_000n * USD);
    expect(t.shareBase).toBe(40_000n * USD);
    // The real ends, the fees and the small branches are the whole of what shares are of.
    const real = t.leads.filter((l) => !isAtStart(l)).reduce((s, l) => s + l.equiv, 0n);
    expect(real + t.fees + t.belowThreshold).toBe(t.shareBase);
  });

  it("marks every start's address, and keeps the counted-twice money off the points' ends", () => {
    const t = fwd();
    const seeds = t.graph.nodes.filter((n) => n.seed).map((n) => n.address);
    expect(new Set(seeds)).toEqual(new Set(t.starts.map((s) => s.address)));
    const i = t.leads.findIndex(isAtStart);
    for (const n of t.graph.nodes) expect(n.lead?.index === i || n.lead?.others.includes(i)).toBeFalsy();
    // Still found on the graph: at the start it reached.
    expect(nodeForLead(t, i)?.address).toBe(t.leads[i]!.address);
    // That point's own end is the money still held there, not the money counted at it.
    expect(nodeForLead(t, i)?.lead?.kind.kind).toBe("at_rest");
  });

  it("a counted-twice lead has an amount and no share; the others' shares are of the distinct amount", () => {
    const t = fwd();
    const twice = t.leads.find(isAtStart)!;
    expect(leadShare(t, twice)).toBeNull();
    expect(twice.title).toBe("Counted at another start");
    const largest = t.leads.find((l) => l.amount === 34_000n * USD)!;
    expect(leadShare(t, largest)).toBe("85.00%");
  });

  it("is one start, with the traced amount as the base, for a trace from one start", () => {
    const t = toTrace(one as unknown as AccountTraceView);
    expect(severalStarts(t)).toBe(false);
    expect(t.starts).toHaveLength(1);
    expect(t.shareBase).toBe(t.seedAmount);
    const b = fromBtc(btcOne as unknown as TraceView);
    expect(b.starts).toHaveLength(1);
    expect(b.shareBase).toBe(b.seedAmount);
    expect(startsAnswer(b)).toBeNull();
  });

  it("draws each start's own payment in a backward trace", () => {
    const t = toTrace(back as unknown as AccountTraceView);
    const seeds = t.graph.edges.filter((e) => e.role.role === "seed");
    expect(seeds).toHaveLength(2);
    expect(seeds.reduce((s, e) => s + e.amount, 0n)).toBe(t.seedAmount);
    expect(new Set(seeds.map((e) => e.txid)).size).toBe(2);
    expect(backwardSummary(t)).not.toBeNull();
  });

  it("reads a Bitcoin report's starts from its seed text and seed outputs", () => {
    const v = structuredClone(btcOne) as unknown as TraceView;
    const o = v.report.seed_outputs[0]!;
    const other = { ...o, txid: H("b"), vout: 3, amount: 700, traced: 700 };
    v.report.seed_outputs = [o, other];
    v.report.seed = `2 starts: ${o.txid}:${o.vout}; ${H("b")} → ${other.address!.value}`;
    v.report.seed_amount = o.amount + 700;
    // Part of the first start went into the second: a lead that is counted once.
    v.report.leads = [
      ...v.report.leads,
      { ...v.report.leads[0]!, kind: { kind: "unexplored", stop: { reason: "at_start" } }, title: "Not followed twice: this is a start of the trace, followed from there", amount: 500 },
    ];
    const t = fromBtc(v);
    expect(t.starts.map((s) => [s.txid, s.vout, s.amount])).toEqual([
      [o.txid, o.vout, BigInt(o.amount)],
      [H("b"), 3, 700n],
    ]);
    expect(countedTwice(t)).toBe(500n);
    expect(t.shareBase).toBe(t.seedAmount - 500n);
    expect(t.leads[t.leads.length - 1]!.title).toBe("Counted at another start");
  });
});

describe("a trace from several starts: the words", () => {
  it("says first how many and their sum, and in one sentence what is counted once", () => {
    const a = storyAnswer(fwd());
    expect(a.starts?.line).toBe("3 payments, 65,000.00 USDT in all.");
    expect(a.starts?.twice).toBe("25,000.00 USDT of that passed from one start into another, so it is counted once: 40,000.00 USDT is followed here.");
    expect(a.starts?.more.join(" ")).toContain("every share below is a share of 40,000.00 USDT");
    // The bars are the real ends and add up to the whole.
    expect(a.total).toBe(40_000n * USD);
    expect(a.outcomes.reduce((s, o) => s + o.equiv, 0n) + a.rest).toBe(a.total);
    expect(a.outcomes.some((o) => o.group === "open")).toBe(false);
    expect(a.sub).toBeNull();
    expect(a.headline).not.toMatch(/not followed/i);
  });

  it("has no overlap sentence where the starts do not meet", () => {
    const a = storyAnswer(toTrace(back as unknown as AccountTraceView));
    expect(a.starts?.line).toBe("2 payments, 35,000.00 USDT in all.");
    expect(a.starts?.twice).toBeNull();
  });

  it("never says the payments are the reader's own", () => {
    const t = fwd();
    expect(fromOwnPayment(t, null)).toBe(false);
    expect(moneyAnswer(t, storyAnswer(t), { past: null, own: true })).toBeNull();
  });

  it("words the counted-twice lead as what it is, with nothing to do there", () => {
    const t = fwd();
    const i = t.leads.findIndex(isAtStart);
    const l = t.leads[i]!;
    expect(leadKindName(l.kind, t.chain)).toBe("Counted at another start");
    expect(leadKindExplanation(l.kind, l.category, "forward", t.chain, l.title)).toBe(
      "This money came from one of the trace's starts and went into a payment that is itself another start. It is followed from that start, so it is not counted or followed twice.",
    );
    expect(leadKindExplanation(l.kind, null, "backward", t.chain)).toContain("traced back from that start");
    expect(stopReasonText({ reason: "at_start" })).toContain("another start");
    expect(endingKind(l)).toBe("at_start");
    const n = nextSteps(t, l);
    expect(n.steps[0]).toContain("Nothing to do at this point");
    expect(n.give).toEqual([]);
    expect(n.lookPast).toBe(false);
    expect(n.lookups).toEqual([]);
    const r = storyRoute(t, i)!;
    expect(r.end.share).toBeNull();
    expect(r.notKnown.join(" ")).not.toContain("stopped at its limits");
    expect(r.intro).toContain("3 payments (65,000.00 USDT in all)");
  });

  it("lists every start for a report", () => {
    const rows = startRows(fwd());
    expect(rows.map((r) => r.n)).toEqual([1, 2, 3]);
    expect(rows.reduce((s, r) => s + r.amount, 0n)).toBe(65_000n * USD);
  });
});

describe("more starts in links", () => {
  it("round-trips Bitcoin starts, and leaves a link without them as it was", () => {
    const plain = { txid: H("a"), vout: 1, direction: "forward" as const, run: true };
    expect(href({ page: "trace", params: plain })).toBe(`#/trace?txid=${H("a")}&dir=forward&vout=1&run=1`);
    const more = [{ txid: H("b"), vout: 0 }, { txid: H("c"), to: "bc1qexample0000000000000000000000000000000" }];
    const link = href({ page: "trace", params: { ...plain, more } });
    const back = parseRoute(link);
    expect(back.page === "trace" && back.params?.more).toEqual(more);
    expect(back.page === "trace" && back.params?.run).toBe(true);
    // Stable: the same starts give the same link.
    expect(href(back)).toBe(link);
    expect(sameTrace({ ...plain, more }, { ...plain, more })).toBe(true);
    expect(sameTrace({ ...plain, more }, plain)).toBe(false);
  });

  it("round-trips account starts with their shares and mixing points", () => {
    const base = { chain: "ethereum" as const, hash: `0x${H("a")}`, to: `0x${"1".repeat(40)}`, direction: "backward" as const, share: "5", run: true };
    const more = [
      { hash: `0x${H("b")}`, to: `0x${"2".repeat(40)}`, share: "700", mixed: `0x${H("d")}` },
      { hash: `0x${H("c")}`, to: `0x${"2".repeat(40)}`, mixed: `0x${H("d")}` },
      { hash: `0x${H("e")}`, to: `0x${"3".repeat(40)}`, share: "9" },
      { hash: `0x${H("f")}`, to: `0x${"3".repeat(40)}` },
    ];
    const link = href({ page: "atrace", chain: "ethereum", params: { ...base, more } });
    const back = parseRoute(link);
    expect(back.page === "atrace" && back.params?.more).toEqual(more);
    expect(href(back)).toBe(link);
    expect(sameAccountTrace({ ...base, more }, { ...base, more: more.slice(0, 3) })).toBe(false);
    // Tron ids and addresses too.
    const tron = { chain: "tron" as const, hash: H("a"), to: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", direction: "forward" as const, more: [{ hash: H("b"), to: "T9yD14Nj9j7xAB4dbGeiX9h8unkKHxuWwb" }] };
    const t = parseRoute(href({ page: "atrace", chain: "tron", params: tron }));
    expect(t.page === "atrace" && t.params?.more).toEqual(tron.more);
  });

  it("never runs a link whose more starts cannot be read whole", () => {
    const link = `#/trace?txid=${H("a")}&dir=forward&vout=1&more=${H("b")}:0,${H("c").slice(0, 40)}&run=1`;
    const r = parseRoute(link);
    expect(r.page === "trace" && r.params?.more).toBeUndefined();
    expect(r.page === "trace" && r.params?.run).toBe(false);
    expect(moreUnreadable(link)).toBe(true);
    expect(moreUnreadable(`#/trace?txid=${H("a")}&dir=forward&run=1`)).toBe(false);
  });

  it("keeps a trail short, and starts over from a seed text only when it names every start", () => {
    const seed = `3 starts: ${H("a")}:0; ${H("b")} → bc1qxyz; ${H("c")}:2`;
    expect(trailSeed(seed)).toBe(`3 starts: ${H("a")}:0; …`);
    expect(continuationTrail({ seed, config: { continued_from: "x" } })).toBe(`x > 3 starts: ${H("a")}:0; …`);
    expect(trailSeed(`${H("a")}:0`)).toBe(`${H("a")}:0`);
    const p = paramsForSeed(seed, "forward")!;
    expect(p.vout).toBe(0);
    expect(p.more).toEqual([{ txid: H("b"), to: "bc1qxyz" }, { txid: H("c"), vout: 2 }]);
    expect(paramsForSeed(trailSeed(seed), "forward")).toBeNull();
    expect(paramsForSeed(seed, "backward")).toBeNull();
    const t = fwd();
    const a = paramsForAccountSeed(t.seed, "ethereum", "forward", [{ symbol: "USDT", contract: t.seedAsset.contract }])!;
    expect(a.token).toBe(t.seedAsset.contract);
    expect([a.hash, ...a.more!.map((m) => m.hash)]).toEqual(t.starts.map((s) => s.txid));
    expect(paramsForAccountSeed(trailSeed(t.seed), "ethereum", "forward", [])).toBeNull();
  });
});

describe("more payments on the trace forms", () => {
  const btc = (over: object) => toRequest({ ...btcForm({ txid: H("a"), vout: 1, direction: "forward" }), ...over });
  const field = (r: unknown) => (r as FieldError<BitcoinField | AccountField>).field;

  it("Bitcoin: the request carries them; empty rows are no payment", () => {
    const r = btc({ more: [{ txid: H("b"), vout: "0", to: "" }, { txid: "", vout: "", to: "" }, { txid: H("c"), vout: "", to: "bc1qabc" }] });
    expect("message" in r).toBe(false);
    expect((r as { more?: unknown }).more).toEqual([
      { txid: H("b"), vout: 0, to: null },
      { txid: H("c"), vout: null, to: "bc1qabc" },
    ]);
    expect("more" in (btc({}) as object)).toBe(false);
  });

  it("Bitcoin: forward only, the first payment named too, none twice, each said in place", () => {
    const row = { txid: H("b"), vout: "0", to: "" };
    expect(field(btc({ more: [row], direction: "backward" }))).toBe("direction");
    expect(field(toRequest({ ...btcForm({ txid: H("a"), direction: "forward" }), more: [row] }))).toBe("to");
    expect(field(btc({ more: [row, { txid: H("b"), vout: "0", to: "" }] }))).toBe("more-1");
    expect(field(btc({ more: [{ txid: H("b"), vout: "", to: "" }] }))).toBe("more-0");
    expect(field(btc({ more: [{ txid: "nope", vout: "1", to: "" }] }))).toBe("more-0");
    expect(field(btc({ more: [{ txid: H("a"), vout: "1", to: "" }] }))).toBe("more-0");
    expect(field(btc({ more: [row], share: 5 }))).toBe("more-0");
    const many = Array.from({ length: MAX_STARTS }, (_, i) => ({ txid: i.toString(16).padStart(64, "0"), vout: "0", to: "" }));
    expect((btc({ more: many }) as FieldError).message).toContain("at most 200 payments");
    expect("message" in btc({ more: many.slice(1) })).toBe(false);
  });

  it("accounts: the request carries them with their shares; checked like the first", () => {
    const base = accountForm({ chain: "ethereum", hash: `0x${H("a")}`, to: `0x${"1".repeat(40)}`, direction: "backward", share: "5" });
    const good = { hash: `0x${H("b")}`, to: `0x${"2".repeat(40)}`, share: "7", mixed: `0x${H("d")}` };
    const r = toAccountRequest("ethereum", { ...base, more: [good, { hash: "", to: "" }] }, 6);
    expect((r as { more?: unknown }).more).toEqual([{ hash: good.hash, to: good.to, share_units: "7", mixed_in: good.mixed }]);
    expect("more" in (toAccountRequest("ethereum", base, 6) as object)).toBe(false);
    expect(field(toAccountRequest("ethereum", { ...base, more: [{ hash: good.hash, to: "" }] }, 6))).toBe("more-0");
    expect(field(toAccountRequest("ethereum", { ...base, more: [{ hash: "x", to: good.to }] }, 6))).toBe("more-0");
    expect(field(toAccountRequest("ethereum", { ...base, more: [good, { hash: good.hash.toUpperCase().replace("0X", "0x"), to: good.to }] }, 6))).toBe("more-1");
    expect(field(toAccountRequest("ethereum", { ...base, more: [{ hash: base.hash, to: base.to }] }, 6))).toBe("more-0");
  });

  it("the form, a saved request, the folded line and the recent list keep them", () => {
    const more = [{ txid: H("b"), vout: 0 }, { txid: H("c"), to: "bc1qabc" }];
    const f = btcForm({ txid: H("a"), vout: 1, direction: "forward", more });
    expect(f.more).toEqual([{ txid: H("b"), vout: "0", to: "" }, { txid: H("c"), vout: "", to: "bc1qabc" }]);
    const req = toRequest(f);
    if ("message" in req) throw new Error(req.message);
    const again = rerunRoute({ kind: "bitcoin" } as never, req);
    expect(again?.page === "trace" && again.params?.more).toEqual(more);
    const amore = [{ hash: `0x${H("b")}`, to: `0x${"2".repeat(40)}`, share: "7" }];
    const areq = toAccountRequest("ethereum", accountForm({ chain: "ethereum", hash: `0x${H("a")}`, to: `0x${"1".repeat(40)}`, direction: "forward", more: amore }), 6);
    if ("message" in areq) throw new Error(areq.message);
    const aagain = rerunRoute({ kind: "account", decimals: 6 } as never, areq);
    expect(aagain?.page === "atrace" && aagain.params?.more).toEqual(amore);
    expect(foldSummary({ chain: "Ethereum", direction: "forward", id: H("a"), to: `0x${"1".repeat(40)}`, amount: "65,000.00 USDT", more: 2 })).toBe(
      "Forward from aaaaaaaa…aaaaaa paid to 0x111111…111111 + 2 more · 3 payments, 65,000.00 USDT in all · Ethereum",
    );
    expect(foldSummary({ chain: "Bitcoin", direction: "forward", id: H("a"), vout: 1 })).toBe("Forward from aaaaaaaa…aaaaaa · output 1 · Bitcoin");
    expect(recentEntry({ page: "trace", params: { txid: H("a"), vout: 1, direction: "forward", more } })?.label).toMatch(/ \+ 2 more$/);
  });
});

describe("ticking payments on an address page", () => {
  const A = "bc1qaddress";
  const rows = [
    { txid: H("4"), height: 4, time: 400, net: 99, fee: 1, inputs: 1, outputs: 2 },
    { txid: H("3"), height: 3, time: 300, net: -50, fee: 1, inputs: 1, outputs: 2 },
    { txid: H("2"), height: 2, time: 200, net: 70, fee: 1, inputs: 1, outputs: 2 },
    { txid: H("1"), height: 1, time: 100, net: 30, fee: 1, inputs: 1, outputs: 2 },
  ];
  it("Bitcoin: two or more payments in, the earliest first, forward", () => {
    expect(bitcoinPlan(A, rows, new Set()).count).toBe(0);
    const one = bitcoinPlan(A, rows, new Set([H("4")]));
    expect([one.count, one.route, one.refusal]).toEqual([1, null, null]);
    const p = bitcoinPlan(A, rows, new Set([H("4"), H("1")]));
    expect(p.count).toBe(2);
    expect(p.route).toEqual({ page: "trace", params: { txid: H("1"), to: A, more: [{ txid: H("4"), to: A }], direction: "forward", run: true } });
    expect(p.line).toBe("Follows what these 2 transactions paid this address, as one trace.");
  });

  it("Bitcoin: payments out start at every output that went to another address", () => {
    const outs = [
      { ...rows[1]!, paid_to: [0, 2] },
      { ...rows[1]!, txid: H("0"), time: 50, paid_to: [1] },
    ];
    const all = [rows[0]!, ...outs];
    expect(bitcoinTickable(outs[0]!)).toBe(true);
    // A row whose outputs all came back, or whose outputs were not read, cannot be ticked.
    expect(bitcoinTickable(rows[1]!)).toBe(false);
    const p = bitcoinPlan(A, all, new Set([H("3"), H("0")]));
    expect(p.route).toEqual({ page: "trace", params: { txid: H("0"), vout: 1, more: [{ txid: H("3"), vout: 0 }, { txid: H("3"), vout: 2 }], direction: "forward", run: true } });
    expect(p.line).toContain("paid other addresses, change to a new address included");
    const mixed = bitcoinPlan(A, all, new Set([H("4"), H("3")]));
    expect([mixed.route, mixed.refusal]).toEqual([null, "Tick payments in or payments out, not both: the money of one may be in the other."]);
    const many = bitcoinPlan(A, [outs[1]!, { ...outs[0]!, paid_to: Array.from({ length: 300 }, (_, i) => i) }], new Set([H("3"), H("0")]));
    expect(many.route).toBeNull();
    expect(many.refusal).toMatch(/^These payments went to 301 addresses/);
  });

  const X = `0x${"a".repeat(40)}`;
  const usdt = { symbol: "USDT", decimals: 6, contract: `0x${"d".repeat(40)}` };
  const eth = { symbol: "ETH", decimals: 18, contract: null };
  const row = (hash: string, direction: "in" | "out" | "self", with_: string, asset: { symbol: string; decimals: number; contract: string | null } = usdt) => ({
    tx_hash: `0x${H(hash)}`,
    block_height: 1,
    time: 1,
    direction,
    counterparty: `0x${with_.repeat(40)}`,
    counterparty_label: null,
    kind: "token" as const,
    asset,
    amount: "5",
  });
  const acct = [row("4", "out", "4"), row("3", "out", "3"), row("2", "in", "2"), row("1", "in", "1"), row("0", "in", "0", eth), row("9", "self", "a")];
  const keys = (...i: number[]) => new Set(i.map((k) => accountKey("ethereum", X, acct[k]!)!));

  it("accounts: payments in start at this address, payments out at their recipients", () => {
    expect(accountKey("ethereum", X, acct[5]!)).toBeNull();
    const ins = accountPlan("ethereum", X, acct, keys(2, 3));
    expect(ins.route).toEqual({
      page: "atrace",
      chain: "ethereum",
      params: { chain: "ethereum", hash: `0x${H("1")}`, to: X, token: usdt.contract, more: [{ hash: `0x${H("2")}`, to: X }], direction: "forward", run: true },
    });
    expect(ins.line).toBe("Follows what these 2 transactions paid this address in USDT, as one trace.");
    const outs = accountPlan("ethereum", X, acct, keys(0, 1));
    expect(outs.route?.page === "atrace" && [outs.route.params?.to, outs.route.params?.more?.[0]?.to]).toEqual([`0x${"3".repeat(40)}`, `0x${"4".repeat(40)}`]);
    expect(outs.line).toBe("Follows what this address paid out in these 2 transactions in USDT, as one trace.");
  });

  it("accounts: one asset, and in or out, each refused in a plain line", () => {
    const assets = accountPlan("ethereum", X, acct, keys(3, 4));
    expect(assets.route).toBeNull();
    expect(assets.refusal).toContain("two assets (ETH, USDT)");
    const mixed = accountPlan("ethereum", X, acct, keys(1, 2));
    expect(mixed.route).toBeNull();
    expect(mixed.refusal).toContain("not both");
    // Two rows of one transaction to one recipient are one start.
    const twin = [row("1", "in", "1"), row("1", "in", "7"), row("2", "in", "2")];
    const p = accountPlan("ethereum", X, twin, new Set(twin.map((t) => accountKey("ethereum", X, t)!)));
    expect(p.count).toBe(2);
  });
});

describe("a trace from several starts (ADR-0095): the reports", () => {
  const view = several as unknown as AccountTraceView;
  const when = new Date("2026-12-20T00:00:00Z");
  const texts = (blocks: Block[]) => blocks.flatMap((b) => (b.kind === "text" || b.kind === "callout" ? [b.text] : []));
  const fields = (blocks: Block[]) => blocks.flatMap((b) => (b.kind === "fields" ? b.rows : []));
  const NOTE =
    "3 payments, 65,000.00 USDT in all. 25,000.00 USDT of that passed from one start into another, so it is counted once: 40,000.00 USDT is followed here, and every share is a share of that.";

  it("the full report says the starts before the answer, lists every one, and keeps the counted-twice money out of the shares", () => {
    const blocks = traceBlocks(view);
    const said = texts(blocks);
    expect(said.indexOf(NOTE)).toBeGreaterThanOrEqual(0);
    expect(said.indexOf(NOTE)).toBeLessThan(said.indexOf(storyAnswer(fwd()).headline));
    const rows = fields(blocks);
    expect(rows.find((r) => r.label === "Starts")?.value).toBe(`${NOTE} Each is listed under “The payments traced” at the start.`);
    expect(rows.some((r) => r.label === "Start")).toBe(false);
    expect(rows.find((r) => r.label === "Traced amount")?.value).toContain("(the starts added up)");
    expect(rows.find((r) => r.label === "Counted at another start")?.value).toMatch(/^25,000\.00 USDT in 1 payment /);
    expect(rows.find((r) => r.label === "Leads (4)")?.value).toBe("40,000.00 USDT (100.00%)");
    expect(rows.find((r) => r.label === "Total")?.value).toBe("65,000.00 USDT, the traced amount (the starts added up)");
    const at = blocks.findIndex((b) => b.kind === "heading" && b.text === "The payments traced");
    const table = blocks[at + 2]!;
    if (table.kind !== "table") throw new Error("no table of the starts");
    expect(table.rows).toHaveLength(3);
    expect(table.rows.map((r) => r[1])).toEqual(fwd().starts.map((s) => s.txid));
    // The leads table: an amount, never a share, for the money counted at another start.
    const leads = blocks.find((b) => b.kind === "table" && b.columns[1]?.title === "Lead");
    if (leads?.kind !== "table") throw new Error("no leads table");
    const row = leads.rows.find((r) => r[1]!.startsWith("Counted at another start"))!;
    expect(row[3]).toBe("not a share");
    expect(leads.rows.filter((r) => r[3] !== "not a share").map((r) => r[3])).toContain("85.00%");
  });

  it("the short report names the first starts and the sum, and pictures no route to the counted-twice money", () => {
    const doc = shortReport(view, {}, when);
    const rows = fields(doc.blocks);
    expect(rows.some((r) => r.label === "Starts")).toBe(false);
    // Said once: with the payments, first, and not again over the answer.
    expect(texts(doc.blocks).filter((x) => x === NOTE)).toHaveLength(1);
    const table = doc.blocks[3]!;
    expect(doc.blocks[1]).toMatchObject({ kind: "heading", text: "The payments traced" });
    expect(table.kind === "table" && table.rows.length).toBe(3);
    const t = fwd();
    expect(isAtStart(t.leads[shortRouteLead(t)!]!)).toBe(false);
    for (const i of routeLeads(t)) expect(isAtStart(t.leads[i]!)).toBe(false);
  });

  it("a long list of starts is cut in the short report and whole in the full one", () => {
    const t = fwd();
    const many = { ...t, starts: Array.from({ length: 9 }, (_, i) => ({ ...t.starts[0]!, txid: H(String(i)) })) };
    const short = paymentBlocks(many, { short: true });
    const cut = short.find((b) => b.kind === "table");
    expect(cut?.kind === "table" && cut.rows.length).toBe(5);
    expect(texts(short).at(-1)).toBe("The first 5 of 9 payments: the full report lists every one.");
    const table = startsTableBlocks(many)[0]!;
    expect(table.kind === "table" && table.rows.length).toBe(9);
  });

  it("the workbook has the starts line on its report sheet and a sheet of the starts", () => {
    const t = fwd();
    const { doc, sheets } = traceWorkbook(view, {}, provenance(t, null, when), when);
    expect(texts(summaryBlocks(doc.blocks))).toContain(NOTE);
    const starts = sheets.find((s) => s.name === "Starts")!;
    expect(starts.rows).toHaveLength(4);
    expect(starts.rows[0]!.map((c) => (typeof c === "object" && c !== null ? c.v : c))).toContain("Paid to");
    expect(startsTable(view).rows.map((r) => r[6])).toEqual(["30000.000000", "25000.000000", "10000.000000"]);
    // A trace from one start: no such sheet, and its report still says "Start".
    const single = toTrace(one as unknown as AccountTraceView);
    expect(traceWorkbook(one as unknown as AccountTraceView, {}, provenance(single, null, when), when).sheets.some((s) => s.name === "Starts")).toBe(false);
    expect(fields(traceBlocks(one as unknown as AccountTraceView)).some((r) => r.label === "Start")).toBe(true);
  });

  it("the leads CSV gives the counted-twice money an amount and no share", () => {
    const table = leadsTable(view);
    const share = table.header.indexOf("share_of_traced");
    const kind = table.header.indexOf("kind");
    const row = table.rows.find((r) => r[kind] === "Counted at another start")!;
    expect(row[share]).toBe("");
    expect(table.rows.filter((r) => r !== row).every((r) => r[share] !== "")).toBe(true);
  });
});
