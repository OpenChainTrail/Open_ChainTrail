import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import btcForward from "../../fixtures/btc_trace_forward.json";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import btcLarge from "../../fixtures/btc_trace_large.json";
import btcFanin from "../../fixtures/btc_trace_fanin.json";
import btcChain from "../../fixtures/btc_trace_chain.json";
import btcAllOutputs from "../../fixtures/btc_trace_alloutputs.json";
import btcColonial from "../../fixtures/earlier/btc_trace_colonial.json";
import btcSilkroad from "../../fixtures/earlier/btc_trace_silkroad.json";
import ethBridge from "../../fixtures/eth_trace_bridge.json";
import ethExchange from "../../fixtures/earlier/eth_trace_exchange10.json";
import ethWeth from "../../fixtures/eth_trace_weth.json";
import ethWethPoison from "../../fixtures/eth_trace_weth_poison.json";
import opWithdrawal from "../../fixtures/op_trace_withdrawal.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import ethForwardPoison from "../../fixtures/synthetic-eth_trace_forward_poison.json";
import tronBackward from "../../fixtures/synthetic-tron_trace_backward.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronHamas from "../../fixtures/tron_trace_hamas.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import { type Trace, fromAccount, foundBySpend, fromBtc, toTrace } from "./model";
import { routeTable } from "./routeTable";
import { formatShare, formatUtcDate } from "./format";
import { QUICK_STEP, backwardAddresses, basisText, beyondBar, heldText, endHeading, limitCountText, mainRouteHops, rowsLengthText, outcomeGroup, routeLengthText, sharesNote, stepDates, storyAnswer, storyRoute, suggestedOwner } from "./story";

const btc = (v: unknown) => fromBtc(v as TraceView);
const account = (v: unknown) => fromAccount(v as AccountTraceView);
const traces: [string, Trace][] = [
  ["Bitcoin forward", btc(btcForward)],
  ["Bitcoin backward", btc(btcBackward)],
  ["Bitcoin large fan-out", btc(btcLarge)],
  ["Bitcoin fan-in", btc(btcFanin)],
  ["Bitcoin long chain", btc(btcChain)],
  ["Bitcoin all outputs", btc(btcAllOutputs)],
  ["Ethereum bridges", account(ethBridge)],
  ["Ethereum exchange", account(ethExchange)],
  ["Ethereum WETH", account(ethWeth)],
  ["Ethereum WETH, Poison", account(ethWethPoison)],
  ["OP Mainnet withdrawal", account(opWithdrawal)],
  ["Ethereum backward (synthetic)", account(ethBackward)],
  ["Ethereum forward (synthetic)", account(ethForward)],
  ["Ethereum forward, Poison (synthetic)", account(ethForwardPoison)],
  ["Tron backward (synthetic)", account(tronBackward)],
  ["Tron forward (synthetic)", account(tronForward)],
  ["Tron Hamas", account(tronHamas)],
  ["Tron SDNY", account(tronSdny)],
];

