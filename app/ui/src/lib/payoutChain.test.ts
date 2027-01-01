import { describe, expect, it } from "vitest";
import chain from "../../fixtures/earlier/btc_trace_payout_chain.json";
import plain from "../../fixtures/btc_trace_forward.json";
import type { TraceView } from "../api/types";
import { fromBtc } from "./model";
import { behindPayoutChain, payoutChainNotes } from "./payoutChain";
import { payoutChainBlocks, traceBlocks } from "./report";
import { shortReport } from "./reportShort";
import { storyAnswer } from "./story";
import { nextTrace } from "../components/DetailsPanel";
import { nodeForLead } from "./graph";
import { PAST_CHAIN_TEXT, nextSteps, pastByTrail, recordsFrom } from "./nextSteps";
import { href } from "./route";

// The WannaCry cash-out of 3 August 2017 as traced on 2026-12-21: 1.8376 BTC paid to one
// address, then a run of four quick payments at one fee rate.
const t = fromBtc(chain as unknown as TraceView);

describe("possibly a service's payout chain (ADR-0098)", () => {
  it("is said once, as a possibility, with the share and the ends behind it", () => {
    const notes = payoutChainNotes(t);
    expect(notes).toHaveLength(1);
    const n = notes[0]!;
    expect(n.found.address).toBe("18hjgJRmafRkJmGNiNDy9sEsERLw53ZWv3");
    expect(n.short).toMatch(/^20\.25% of this \(1\.77 BTC\) went on from the address 18hjgJRm…53ZWv3 through what is possibly a service's payout chain \(inferred\)\. If it is one, the 17 ends after it are that service's payments to other people\.$/);
    expect(n.means.join(" ")).toContain("a run of 4 payments");
    expect(n.means.join(" ")).toContain("cannot tell which");
    expect(n.means.join(" ")).toContain("SpectroCoin");
    expect(n.found.claim.kind === "inference" && n.found.claim.confidence).toBe("low");
  });

  it("names the leads the engine reported, by their place in the list", () => {
    const n = payoutChainNotes(t)[0]!;
    // Each of them came through the run's first transaction; the largest end did not.
    for (const i of n.leads) expect(t.leads[i]!.path).toContain(n.found.first);
    expect(t.leads[0]!.path).not.toContain(n.found.first);
    expect(behindPayoutChain([n], 0)).toBeNull();
    expect(behindPayoutChain([n], n.leads[0]!)).toBe(n);
  });

  it("changes no lead and no amount", () => {
    const without = fromBtc({ ...(chain as unknown as TraceView), payout_chains: [] });
    expect(payoutChainNotes(without)).toEqual([]);
    expect(without.leads.map((l) => [l.title, l.amount])).toEqual(t.leads.map((l) => [l.title, l.amount]));
  });

  it("counts the ends past the run apart, so the answer's figure does not rest on them (ADR-0099)", () => {
    const a = storyAnswer(t);
    const without = storyAnswer(fromBtc({ ...(chain as unknown as TraceView), payout_chains: [] }));
    expect(without.short).toMatch(/^85\.43% reached/);
    expect(a.short).toMatch(/^77\.84% reached an address labelled “HitBTC” \(an exchange\)\./);
    const past = a.outcomes.find((o) => o.group === "past_chain")!;
    // The bar is the note's own share, and says how much of it ended at exchanges.
    expect(past.leads.length).toBe(payoutChainNotes(t)[0]!.leads.length);
    expect(past.text).toMatch(/^20\.25% went on .*possibly a service's payout chain \(inferred\), 7\.59% of the traced amount to addresses labelled or detected as exchanges\. If it is one/);
    // Nothing is lost or counted twice.
    const sum = (x: typeof a) => x.outcomes.reduce((s, o) => s + o.equiv, 0n) + x.rest;
    expect(sum(a)).toBe(sum(without));
    expect(new Set(a.outcomes.flatMap((o) => o.leads)).size).toBe(a.outcomes.flatMap((o) => o.leads).length);
  });

  it("where everything went past the run, the answer still says how much reached exchanges", () => {
    const all = { ...t, leads: t.leads.map((l) => ({ ...l, pastChain: true })) };
    expect(storyAnswer(all).headline).toMatch(/^99\.19% went on through what is possibly.* 85\.43% of the traced amount to addresses labelled or detected as exchanges/);
  });

  it("the records request lists what lies past the run apart, at the end", async () => {
    const { requestBlocks, PAST_CHAIN_HEADING } = await import("./reportParts");
    const services = t.leads.map((l, i) => ({ l, i })).filter(({ l }) => l.kind.kind === "endpoint" && l.address);
    const first = services[0]!.i;
    const some = { ...t, leads: t.leads.map((l, i) => ({ ...l, pastChain: i !== first })) };
    const main = JSON.stringify(requestBlocks(some));
    const later = JSON.stringify(requestBlocks(some, null, "past_chain"));
    expect(main).toContain(t.leads[first]!.address!);
    expect(main).not.toContain("Past a possible payout chain: may be another person's payment");
    expect(main).toContain(PAST_CHAIN_HEADING);
    expect(later).toContain("Past a possible payout chain: may be another person's payment");
    // Every one of them past it: there is no other to ask first, and no second table.
    const all = { ...t, leads: t.leads.map((l) => ({ ...l, pastChain: true })) };
    expect(requestBlocks(all, null, "past_chain")).toEqual([]);
    expect(requestBlocks(all).some((b) => b.kind === "table")).toBe(true);
  });

  it("the address before the run is asked about by its share, before the services past it", async () => {
    const { requestBlocks } = await import("./reportParts");
    const { shortRequestBlocks } = await import("./reportShort");
    const found = t.source.kind === "bitcoin" ? t.source.view.payout_chains![0]! : null;
    const share = payoutChainNotes(t)[0]!.leads.reduce((n, i) => n + t.leads[i]!.equiv, 0n);
    for (const blocks of [requestBlocks(t)]) {
      const row = blocks.flatMap((b) => (b.kind === "table" ? b.rows : [])).find((r) => r.includes(found!.address));
      expect(row).toBeDefined();
      expect(row![0]).toMatch(/^Possibly a service's own address\nNot identified/);
      expect(row![2]).toBe(found!.paid_in);
      // A named service that got more stands above it (before: the unnamed address led the list).
      const rows = blocks.flatMap((b) => (b.kind === "table" ? b.rows : []));
      const larger = t.leads.filter((l) => !l.pastChain && l.equiv > share && rows.some((r) => l.address && r[1]!.includes(l.address)));
      expect(larger.length).toBeGreaterThan(0);
      for (const l of larger) expect(rows.findIndex((r) => r[1]!.includes(l.address!))).toBeLessThan(rows.indexOf(row!));
    }
    // The short report's first page asks the named service that got more, and says the address in full among
    // what to know: an entry of its own only where it got the most.
    expect(JSON.stringify(shortRequestBlocks(t, 6))).not.toContain(found!.address);
    expect(JSON.stringify(shortReport(chain as unknown as TraceView).blocks.find((b) => b.kind === "points"))).toContain(`From ${found!.address} on it went through what is possibly a service's payout chain (inferred)`);
    const most = shortRequestBlocks({ ...t, leads: t.leads.map((l) => (l.pastChain ? l : { ...l, equiv: l.equiv / 100n })) }, 6).find((b) => b.kind === "place");
    expect(most).toMatchObject({ address: found!.address, title: "Possibly a service's own address" });
    const past = shortRequestBlocks({ ...t, leads: t.leads.map((l) => ({ ...l, pastChain: true })) }, 3);
    expect(JSON.stringify(past)).toContain("past a possible payout chain: may be another person's payment");
  });

  it("says that the coin was gathered with others before the run, where it was", () => {
    const view = structuredClone(chain) as unknown as TraceView;
    view.payout_chains![0]!.joined = 6;
    const note = payoutChainNotes(fromBtc(view))[0]!;
    expect(note.means[0]).toContain("gathered with coins of other addresses, 6 in all");
    expect(note.means.join(" ")).toContain("reached past the address");
    expect(payoutChainNotes(t)[0]!.means.join(" ")).toContain("reached through the run");
  });

  it("says nothing of a trace without one, or backward", () => {
    expect(payoutChainNotes(fromBtc(plain as unknown as TraceView))).toEqual([]);
    expect(payoutChainNotes({ ...t, direction: "backward" })).toEqual([]);
  });

  it("is printed in the full report with both readings, and in one sentence in the short one", () => {
    const blocks = payoutChainBlocks(t);
    expect(blocks[0]).toEqual({ kind: "heading", level: 2, text: "Possibly a service on the way" });
    const text = blocks.map((b) => (b.kind === "text" ? b.text : "")).join(" ");
    expect(text).toContain("So does one holder paying out in parts, and the transactions cannot tell which.");
    expect(text).toContain("confidence low");
    const full = JSON.stringify(traceBlocks(chain as unknown as TraceView));
    expect(full).toContain("Possibly a service on the way");
    // Its sentence stands with the answer, before the shares: on the report's first page.
    const all = traceBlocks(chain as unknown as TraceView);
    const answer = all.findIndex((b) => b.kind === "callout");
    expect(all[answer + 1]).toMatchObject({ kind: "text", style: "warn", text: payoutChainNotes(t)[0]!.short });
    expect(all[answer + 2]).toMatchObject({ kind: "bars" });
    const short = JSON.stringify(shortReport(chain as unknown as TraceView));
    expect(short).toContain("possibly a service's payout chain (inferred)");
    expect(short).not.toContain("So does one holder paying out in parts, and the transactions cannot tell which.");
  });
});

describe("the count of places leaves dust apart", () => {
  it("counts amounts under 0.01% beside the places, never as places", async () => {
    const { isDust, leadsCountText } = await import("./story");
    // The WannaCry trace ends at 19 coins, several of a few thousand satoshi.
    const dust = t.leads.filter((l) => isDust(t, l)).length;
    expect(dust).toBeGreaterThan(0);
    expect(leadsCountText(t, true)).toBe("19 leads");
    expect(leadsCountText(t, false)).toMatch(new RegExp(`^\\d+ places it went(?: \\(\\d+ coins\\))?, and ${dust} amounts? under 0\\.01%$`));
    // A trace whose every end is dust says its places as they are.
    const all = { ...t, shareBase: t.shareBase * 1_000_000n };
    expect(leadsCountText(all, false)).not.toContain("under 0.01%");
  });
});

describe("money sent from a labelled perpetrator's address is never \"your\" money", () => {
  it("reads the sender's label, and only the sender's", async () => {
    const { sentFromFlagged } = await import("./documented");
    const view = chain as unknown as TraceView;
    const label = (category: string) => ({
      address: { chain: "bitcoin", value: "12t9YDPgwueZ9NyMgw519p7AA8isjr6SMw" },
      entity: "WannaCry",
      category,
      claim: { kind: "attribution", source: "a-pack", confidence: "high", as_of: null, url: null },
    });
    const sentBy = (category: string | null) =>
      fromBtc({ ...view, label_notes: { ...view.label_notes!, senders: category ? [label(category)] : [] } } as unknown as TraceView);
    expect(sentFromFlagged(sentBy("ransomware"))).toBe(true);
    expect(sentFromFlagged(sentBy("sanctioned"))).toBe(true);
    // An exchange paying out is no perpetrator; no label says nothing.
    expect(sentFromFlagged(sentBy("exchange"))).toBe(false);
    expect(sentFromFlagged(sentBy(null))).toBe(false);
    expect(sentFromFlagged({ ...sentBy("ransomware"), direction: "backward" })).toBe(false);
    // A label on an address that was paid (a lead's) is not the sender's.
    expect(sentFromFlagged(t)).toBe(false);
  });
});

describe("a trace taken on from an end behind the chain", () => {
  const n = payoutChainNotes(t)[0]!;
  // A way on from an end that is no service, behind the chain and not behind it.
  const open = (behind: boolean) => t.leads.findIndex((l, i) => n.leads.includes(i) === behind && l.kind.kind === "unexplored" && nextTrace(t, nodeForLead(t, i)!, l) !== null);
  const params = (i: number) => {
    const r = nextTrace(t, nodeForLead(t, i)!, t.leads[i])!.route;
    if (r.page !== "trace" || !r.params) throw new Error("no way on");
    return r.params;
  };

  it("carries the doubt in its link and its trail; one not behind the chain does not", () => {
    const p = params(open(true));
    expect(p.chained).toBe(true);
    expect(href({ page: "trace", params: p })).toContain("via=chain");
    expect(p.from).toMatch(/ \[past a possible payout chain\]$/);
    const other = open(false);
    if (other >= 0) expect(params(other).chained).toBeUndefined();
  });

  it("says so first in its story and in both reports, saved without its link too, and asks no one there to hold funds", () => {
    const v = plain as unknown as TraceView;
    const on: TraceView = { ...v, report: { ...v.report, config: { ...v.report.config, continued_from: params(open(true)).from! } } };
    const next = fromBtc(on);
    expect(pastByTrail(next)).toBe("chain");
    for (const blocks of [traceBlocks(on), shortReport(on).blocks]) {
      const text = JSON.stringify(blocks);
      expect(text).toContain(PAST_CHAIN_TEXT);
      expect(text.indexOf(PAST_CHAIN_TEXT)).toBeLessThan(text.indexOf(storyAnswer(next).headline.slice(0, 30)));
    }
    expect(JSON.stringify(traceBlocks(v))).not.toContain(PAST_CHAIN_TEXT);
    for (const l of next.leads.filter((x) => x.kind.kind === "endpoint")) {
      expect(nextSteps(next, l, "chain").steps[0]).toContain("possibly a service paying its customers");
      expect(recordsFrom(l, "chain")).toBeNull();
    }
  });

  it("the first trace's own ends behind the chain are no one to ask for a hold either", () => {
    for (const i of n.leads.filter((x) => t.leads[x]!.kind.kind === "endpoint")) {
      expect(nextSteps(t, t.leads[i]!).steps.join(" ")).not.toMatch(/\bhold\b|compliance team/);
      expect(recordsFrom(t.leads[i]!)).toBeNull();
    }
  });
});
