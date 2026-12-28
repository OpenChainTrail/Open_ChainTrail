import { describe, expect, it } from "vitest";
import type { AnyTrace } from "./graph";
import { type Trace, toTrace } from "./model";
import { nextSteps } from "./nextSteps";
import { cellLine, headRow, nameCaution, placeRows, senderCaution, sharesCaution, shortSteps, stepShort } from "./shortAnswer";
import { sharesNote, storyAnswer } from "./story";
import { moneyAnswer, shortWords } from "./storyMoney";

const files = import.meta.glob<{ default: unknown }>("../../fixtures/*_trace_*.json", { eager: true });
const all: [string, Trace][] = Object.entries(files).map(([f, m]) => [f.replace(/^.*\/|\.json$/g, ""), toTrace(m.default as AnyTrace)]);
const demo = (name: string) => all.find(([n]) => n === name)![1];
const short = (t: Trace) => moneyAnswer(t, storyAnswer(t), { past: null, own: false });
const rows = (t: Trace) => placeRows(t, storyAnswer(t));
const steps = (t: Trace) => {
  const l = t.leads[storyAnswer(t).outcomes[0]!.leads[0]!]!;
  return shortSteps(t, l, nextSteps(t, l, null), null);
};

describe("the answer at a glance (ADR-0167)", () => {
  it("says the largest end in one short sentence, with how its name is known, and its figure apart", () => {
    const said = (name: string) => {
      const m = short(demo(name))!;
      return [m.short, m.figure.amount, m.figure.share];
    };
    expect(said("btc_trace_payout_chain")).toEqual(["Most of the money likely reached Changelly, a swap service.", "About 6.889 of the 8.73 BTC paid", "78.94%"]);
    expect(said("synthetic-eth_trace_forward")).toEqual(["The largest part of the money likely reached Example Exchange, an exchange.", "About 92,188 of the 250,000 USDT paid", "36.88%"]);
    // Counted as an upper bound, it is never "most of the money".
    expect(said("synthetic-eth_trace_forward_poison")).toEqual(["Up to 36.88% of the money likely reached Example Exchange, an exchange.", "Up to 92,188 of the 250,000 USDT paid", "up to 36.88%"]);
    // All but a fee: the headline says so, the amount paid is the figure.
    expect(said("eth_trace_exchange10")).toEqual(["Almost all of the money likely reached ProBit, an exchange.", "194,591.33 USDT paid", "99.95%"]);
  });

  it("never drops the word a name is known by", () => {
    for (const [name, t] of all) {
      const m = short(t);
      if (!m) continue;
      for (const word of ["labelled or detected", "labelled", "likely"]) if (new RegExp(`^[^.;]*${word}`).test(m.headline.split(" and was ")[0]!) && !/ and /.test(m.headline)) expect(m.short, name).toContain(word);
    }
    expect(shortWords("reached addresses labelled or detected as “Binance” (an exchange)")).toBe("reached addresses labelled or detected as Binance, an exchange");
    expect(shortWords("reached an address likely one of “ProBit”, an exchange (inferred)")).toBe("likely reached ProBit, an exchange");
  });

  it("gives every lead of the answer one row, and the rows add up to the whole", () => {
    for (const [name, t] of all) {
      const a = storyAnswer(t);
      const r = placeRows(t, a);
      const leads = r.flatMap((x) => x.leads);
      expect(new Set(leads).size, name).toBe(leads.length);
      expect([...leads].sort((x, y) => x - y), name).toEqual(a.outcomes.flatMap((o) => o.leads).sort((x, y) => x - y));
      expect(r.reduce((n, x) => n + x.equiv, 0n) + a.rest, name).toBe(a.total);
    }
  });

  it("tells a labelled name and a likely one apart, though it is one company", () => {
    const r = rows(demo("btc_trace_colonial_backward")).filter((x) => x.name.includes("Gemini"));
    expect(r.map((x) => [x.name, x.claim?.kind])).toEqual([
      ["Gemini", "attribution"],
      ["Likely Gemini", "inference"],
    ]);
    expect(r[0]!.sub).toMatch(/^bc1q/);
  });

  it("marks what is possibly a service's payout chain as inferred, at its own confidence", () => {
    const t = demo("btc_trace_payout_chain");
    const r = rows(t);
    expect(r.map((x) => [x.share, x.name, x.sub])).toEqual([
      ["78.94%", "Likely Changelly", "at 3 addresses"],
      ["20.05%", "Possibly a service's payments to other people", "17 places after one address"],
    ]);
    expect(r[1]!.claim).toMatchObject({ kind: "inference", confidence: "low" });
    expect(headRow(r, short(t)!.figure.share)).toBe(r[0]);
    expect(headRow(r, "50.00%")).toBeNull();
  });

  it("says each caution in a line, its whole words behind it", () => {
    const t = demo("btc_trace_payout_chain");
    const n = nameCaution(t, storyAnswer(t).outcomes[0]!.leads[0])!;
    expect(n.line).toBe("The name is Arkham Intelligence's, not Changelly's own word.");
    expect(n.text).toContain("Ask the service to confirm the address is its own.");
    expect(sharesCaution(sharesNote(t))!.line).toBe("The money was mixed, so amounts are estimates.");
    expect(sharesCaution(sharesNote(demo("btc_trace_colonial")))!.line).toBe("More than 99.99% of the amounts is certain, the small rest is an estimate.");
    expect(sharesCaution(sharesNote(demo("synthetic-eth_trace_forward_poison")))!.line).toBe("The money was mixed, so each amount is the most it can be.");
    expect(nameCaution(demo("eth_trace_bridge"), storyAnswer(demo("eth_trace_bridge")).outcomes[0]!.leads[0])).toBeNull();
    expect(senderCaution("Sent from an address labelled “Wannacry” (Ransomware, a label of medium confidence). A lead, not proof of who holds it.")).toBe("It was sent from an address labelled “Wannacry”.");
  });

  it("says what to do in at most three short lines", () => {
    expect(steps(demo("btc_trace_payout_chain"))).toEqual(["Ask Changelly's compliance team to look at these 3 deposits.", "If the money was stolen, report the theft and add the report."]);
    expect(steps(demo("eth_trace_exchange10"))).toEqual([
      "Ask ProBit's compliance team to look at this deposit and, if they can, hold the money.",
      "If the money was stolen, report the theft and add the report. ProBit usually names the account holder only on an official request.",
    ]);
    for (const [name, t] of all) {
      const s = steps(t);
      expect(s.length, name).toBeGreaterThan(0);
      expect(s.length, name).toBeLessThanOrEqual(3);
    }
  });

  it("tells a route's step by where it went, and whole where the steps do not meet", () => {
    expect(stepShort("tx 409803bb…7c1698 → 1FQQ86tM…Z69gpY", null, true)).toBe("The payment, to 1FQQ86tM…Z69gpY");
    expect(stepShort("0x57efff…736456 → 0x700f5c…1d3eb1", null, false)).toBe("0x700f5c…1d3eb1");
    expect(stepShort("0x700f5c…1d3eb1 → a swap", "0x57efff…736456 → 0x700f5c…1d3eb1", false)).toBe("Swapped for another coin");
    expect(stepShort("A swap → 0x700f5c…1d3eb1", "0x700f5c…1d3eb1 → a swap", false)).toBe("Out of the swap, to 0x700f5c…1d3eb1");
    expect(stepShort("1FQQ86tM…Z69gpY → back to the sender (likely change)", "tx 409803bb…7c1698 → 1FQQ86tM…Z69gpY", false)).toBe("Back to the sender (likely change)");
    expect(stepShort("1A6ezvhz…jbuwxr → 1HQiNj…e97M", "1FQQ86tM…Z69gpY → back to the sender (likely change)", false)).toBe("1A6ezvhz…jbuwxr → 1HQiNj…e97M");
  });

  it("keeps “possibly” in a note's line; how it is known stands beside it", () => {
    expect(cellLine("possibly an address at Binance (inferred, low confidence): ask Binance first")).toBe("Possibly an address at Binance");
    expect(cellLine("possibly paid out as 260 USDT on Ethereum, 84 seconds later, to 0x0194be…6cb494 (inferred from SideShift's own list)")).toBe("Possibly paid out as 260 USDT on Ethereum, 84 seconds later, to 0x0194be…6cb494");
  });
});
