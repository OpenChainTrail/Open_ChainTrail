import { describe, expect, it } from "vitest";
import type { TraceProgress } from "../api/types";
import { historyLeft, historySeen, readingNow, readingShort, readingText, traceTaskText, walletsText } from "./progress";

const TRON = "THQKidZhq1FTFPHTXEBKCt1gFYdKbaCb7u";
const HASH = "80505904047bb62bcb555ae37dcf70c897661346d36a75c25e1abadcad2d0ec6";

function progress(p: Partial<TraceProgress>): TraceProgress {
  return { txs_examined: 0, pending: 0, leads: 0, ...p };
}

describe("what a running account trace is reading", () => {
  it("names the address, the asset and the page of a history", () => {
    const t = readingText({ kind: "history", address: TRON, asset: "USDT", page: 3, movements: 0, most: 2000 });
    expect(t).toBe("Reading the history of THQKidZh…baCb7u (USDT), page 3");
  });
  it("shortens a token known only by its contract", () => {
    const t = readingText({
      kind: "history",
      address: "0x" + "ab".repeat(20),
      asset: "0x" + "cd".repeat(20),
      page: 1, movements: 0, most: 2000
    });
    expect(t).toContain("(token 0xcdcdcd…cdcdcd), page 1");
  });
  it("names a transaction, an address check, balances and the last lookups", () => {
    expect(readingText({ kind: "transaction", hash: HASH })).toBe("Reading transaction 80505904…2d0ec6");
    expect(readingText({ kind: "address", address: TRON })).toBe("Checking wallet THQKidZh…baCb7u");
    expect(readingText({ kind: "balances", address: TRON })).toContain("balance of THQKidZh…baCb7u");
    expect(readingText({ kind: "finishing" })).toMatch(/^Nothing is left to follow: the last lookups/);
  });
  it("says nothing without a reading (Bitcoin, before the first answer, a facts check)", () => {
    expect(readingNow(null)).toBeNull();
    expect(readingNow(progress({ txs_examined: 5 }))).toBeNull();
    expect(readingNow(progress({ checking: "transactions", reading: null }))).toBeNull();
    expect(readingNow(progress({ reading: { kind: "history", address: TRON, asset: "TRX", page: 12, movements: 0, most: 2000 } }))).toBe(
      "Reading the history of THQKidZh…baCb7u (TRX), page 12",
    );
  });
  it("says how much of one address's history is read, and the most time it can still take", () => {
    const at = (page: number) => progress({ reading: { kind: "history", address: TRON, asset: "USDT", page, movements: (page - 1) * 200, most: 2000 } });
    expect(readingText(at(3).reading!)).toBe("Reading the history of THQKidZh…baCb7u (USDT), page 3: 400 of at most 2,000 movements read");
    const seen = historySeen(null, at(1), 1_000);
    expect(historySeen(seen, at(1), 6_000)).toBe(seen);
    const third = historySeen(historySeen(seen, at(2), 6_000), at(3), 11_000);
    expect(historySeen(seen, progress({}), 6_000)).toBeNull();
    // One page read is no pace yet; two in 10 s leave at most eight, 40 s.
    expect(historyLeft(seen, at(2), 6_000)).toBeNull();
    expect(historyLeft(third, at(3), 11_000)).toBe(40);
    // While the next page is waited for the time counts down, never up.
    expect(historyLeft(historySeen(third, at(3), 21_000), at(3), 21_000)).toBe(30);
    expect(historyLeft(historySeen(third, at(11), 60_000), at(11), 60_000)).toBeNull();
  });
  it("counts the pace from what was read since the page opened, wherever in the history that was", () => {
    const at = (page: number) => progress({ reading: { kind: "history", address: TRON, asset: "USDT", page, movements: (page - 1) * 200, most: 2000 } });
    // Opened on page 5: nothing of it is timed yet, so nothing is said.
    const opened = historySeen(null, at(5), 100_000);
    expect(historyLeft(opened, at(5), 104_000)).toBeNull();
    // 200 movements in the 10 s since: 1,000 more take 50 s, not the 10 s a pace of all 1,000 would say.
    expect(historyLeft(historySeen(opened, at(6), 110_000), at(6), 110_000)).toBe(50);
  });
  it("has a short form for the strip of running work", () => {
    expect(readingShort({ kind: "history", address: TRON, asset: "USDT", page: 12, movements: 0, most: 2000 })).toBe("history of THQKidZh…baCb7u, page 12");
    expect(readingShort({ kind: "finishing" })).toBe("last lookups");
  });
});

describe("a running trace in the strip", () => {
  it("leads with what is being read when the trace says it", () => {
    const t = traceTaskText(
      progress({ txs_examined: 3, leads: 1, reading: { kind: "history", address: TRON, asset: "USDT", page: 2, movements: 0, most: 2000 } }),
    );
    expect(t).toBe("history of THQKidZh…baCb7u, page 2 · 3 read, 1 lead so far");
  });
  it("keeps the counts alone without it (Bitcoin), as before", () => {
    expect(traceTaskText(progress({ txs_examined: 12, leads: 2 }))).toBe("12 read, 2 leads so far");
  });
  it("says which source it waits for, and never that nothing is left to do meanwhile", () => {
    const waiting = { source: "TronGrid", seconds: 14 };
    const last = readingNow(progress({ reading: { kind: "finishing" }, waiting }))!;
    expect(last).toMatch(/^Waiting for TronGrid, 14 s so far\. .*goes on by itself\.$/);
    expect(last).not.toContain("Nothing is left");
    expect(readingNow(progress({ reading: { kind: "transaction", hash: "a".repeat(64) }, waiting }))).toMatch(/^Reading transaction .*\. Waiting for TronGrid/);
    // Bitcoin says no reading line, but the wait.
    expect(readingNow(progress({ waiting }))).toBe(last);
    expect(traceTaskText(progress({ txs_examined: 3, leads: 1, waiting }))).toBe("waiting for TronGrid, 14 s · 3 read, 1 lead so far");
  });
});

describe("how many of the wallets reached are done", () => {
  const at = (checked: number, known: number, more: object = {}) => progress({ txs_examined: 1, leads: 0, wallets: { checked, known }, ...more });
  it("says so once more than the first is known, and not while only the last lookups are left", () => {
    expect(walletsText(at(0, 1))).toBeNull();
    expect(walletsText(at(4, 11))).toBe("4 of 11 wallets checked. More can turn up on the way.");
    expect(walletsText(at(4, 11), true)).toBe("4 of 11 wallets checked. More can turn up on the way back.");
    expect(walletsText(at(11, 11, { reading: { kind: "finishing" } }))).toBeNull();
    expect(walletsText(progress({}))).toBeNull();
  });
  it("is in the strip of running work too, in place of the histories read", () => {
    expect(traceTaskText(at(4, 11))).toBe("4 of 11 wallets checked, 0 leads so far");
  });
});
