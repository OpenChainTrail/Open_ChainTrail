import { describe, expect, it, vi } from "vitest";
import type { TxBrief } from "../api/types";
import { findOlderPayments, isPaymentOut, listNote, mergeRows, shownRows } from "./addressPage";

const row = (txid: string, net: number): TxBrief => ({ txid, height: 1, time: 1, net, fee: 0, inputs: 1, outputs: 1 });

describe("the Bitcoin address page's list", () => {
  it("adds older rows once", () => {
    const rows = mergeRows([row("a", 5), row("b", -5)], [row("b", -5), row("c", 1)]);
    expect(rows.map((r) => r.txid)).toEqual(["a", "b", "c"]);
  });

  it("only payments out leaves the rows that spent from the address", () => {
    const rows = [row("a", 5), row("b", -5), row("c", 0)];
    expect(isPaymentOut(rows[1]!)).toBe(true);
    expect(shownRows(rows, true).map((r) => r.txid)).toEqual(["b"]);
    expect(shownRows(rows, false)).toHaveLength(3);
  });

  it("says how much of the history is on screen, and that the filter covers only that", () => {
    expect(listNote(50, 250, true, false, 50)).toBe("The 50 most recent of 250 transactions.");
    expect(listNote(250, 250, false, false, 250)).toBe("All 250 transactions.");
    expect(listNote(50, 250, true, true, 3)).toBe("The 50 most recent of 250 transactions: 3 of them are payments out. Older ones are not loaded yet.");
    expect(listNote(4, 4, false, true, 1)).toBe("All 4 transactions: 1 of them is a payment out.");
    // The count can lag behind what was loaded (new transactions): never "50 of 48".
    expect(listNote(50, 48, true, false, 50)).toBe("The 50 most recent transactions.");
  });

  it("loads older pages once in order until a payment out is found", async () => {
    const loaded = [row("b", 5), row("c", 1)];
    let after = "";
    const result = await findOlderPayments([row("a", 5)], async (txid) => {
      after = txid;
      return { transactions: loaded, more: false };
    });
    expect(after).toBe("a");
    expect(result.rows.map((r) => r.txid)).toEqual(["a", "b", "c"]);
    expect(result.pages).toBe(1);
    expect(result.found).toBe(false);
  });

  it("stops at the first older payment out and stops on request", async () => {
    const stop = vi.fn(() => false);
    const found = await findOlderPayments([row("a", 5)], async () => ({ transactions: [row("b", -5)], more: true }), stop);
    expect(found.found).toBe(true);
    expect(found.pages).toBe(1);

    let stopNow = false;
    const stopped = await findOlderPayments([row("a", 5)], async () => {
      stopNow = true;
      return { transactions: [row("b", 5)], more: true };
    }, () => stopNow);
    expect(stopped.stopped).toBe(true);
  });
});
