import { describe, expect, it } from "vitest";
import type { AccountTxView, TransferView } from "../api/types";
import tronPayment from "../../fixtures/synthetic-tron_tx_payment.json";
import ethSwap from "../../fixtures/synthetic-eth_tx_swap.json";
import ethFailed from "../../fixtures/synthetic-eth_tx_failed.json";
import { href } from "./route";
import { startRoute, startText, togetherPlan, txStarts } from "./txStarts";

const tron = tronPayment as unknown as AccountTxView;
const swap = ethSwap as unknown as AccountTxView;
const USDT = { symbol: "USDT", decimals: 6, contract: "0xdac17f958d2ee523a2206206994597c13d831ec7" };
const A = "0x00000000000000000000000000000000000000aa";
const B = "0x00000000000000000000000000000000000000bb";
const C = "0x00000000000000000000000000000000000000cc";
const D = "0x00000000000000000000000000000000000000dd";
const move = (index: number, from: string, to: string, amount: string, asset: TransferView["asset"] = USDT): TransferView => ({ index, kind: "token", from, to, from_label: null, to_label: null, asset, amount });
const tx = (transfers: TransferView[]): AccountTxView => ({ ...swap, transfers });

describe("what an account transaction paid, as the starts of a trace", () => {
  it("gives a one-transfer transaction one start, said with its amount and recipient", () => {
    const starts = txStarts("tron", tron);
    expect(starts.length).toBe(1);
    expect(startText(starts[0]!)).toBe("50,000.00 USDT to TFqKYwMT…s9xyUy");
    expect(href(startRoute("tron", tron, starts[0]!, "forward"))).toBe(
      "#/trace?chain=tron&hash=26e235cb572f4241f3d6d87970baed8f169cca5b138d1b377441a4831c0ebd13&to=TFqKYwMTj38fodaYJ7cYnMcFDF7ds9xyUy&dir=forward&token=TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t&run=1",
    );
    expect(href(startRoute("tron", tron, starts[0]!, "backward"))).toContain("dir=backward");
  });

  it("has none for a transaction that failed or is not in a block, and none for a payment to itself", () => {
    expect(txStarts("ethereum", ethFailed as unknown as AccountTxView)).toEqual([]);
    expect(txStarts("ethereum", { ...swap, block: null })).toEqual([]);
    expect(txStarts("ethereum", tx([move(0, A, A, "5")]))).toEqual([]);
  });

  it("joins the transfers to one address in one asset into one start, as the trace follows them", () => {
    const starts = txStarts("ethereum", tx([move(0, A, B, "1000000"), move(1, C, B.toUpperCase().replace("0X", "0x"), "2000000"), move(2, A, D, "7000000")]));
    expect(starts.map(startText)).toEqual(["3.00 USDT to 0x000000…0000bb in 2 transfers", "7.00 USDT to 0x000000…0000dd"]);
    expect(starts[0]!.senders).toBe(2);
  });

  it("traces ticked starts of one asset together, the first as the trace's start and the rest as more", () => {
    const t = tx([move(0, A, B, "1000000"), move(1, A, C, "2000000"), move(2, A, D, "3000000")]);
    const starts = txStarts("ethereum", t);
    expect(togetherPlan("ethereum", t, starts, new Set([starts[0]!.key]))).toMatchObject({ count: 1, forward: null, refusal: null });
    const plan = togetherPlan("ethereum", t, starts, new Set([starts[0]!.key, starts[2]!.key]));
    expect(plan.refusal).toBeNull();
    expect(plan.line).toBe("What this transaction paid these 2 addresses in USDT, as one trace with one accounting.");
    expect(href(plan.forward!)).toBe(`#/trace?chain=ethereum&hash=${t.hash}&to=${B}&dir=forward&token=${USDT.contract}&more=${t.hash}%7E${D}&run=1`);
    expect(href(plan.backward!)).toContain("dir=backward");
  });

  it("refuses two assets, and a payment passed along inside the transaction, in plain words", () => {
    const ETH = { symbol: "ETH", decimals: 18, contract: null };
    const two = tx([move(0, A, B, "1000000"), move(1, A, C, "5", ETH)]);
    const s2 = txStarts("ethereum", two);
    expect(togetherPlan("ethereum", two, s2, new Set(s2.map((s) => s.key))).refusal).toBe("The ticked payments are in two assets (USDT, ETH). One trace follows one asset: untick the others.");
    // A pays B, B pays C: the second may be the first one's money.
    const chain = tx([move(0, A, B, "1000000"), move(1, B, C, "1000000")]);
    const sc = txStarts("ethereum", chain);
    const plan = togetherPlan("ethereum", chain, sc, new Set(sc.map((s) => s.key)));
    expect(plan.forward).toBeNull();
    expect(plan.refusal).toMatch(/^The payment to 0x000000…0000cc was paid by an address another ticked payment went to/);
  });
});
