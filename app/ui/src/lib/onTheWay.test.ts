import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import colonialJson from "../../fixtures/btc_trace_colonial_further.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import { documentSays } from "./documented";
import { type MFlow, type Trace, toTrace } from "./model";
import { sweptInto } from "./leadNames";
import { lineName } from "./names";
import { ON_THE_WAY_PERCENT, onTheWay } from "./onTheWay";
import { answerBlocks, statBlocks } from "./reportParts";
import { answerDocumentNote, answerLead, finishedSummary, mostlyOneExchange, storyAnswer, storyRoute, wayLeads } from "./story";
import { moneyAnswer } from "./storyMoney";
import { transitLayout } from "./transit";

// The Colonial Pipeline ransom traced past the address the seizure affidavit names (ADR-0141).
const colonial = () => toTrace(colonialJson as unknown as TraceView);
const FBI = "bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfsegq";
const into = (t: Trace, address: string) => t.flows.filter((f) => f.to === address);

describe("a labelled address most of the money went through (ADR-0141)", () => {
  it("opens the answer, in shares and in money, though the trace went a step further", () => {
    const t = colonial();
    const way = onTheWay(t)!;
    expect(way.address).toBe(FBI);
    // One payment brought it; the 5.40 BTC of its own later payment that came back to it are not counted again.
    const [first, ...back] = into(t, FBI).sort((a, b) => a.hop - b.hop);
    expect(back.reduce((s, f) => s + f.equiv, 0n)).toBe(540262333n);
    expect(way.equiv).toBe(first!.equiv);
    const a = storyAnswer(t);
    expect(a.headline).toMatch(/^84\.92% of the traced amount reached an address labelled .*Subject Address.*a label, not a finding.*then went on\. When the trace stopped, 99\.92% was not followed further/);
    const money = moneyAnswer(t, a, { past: null, own: false })!;
    expect(money.headline).toMatch(/63\.69 of the 75 BTC paid reached an address labelled .*Subject Address/);
    expect(money.line).toMatch(/^That is 84\.92% of the payment\. Where the trace stopped: 74\.94 BTC \(99\.92%\) was not followed further\.$/);
    // One share under its name, the headline's: what came back to it is in "not followed".
    expect(a.outcomes.map((o) => o.key)).toEqual(["open"]);
    expect(finishedSummary(t, false, false)).toContain("84.92%: Reached an address labelled FBI's ‘Subject Address’, then went on. Where the trace stopped: 99.92%: Not followed");
    expect(statBlocks(t, { value: "", detail: "", accent: "#000000" })[0]).toMatchObject({ items: [{}, { label: "Reached an address labelled FBI's ‘Subject Address’, then went on", value: "84.92%" }, {}, {}] });
    expect(documentSays(t.seed, t.labelsSeen.map((l) => l.address))).not.toBeNull();
  });

  it("tells the route through that address first, each step naming where the money went", () => {
    const t = colonial();
    const way = onTheWay(t)!;
    const [first, ...others] = wayLeads(t, way);
    expect(first).toBe(answerLead(t));
    expect(others.every((i) => t.leads[i]!.equiv <= t.leads[first!]!.equiv)).toBe(true);
    const lines = storyRoute(t, first!)!.steps.map((s) => s.line);
    expect(lines[0]).toMatch(/^DarkSide \(Low\) → Colonial Pipeline ransom 2021 bc1qxu…\S+ \(85\/15 split, or change\)$/);
    // DarkSide's 85% and 15%: the rule's own reading, change, is not said alone (ADR-0144).
    expect(storyRoute(t, first!)!.steps[0]!.text).toMatch(/divided 85% to 15%: both parts may be shares.*sender's change \(inferred/);
    expect(lines[1]!.startsWith(lines[0]!.split(" → ")[1]!.replace(" (85/15 split, or change)", ""))).toBe(true);
  });

  it("says its label is that document's word, in the Story and the reports", () => {
    const t = colonial();
    const note = answerDocumentNote(t, storyAnswer(t));
    expect(note).toMatch(/^The label .*Subject Address.* rests on the same record as this case: the two are one statement, so neither confirms the other\.$/);
    expect(answerBlocks(t)).toContainEqual({ kind: "text", style: "small", text: note });
  });

  it("is said from one half on, and not under it", () => {
    const t = colonial();
    const at = (share: bigint): Trace => {
      const flows = t.flows.map((f): MFlow => (f.to === FBI ? { ...f, equiv: 0n } : f));
      const first = flows.reduce((a, f, i) => (f.to === FBI && (a < 0 || f.hop < flows[a]!.hop) ? i : a), -1);
      flows[first] = { ...flows[first]!, equiv: share };
      // The other addresses the affidavit names are left out: only this one is asked about.
      return { ...t, flows, labelsSeen: t.labelsSeen.filter((l) => l.address === FBI) };
    };
    expect(ON_THE_WAY_PERCENT).toBe(50n);
    const half = (t.shareBase + 1n) / 2n;
    expect(onTheWay(at(half))?.address).toBe(FBI);
    expect(onTheWay(at(half - 1n))).toBeNull();
  });

  it("does not count coins again that came back to the address", () => {
    const t = colonial();
    const on = t.flows.find((f) => f.from === FBI && f.to && f.to !== FBI)!;
    const back: MFlow = { ...on, from: on.to, to: FBI };
    expect(onTheWay({ ...t, flows: [...t.flows, back] })!.equiv).toBe(onTheWay(t)!.equiv);
  });

  it("is never a low-confidence name, a start, the end itself, or part of a backward answer", () => {
    const t = colonial();
    const only = (f: (l: Trace["labelsSeen"][number]) => Trace["labelsSeen"][number]) => ({ ...t, labelsSeen: t.labelsSeen.filter((l) => l.address === FBI).map(f) });
    expect(onTheWay(only((l) => l))).not.toBeNull();
    expect(onTheWay(only((l) => ({ ...l, claim: { ...l.claim, confidence: "low" } as typeof l.claim })))).toBeNull();
    expect(onTheWay({ ...only((l) => l), starts: [{ ...t.starts[0]!, address: FBI }] })).toBeNull();
    expect(onTheWay({ ...only((l) => l), flows: t.flows.filter((f) => f.from !== FBI) })).toBeNull();
    expect(onTheWay({ ...t, direction: "backward" })).toBeNull();
  });
});

describe("several exchanges, one of them with most of it", () => {
  it("names that one, and only where it holds at least half", () => {
    const t = toTrace(exchange10 as never);
    expect(storyAnswer(t).headline).toBe("100.00% reached exchanges (labelled or detected): 99.95% at an address likely one of “ProBit”, an exchange (inferred), 0.05% at others.");
    const split = (one: bigint, two: bigint) => ({ ...t, leads: t.leads.map((l, i) => ({ ...l, equiv: i === 0 ? one : two })) });
    expect(mostlyOneExchange(split(50n, 50n), [0, 1])?.leads).toEqual([0]);
    expect(mostlyOneExchange({ ...split(49n, 51n), leads: split(49n, 51n).leads.map((l, i) => (i === 1 ? { ...l, title: "Not followed" } : l)) }, [0, 1])).toBeNull();
    expect(mostlyOneExchange(t, [0])).toBeNull();
  });
});

describe("names on the Route tab and in an end's details", () => {
  it("says a name from a label of low confidence is one, also where the name is cut", () => {
    const t = toTrace(exchange10 as never);
    const names = [...transitLayout(t).stations.values()].map((s) => s.name);
    expect(names.some((n) => /^Defendant property.* \(Low\)$/.test(n))).toBe(true);
    expect(lineName("Defendant property (Low)", 20)).toMatch(/^Defendant.*… \(Low\)$/);
    expect(lineName("Defendant property (Low)", 40)).toBe("Defendant property (Low)");
  });
  it("reads every wallet a deposit address forwards to", () => {
    const claim = toTrace(exchange10 as never).leads[0]!.claim;
    expect(sweptInto(claim.kind === "inference" ? claim.evidence : [])).toEqual(["0xf71afe21cd32959113fc47ae2ef886b43a9413d5", "0x72e5263ff33d2494692d7f94a758aa9f82062f73"]);
    expect(sweptInto(["every payment from this address (3) forwarded its whole balance to 0x689c56aef474df92d44a1b70850f808488f9769c"])).toEqual(["0x689c56aef474df92d44a1b70850f808488f9769c"]);
    expect(sweptInto(["it received from 4 other address(es)"])).toEqual([]);
  });
});
