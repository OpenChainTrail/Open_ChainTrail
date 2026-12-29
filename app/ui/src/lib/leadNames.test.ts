import { describe, expect, it } from "vitest";
import btcColonial from "../../fixtures/earlier/btc_trace_colonial.json";
import btcSilkRoad from "../../fixtures/earlier/btc_trace_silkroad.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import tronHamas from "../../fixtures/tron_trace_hamas.json";
import ethExchange from "../../fixtures/earlier/eth_trace_exchange10.json";
import type { AccountTraceView, Claim, TraceView } from "../api/types";
import { plural } from "./format";
import { nameInTitle } from "./names";
import { busySize, isBusyOnly, labelledStopTitle, leadCategory, plainStopTitle, possiblyTitle, possiblyWords, stopWords } from "./leadNames";
import { changeAlsoEnd, fromAccount, fromBtc, leadKind, leadMeaning, leadName } from "./model";
import { nextSteps } from "./nextSteps";
import { moneyAnswer } from "./storyMoney";
import { traceBlocks } from "./report";
import { mainRouteHops, plainKind, routeLengthText } from "./story";
import { routeTable } from "./routeTable";
import { finishedSummary, leadsCountText, routeChoices, storyAnswer, storyRoute } from "./story";

const low: Claim = { kind: "attribution", source: "list-150", confidence: "low", as_of: "2026-12-01" };
const label = (entity: string, claim: Claim = low) => ({ address: "a", entity, category: "exchange" as const, claim });

describe("one name for one end (lib/leadNames.ts)", () => {
  it("names a stop at a labelled address in the Story's words, never as an end", () => {
    const hop = { reason: "hop_limit" } as const;
    const medium: Claim = { ...low, confidence: "medium" } as Claim;
    expect(labelledStopTitle("forward", label('Case (2021): the FBI\'s "Subject Address"', medium), hop)).toBe(
      "Stopped at a labelled address: FBI's ‘Subject Address’ (this trace's limit; the money may have moved on)",
    );
    expect(labelledStopTitle("backward", label("Defendant property, United States v. X (S.D.N.Y.)", medium), hop)).toBe(
      "Came from a labelled address: Defendant property (this trace's limit; the money came from further back)",
    );
    // A low-confidence label says so in the name itself.
    expect(labelledStopTitle("forward", label("Coinbase"), { reason: "budget" })).toBe(
      "Stopped at a labelled address (low-confidence label): Coinbase (transaction budget used up, not followed further)",
    );
    for (const t of [labelledStopTitle("forward", label("X"), hop), labelledStopTitle("backward", label("X"), hop)]) {
      expect(t).not.toMatch(/\b(ended|end|reached an|exchange)\b/i);
    }
  });

  it("says a limit in plain words at the Standard level only for the hop limit", () => {
    expect(plainStopTitle("forward", { kind: "unexplored", stop: { reason: "hop_limit" } }, 8)).toBe("We stopped here after 8 steps; the money may have moved on");
    expect(plainStopTitle("backward", { kind: "unexplored", stop: { reason: "hop_limit" } }, 1)).toBe("We stopped here after 1 step; the money came from further back");
    expect(plainStopTitle("forward", { kind: "unexplored", stop: { reason: "budget" } }, 8)).toBeNull();
    expect(plainStopTitle("forward", { kind: "at_rest" }, 8)).toBeNull();
    expect(stopWords({ reason: "hop_limit" })).toBe("step limit reached");
    expect(stopWords({ reason: "error", detail: "the address has more than 2000 movements of USDT; raise the history limit" })).toBe("too busy to follow");
  });

  it("says a label on an end found by behaviour with how sure it is", () => {
    expect(possiblyWords(label("Coinbase"), null)).toBe("a low-confidence label calls it Coinbase");
    expect(possiblyWords(label("Coinbase"), { basis: "research" })).toBe("a low-confidence label calls it Coinbase");
    expect(possiblyTitle("Likely service (busy wallet)", label("Upbit"), { basis: "derived" })).toBe(
      "Likely service (busy wallet); a low-confidence label (OpenChainTrail's own match) calls it Upbit",
    );
  });

  it("counts with one helper: never \"1 leads\"", () => {
    expect(plural(1, "lead")).toBe("1 lead");
    expect(plural(0, "lead")).toBe("0 leads");
    expect(plural(1204, "branch", "branches")).toBe("1,204 branches");
  });
});

