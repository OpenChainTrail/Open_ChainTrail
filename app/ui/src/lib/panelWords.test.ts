import { describe, expect, it } from "vitest";
import btcTrace from "../../fixtures/earlier/btc_trace_payout_chain.json";
import btcColonial from "../../fixtures/earlier/btc_trace_colonial.json";
import ethExchange from "../../fixtures/earlier/eth_trace_exchange10.json";
import type { AccountTraceView, TraceView } from "../api/types";
import { fromAccount, fromBtc, mostlyCertain } from "./model";
import { barCount, kindWords, ruleWords, sameplaceWords, shareTag, sharesLine, stepsText } from "./panelWords";
import { placeCount, sharesNote, storyAnswer } from "./story";

const t = fromBtc(btcTrace as unknown as TraceView);

describe("the panel's words", () => {
  it("say steps, places and shares at Standard, the trade's words at Advanced", () => {
    const end = t.leads.find((l) => l.kind.kind === "endpoint")!;
    expect(kindWords(t, end, false)).toBe("Where it ended");
    expect(kindWords(t, end, true)).toBe("Endpoint");
    expect(stepsText(1, 8, false)).toBe("1 step");
    expect(stepsText(3, 8, true)).toBe("3 hops");
    expect(stepsText(0, 8, false)).toBe("at the start");
    expect(shareTag(t, false)).toBe("estimated share");
    expect(shareTag(t, true)).toBe("proportional share");
    expect(ruleWords(t, false)).toEqual({ term: "Mixed money", rule: "amounts are estimated shares" });
    // No "Mixed money" over money that met no other money, and the certain part first where that is
    // nearly all of it (Colonial).
    expect(ruleWords(fromAccount(ethExchange as unknown as AccountTraceView), false)).toBeNull();
    expect(ruleWords(fromAccount(ethExchange as unknown as AccountTraceView), true)).toEqual({ term: "Allocation", rule: "Pro-rata (default)" });
    const colonial = fromBtc(btcColonial as unknown as TraceView);
    expect(mostlyCertain(colonial)).toBe(">99.99%");
    expect(sharesNote(colonial)).toMatch(/^>99\.99% of what the ends got is certain/);
    // The Story says the same beside its answer.
    expect(sharesLine(colonial, false)).toBe("Mixed money: >99.99% of the amount is certain, the rest is an estimated share");
    expect(sharesLine(t, false)).toBe("The money was mixed: amounts are estimates");
    expect(mostlyCertain(t)).toBeNull();
    expect(sameplaceWords(t, 40, false)).toBe("40 coins");
  });

  it("count places as the Story does, leads at Advanced", () => {
    const all = t.leads.map((_, i) => i);
    expect(barCount(t, all, false)).toBe(`${placeCount(t)} places`);
    expect(barCount(t, all, true)).toBe(`${t.leads.length} leads`);
    expect(storyAnswer(t).outcomes.every((o) => /^\d+ places?$/.test(barCount(t, o.leads, false)))).toBe(true);
  });
});
