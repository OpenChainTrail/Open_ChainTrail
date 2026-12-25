import { describe, expect, it } from "vitest";
import colonial from "../../fixtures/btc_trace_colonial.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { toTrace } from "./model";
import { savedTitle } from "./savedTitle";

describe("the name a trace is saved under", () => {
  it("says what was paid, when, and where it went as surely as the trace knows it", () => {
    const t = toTrace(exchange10 as never);
    expect(savedTitle(t)).toBe("194,591.33 USDT paid 25 Sep 2019, likely ProBit");
    const labelled = { ...t, leads: t.leads.map((l) => ({ ...l, title: "ProBit (exchange)", claim: { kind: "attribution", source: "p", confidence: "medium" } as never })) };
    expect(savedTitle(labelled)).toBe("194,591.33 USDT paid 25 Sep 2019, to an address labelled ProBit");
  });
  it("names nobody where the trace does not", () => {
    expect(savedTitle(toTrace(colonial as never))).toBe("75.00 BTC paid 8 May 2021");
    expect(savedTitle(toTrace(sdny as never))).toMatch(/^12,500,000\.00 USDT traced back \d+ \w{3} \d{4}$/);
  });
});
