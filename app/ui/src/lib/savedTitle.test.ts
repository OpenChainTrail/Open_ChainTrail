import { describe, expect, it } from "vitest";
import colonial from "../../fixtures/btc_trace_colonial.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import earlier from "../../fixtures/earlier/btc_trace_colonial.json";
import alloutputs from "../../fixtures/btc_trace_alloutputs.json";
import silkroad from "../../fixtures/btc_trace_silkroad.json";
import whole from "../../fixtures/synthetic-eth_trace_deposit_code.json";
import poison from "../../fixtures/synthetic-eth_trace_forward_poison.json";
import tron from "../../fixtures/synthetic-tron_trace_forward.json";
import hamas from "../../fixtures/tron_trace_hamas.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { toTrace } from "./model";
import { savedTitle } from "./savedTitle";

describe("the name a trace is saved under", () => {
  it("says what was paid, when, and where it went as surely as the trace knows it", () => {
    const t = toTrace(exchange10 as never);
    expect(savedTitle(t)).toBe("194,591.33 USDT paid 25 Sep 2019, 99.95% reached likely ProBit");
    const labelled = { ...t, leads: t.leads.map((l) => ({ ...l, title: "ProBit (exchange)", claim: { kind: "attribution", source: "p", confidence: "medium" } as never })) };
    expect(savedTitle(labelled)).toBe("194,591.33 USDT paid 25 Sep 2019, all reached an address labelled ProBit");
  });
  it("counts every end of the one name, said as likely where one of them is only that", () => {
    // Two ends at Binance, 54.02% by a label and 45.78% inferred: the answer says 99.80%, so does the title.
    expect(savedTitle(toTrace(hamas as never))).toMatch(/, 99\.80% reached likely Binance$/);
  });
  it("never says all of it went where a part did", () => {
    expect(savedTitle(toTrace(tron as never))).toBe("50,000.00 USDT paid 2 Dec 2024, 60.00% reached an address labelled Example Exchange");
    expect(savedTitle(toTrace(poison as never))).toMatch(/, up to 36\.88% reached likely Example Exchange$/);
    expect(savedTitle(toTrace(whole as never))).toMatch(/, all reached likely Example Exchange$/);
  });
  it("names nobody where the trace does not", () => {
    expect(savedTitle(toTrace(colonial as never))).toBe("75.00 BTC paid 8 May 2021, 84.92% reached an address labelled FBI's ‘Subject Address’");
    expect(savedTitle(toTrace(earlier as never))).toBe("75.00 BTC paid 8 May 2021, 84.92% reached an address labelled FBI's ‘Subject Address’");
    // A stop at a labelled address, a busy wallet and money at rest: words about the end, never its name.
    expect(savedTitle(toTrace(silkroad as never))).toMatch(/^69,369\.17 BTC traced back 3 Nov 2020, >99\.99% came from an address labelled “Addresses a forfeiture complaint .*” \(Low\)$/);
    expect(savedTitle(toTrace(alloutputs as never))).toBe("1.89 BTC paid 25 Nov 2026");
    expect(savedTitle(toTrace(sdny as never))).toMatch(/^12,500,000\.00 USDT traced back \d+ \w{3} \d{4}$/);
  });
});
