import { describe, expect, it } from "vitest";
import type { AccountTraceView, Claim, EntityCategory, TraceView } from "../api/types";
import payoutChain from "../../fixtures/btc_trace_payout_chain.json";
import colonialBackward from "../../fixtures/btc_trace_colonial_backward.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import { againstListing, listedCustomerText, listedFirst, listedStarts, listingNotes, listingSentence, senderText, startLabelText, timesAt } from "./labelNotes";
import { fromAccount, leadName, toTrace, traceLabels } from "./model";
import { nameInTitle } from "./names";
import { requestLetter } from "./nextSteps";
import { savedTitle } from "./savedTitle";
import { answerBlocks, listingBlocks, routeSteps } from "./reportParts";
import { traceBlocks } from "./report";
import { shortReport } from "./reportShort";
import { summaryBlocks } from "./workbook";
import { drawnStyle } from "./meaning";
import { finishedSummary, storyAnswer, storyRoute } from "./story";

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

describe("a listed person's deposit address at a service (ADR-0165)", () => {
  const trace = (listed: boolean, role = "deposit address of one customer at the exchange") => {
    const v = structuredClone(payoutChain) as unknown as TraceView;
    const at = [...v.report.leads].sort((a, b) => b.amount - a.amount)[0]!;
    at.kind = { kind: "endpoint" };
    at.title = "An Exchange (exchange)";
    at.claim = { kind: "attribution", source: "test-wallets", confidence: "medium", as_of: null };
    at.category = "exchange";
    const address = at.address!.value;
    const label = { entity: "An Exchange", category: "exchange", pack: "test-wallets", confidence: "medium", role };
    v.label_notes = {
      start: [],
      listings: listed ? [{ address, entity: "A PERSON", pack: "test-sdn", listed_from: "2020-03-02", listed_to: null }] : [],
      labels: [{ address, label }, ...(listed ? [{ address, label: { entity: "A PERSON", category: "sanctioned", pack: "test-sdn", confidence: "high" } }] : [])],
    } as unknown as TraceView["label_notes"];
    return { view: v, t: toTrace(v), address };
  };
  const { view, t, address } = trace(true);
  const lead = t.leads.findIndex((l) => l.address === address);
  const FIRST = /^On a sanctions list/;

  it("opens the answer of every report, before the headline", () => {
    const text = listedCustomerText(t)!;
    expect(text).toMatch(FIRST);
    expect(text).toContain(`A PERSON, listed from 2020-03-02, with the address ${address}. A label calls that address their deposit address at An Exchange`);
    const blocks = answerBlocks(t).filter((b) => b.kind !== "heading");
    expect(blocks[0]).toEqual({ kind: "text", text, style: "warn" });
    expect(blocks[1]!.kind).toBe("callout");
    for (const all of [traceBlocks(view), shortReport(view).blocks, summaryBlocks(traceBlocks(view)), summaryBlocks(shortReport(view).blocks)]) {
      const at = all.findIndex((b) => b.kind === "text" && b.text === text);
      expect(at).toBeGreaterThanOrEqual(0);
      expect(at).toBeLessThan(all.findIndex((b) => (b.kind === "callout" || b.kind === "answer") && b.text.includes("An Exchange")));
    }
  });
  it("is said first too where the trace starts at such an address and goes on", () => {
    const v = structuredClone(view);
    const paid = v.report.seed_outputs[0]!.address!.value;
    v.label_notes!.listings[0]!.address = paid;
    for (const l of v.label_notes!.labels!) l.address = paid;
    const s = toTrace(v);
    expect(s.leads.some((l) => l.listed)).toBe(false);
    // All of it still at the address paid, or ended there: nothing followed.
    const there = structuredClone(v);
    for (const l of there.report.leads) {
      l.kind = { kind: "endpoint" };
      l.address = { chain: "bitcoin", value: paid };
    }
    expect(listedStarts(toTrace(there))).toEqual([]);
    // A remainder still there changes nothing: the rest of the money went on.
    const rest = structuredClone(v);
    rest.report.leads.push({ ...structuredClone(rest.report.leads[0]!), kind: { kind: "at_rest" }, address: { chain: "bitcoin", value: paid } });
    expect(listedCustomerText(toTrace(rest))).toContain("what follows may be payments");
    expect(listedCustomerText(toTrace(rest))).not.toContain("does not go on");
    const text = listedCustomerText(s)!;
    expect(text).toMatch(FIRST);
    expect(text).toContain(`with the address paid, ${paid}. A label calls that address their deposit address at An Exchange`);
    expect(answerBlocks(s).filter((b) => b.kind !== "heading")[0]).toEqual({ kind: "text", text, style: "warn" });
    expect(finishedSummary(s, false, false)).toMatch(/^On a sanctions list: A PERSON\. /);
  });
  it("is not said of a start whose money is still there because another start's went on", () => {
    const v = structuredClone(view);
    const paid = "17UVSMegvrzfobKC82dHXpZLtLcqzW9stF";
    v.report.seed_outputs.push({ ...structuredClone(v.report.seed_outputs[0]!), vout: 77, address: { chain: "bitcoin", value: paid } });
    v.report.leads.push({ ...structuredClone(v.report.leads[0]!), kind: { kind: "at_rest" }, address: { chain: "bitcoin", value: paid } });
    v.label_notes!.listings[0]!.address = paid;
    for (const l of v.label_notes!.labels!) l.address = paid;
    expect(listedStarts(toTrace(v))).toEqual([]);
  });
  it("is never said of a listing that has ended as if it were in force", () => {
    const v = structuredClone(view);
    v.label_notes!.listings[0]!.listed_to = "2023-01-01";
    const s = toTrace(v);
    expect(finishedSummary(s, false, false)).not.toMatch(FIRST);
    expect(s.leads[lead]!.title).toBe("An Exchange (exchange)");
    expect(s.graph.nodes.find((x) => x.address === address)!.label).not.toContain("Sanctioned person");
    // The dates are still told.
    expect(listingNotes(s)[0]!.dates).toContain("2023-01-01");
    // Listed again by another list still in force: said.
    const again = structuredClone(v);
    again.label_notes!.listings.push({ address, entity: "A PERSON", pack: "other", listed_from: "2024-01-01", listed_to: null });
    expect(finishedSummary(toTrace(again), false, false)).toMatch(FIRST);
  });
  it("is said by the point in every picture, in the danger colour", () => {
    const n = t.graph.nodes.find((x) => x.address === address)!;
    expect([n.entity, n.label, n.category]).toEqual(["Sanctioned person at An Exchange", "Sanctioned person at An Exchange", "sanctioned"]);
    expect(drawnStyle(t, n)).toBe("sanctioned");
    expect(toTrace(trace(false).view).graph.nodes.find((x) => x.address === address)!.category).not.toBe("sanctioned");
    expect(traceLabels(t).filter((l) => l.address === address).map((l) => l.entity)).toEqual(["A PERSON", "An Exchange"]);
  });
  it("opens the end's name in the lists, the Route heading, the details and the files", () => {
    const l = t.leads[lead]!;
    for (const advanced of [true, false]) expect(leadName(l, advanced)).toBe("On a sanctions list (A PERSON): An Exchange (exchange)");
    // The service's name is still read from it, for the headline and the words to send.
    expect(nameInTitle(l.title)).toBe("An Exchange");
    expect(storyAnswer(t).headline).toContain("An Exchange");
  });
  it("opens the copied letter, the spoken line and a saved trace's title", () => {
    const l = t.leads[lead]!;
    const letter = requestLetter(t, l, "exchange");
    expect(letter.split("\n\n")[0]).toBe("To An Exchange:");
    expect(letter.split("\n\n")[1]).toMatch(/^Please note first: this address is on a sanctions list, as an address of A PERSON\./);
    expect(finishedSummary(t, false, false)).toMatch(FIRST);
    expect(savedTitle(t)).toMatch(FIRST);
  });
  it("opens the letter for several addresses at one service, naming the listed one, whichever end is pressed", () => {
    const l = t.leads[lead]!;
    const other = { ...l, address: "1BoatSLRHtKNngkdXEeobR76b53LETtpyT", listed: undefined as never, txid: null as never, equiv: l.equiv / 2n };
    const two = { ...t, leads: [...t.leads, other] };
    for (const pressed of [l, other]) {
      const text = requestLetter(two, pressed, "exchange");
      expect(text.split("\n\n")[1]).toMatch(new RegExp(`^Please note first: the address ${address} is on a sanctions list, as an address of A PERSON\\.`));
      expect(text).toContain(other.address);
      expect(text).toContain("The names of the addresses and the way there come from");
    }
  });
  it("is not said where nobody is listed, or where the label says something else of the address", () => {
    for (const { t: other } of [trace(false), trace(true, "hot wallet")]) {
      expect(listedCustomerText(other)).toBeNull();
      expect(listedFirst(other)).toBe("");
      expect(other.leads.some((l) => FIRST.test(l.title))).toBe(false);
    }
  });
  it("says a listing without a date as one", () => {
    const [n] = listingNotes({ ...t, listings: [{ address, entity: "A PERSON", pack: "p", listed_from: null, listed_to: null }] });
    expect(n!.dates).toBe("listed (since when is not recorded)");
    expect(n!.against).not.toContain("while the source listed");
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
      `${RECIPIENT}: labelled “Example Mixer: 100 ETH” (Mixer, a label of high confidence): a lead, not proof of who holds it`,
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
      `EXAMPLE GROUP (${SOURCE}): on a sanctions list, listed from 2024-12-10. ${n!.against}`,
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
    expect(againstListing(["2022-07-02"], both)).toMatch(/after the date the address was taken off the list\.$/);
    expect(againstListing(["2022-06-01", "2022-07-02"], both)).toMatch(/some while the address was listed, some after it was taken off\.$/);
    expect(againstListing([], from)).toMatch(/no time for its transfers/);
  });
});

describe("the sender's label", () => {
  it("is on the way of a trace back from a whole transaction, once, on its point and in the list of labels seen", () => {
    const v = structuredClone(colonialBackward) as unknown as TraceView;
    const payer = v.graph.nodes.find((n) => n.address && !v.report.labels_seen.some((l) => l.address.value === n.address))!;
    const label = { address: { chain: "bitcoin", value: payer.address! }, entity: "Example ransom wallet", category: "ransomware", claim } as never;
    const before = toTrace(structuredClone(v)).labelsSeen.length;
    v.label_notes = { ...v.label_notes, senders: [label, ...v.report.labels_seen.slice(0, 1)] } as TraceView["label_notes"];
    const t = toTrace(v);
    expect(t.labelsSeen).toHaveLength(before + 1);
    expect(t.graph.nodes.find((n) => n.address === payer.address)!.label).toContain("Example ransom wallet");
    expect(JSON.stringify(shortReport(v, {}).blocks) + JSON.stringify(traceBlocks(v))).toContain("Example ransom wallet");
    // Forward it is who sent the payment, said in its own sentence.
    expect(senderText(t)).toBeNull();
  });
});