describe("story: the short answer", () => {
  it.each(traces)("%s: every lead is in one group, and the groups and the rest add up to the traced amount", (_, t) => {
    const a = storyAnswer(t);
    const seen = a.outcomes.flatMap((o) => o.leads).sort((x, y) => x - y);
    expect(seen).toEqual(t.leads.map((_, i) => i));
    for (const o of a.outcomes) {
      expect(o.leads.every((i) => outcomeGroup(t.leads[i]!) === o.group)).toBe(true);
      expect(o.equiv).toBe(o.leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n));
    }
    const inLeads = a.outcomes.reduce((s, o) => s + o.equiv, 0n);
    expect(inLeads + a.rest).toBe(inLeads > t.seedAmount ? inLeads : t.seedAmount);
    // Largest first, and the headline is a group's own sentence.
    for (let k = 1; k < a.outcomes.length; k++) expect(a.outcomes[k - 1]!.equiv >= a.outcomes[k]!.equiv).toBe(true);
    // The first thing the headline says of an end is the largest group's sentence (ADR-0064);
    // only what a backward trace went through, and the addresses it got back to, may stand before it.
    const main = a.outcomes[0]!;
    const lead = a.named !== null && a.headline.includes(main.text) === false ? a.named : /^[^.]*[\d.]+% was traced back to /.test(a.headline) && !a.headline.includes(main.text)
      ? // The places and their shares are the sentence before: only why it stopped comes after.
        a.headline.slice(a.headline.indexOf("That is as far as this trace went: "))
      : main.text;
    const before = a.headline.slice(0, a.headline.indexOf(lead));
    expect(a.headline).toContain(lead);
    if (before !== "") {
      // A labelled address it went through is said first (ADR-0068).
      expect(before).toMatch(/^(On the way back, [\d.,<>]+% of the traced amount went through (an address labelled|a flagged wallet labelled|the address the complaint calls) “[^”]+” \([^)]+\)\. )?((Most of the funds|The funds also) went through: .*\. )?([\d.,<>]+% was traced back to .*\. )?$/);
      expect(t.direction === "backward" && main.group === "open").toBe(true);
    }
    // The short form says the same points: its shares are the headline's.
    for (const share of a.short.match(/[<>]?[\d.,]+%/g) ?? []) expect(a.headline).toContain(share);
  });

  it("leads with the largest end, never a smaller one that reads better (ADR-0064)", () => {
    // 88% at services no label names, under 1% at exchanges: the services are the answer.
    const a = storyAnswer(btc(btcAllOutputs));
    expect(a.outcomes[0]!.group).toBe("service");
    expect(a.short).toMatch(/^75\.85% reached addresses that behave like a service/);
    expect(a.headline).not.toContain("exchanges");
    // Exchanges that hold a real share, but not the largest, are the second point.
    const t = account(ethForward);
    const ex = t.leads.findIndex((l) => outcomeGroup(l) === "exchange");
    const held = t.leads.findIndex((l) => outcomeGroup(l) === "held");
    const total = t.seedAmount;
    const leads = t.leads.map((l, i) => (i === ex ? { ...l, equiv: (total * 12n) / 100n } : i === held ? { ...l, equiv: (total * 60n) / 100n } : { ...l, equiv: 0n }));
    const b = storyAnswer({ ...t, leads });
    expect(b.outcomes[0]!.group).toBe("held");
    expect(b.short).toMatch(/^60\.00% is still held where it arrived\. 12\.00% reached .*Exchange.*\.$/);
    // Under a tenth of the traced amount they are in the bars only.
    const small = storyAnswer({ ...t, leads: leads.map((l, i) => (i === ex ? { ...l, equiv: (total * 9n) / 100n } : l)) });
    expect(small.short).toBe("60.00% is still held where it arrived.");
    expect(small.headline).not.toContain("exchanges");
  });

  it("names a labelled side branch second, or not at all, never first (WannaCry)", () => {
    const t = btc(btcForward);
    const total = t.seedAmount;
    // Services found by behaviour: one holds 79%, a small one carries a low-confidence label.
    const share = (pc: bigint) => (total * pc) / 100n;
    const leads = t.leads.map((l, i) => ({ ...l, kind: { kind: "endpoint" as const }, category: "unknown_service" as const, equiv: i === 0 ? share(79n) : i === 1 ? share(2n) : 0n }));
    const claim = { kind: "attribution" as const, source: "some-pack", confidence: "low" as const, as_of: null };
    const side: Trace = { ...t, leads, labelsSeen: [{ address: leads[1]!.address!, entity: "Crypto.com", category: "exchange", claim }] };
    const a = storyAnswer(side);
    expect(a.named).toBeNull();
    expect(a.headline).not.toContain("Crypto.com");
    expect(a.short).toBe("81.00% reached addresses that behave like a service (an exchange or similar); a label on some of them is only a possibility.");
    // At 12% it is said, after the main end, still as a possibility.
    const more = storyAnswer({ ...side, leads: leads.map((l, i) => (i === 1 ? { ...l, equiv: share(12n) } : l)) });
    expect(more.short).toBe(
      "91.00% reached addresses that behave like a service (an exchange or similar); a label on some of them is only a possibility. 12.00% reached a wallet that behaves like a service; a label calls it “Crypto.com” (possibly, not confirmed).",
    );
    expect(more.headline.indexOf("Crypto.com")).toBeGreaterThan(more.headline.indexOf("behave like a service"));
  });

  it("leads with the labelled address most of \"not followed\" stopped at, then the rest of the group (Colonial; ADR-0068, ADR-0080)", () => {
    const a = storyAnswer(btc(btcColonial));
    // "Stopped at", in the bar's and the panel's words, the label's short name on screen; the
    // rest of what was not followed as "another" share, never a total holding the stop too.
    expect(a.short).toBe("84.92% stopped at an address labelled FBI's ‘Subject Address’ and was not followed further. Another 15.00% was not followed further.");
    expect(a.headline).toBe(
      "84.92% stopped at an address labelled “Colonial Pipeline ransom (2021): the FBI's ‘Subject Address’” (named in a forfeiture case; a label, not a finding), where the trace reached its limit of 3 steps after the payment. Another 15.00% was not followed further, at address bc1qvya3…nvu7rm. A higher limit, or a new trace from there, can follow it further.",
    );
    // The bars say the same, in the same order: the labelled stop is its own bar, in its
    // label's colour, before the rest of what was not followed.
    expect(a.outcomes.map((o) => [o.key, formatShare(o.equiv, a.total)])).toEqual([
      ["open:named", "84.92%"],
      ["open", "15.00%"],
    ]);
    expect(a.outcomes[0]!.named).toEqual({ entity: "Colonial Pipeline ransom (2021): the FBI's \"Subject Address\"", category: "forfeiture", count: 1, addresses: 1 });
    expect(a.outcomes[0]!.label).toBe("Stopped at an address labelled FBI's ‘Subject Address’, not followed further");
    // One name for one end: the lead itself is called what the bar and the headline call it.
    const stop = btc(btcColonial).leads[a.outcomes[0]!.leads[0]!]!;
    expect(stop.title).toBe("Stopped at a labelled address: FBI's ‘Subject Address’ (this trace's limit; the money may have moved on)");
    expect(stop.plain).toBe("Stopped at a labelled address: FBI's ‘Subject Address’ (this trace's limit; the money may have moved on)");
    expect(stop.category).toBeNull();
    expect(stop.kind.kind).toBe("unexplored");
    expect(a.outcomes[1]!.named).toBeNull();
  });

  it("says how far back a backward trace got, then what the funds went through on the way", () => {
    const a = storyAnswer(account(tronSdny));
    // A documented case whose document names an address on the way back: that first, then how far
    // back it got. Two shares about two things, and the words say which.
    expect(a.short).toBe(
      "72.00% of the traced amount went through the address the complaint calls “Entity A”. 71.71% was traced back to TW6g1duf…1Lurfu. That is as far as this trace went.",
    );
    expect(a.headline).toMatch(
/^On the way back, 72\.00% of the traced amount went through the address the complaint calls “Entity A” \(TWzSiPtN…KBqchq; the document's claim, not a finding\)\. The funds also went through: TGkNWvrC…pLaUui, >99\.99%; Defendant property \(TGuqbYqJ…Qkgdyf\), 72\.00%\. 71\.71% was not traced further back: the trace reached its limit of 3 steps before the payment at address TW6g1duf…1Lurfu\. /,
    );
    // Without the label, what it went through most.
    // Of a trace that is no documented case, how far back comes first.
    const bare = storyAnswer({ ...account(tronSdny), seed: "00", labelsSeen: [] });
    expect(bare.short).toBe("71.71% was traced back to TW6g1duf…1Lurfu. That is as far as this trace went. On the way, >99.99% of the traced amount went through TGkNWvrC…pLaUui.");
    // Several leads at one address: "the largest part" is the address's whole part.
    const silk = storyAnswer(btc(btcSilkroad));
    // The report's answer opens the same way, then says why the trace stopped.
    expect(silk.headline).toMatch(/^68\.31% was traced back to 1BBqjKsY…gHqtPN and 31\.69% to 1BADznNF…TaGuYZ\. That is as far as this trace went: the trace reached its limit of 3 steps before the payment at 2 places\. /);
    expect(silk.headline.split("68.31%")).toHaveLength(2);
    // One set of shares: a total beside them read as a second, conflicting answer.
    expect(silk.headline).not.toContain("99.99%");
    expect(silk.short).toBe(
      "68.31% was traced back to 1BBqjKsY…gHqtPN and 31.69% to 1BADznNF…TaGuYZ. That is as far as this trace went. On the way, all of it went through 1HQ3Go3g…G8Hbhx.",
    );
    // A backward trace whose sources were found says those, as before.
    expect(storyAnswer(btc(btcBackward)).short).toBe("100.00% came from an address labelled “Bitfinex” (an exchange).");
  });

  it("leads with the exchanges when any were reached, and names a label as a label", () => {
    const a = storyAnswer(btc(btcBackward));
    expect(a.outcomes[0]!.group).toBe("exchange");
    expect(a.headline).toMatch(/came from an address labelled “Bitfinex” \(an exchange\)/);
    const f = storyAnswer(account(tronForward));
    expect(f.headline).toMatch(/^[\d.,<>%]+% reached an address labelled “Example Exchange” \(an exchange\)\.$/);
  });

  it("says the services group in parts where a label names some of it, in the results panel's terms", () => {
    const t = btc(btcForward);
    const total = t.seedAmount;
    const leads = t.leads.map((l, i) => ({
      ...l,
      kind: { kind: "endpoint" as const },
      category: i === 1 ? ("dex" as const) : ("unknown_service" as const),
      equiv: i === 0 ? (total * 84n) / 100n : i === 1 ? (total * 3n) / 100n : 0n,
    }));
    const a = storyAnswer({ ...t, labelsSeen: [], leads });
    // "Other than exchanges" only of the part a label names as something else: an end no
    // label names may well be an exchange.
    expect(a.short).toBe("87.00% reached services: 84.00% at ones no label names (an exchange or similar), 3.00% at named ones other than exchanges.");
    expect(a.headline).toBe(
      "87.00% reached services: 84.00% at wallets that behave like a service (an exchange or similar), which no label names, and 3.00% at services other than exchanges that a label names or the trace identified (decentralised exchange (DEX) 3.00%).",
    );
    expect(a.outcomes[0]!.label).toBe("Reached services, named and unnamed");
    expect(`${a.short} ${a.headline} ${a.outcomes[0]!.label}`).not.toMatch(/services other than exchanges: /);
  });

  it("says when funds were not followed to their end", () => {
    const a = storyAnswer(btc(btcForward));
    expect(a.outcomes.map((o) => o.group)).toEqual(["open"]);
    // Where the trail stopped and why, not only that it did.
    expect(a.headline).toMatch(/^[\d.,<>]+% was not followed further: the trace reached its limit of 4 steps after the payment at 4 places \(the largest part, [\d.]+%, at address bc1qpx7v…h77gls\)\. A higher limit, or a new trace from there, can follow it further\.$/);
  });

  it("puts a short answer on screen, still calling a label a label (ADR-0055)", () => {
    const t = btc(btcForward);
    const a = storyAnswer(t);
    expect(a.short).toMatch(/^[\d.,<>]+% was not followed further\.$/);
    expect(a.sub).toBe("The trace stopped at its limits, so some of the money may have gone further.");
    const at = t.leads[0]!;
    const labelled = { ...t, labelsSeen: [...t.labelsSeen, { address: at.address!, entity: "FBI Subject Address", category: "forfeiture" as const, claim: at.claim }] };
    const l = storyAnswer(labelled);
    expect(l.short).toMatch(/^[\d.,<>]+% stopped at an address labelled “FBI Subject Address” and was not followed further\. Another [\d.,<>]+% was not followed further\.$/);
    // The whole answer is still there for the fold and the reports.
    expect(l.headline).toContain(l.named!);
    // Each step has its one line, both ends named.
    const route = storyRoute(t, 0)!;
    for (const s of route.steps) expect(s.line).toMatch(/→|^Stayed at /);
  });

  it("says a labelled stop with the limit it lies in (ADR-0064), as a label", () => {
    const t = btc(btcForward);
    const at = t.leads[0]!;
    const labelled = { ...t, labelsSeen: [...t.labelsSeen, { address: at.address!, entity: "FBI Subject Address", category: "forfeiture" as const, claim: at.claim }] };
    const a = storyAnswer(labelled);
    expect(a.named).toMatch(
      /^[\d.,<>]+% stopped at an address labelled “FBI Subject Address” \(named in a forfeiture case; a label, not a finding\), where the trace reached its limit of 4 steps after the payment\.$/,
    );
    // Said first, and the rest of what was not followed after it (ADR-0068, ADR-0080).
    expect(a.headline.startsWith(a.named!)).toBe(true);
    expect(a.headline).toMatch(/ Another [\d.,<>]+% was not followed further, at 3 places/);
    // A tiny labelled stop is not in the headline.
    const tiny = { ...labelled, leads: labelled.leads.map((l, i) => (i === 0 ? { ...l, equiv: 1n } : l)) };
    expect(storyAnswer(tiny).named).toBeNull();
    expect(storyAnswer(t).named).toBeNull();
  });

  it("keeps the first line on the exchanges when they lead, even with a labelled stop", () => {
    const t = account(ethForward);
    const total = t.seedAmount;
    const open = t.leads.findIndex((l) => outcomeGroup(l) === "open" && l.address);
    expect(open).toBeGreaterThanOrEqual(0);
    // The open stop holds 2% and carries a label.
    const leads = t.leads.map((l, i) => (i === open ? { ...l, equiv: (total * 2n) / 100n } : l));
    const at = leads[open]!;
    const labelled = { ...t, leads, labelsSeen: [...t.labelsSeen, { address: at.address!, entity: "Some Named Holder", category: "forfeiture" as const, claim: at.claim }] };
    const a = storyAnswer(labelled);
    expect(a.outcomes.some((o) => o.group === "exchange")).toBe(true);
    expect(a.named).toBeNull();
    expect(a.short).not.toContain("Some Named Holder");
    const ex = a.outcomes.find((o) => o.group === "exchange")!;
    expect(a.headline.startsWith(ex.text)).toBe(true);
  });

  it("never lets an unnamed service read as an exchange, and says what a label there suggests", () => {
    const t = btc(btcForward);
    // Every lead an end found by behaviour, with no label.
    const services: Trace = {
      ...t,
      labelsSeen: [],
      leads: t.leads.map((l) => ({ ...l, kind: { kind: "endpoint" as const }, category: "unknown_service" as const })),
    };
    const a = storyAnswer(services);
    expect(a.outcomes.map((o) => o.group)).toEqual(["service"]);
    expect(a.named).toBeNull();
    expect(a.headline).toMatch(/^[\d.,<>]+% reached addresses that behave like a service \(an exchange or similar\)\. Who runs them is not known\.$/);
    expect(a.outcomes[0]!.label).toBe("Unknown services (an exchange or similar)");
    // A low-confidence label on the largest end's address: said, as a label, with its confidence.
    const at = services.leads[0]!;
    const claim = { kind: "attribution" as const, source: "list-023", confidence: "low" as const, as_of: null };
    const labelled: Trace = { ...services, labelsSeen: [{ address: at.address!, entity: "Gemini", category: "exchange", claim }] };
    const b = storyAnswer(labelled);
    expect(b.named).toMatch(
      /^[\d.,<>]+% reached a service the trace found by its behaviour; a low-confidence label calls its address “Gemini” \(exchange; a label, not a finding\): possibly Gemini, to be confirmed\.$/,
    );
    // The group no longer says "no label names them" once one does.
    expect(b.headline).not.toContain("no label names them");
    expect(b.headline).toContain("reached addresses that behave like a service (an exchange or similar); a label on some of them is only a possibility.");
    // A service a label already named is not "possibly" anything.
    const named: Trace = { ...labelled, leads: labelled.leads.map((l, i) => (i === 0 ? { ...l, category: "swap_service" as const } : l)) };
    expect(storyAnswer(named).named).toBeNull();
  });

  it("says in one plain sentence when amounts become shares, and only then", () => {
    // Nothing mixed: every amount is the chain's own.
    const plain = btc(btcForward);
    expect(sharesNote({ ...plain, leads: plain.leads.map((l) => ({ ...l, mixed_in: null, certain: null })) })).toBeNull();
    const mixed = { ...plain, leads: plain.leads.map((l, i) => (i === 0 ? { ...l, mixed_in: "ab".repeat(32), certain: null } : l)) };
    expect(sharesNote(mixed)).toBe(
      "On the way, these funds were mixed with other money (a busy wallet, or a transaction with other people's coins). From there on, each amount is these funds' proportional share of what was paid out, not the exact coins.",
    );
    // The Poison rule gives upper bounds, and the sentence says so.
    expect(sharesNote(account(ethWethPoison))).toMatch(/the most that can be these funds \(an upper bound\), not an exact amount\.$/);
    expect(sharesNote(account(tronSdny))).toMatch(/^On the way back, these funds were mixed with other money/);
  });

  it("says what \"still held\" counts, and that the issuer can freeze USDT", () => {
    const sdny = account(tronSdny);
    const usdt = heldText(sdny, "<0.01%");
    expect(usdt).toMatch(/^<0\.01% is still held where it arrived\. This counts only the traced funds/);
    expect(usdt).toContain("can hold more than this now");
    expect(usdt).toContain("Tether can freeze USDT still at an address");
    expect(heldText(btc(btcForward), "1%")).not.toContain("freeze");
  });

  it("does not say an end's kind twice", () => {
    expect(endHeading({ kind: "Not followed", title: "Not followed: step limit reached" })).toBe("Not followed: step limit reached");
    expect(endHeading({ kind: "Not followed", title: "The trace stopped here after 3 steps; the money came from further back" })).toBe("The trace stopped here after 3 steps; the money came from further back");
    expect(endHeading({ kind: "Endpoint", title: "Binance" })).toBe("Endpoint: Binance");
  });
});

