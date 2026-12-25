import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import colonialJson from "../../fixtures/btc_trace_colonial.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import { documentSays } from "./documented";
import { type MFlow, type Trace, toTrace } from "./model";
import { ON_THE_WAY_PERCENT, onTheWay } from "./onTheWay";
import { mostlyOneExchange, storyAnswer } from "./story";
import { moneyAnswer } from "./storyMoney";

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
    expect(money.line).toMatch(/^That is 84\.92% of the payment\. Where the trace stopped: 69\.54 BTC \(92\.72%\)/);
    expect(documentSays(t.seed, t.labelsSeen.map((l) => l.address))).not.toBeNull();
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
    const half = (t.shareBase * ON_THE_WAY_PERCENT + 99n) / 100n;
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
