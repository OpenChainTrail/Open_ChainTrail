import { describe, expect, it } from "vitest";
import btcColonial from "../../fixtures/btc_trace_colonial.json";
import btcSilkRoad from "../../fixtures/btc_trace_silkroad.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import type { AccountTraceView, Claim, TraceView } from "../api/types";
import { plural } from "./format";
import { labelledStopTitle, plainStopTitle, possiblyTitle, possiblyWords, stopWords } from "./leadNames";
import { fromAccount, fromBtc, leadKind, leadMeaning, leadName } from "./model";
import { nextSteps } from "./nextSteps";
import { finishedSummary, leadsCountText, routeChoices, storyAnswer, storyRoute } from "./story";

const low: Claim = { kind: "attribution", source: "walletexplorer", confidence: "low", as_of: "2026-12-01" };
const label = (entity: string, claim: Claim = low) => ({ address: "a", entity, category: "exchange" as const, claim });

describe("one name for one end (lib/leadNames.ts)", () => {
  it("names a stop at a labelled address in the Story's words, never as an end", () => {
    const hop = { reason: "hop_limit" } as const;
    const medium: Claim = { ...low, confidence: "medium" } as Claim;
    expect(labelledStopTitle("forward", label('Case (2021): the FBI\'s "Subject Address"', medium), hop, false)).toBe(
      "Stopped at a labelled address: FBI's ‘Subject Address’ (hop limit reached, not followed further)",
    );
    expect(labelledStopTitle("backward", label("Defendant property, United States v. X (S.D.N.Y.)", medium), hop, true)).toBe(
      "Came from a labelled address: Defendant property (step limit reached, not traced further back)",
    );
    // A low-confidence label says so in the name itself.
    expect(labelledStopTitle("forward", label("Coinbase"), { reason: "budget" }, false)).toBe(
      "Stopped at a labelled address (low-confidence label): Coinbase (transaction budget used up, not followed further)",
    );
    for (const t of [labelledStopTitle("forward", label("X"), hop, false), labelledStopTitle("backward", label("X"), hop, true)]) {
      expect(t).not.toMatch(/\b(ended|end|reached an|exchange)\b/i);
    }
  });

  it("says a limit in plain words at the Standard level only for the hop limit", () => {
    expect(plainStopTitle("forward", { kind: "unexplored", stop: { reason: "hop_limit" } }, 8)).toBe("Not followed further (the trace stops after 8 steps)");
    expect(plainStopTitle("backward", { kind: "unexplored", stop: { reason: "hop_limit" } }, 1)).toBe("Not traced further back (the trace stops after 1 step)");
    expect(plainStopTitle("forward", { kind: "unexplored", stop: { reason: "budget" } }, 8)).toBeNull();
    expect(plainStopTitle("forward", { kind: "at_rest" }, 8)).toBeNull();
    expect(stopWords({ reason: "hop_limit" }, true)).toBe("step limit reached");
    expect(stopWords({ reason: "error", detail: "the address has more than 2000 movements of USDT; raise the history limit" }, false)).toBe("too busy to follow");
  });

  it("says a label on an end found by behaviour with how sure its source is and who that is", () => {
    expect(possiblyWords(label("Coinbase"), null)).toBe("one low-confidence source (a third-party label) calls it Coinbase");
    expect(possiblyWords(label("Coinbase"), { basis: "research" })).toBe("one low-confidence source (published research) calls it Coinbase");
    expect(possiblyTitle("Likely service (busy wallet)", label("Upbit"), { basis: "derived" })).toBe(
      "Likely service (busy wallet); one low-confidence source (ChainTrail's own match) calls it Upbit",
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
    expect(stop.title).toMatch(/^Stopped at a labelled address: FBI's ‘Subject Address’ \(hop limit reached, not followed further\)$/);
    expect(leadName(stop, false)).toContain("step limit reached");
    expect(leadKind(t, stop)).toBe("Stopped at a labelled address");
    // The graph's point carries the same name.
    expect(t.graph.nodes.find((n) => n.lead?.index === t.leads.indexOf(stop))?.lead?.title).toBe(stop.title);
  });

  it("keeps it true: not an end, not an exchange, the label a label", () => {
    expect(stop.kind.kind).toBe("unexplored");
    expect(stop.category).toBeNull();
    expect(stop.stopLabel?.category).toBe("ransomware");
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
    expect(other.title).toBe("Not followed: hop limit reached");
    expect(leadName(other, false)).toBe("Not followed further (the trace stops after 3 steps)");
    expect(leadName(other, true)).toBe("Not followed: hop limit reached");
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