describe("story: the route to one end", () => {
  it.each(traces)("%s: every transfer of the route table is told once, in order", (_, t) => {
    t.leads.forEach((_, i) => {
      const s = storyRoute(t, i);
      const table = routeTable(t, i);
      expect(s === null).toBe(table === null);
      if (!s || !table) return;
      // The Story and Route tab use the same shortest/main count and wording.
      const reach = mainRouteHops(table.rows);
      const count = routeLengthText(t.leads[i]!.hops, reach);
      if (reach > t.leads[i]!.hops && t.leads[i]!.hops > 0) {
        expect(s.intro).toContain(count);
      } else {
        expect(s.intro).not.toContain("shortest route");
      }
      // Every transfer once, in the main way or another one (one way per list).
      const ways = [s.steps, ...s.others.map((w) => w.steps)];
      expect(ways.flat().flatMap((x) => x.rows.map((r) => r.edge)).sort()).toEqual(table.rows.map((r) => r.edge).sort());
      // Within a way the steps stand in the order they began, and a step's transfers in theirs.
      const ordered = (rows: { time: number | null }[]) => {
        const times = rows.flatMap((r) => (r.time !== null ? [r.time] : []));
        for (let k = 1; k < times.length; k++) expect(times[k]!).toBeGreaterThanOrEqual(times[k - 1]!);
      };
      for (const way of ways) {
        ordered(way);
        for (const step of way) ordered(step.rows);
        // One line for all payments of one asset between the same two points.
        const pairs = way.filter((x) => x.rows.length > 1 || x.rows[0]!.role.role === "payment" || x.rows[0]!.role.role === "source").filter((x) => x.rows.every((r) => r.from.node === x.rows[0]!.from.node && r.to.node === x.rows[0]!.to.node));
        const names = pairs.map((x) => `${x.rows[0]!.from.node} ${x.rows[0]!.to.node}`);
        expect(new Set(names).size).toBe(names.length);
      }
      for (const step of ways.flat()) {
        expect(step.text.length).toBeGreaterThan(0);
        // A step joins transfers only when each follows the one before within the hour, or
        // when they all go between the same two points (ADR-0080).
        const side = step.rows.every((r) => r.from.node === step.rows[0]!.from.node && r.to.node === step.rows[0]!.to.node);
        if (step.rows.length > 1 && side) expect(step.text).toMatch(new RegExp(`^${step.rows.length} transfers, .* in all, moved from `));
        else for (let k = 1; k < step.rows.length; k++) {
          const [p, r] = [step.rows[k - 1]!, step.rows[k]!];
          expect(r.time! - p.time!).toBeLessThan(QUICK_STEP);
        }
        // An allocation anywhere in the step is never told as a fact.
        if (step.rows.some((r) => r.basis === "allocation")) expect(step.basis.kind).not.toBe("fact");
        if (step.rows.some((r) => r.role.role === "change")) expect(step.basis.kind).toBe("inferred");
      }
      expect(s.end.title).toBe(t.leads[i]!.title);
      expect(s.known.length).toBeGreaterThan(0);
      // Shares after mixing are said not to be the same coins.
      if (table.allocatedFrom !== null) expect(s.notKnown.join(" ")).toMatch(/same coins/);
      if (t.leads[i]!.claim.kind === "attribution") expect(s.notKnown.join(" ")).toMatch(/a lead, not proof/);
    });
  });

  it("tells a route of repeated payments in as many lines as the graph draws arrows (the SDNY example)", () => {
    const t = account(tronSdny);
    const s = storyRoute(t, 0)!;
    const table = routeTable(t, 0)!;
    expect(table.rows.length).toBeGreaterThan(10);
    expect(s.steps.length).toBeLessThanOrEqual(5);
  });

  it("tells the Colonial Pipeline demo in plain words: rests, shares and where it stops", () => {
    const t = btc(btcForward);
    const largest = t.leads.reduce((b, l, i) => (l.equiv > t.leads[b]!.equiv ? i : b), 0);
    const s = storyRoute(t, largest)!;
    expect(s.intro).toMatch(/^The trace starts from 75(\.\d+)? BTC paid on 2021-05-08/);
    expect(s.steps[0]!.text).toMatch(/^63\.75 BTC moved from DarkSide \(bc1q7eqw…fytpsf\) to address bc1qxu83…eqwg45\.$/);
    expect(s.steps.some((x) => /^After \d+ days at address /.test(x.rest ?? ""))).toBe(true);
    expect(s.steps.every((x) => x.basis.kind === "allocation")).toBe(true);
    expect(s.end.kind).toBe("Not followed");
    expect(s.notKnown.join(" ")).toMatch(/trace onward to find out/);
    // The other branch rested five months: said in a sentence of its own.
    const branch = t.leads.findIndex((_, i) => i !== largest && storyRoute(t, i)!.steps.some((x) => /sat at .* for 5 months/.test(x.rest ?? "")));
    expect(branch).toBeGreaterThanOrEqual(0);
  });

  it("tells points with the same label apart, and a court caption by its first words", () => {
    const s = storyRoute(account(ethExchange), 0)!;
    // Its three transfers between the same two addresses are one step (ADR-0080).
    // Both are named by a label of low confidence: said so on the line (ADR-0083).
    expect(s.steps[0]!.line).toBe("Defendant property 0x8bb6…1fc5 (Low) → Defendant property 0x742b…4ca9 (Low), 3 transfers");
    expect(s.steps[0]!.text).toMatch(/^3 transfers, [\d,]+\.\d\d USDT in all, moved from /);
    // The whole caption is a click away, in the step's sentence, said as a label.
    expect(s.steps[0]!.text).toContain(
      "an address labelled “Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396)” (Low, 0x8bb65f…fd1fc5)",
    );
  });

  it("tells each way to an end as its own list, the main way first", () => {
    const t = btc(btcFanin);
    const i = t.leads.findIndex((_, k) => (storyRoute(t, k)?.others.length ?? 0) > 0);
    expect(i).toBeGreaterThanOrEqual(0);
    const s = storyRoute(t, i)!;
    expect(s.intro).toMatch(/on its main route; another route \(2 transfers\) is told below it\.$/);
    const narrowest = (steps: typeof s.steps) => steps.flatMap((x) => x.rows).reduce((m, r) => (r.equiv < m ? r.equiv : m), steps[0]!.rows[0]!.equiv);
    // The main way carried more at its narrowest step than the other.
    expect(narrowest(s.steps) >= narrowest(s.others[0]!.steps)).toBe(true);
    expect(s.others[0]!.line).toMatch(/ → /);
    // One way: nothing folded.
    expect(storyRoute(btc(btcColonial), 0)!.others).toEqual([]);
  });

  it("tells transfers within the hour as one step", () => {
    const quick = traces
      .flatMap(([, t]) => t.leads.flatMap((_, i) => storyRoute(t, i)?.steps ?? []))
      .filter((x) => x.rows.length > 1 && x.rows.some((r) => r.from.node !== x.rows[0]!.from.node));
    expect(quick.length).toBeGreaterThan(0);
    for (const x of quick) expect(x.text).toMatch(/moved through \d+ addresses( in [^,]+)?, from /);
  });

  it("names the basis of a step in words", () => {
    expect(basisText({ kind: "fact" })).toBe("On-chain fact");
    expect(basisText({ kind: "allocation", rule: "pro-rata" })).toBe("Share counted by the pro-rata rule");
    expect(basisText({ kind: "inferred", what: "likely change back to the sender", confidence: "medium" })).toMatch(/^Inferred/);
  });
});

