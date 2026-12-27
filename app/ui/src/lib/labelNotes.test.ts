import { describe, expect, it } from "vitest";
import type { AccountTraceView, Claim, EntityCategory, TraceView } from "../api/types";
import payoutChain from "../../fixtures/btc_trace_payout_chain.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import { againstListing, listingNotes, listingSentence, senderText, startLabelText, timesAt } from "./labelNotes";
import { fromAccount, toTrace } from "./model";
import { listingBlocks, routeSteps } from "./reportParts";
import { traceBlocks, usedPacks } from "./report";
import { storyRoute } from "./story";

const RECIPIENT = "0x57efff6c3ef1891662c04adfd0fb92aeda736456";
const SOURCE = "0x53e74eb71fbe7f37e430b812d8951b7b0360c1ae";
const claim: Claim = { kind: "attribution", source: "test-mixers", confidence: "high", as_of: null };

/** The synthetic backward trace with the notes the service adds: its start (where the traced
 * payment ended) labelled a mixer pool, and a sanctions listing for the largest source. */
function noted(): AccountTraceView {
  const v = structuredClone(ethBackward) as unknown as AccountTraceView;
  v.label_notes = {
    start: [{ address: { chain: "ethereum", value: RECIPIENT }, entity: "Example Mixer: 100 ETH", category: "mixer", claim }],
    listings: [{ address: SOURCE, entity: "EXAMPLE GROUP", pack: "test-sdn", listed_from: "2024-12-10", listed_to: null }],
  };
  return v;
}

describe("who sent a payment", () => {
  const sent = (...categories: EntityCategory[]) => {
    const v = structuredClone(payoutChain) as unknown as TraceView;
    v.label_notes = { ...v.label_notes, senders: categories.map((category, i) => ({ address: { chain: "bitcoin", value: `a${i}` }, entity: `Example ${i}`, category, claim })) } as TraceView["label_notes"];
    return senderText(toTrace(v));
  };
  it("says what a swap service does, and that an exchange has a record, only where every payer is one", () => {
    expect(sent("bridge")).toContain("takes in one coin and pays out another");
    expect(sent("swap_service", "bridge")).toContain("not straight from your own wallet");
    expect(sent("exchange")).toContain("a withdrawal from an account there");
    expect(sent("exchange", "bridge")).toMatch(/not proof of who holds it\.$/);
    expect(sent("hack")).toMatch(/not proof of who holds it\.$/);
  });
});

describe("a backward trace's start is named by its label", () => {
  it("names the start in the graph, the route lines, the route picture and the report", () => {
    const t = fromAccount(noted());
    const start = t.graph.nodes.find((n) => n.seed)!;
    expect(start.address).toBe(RECIPIENT);
    expect([start.label, start.entity, start.category, start.confidence]).toEqual(["Example Mixer: 100 ETH", "Example Mixer: 100 ETH", "mixer", "high"]);
    // Said as a label, never as a finding.
    expect(startLabelText(t)).toBe(
      `${RECIPIENT}: labelled “Example Mixer: 100 ETH” (Mixer, a label from the “test-mixers” pack, high confidence): a lead, not proof of who holds it`,
    );
    const lead = t.leads.findIndex((l) => l.address === SOURCE);
    const steps = routeSteps(t, lead)!.steps;
    expect(steps.some((s) => s.point.name === "Start: Example Mixer: 100 ETH" && s.point.address === RECIPIENT)).toBe(true);
    const story = storyRoute(t, lead)!;
    expect(story.steps.some((s) => s.line.includes("Example Mixer: 100 ETH"))).toBe(true);
    const fields = traceBlocks(t).flatMap((b) => (b.kind === "fields" ? b.rows : []));
    expect(fields.find((r) => r.label === "Start address")?.value).toBe(startLabelText(t));
  });

  it("leaves a trace without notes as it was", () => {
    const t = fromAccount(ethBackward as unknown as AccountTraceView);
    expect(t.startLabels).toEqual([]);
    expect(t.listings).toEqual([]);
    expect(startLabelText(t)).toBeNull();
    expect(t.graph.nodes.find((n) => n.seed)!.entity).toBeNull();
    expect(listingBlocks(t)).toEqual([]);
    expect(traceBlocks(t).flatMap((b) => (b.kind === "fields" ? b.rows : [])).some((r) => r.label === "Start address")).toBe(false);
  });
});

describe("a sanctions label's listing dates beside the transfers'", () => {
  it("says the transfers there were before the listing date, from two dates", () => {
    const t = fromAccount(noted());
    expect(timesAt(t, SOURCE)).toEqual([1732995200, 1732998080]);
    const [n] = listingNotes(t);
    expect(n!.dates).toBe("listed from 2024-12-10");
    expect(n!.against).toBe("The traced transfers at this address were made on 2024-11-30 (UTC, read from the chain): 10 days before the listing date.");
    expect(listingSentence(n!)).toBe(
      `EXAMPLE GROUP (${SOURCE}): on a sanctions list, listed from 2024-12-10 as the “test-sdn” pack records it. ${n!.against}`,
    );
    const blocks = listingBlocks(t);
    expect(blocks[0]).toEqual({ kind: "heading", level: 2, text: "Sanctions lists: the dates" });
    expect(blocks.some((b) => b.kind === "text" && b.text.includes("not a legal finding"))).toBe(true);
    // In the full report after the answer.
    const report = traceBlocks(t);
    expect(report.some((b) => b.kind === "heading" && b.text === "Sanctions lists: the dates")).toBe(true);
  });

  it("words every case as two dates", () => {
    const from = { listed_from: "2022-04-14", listed_to: null };
    expect(againstListing(["2022-04-04"], from)).toMatch(/on 2022-04-04 .*: 10 days before the listing date\.$/);
    expect(againstListing(["2022-04-13"], from)).toMatch(/: 1 day before the listing date\.$/);
    expect(againstListing(["2022-04-14"], from)).toMatch(/on the listing date itself; whether before or after the listing cannot be told/);
    expect(againstListing(["2022-04-20"], from)).toMatch(/: 6 days after the listing date\.$/);
    expect(againstListing(["2022-04-01", "2022-04-20"], from)).toMatch(/between 2022-04-01 and 2022-04-20 .*: some before the listing date, some on or after it\.$/);
    expect(againstListing(["2022-04-14", "2022-04-20"], from)).toMatch(/: on or after the listing date\.$/);
    expect(againstListing(["2022-05-01", "2022-05-02"], from)).toMatch(/: after the listing date\.$/);
    const both = { listed_from: "2022-01-01", listed_to: "2022-06-30" };
    expect(againstListing(["2022-07-02"], both)).toMatch(/after the date the source stopped listing the address\.$/);
    expect(againstListing(["2022-06-01", "2022-07-02"], both)).toMatch(/some while the source listed the address, some after it stopped\.$/);
    expect(againstListing([], from)).toMatch(/no time for its transfers/);
  });
});

describe("the sender's label", () => {
  it("counts its pack among those that name an address the trace shows, as the report prints it", () => {
    const v = structuredClone(payoutChain) as unknown as TraceView;
    const sender = v.label_notes!.senders![0]!;
    if (sender.claim.kind !== "attribution") throw new Error("the sender's label has a source");
    expect(usedPacks(v).has(sender.claim.source)).toBe(true);
    // Nothing else of this trace is from that pack: the sender's label alone carries it.
    const without = { ...v, label_notes: { ...v.label_notes!, senders: [] } };
    expect(usedPacks(without).has(sender.claim.source)).toBe(false);
  });
});
