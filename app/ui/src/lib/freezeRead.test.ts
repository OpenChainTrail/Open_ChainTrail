import { afterEach, describe, expect, it } from "vitest";
import type { AccountHoldingsView, AccountTraceView, CaseTraceView } from "../api/types";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import colonial from "../../fixtures/btc_trace_colonial.json";
import { caseFreezes, forgetFreezeReads, freezeHeld, keptReading, readingKept } from "./freezeRead";
import type { FreezeReading } from "./freezeRoute";
import { toTrace } from "./model";

const view = exchange10 as unknown as AccountTraceView;
const t = toTrace(view);
const paid = t.starts[0]!.address!;
const reading: FreezeReading = { address: paid, symbol: "USDT", decimals: 6, issuer: "Tether", amount: 1_500_000n, state: "not_frozen", readAt: 1_797_000_000, source: "example" };
const saved = (id: string, of: unknown, view_state: unknown, imported?: string) => ({ entry: { id, imported }, view: of, view_state }) as unknown as CaseTraceView;
const down = () => Promise.reject(new Error("no answer"));
afterEach(forgetFreezeReads);

describe("the freeze status a case report prints", () => {
  it("is read when the report is made, once for each address, and only where a token can be frozen", async () => {
    const asked: string[] = [];
    const got = await caseFreezes([saved("t1", view, null), saved("t2", view, null), saved("t3", colonial, null)], 1000, (_c, address) => {
      asked.push(address);
      return down();
    });
    expect(asked).toEqual([paid]);
    expect([...got]).toEqual([["t1", "not_read"], ["t2", "not_read"]]);
  });

  it("falls back on the reading kept with the trace, with its own time, never on an imported file's", async () => {
    const kept = { freeze: JSON.parse(JSON.stringify(keptReading(reading))) as unknown };
    const got = await caseFreezes([saved("t1", view, kept)], 1000, down as () => Promise<AccountHoldingsView>);
    expect(got.get("t1")).toEqual(reading);
    forgetFreezeReads();
    const imported = await caseFreezes([{ ...saved("t1", view, kept), entry: { id: "t1", imported: true } } as unknown as CaseTraceView], 1000, down as () => Promise<AccountHoldingsView>);
    expect(imported.get("t1")).toBe("not_read");
  });

  it("takes only a reading that is one, of this trace's address and token", () => {
    const k = keptReading(reading);
    expect(readingKept(t, k)).toEqual(reading);
    for (const bad of [null, {}, { ...k, address: "0x1" }, { ...k, symbol: "ABC" }, { ...k, readAt: "yesterday" }, { ...k, amount: "-5" }, { ...k, amount: 5 }, { ...k, state: "fine" }]) expect(readingKept(t, bad), JSON.stringify(bad)).toBeNull();
    expect(readingKept(toTrace(colonial as never), k)).toBeNull();
  });

  it("asks nothing by itself about an unchecked trace of an imported file, and prints what the person asked for", async () => {
    forgetFreezeReads();
    const asked: string[] = [];
    const entry = { id: "t1", imported: true };
    const ask = (_c: unknown, address: string) => {
      asked.push(address);
      return down();
    };
    const got = await caseFreezes([{ ...saved("t1", view, null), entry } as unknown as CaseTraceView], 1000, ask);
    expect(asked).toEqual([]);
    expect(got.get("t1")).toBe("not_read");
    expect(freezeHeld(t)).toBe("not_read");
    expect(freezeHeld(toTrace(colonial as never))).toBeNull();
  });
});