describe("the Colonial trace: one name in every place", () => {
  const t = fromBtc(btcColonial as unknown as TraceView);
  const a = storyAnswer(t);
  const stop = t.leads[a.outcomes[0]!.leads[0]!]!;

  it("calls the lead what the headline and its bar call it", () => {
    expect(a.short).toContain("stopped at an address labelled FBI's ‘Subject Address’");
    expect(a.outcomes[0]!.label).toContain("Stopped at an address labelled FBI's ‘Subject Address’");
    expect(stop.title).toMatch(/^Stopped at a labelled address: FBI's ‘Subject Address’ \(this trace's limit; the money may have moved on\)$/);
    expect(leadName(stop, false)).toContain("this trace's limit");
    expect(leadKind(t, stop)).toBe("Stopped at a labelled address");
    // The graph's point carries the same name.
    expect(t.graph.nodes.find((n) => n.lead?.index === t.leads.indexOf(stop))?.lead?.title).toBe(stop.title);
  });

  it("keeps it true: not an end, not an exchange, the label a label", () => {
    expect(stop.kind.kind).toBe("unexplored");
    expect(stop.category).toBeNull();
    expect(stop.stopLabel?.category).toBe("forfeiture");
    const meaning = leadMeaning(t, stop);
    expect(meaning).toContain("a label, not a finding");
    expect(meaning).toContain("by its rules this is not an end");
    expect(nextSteps(t, stop).steps[0]).toContain("a label, a lead and not proof");
    expect(storyRoute(t, t.leads.indexOf(stop))!.end.kind).toBe("Stopped at a labelled address");
  });

  it("says it aloud when the trace ends, with no \"0 endpoints\"", () => {
    const said = finishedSummary(t, false, false);
    expect(said).toBe("Trace finished: 2 places it went. 84.92%: Stopped at an address labelled FBI's ‘Subject Address’, not followed further. Results are in the panel after the graph.");
    expect(finishedSummary(t, true, true)).toMatch(/^Trace stopped: 2 leads\. /);
  });

  it("names the other stop in plain words at Standard, the exact term at Advanced", () => {
    const other = t.leads.find((l) => !l.stopLabel)!;
    expect(other.title).toBe("Not followed: step limit reached");
    expect(leadName(other, false)).toBe("We stopped here after 3 steps; the money may have moved on");
    expect(leadName(other, true)).toBe("Not followed: step limit reached");
  });
});

describe("places: several leads at one address are one line", () => {
  const t = fromBtc(btcSilkRoad as unknown as TraceView);

  it("offers the two sources, largest first, never forty-seven coins of 3.6%", () => {
    const choices = routeChoices(t, null, 8);
    expect(choices.map((c) => [t.leads[c.lead]!.address, c.share, c.leads.length])).toEqual([
      ["1BBqjKsYuLEUE9Y5WzdbzCtYzCiQgHqtPN", "68.31%", 20],
      ["1BADznNF3W1gi47R65MQs754KB7zTaGuYZ", "31.69%", 27],
    ]);
    // The board opens on the largest source.
    const first = storyAnswer(t).outcomes[0]!.leads[0]!;
    expect(t.leads[first]!.address).toBe("1BBqjKsYuLEUE9Y5WzdbzCtYzCiQgHqtPN");
    expect(storyRoute(t, first)!.end.place).toMatchObject({ count: 20, share: "68.31%" });
  });

  it("keeps the lead being told chosen in the list", () => {
    const mine = t.leads.findIndex((l) => l.address === "1BADznNF3W1gi47R65MQs754KB7zTaGuYZ");
    const choices = routeChoices(t, mine, 1);
    expect(choices.map((c) => c.lead)).toContain(mine);
    expect(choices).toHaveLength(2);
  });

  it("counts places in the Standard level's words and leads at Advanced", () => {
    expect(leadsCountText(t, false)).toBe("2 places it came from (47 coins)");
    expect(leadsCountText(t, true)).toBe("47 leads");
    expect(leadsCountText(fromAccount(tronSdny as unknown as AccountTraceView), false)).toBe("6 places it came from");
  });
});

