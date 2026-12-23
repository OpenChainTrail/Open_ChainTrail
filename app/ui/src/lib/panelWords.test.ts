import { describe, expect, it } from "vitest";
import btcTrace from "../../fixtures/btc_trace_payout_chain.json";
import type { TraceView } from "../api/types";
import { fromBtc } from "./model";
import { barCount, kindWords, ruleWords, sameplaceWords, shareTag, stepsText } from "./panelWords";
import { placeCount, storyAnswer } from "./story";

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
    expect(sameplaceWords(t, 40, false)).toBe("40 coins");
  });

  it("count places as the Story does, leads at Advanced", () => {
    const all = t.leads.map((_, i) => i);
    expect(barCount(t, all, false)).toBe(`${placeCount(t)} places`);
    expect(barCount(t, all, true)).toBe(`${t.leads.length} leads`);
    expect(storyAnswer(t).outcomes.every((o) => /^\d+ places?$/.test(barCount(t, o.leads, false)))).toBe(true);
  });
});