describe("suggestedOwner", () => {
  const label = (entity: string, category: "exchange" | "sanctioned", confidence: "low" | "medium") => ({
    entity,
    category,
    category_name: category === "exchange" ? "exchange" : "sanctioned",
    confidence,
    pack: "list-023",
    source: "S.D. Iowa 4:25-cv-00348",
    as_of: null,
    note: null,
    basis: "derived" as const,
    role: null,
    listed_from: null,
    listed_to: null,
  });
  it("names what a label suggests as a possibility, never as the owner", () => {
    expect(suggestedOwner([])).toBeNull();
    expect(suggestedOwner([label("Garantex", "sanctioned", "medium")])).toBeNull();
    expect(suggestedOwner([label("Gemini", "exchange", "low")])).toBe(
      "Owner not established: the trace found this service by its behaviour, but a label on its address says Gemini (exchange, low confidence). Possibly Gemini: confirm who runs it before sending a request.",
    );
    expect(suggestedOwner([label("Gemini", "exchange", "low"), label("Kraken", "exchange", "medium")])).toContain("Possibly Gemini or Kraken");
  });
});

describe("a trace that starts from a whole transaction", () => {
  it("counts the payment itself apart, so the Story's count is the end's steps", async () => {
    const { default: chain } = await import("../../fixtures/earlier/btc_trace_payout_chain.json");
    const t = fromBtc(chain as unknown as TraceView);
    const s = storyRoute(t, 0)!;
    expect(t.leads[0]!.hops).toBe(3);
    expect(s.intro).toContain("the payment itself and 3 transfers after it to this end");
  });
  it("says the transfers of a backward trace came before the payment, never after it", async () => {
    const { default: silk } = await import("../../fixtures/earlier/btc_trace_silkroad.json");
    const t = fromBtc(silk as unknown as TraceView);
    const intros = t.leads.map((_, i) => storyRoute(t, i)?.intro ?? "");
    expect(intros.some((i) => /the payment itself and \d+ transfers? before it back to this end/.test(i))).toBe(true);
    expect(intros.some((i) => /after it back to/.test(i))).toBe(false);
  });
});