describe("a low-confidence name on a busy wallet the trace found by behaviour", () => {
  // No recorded trace has one: the Exchange 10 trace's busy wallet with a Low label added to what
  // the trace saw (the engine lists a label it met and did not stop on in `labels_seen`).
  const v = ethExchange as unknown as AccountTraceView;
  const address = v.report.leads[0]!.address!;
  const seen = { address, entity: "Coinbase", category: "exchange", claim: { kind: "attribution", source: "some-pack", url: null, confidence: "low", as_of: null } };
  const t = fromAccount({ ...v, report: { ...v.report, labels_seen: [...v.report.labels_seen, seen] } } as unknown as AccountTraceView);
  const lead = t.leads[0]!;

  it("says the name in the lead's title with its caveat, and the end stays inferred", () => {
    expect(lead.title).toBe("Busy wallet; a low-confidence label calls it Coinbase");
    // A name in brackets is no kind of service: the end has no name of its own.
    for (const n of ["Coinbase", "Huobi (HTX)"]) expect(nameInTitle(possiblyTitle("Busy wallet", label(n), null)), n).toBeNull();
    expect(nameInTitle(possiblyTitle("Likely Bitso (exchange): deposit address", label("Huobi (HTX)"), null))).toBe("Bitso");
    expect(lead.claim).toEqual(fromAccount(v).leads[0]!.claim);
    expect(lead.claim).toMatchObject({ kind: "inference", heuristic: "service.busy_wallet" });
    expect(lead.confidence).toBe(fromAccount(v).leads[0]!.confidence);
    expect(lead.category).toBe(fromAccount(v).leads[0]!.category);
  });

  it("says it in the headline, the money answer and the report's lead table", () => {
    const a = storyAnswer(t);
    expect(a.short).toContain("reached a busy wallet; a low-confidence label calls it Coinbase (possibly, not confirmed).");
    expect(a.headline).toContain("a low-confidence label calls its address “Coinbase”");
    const m = moneyAnswer(t, a, { past: null, own: true });
    expect(m?.headline).toBe(
      "Almost all of your 194,591.33 USDT reached a busy wallet; a low-confidence label calls it Coinbase (possibly, not confirmed).",
    );
    // Never as a fact, never as an exchange reached.
    for (const said of [a.short, m?.headline ?? ""]) expect(said).not.toMatch(/reached (an address labelled|Coinbase|an exchange)/);
    expect(JSON.stringify(traceBlocks(t, {}))).toContain("a low-confidence label calls it Coinbase");
  });
});

