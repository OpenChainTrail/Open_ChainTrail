import { describe, expect, it } from "vitest";
import type { CaseTraceView, WorthView } from "../api/types";
import hamas from "../../fixtures/tron_trace_hamas.json";
import bitcoin from "../../fixtures/btc_trace_alloutputs.json";
import { toTrace } from "./model";
import { coinPrice, restoreWorth, worthSource } from "./worth";

describe("coin price", () => {
  it("writes enough digits below a dollar", () => {
    expect(coinPrice(84_200n, 4)).toBe("$0.0842");
    expect(coinPrice(84_256n, 4)).toBe("$0.08426");
    expect(coinPrice(84_256n, 3)).toBe("$0.0843");
    expect(coinPrice(284_312n, 4)).toBe("$0.2843");
    expect(coinPrice(100_000n, 4)).toBe("$0.10");
    expect(coinPrice(999_960n, 4)).toBe("$1");
    expect(coinPrice(12n, 4)).toBe("$0.000012");
    // The edges: the smallest price kept, each power of ten, and both sides of a dollar.
    expect([1n, 1_000n, 10_000n, 99_996n, 999_949n, 999_950n, 1_000_000n, 1_239_999n].map((m) => coinPrice(m, 4))).toEqual(["$0.000001", "$0.001", "$0.01", "$0.10", "$0.9999", "$1", "$1", "$1.23"]);
  });

  it("is used in a Tron trace's source but not in a Bitcoin trace", () => {
    const priced = (fixture: unknown, worth: WorthView) => {
      const view = structuredClone(fixture) as Parameters<typeof toTrace>[0];
      restoreWorth({ entry: { id: "t1" }, view, view_state: { worth } } as unknown as CaseTraceView);
      return toTrace(view);
    };
    const tron = priced(hamas, {
      usd_micros: 84_200,
      how: { kind: "pool", time: 1_620_493_200 },
      source: "SunSwap",
    });
    expect(worthSource(tron)).toContain("about $0.0842");

    const btc = priced(bitcoin, {
      usd_micros: 58_913_480_000,
      how: { kind: "hour", time: 1_620_493_200 },
      source: "mempool.space",
    });
    expect(worthSource(btc)).toContain("about $58,910");
  });
});
