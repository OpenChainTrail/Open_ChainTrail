// The Story's answer in the person's own money (ADR-0089).
import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import btcColonial from "../../fixtures/earlier/btc_trace_colonial.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import ethForwardPoison from "../../fixtures/synthetic-eth_trace_forward_poison.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronHamas from "../../fixtures/tron_trace_hamas.json";
import { type Trace, toTrace } from "./model";
import { storyAnswer } from "./story";
import { aboutUnits, fromOwnPayment, moneyAnswer, paidUnits } from "./storyMoney";

const trace = (v: unknown) => toTrace(v as TraceView | AccountTraceView);
const money = (t: Trace, own = true) => moneyAnswer(t, storyAnswer(t), { past: null, own });

describe("amounts said as about", () => {
  it("keeps four significant digits, whole units from 1,000 up", () => {
    expect(aboutUnits(1_685_123_456n, 6)).toBe("1,685");
    expect(aboutUnits(43_611_400_000n, 6)).toBe("43,611");
    expect(aboutUnits(5_829_000_000n, 8)).toBe("58.29");
    expect(aboutUnits(5_017_449n, 8)).toBe("0.05017");
    expect(aboutUnits(199_999n, 2)).toBe("2,000");
    expect(aboutUnits(0n, 6)).toBe("0");
  });

  it("says the payment as the person knows it", () => {
    expect(paidUnits(2_000_000_000n, 6)).toBe("2,000");
    expect(paidUnits(43_700_500_000n, 6)).toBe("43,700.5");
    expect(paidUnits(5_016_500n, 8)).toBe("0.050165");
  });
});

describe("the answer in the person's money", () => {
  it("says the largest end first, in the payment's own asset, and the next two in one sentence", () => {
    expect(money(trace(tronForward))).toEqual({
      short: "Most of your money reached an address labelled Example Exchange, an exchange.",
      figure: { amount: "About 30,000 of your 50,000 USDT", share: "60.00%" },
      headline: "About 30,000 of your 50,000 USDT reached an address labelled “Example Exchange” (an exchange).",
      line: "That is 60.00% of your payment; 19,990 USDT (39.98%) reached unnamed wallets that behave like a service and 10 USDT (0.02%) is still held where it arrived.",
    });
    expect(money(trace(ethForward))?.headline).toBe("About 92,188 of your 250,000 USDT reached an address likely one of “Example Exchange”, an exchange (inferred).");
    expect(money(trace(tronHamas))?.short).toMatch(/^Almost all of your money reached /);
    expect(money(trace(tronHamas))?.line).toBe("That is 99.80% of your payment; 89.07 USDT (0.20%) was paid into a contract.");
  });

  it("keeps a label a label: an address labelled, not followed further", () => {
    expect(money(trace(btcColonial), false)).toEqual({
      short: "Most of the money stopped at an address labelled FBI's ‘Subject Address’.",
      figure: { amount: "About 63.69 of the 75 BTC paid", share: "84.92%" },
      headline: "About 63.69 of the 75 BTC paid stopped at an address labelled FBI's ‘Subject Address’ and was not followed further.",
      line: "That is 84.92% of the payment; 11.25 BTC (15.00%) was not followed further.",
    });
  });

  it("names the one mixer or sanctioned party the money reached, as its label says it", () => {
    const at = (category: string, entity: string) => {
      const t = trace(JSON.parse(JSON.stringify(tronForward).replaceAll("Example Exchange", entity)));
      return { ...t, leads: t.leads.map((l) => (l.category === "exchange" ? { ...l, category: category as typeof l.category } : l)) };
    };
    expect(money(at("mixer", "Tornado Cash"), false)?.headline).toMatch(/^About 30,000 of the 50,000 USDT paid reached an address labelled “Tornado Cash” \(.*mixer/);
    expect(money(at("sanctioned", "LAZARUS GROUP"), false)?.headline).toMatch(/^About 30,000 of the 50,000 USDT paid reached an address labelled “LAZARUS GROUP” \(.*sanction/i);
  });

  it("says every amount as an upper bound under the Poison rule", () => {
    const a = money(trace(ethForwardPoison))!;
    expect(a.headline).toMatch(/^Up to (all|[\d,.]+) of your [\d,.]+ USDT /);
    expect(a.line).toMatch(/^That is up to [\d.]+% of your payment/);
    expect(a.line).not.toMatch(/; \d/);
  });

  it("is said only for a trace forward from the person's own whole payment", () => {
    expect(money(trace(btcBackward))).toBeNull();
    const t = trace(tronForward);
    expect(fromOwnPayment(t, null)).toBe(true);
    expect(fromOwnPayment(t, "sweep")).toBe(false);
    expect(fromOwnPayment({ ...t, config: { ...t.config, seedShare: 5000n } } as Trace, null)).toBe(false);
    expect(fromOwnPayment({ ...t, config: { ...t.config, continuedFrom: "earlier" } } as Trace, null)).toBe(false);
  });

  it("uses the payment wording only when the person marked it as their own", () => {
    const t = trace(tronForward);
    expect(money(t, true)?.headline).toContain("of your ");
    expect(money(t, false)?.headline).toContain("of the ");
  });
});
