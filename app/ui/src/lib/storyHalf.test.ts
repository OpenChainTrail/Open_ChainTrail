import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import colonialJson from "../../fixtures/earlier/btc_trace_colonial.json";
import { toTrace } from "./model";
import { storyAnswer } from "./story";

// A labelled stop opens the answer when it is at least half of the largest group of ends (ADR-0068),
// checked one satoshi to either side of the half.
describe("a labelled stop inside what was not followed", () => {
  const base = toTrace(colonialJson as unknown as TraceView);
  const named = storyAnswer(base).outcomes[0]!.leads.filter((i) => base.labelsSeen.some((l) => l.address === base.leads[i]!.address));
  const stop = base.leads[named[0]!]!;
  const others = base.leads.filter((l) => l !== stop && l.equiv > 0n);
  // The other stops are put together in one.
  const all = stop.equiv + others.reduce((s, l) => s + l.equiv, 0n);
  /** The same trace, knowing that one label only, with a second stop beside the labelled one, at an address nobody labels. */
  const answer = (labelled: bigint, of = all) =>
    storyAnswer({
      ...base,
      labelsSeen: base.labelsSeen.filter((l) => l.address === stop.address),
      leads: [{ ...stop, equiv: labelled }, { ...stop, address: "bc1qnobodyknowsthisone", equiv: of - labelled }],
    }).headline;
  const says = /an address labelled/;

  it("opens the answer from one half on and not under it", () => {
    expect(named).toHaveLength(1);
    // An even sum: exactly half of it is enough.
    const even = all - (all % 2n);
    expect(answer(even / 2n, even).split(". ")[0]).toMatch(says);
    expect(answer(even / 2n - 1n, even).split(". ")[0]).not.toMatch(says);
    const half = (all + 1n) / 2n;
    expect(answer(half).split(". ")[0]).toMatch(says);
    expect(answer(half - 1n).split(". ")[0]).not.toMatch(says);
  });
});