describe("the count of steps over the Route tab's numbered rows", () => {
  it("accounts for every row's number, in every trace of the demo", () => {
    const files = import.meta.glob<{ default: TraceView }>("../../fixtures/*_trace*.json", { eager: true });
    expect(Object.keys(files).length).toBeGreaterThan(20);
    for (const [name, file] of Object.entries(files)) {
      const t = toTrace(file.default);
      t.leads.forEach((l, i) => {
        const table = routeTable(t, i);
        if (!table || table.rows.length === 0) return;
        const { shown, apart } = rowsLengthText(t, l, table);
        const own = table.rows.filter((r) => !r.cross);
        const last = Math.max(0, ...own.map((r) => r.step));
        const payment = /the payments? traced, row 1, (is|are) not counted/.test(apart) ? 1 : 0;
        const side = Number(/a side route goes on to row (\d+)/.exec(apart)?.[1] ?? 0);
        const swept = foundBySpend(t, l) ? 1 : 0;
        // The highest row is the count, with the payment's row before it, or a side route's last.
        if (side > 0) expect(side, `${name} ${i}`).toBe(last);
        else expect([shown + payment, shown + payment - swept], `${name} ${i}: ${last}`).toContain(last);
        const across = table.rows.find((r) => r.cross);
        if (across) expect(apart, name).toContain(`row ${across.step} is on the other chain`);
      });
    }
  });
  it("dates a step of several transfers from the first to the last", () => {
    const sdny = account(tronSdny);
    const steps = sdny.leads.flatMap((_, i) => storyRoute(sdny, i)?.steps ?? []);
    const several = steps.filter((s) => stepDates(s).includes(" to "));
    expect(several.some((s) => s.rows.length === 7 && stepDates(s).endsWith(" to 2025-05-07"))).toBe(true);
    for (const s of steps.filter((x) => x.until === null)) expect(stepDates(s)).toBe(formatUtcDate(s.time, ""));
  });
  it("says why more steps are told than the limit the trace stopped at", async () => {
    const { default: colonial } = await import("../../fixtures/btc_trace_colonial_further.json");
    const { default: sdny } = await import("../../fixtures/tron_trace_sdny.json");
    const btc = fromBtc(colonial as unknown as TraceView);
    const at = btc.leads.findIndex((l) => l.hops === 4);
    expect(limitCountText(btc, btc.leads[at]!, storyRoute(btc, at)!.steps.length)).toBe("4 steps are told here: steps where only change moved on do not count toward the limit of 3.");
    expect(limitCountText(btc, btc.leads[at]!, 3)).toBeNull();
    const tron = fromAccount(sdny as unknown as AccountTraceView);
    const stopped = tron.leads.find((l) => l.kind.kind === "unexplored" && l.kind.stop.reason === "hop_limit")!;
    expect(limitCountText(tron, stopped, 4)).toBe("4 steps are told here: the payment traced does not count toward the limit of 3.");
    expect(limitCountText(tron, stopped, 13)).toBe("13 steps are told here for the trace's 3: payments side by side count as one step, and the payment traced as none.");
  });
});