describe("wording that agreed with itself", () => {
  it("an output called change whose address is also an end says both in one line", () => {
    const t = fromAccount(ethExchange as unknown as AccountTraceView);
    const end = t.leads.find((l) => l.kind.kind === "endpoint")!;
    const change = { role: "change", confidence: "medium" };
    const said = changeAlsoEnd(t, change, end.address);
    expect(said).toContain("the same address is also an end of this trace");
    expect(said).toContain(end.title);
    expect(said).toContain("two findings about one address, by different rules");
    // Only for change, and only where the address is an end.
    expect(changeAlsoEnd(t, { role: "payment" }, end.address)).toBe("");
    expect(changeAlsoEnd(t, change, "0x0000000000000000000000000000000000000001")).toBe("");
    expect(changeAlsoEnd(t, change, null)).toBe("");
  });

  it("a lead's count and its main route's are said together where they differ", () => {
    expect(routeLengthText(2, 4)).toBe("shortest route 2 hops, main route 4");
    expect(routeLengthText(1, 3)).toBe("shortest route 1 hop, main route 3");
    expect(routeLengthText(3, 3)).toBe("3 hops");
    expect(routeLengthText(1, 1)).toBe("1 hop");
    expect(routeLengthText(2, 0)).toBe("2 hops");
    expect(routeLengthText(0, 0)).toBe("at the start");
    // On a recorded trace the main route never ends before the lead's own count.
    const t = fromAccount(tronSdny as unknown as AccountTraceView);
    t.leads.forEach((l, i) => {
      const rows = routeTable(t, i)?.rows ?? [];
      if (rows.length > 0 && l.hops > 0) expect(mainRouteHops(rows)).toBeGreaterThanOrEqual(1);
    });
    const story = storyRoute(t, 0)!;
    const reach = mainRouteHops(routeTable(t, 0)!.rows);
    if (reach > t.leads[0]!.hops) expect(story.intro).toContain(routeLengthText(t.leads[0]!.hops, reach));
    else expect(story.intro).not.toContain("shortest route");
  });

  it("the Standard level says a limit and an end without the trade's words", () => {
    const t = fromBtc(btcSilkRoad as unknown as TraceView);
    const l = t.leads.find((x) => x.kind.kind === "unexplored" && !x.stopLabel)!;
    const plain = leadMeaning(t, l, true);
    expect(plain).toBe("The trace did not trace this money further back (step limit reached). That is a limit of the trace, not a place the money came from.");
    expect(plain).not.toMatch(/hop|endpoint/i);
    expect(leadMeaning(t, l)).toContain("step limit reached");
    expect(plainKind("Endpoint", "forward")).toBe("Where it ended");
    expect(plainKind("Endpoint", "backward")).toBe("Where it came from");
    expect(plainKind("Funds at rest", "forward")).toBe("Funds at rest");
  });
});


describe("a contract no label names", () => {
  it("is a contract in the lists and reports too, never an unidentified service", () => {
    const t = fromAccount(tronHamas as unknown as AccountTraceView);
    const contract = t.leads.find((l) => l.claim.kind === "inference" && l.claim.heuristic === "account.contract")!;
    expect(contract.category).toBe("unknown_service");
    expect(leadCategory(contract)).toBe("Contract");
    const exchange = t.leads.find((l) => l.category === "exchange")!;
    expect(leadCategory(exchange)).toBe("Exchange");
    const printed = JSON.stringify(traceBlocks(tronHamas as unknown as AccountTraceView));
    expect(printed).not.toMatch(/Unidentified service(?! or contract)/);
  });
});

describe("a route that ends at the step limit", () => {
  it("states no second count of steps beside the limit", () => {
    const t = fromBtc(btcSilkRoad as unknown as TraceView);
    expect(storyRoute(t, 0)!.intro).not.toContain("counted as");
  });
});

describe("an end known only by its activity (ADR-0138)", () => {
  it("is explained as a busy wallet nobody has named, never as a known or detected service", async () => {
    const { default: ten } = await import("../../fixtures/earlier/eth_trace_exchange10.json");
    const t = fromAccount(ten as never);
    const busy = t.leads.filter((l) => l.kind.kind === "endpoint" && isBusyOnly(l));
    expect(busy).toHaveLength(1);
    expect(leadMeaning(t, busy[0]!)).toMatch(/reached a busy wallet\..*Nobody has named its owner/);
    expect(leadMeaning(t, busy[0]!)).not.toContain("detected service");
    // Its size is said, from the count the engine read; never at an end that has a name.
    expect(busySize(busy[0]!)).toBe("The wallet has at least 10,000 transactions in all.");
    expect(t.leads.filter((l) => !isBusyOnly(l)).every((l) => busySize(l) === null)).toBe(true);
    const counted = { ...busy[0]!, claim: { ...busy[0]!.claim, evidence: ["address has 41716 transactions and has spent 41639 outputs (busy wallet)"] } as Claim };
    expect(busySize(counted)).toBe("The wallet has 41,716 transactions in all.");
  });
});
