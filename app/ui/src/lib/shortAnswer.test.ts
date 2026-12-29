import { describe, expect, it } from "vitest";
import type { AnyTrace } from "./graph";
import { type Trace, nameRecord, toTrace } from "./model";
import { groupName, nameQualityNote } from "./namedBy";
import { GROUPED } from "./quiet";
import { nextSteps, whoToTell } from "./nextSteps";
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
    expect(shortWords("reached addresses labelled “Tornado Cash” and “Railgun” (mixers)")).toBe("reached addresses labelled Tornado Cash and Railgun, mixers");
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
    expect(n.line).toBe("Changelly has not confirmed this address is its own.");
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

  // Each of these guards a word a reader relies on: how sure a name is, whether an amount is a bound, whom to tell.
  const changed = (name: string, change: (t: Trace) => void): Trace => {
    const t = structuredClone({ ...demo(name) });
    change(t);
    return t;
  };
  const inferred = (l: Trace["leads"][number], confidence: "low" | "medium") => ({ ...l, confidence, claim: { ...l.claim, confidence } }) as Trace["leads"][number];

  it("wears the least sure claim of the places a row stands for", () => {
    const at = storyAnswer(demo("btc_trace_payout_chain")).outcomes[0]!.leads;
    expect(rows(demo("btc_trace_payout_chain"))[0]!.claim).toMatchObject({ confidence: "medium" });
    for (const weak of at.slice(0, 3)) {
      const t = changed("btc_trace_payout_chain", (x) => { x.leads[weak] = inferred(x.leads[weak]!, "low"); });
      expect(rows(t)[0]!.claim, String(weak)).toMatchObject({ kind: "inference", confidence: "low" });
    }
  });

  it("says “up to” before every amount that is an upper bound, and before no other", () => {
    for (const [name, t] of all) {
      const bound = t.chain !== "bitcoin" && t.rule === "poison" && t.direction === "forward";
      for (const r of rows(t)) expect(r.amount.startsWith("up to "), `${name}: ${r.name}`).toBe(bound);
    }
    expect(rows(demo("synthetic-eth_trace_forward_poison")).length).toBeGreaterThan(1);
  });

  it("puts the services past the fourth in one row, that wears their least sure claim", () => {
    const t = changed("btc_trace_payout_chain", (x) => {
      const first = x.leads[storyAnswer(x).outcomes[0]!.leads[0]!]!;
      x.leads = [9n, 8n, 7n, 6n, 5n, 4n].map((n, k) => inferred({ ...first, equiv: n * 1000n, address: `1Made${k}`, title: `Likely Name${k} (swap service)`, pastChain: false }, k === 4 ? "low" : "medium"));
    });
    const r = rows(t);
    expect(r.map((x) => x.name)).toEqual(["Likely Name0", "Likely Name1", "Likely Name2", "Other services"]);
    expect(r[3]).toMatchObject({ sub: "3 coins", leads: [3, 4, 5], claim: { kind: "inference", confidence: "low" } });
  });

  it("never says a possible name without “(possibly)”", () => {
    const [name, t, i] = all.flatMap(([n, x]) => rows(x).flatMap((r) => (r.key.endsWith(":unnamed") && r.leads.length === 1 ? [[n, x, r.leads[0]!] as const] : [])))[0]!;
    const said = changed(name, (x) => { x.leads[i] = { ...t.leads[i]!, possiblySays: "an address at Binance" }; });
    expect(rows(said).find((r) => r.leads[0] === i)!.sub).toBe("an address at Binance (possibly)");
  });

  it("says of a labelled address a trace stopped at that its name is a label", () => {
    const t = demo("btc_trace_silkroad");
    expect(nameCaution(t, storyAnswer(t).outcomes[0]!.leads[0])!.line).toBe("“Silk Road 2012 (per a complaint)” is a label: a lead, not proof.");
  });

  it("says to tell the company the payment was sent from, where no exchange is named", () => {
    const told = all.filter(([, t]) => whoToTell(t, null) !== null && ["service_likely", "at_rest", "contract"].includes(nextSteps(t, t.leads[storyAnswer(t).outcomes[0]!.leads[0]!]!, null).kind) && !t.leads[storyAnswer(t).outcomes[0]!.leads[0]!]!.swapped);
    expect(told.length).toBeGreaterThan(0);
    for (const [name, t] of told) expect(steps(t).join(" "), name).toContain("Tell the company you sent the payment from too.");
  });

  it("never says a swapped coin may still be frozen where it is", () => {
    const [, t] = all.find(([, x]) => nextSteps(x, x.leads[storyAnswer(x).outcomes[0]!.leads[0]!]!, null).kind === "at_rest")!;
    const l = t.leads[storyAnswer(t).outcomes[0]!.leads[0]!]!;
    expect(shortSteps(t, { ...l, swapped: undefined } as never, nextSteps(t, l, null), null)[0]).toMatch(/^The money is still there/);
    const swapped = { ...l, swapped: { to: "x" } } as never;
    expect(shortSteps(t, swapped, nextSteps(t, l, null), null).join(" ")).not.toContain("The money is still there");
  });

  it("says how sure a name is in the words of its confidence, a weak one never as a sure one", () => {
    const said = (confidence: "high" | "medium" | "low") => {
      const t = { ...demo("tron_trace_hamas") };
      t.leads = t.leads.map((l, i) => (i === 0 && l.claim.kind === "attribution" ? { ...l, claim: { ...l.claim, confidence } } : l));
      return nameCaution(t, 0)!.text;
    };
    expect(said("high")).toMatch(/^We are quite sure of it \(high confidence\)\./);
    expect(said("medium")).toMatch(/^We are fairly sure of it \(medium confidence\)\./);
    expect(said("low")).toMatch(/^We are not very sure of it \(low confidence\)\./);
  });

  it("says a company has not confirmed the address by the label's own words, and for a name of a group", () => {
    const line = "Gemini has not confirmed this address is its own.";
    const own = demo("btc_trace_colonial_backward");
    expect(groupName(own, own.leads[0]!)).toBe(false);
    expect(nameCaution(own, 0)!.line).toBe(line);
    // A small end of a group's name: no note under the answer speaks of it, so the group alone says it.
    const [, m] = Object.entries(files).find(([f]) => f.endsWith("/tron_trace_hamas.json"))!;
    const t = toTrace(structuredClone(m.default) as AnyTrace);
    t.leads[0] = { ...t.leads[0]!, equiv: 1n };
    expect(nameCaution(t, 0)!.line).toBe("The name Binance is a label: a lead, not proof.");
    nameRecord(t, t.leads[0])!.label.named_by = GROUPED;
    expect(nameCaution(t, 0)).toMatchObject({ line: "Binance has not confirmed this address is its own.", text: expect.not.stringContaining("not confirmed") as string });
  });

  it("opens the caution on a name with how sure the name is", () => {
    let seen = 0;
    for (const [name, t] of all) {
      const quality = nameQualityNote(t);
      const n = nameCaution(t, storyAnswer(t).outcomes[0]?.leads[0]);
      if (!quality || !n || n.line.startsWith("“")) continue;
      seen += 1;
      expect(n.text.startsWith(quality), name).toBe(true);
    }
    expect(seen).toBeGreaterThan(0);
  });

  it("keeps the whole words at an end past a possible payout chain, and says that a limit back is not the source", () => {
    const t = demo("btc_trace_payout_chain");
    const l = t.leads.find((x) => x.pastChain && ["exchange_named", "exchange_likely", "service_named", "service_likely"].includes(nextSteps(t, x, null).kind))!;
    const n = nextSteps(t, l, null);
    expect(shortSteps(t, l, n, null)).toHaveLength(n.steps.length);
    expect(shortSteps(t, l, n, null)).not.toEqual(shortSteps(t, { ...l, pastChain: false }, n, null));
    const subs = all.filter(([, x]) => x.direction === "backward").flatMap(([name, x]) => rows(x).filter((r) => r.outcome.group === "open").map((r) => [name, r.sub] as const));
    expect(subs.length).toBeGreaterThan(0);
    for (const [name, sub] of subs) expect(sub, name).toMatch(/came from further back/);
  });
});