describe("what a backward headline says of the way", () => {
  const silkRoad = async () => fromBtc((await import("../../fixtures/btc_trace_silkroad.json")).default as unknown as TraceView);
  it("says no second label once it names a crime's own address as the source", async () => {
    const a = storyAnswer(await silkRoad());
    expect(a.short).toBe(">99.99% came from 2 addresses labelled “Silk Road 2012 (per a complaint)” and was not traced further back.");
    expect(a.headline).toContain("On the way back, all of it went through a flagged wallet labelled “Defendant property");
  });
  it("leads with the crime the money went through where the source is an exchange, and names it too", async () => {
    const t = await silkRoad();
    // As a ransom traced back to the exchange its coins were bought at.
    const ends = new Set(t.leads.map((l) => l.address));
    const at = t.labelsSeen.map((l) => (ends.has(l.address) ? { ...l, entity: "Gemini", category: "exchange" as const } : { ...l, entity: "DarkSide", category: "ransomware" as const }));
    const leads = t.leads.map((l) => ({ ...l, kind: { kind: "endpoint" }, category: "exchange", title: "Gemini (exchange)", stopLabel: null }));
    const a = storyAnswer({ ...t, seed: "00", labelsSeen: at, leads } as unknown as typeof t);
    expect(a.outcomes[0]!.group).toBe("exchange");
    expect(a.short).toMatch(/^All of it went through a flagged wallet labelled “DarkSide”\. .*“Gemini”/);
  });
});

