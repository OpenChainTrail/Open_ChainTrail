import { describe, expect, it } from "vitest";
import btcTrace from "../../fixtures/earlier/btc_trace_payout_chain.json";
import btcColonial from "../../fixtures/earlier/btc_trace_colonial.json";
import ethExchange from "../../fixtures/earlier/eth_trace_exchange10.json";
import type { AccountTraceView, TraceView } from "../api/types";
import { fromAccount, fromBtc, mostlyCertain } from "./model";
import { barCount, kindWords, ruleWords, sameplaceWords, shareTag, stepsText } from "./panelWords";
import { placeCount, sharesNote, storyAnswer } from "./story";

const t = fromBtc(btcTrace as unknown as TraceView);

describe("the panel's words", () => {
  it("say steps, places and shares, never the trade's words", () => {
    const end = t.leads.find((l) => l.kind.kind === "endpoint")!;
    expect(kindWords(t, end)).toBe("Where it ended");
    expect(stepsText(1)).toBe("1 step");
    expect(stepsText(3)).toBe("3 steps");
    expect(stepsText(0)).toBe("at the start");
    expect(shareTag(t)).toBe("estimated share");
    expect(ruleWords(t)).toEqual({ term: "Mixed money", rule: "amounts are estimated shares" });
    // No "Mixed money" over money that met no other money, and the certain part first where that is
    // nearly all of it (Colonial).
    expect(ruleWords(fromAccount(ethExchange as unknown as AccountTraceView))).toBeNull();
    const colonial = fromBtc(btcColonial as unknown as TraceView);
    expect(mostlyCertain(colonial)).toBe(">99.99%");
    expect(sharesNote(colonial)).toMatch(/^>99\.99% of what the ends got is certain/);
    // The Story says the same beside its answer.
    expect(mostlyCertain(t)).toBeNull();
    expect(sameplaceWords(t, 40)).toBe("40 coins");
  });

  it("count places as the Story does", () => {
    const all = t.leads.map((_, i) => i);
    expect(barCount(t, all)).toBe(`${placeCount(t)} places`);
    expect(storyAnswer(t).outcomes.every((o) => /^\d+ places?$/.test(barCount(t, o.leads)))).toBe(true);
  });
});