describe("a backward headline's addresses", () => {
  it("are given to stand under it wherever it names one in its short form", () => {
    let seen = 0;
    for (const [name, t] of traces) {
      const short = storyAnswer(t).short;
      if (!/as far as this trace went/.test(short)) continue;
      const at = backwardAddresses(t);
      expect(at.length, name).toBeGreaterThan(0);
      const known = new Set(t.graph.nodes.map((n) => n.address));
      for (const x of at) {
        expect(known.has(x.address), name).toBe(true);
        expect(short.includes(x.address.slice(0, 8)) || (/on the route/i.test(x.what) && /went through (an address labelled|a flagged wallet labelled|the address the)/.test(short)), name).toBe(true);
      }
      seen++;
    }
    expect(seen).toBeGreaterThan(0);
    // Where the headline says the label of what it went through, that is the address under it.
    expect(backwardAddresses(account(tronSdny)).map((x) => x.address.slice(0, 8))).toEqual(["TW6g1duf", "TWzSiPtN"]);
    for (const [, t] of traces) if (t.direction === "forward") expect(backwardAddresses(t)).toEqual([]);
  });
});

describe("an end before a sum of scraps (ADR-0145)", () => {
  const base = fromAccount(ethForward as unknown as AccountTraceView);
  const end = base.leads.find((l) => outcomeGroup(l) === "exchange")!;
  const open = base.leads.find((l) => outcomeGroup(l) === "open")!;
  /** `ends` percent at one exchange, then unfollowed places of the given percents. */
  const made = (ends: number, places: number[]): Trace => {
    const part = (n: number) => (base.shareBase * BigInt(n)) / 100n;
    const leads = [{ ...end, equiv: part(ends) }, ...places.map((n, i) => ({ ...open, address: `0x${String(i).padStart(40, "0")}`, equiv: part(n) }))];
    return { ...base, leads };
  };

  it("says the one large end first, the unfollowed rest second, in words and in bars", () => {
    const a = storyAnswer(made(40, [9, 9, 9, 9, 9]));
    expect(a.outcomes.map((o) => o.group)).toEqual(["exchange", "open"]);
    expect(a.short).toMatch(/^40\.00% reached .*“Example Exchange”.* 45\.00% was not followed further\.$/);
  });

  it("keeps the largest group first where one place in it is larger, or it is most of the money, or the end is small", () => {
    expect(storyAnswer(made(20, [25, 10, 10])).outcomes[0]!.group).toBe("open");
    expect(storyAnswer(made(30, [10, 10, 10, 10, 11])).outcomes[0]!.group).toBe("open");
    expect(storyAnswer(made(9, [8, 8, 8, 8, 8])).outcomes[0]!.group).toBe("open");
  });
});

describe("what an end's name adds to its bar", () => {
  it("drops the bar's own words and keeps a name", () => {
    expect(beyondBar("busy", "Busy wallet, owner unknown")).toBeNull();
    expect(beyondBar("held", "Funds at rest (still held)")).toBeNull();
    expect(beyondBar("contract", "Sent to a contract (not identified)")).toBeNull();
    expect(beyondBar("contract", "Sent to a contract that calls itself Seaport")).toBe("contract that calls itself Seaport");
    expect(beyondBar("exchange", "Likely ProBit (exchange): deposit address")).toBe("Likely ProBit (exchange): deposit address");
  });
});
