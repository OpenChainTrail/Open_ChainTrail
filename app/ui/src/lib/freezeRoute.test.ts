import { describe, expect, it } from "vitest";
import type { FreezeView, TokenBalanceView } from "../api/types";
import type { AccountTraceView, TraceView } from "../api/types";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronBackward from "../../fixtures/synthetic-tron_trace_backward.json";
import btcForward from "../../fixtures/btc_trace_forward.json";
import { toTrace } from "./model";
import { traceReport } from "./report";
import { shortReport } from "./reportShort";
import { forgetFreezeReads, freezeReadingFor } from "./freezeRead";
import { freezable, freezeReading, freezeReadingText, freezeRouteBlocks, freezeRouteLine, freezeTarget, heldNow } from "./freezeRoute";

const USDT = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
const usdt = (amount: string, contract = USDT): TokenBalanceView => ({ asset: { symbol: "USDT", decimals: 6, contract }, amount });
const freeze = (listed: boolean, check: FreezeView["check"] = "agrees"): FreezeView => ({
  asset: { symbol: "USDT", decimals: 6, contract: USDT },
  issuer: "Tether",
  listed,
  block: null,
  read_at: 1_766_000_000,
  source: "TronGrid",
  listing: null,
  check,
  checked_by: "Tronscan",
  check_note: null,
  listing_checked: null,
});

describe("the freeze route (ADR-0084)", () => {
  it("says what an address holds now and that it is not frozen, with what to do", () => {
    const [h] = heldNow("tron", [usdt("21836000000")], [freeze(false)]);
    expect(h!.state).toBe("not_frozen");
    expect(freezable(h!)).toBe(true);
    expect(freezeRouteLine(h!, "This address")).toBe(
      "This address holds 21,836.00 USDT now, and it is not on Tether's freeze list. Tether can freeze USDT at an address on an official request: report it quickly, with this address. It may be a service's wallet that holds other people's funds too.",
    );
  });

  it("says a frozen address is frozen, and asks for nothing", () => {
    const [h] = heldNow("tron", [usdt("5000000")], [freeze(true)]);
    expect(freezable(h!)).toBe(false);
    expect(freezeRouteLine(h!, "This address")).toMatch(/is on Tether's freeze list: it cannot send USDT/);
    expect(freezeRouteLine(h!, "This address")).not.toMatch(/official request/);
  });

  it("never states a freeze the sources disagree on, nor one not read", () => {
    const [unsure] = heldNow("tron", [usdt("5000000")], [freeze(true, "disagrees")]);
    expect(unsure!.state).toBe("unsure");
    expect(freezeRouteLine(unsure!, "This address")).toMatch(/is not known \(the sources disagree\)/);
    const [unread] = heldNow("tron", [usdt("5000000")], null);
    expect(freezeRouteLine(unread!, "This address")).toMatch(/Tether's freeze list was not read/);
  });

  it("leaves out look-alike tokens, other tokens and empty balances", () => {
    expect(heldNow("tron", [usdt("5000000", "TXLAQ63Xg1NAzckPwKHvzw7CSEmLMEqcdj")], [freeze(false)])).toEqual([]);
    expect(heldNow("tron", [usdt("0")], [freeze(false)])).toEqual([]);
    expect(heldNow("tron", null, null)).toEqual([]);
  });

  // A reader of the handover report: the screen said "holds 22,036.12 USDT now, and it is not on
  // Tether's freeze list"; the report said only that the address page reads them when opened.
  const tron = toTrace(tronForward as unknown as AccountTraceView);
  const PAID = "TFqKYwMTj38fodaYJ7cYnMcFDF7ds9xyUy";

  it("prints in a report the balance and freeze state as read, with the time, as a reading at that time", () => {
    expect(freezeTarget(tron)).toEqual({ chain: "tron", address: PAID, symbol: "USDT", issuer: "Tether" });
    const r = freezeReading("tron", PAID, USDT, { tokens: [usdt("22036120000")], freezes: [freeze(false)] }, 1)!;
    expect(r).toEqual({ address: PAID, symbol: "USDT", decimals: 6, issuer: "Tether", amount: 22036120000n, state: "not_frozen", readAt: 1_766_000_000, source: "TronGrid" });
    const text = freezeReadingText(r);
    expect(text).toBe(
      `OpenChainTrail read the address the traced payment went to (${PAID}) on 2025-12-17 19:33 UTC: it held 22,036.12 USDT, and it was not on Tether's freeze list. Read then from the token's contract as TronGrid answered: both can change at any time, and neither says who holds the address. Tether can freeze USDT at an address on an official request: report it quickly, with this address. It may be a service's wallet that holds other people's funds too.`,
    );
    // The short and the full report print it, in place of "may hold USDT now".
    for (const doc of [shortReport(tron, { freeze: r }), traceReport(tron, { freeze: r })]) {
      const said = doc.blocks.flatMap((b) => (b.kind === "callout" ? [b.text] : []));
      const at = doc.blocks.findIndex((b) => b.kind === "callout" && b.text.startsWith("Tether can freeze USDT at an address on an official request: report it quickly, with this address. OpenChainTrail read the address paid on 2025-12-17 19:33 UTC: it held 22,036.12 USDT, and it was not on Tether's freeze list."));
      expect(at).toBeGreaterThan(-1);
      // Before the answer (page one), what the reading is worth right under it.
      expect(at).toBeLessThan(doc.blocks.findIndex((b) => b.kind === "bars" || b.kind === "answer"));
      expect(doc.blocks[at + 1]).toEqual({ kind: "text", style: "small", text: "It may be a service's wallet that holds other people's funds too. Read then from the token's contract as TronGrid answered: both can change at any time, and neither says who holds the address." });
      expect(said.some((x) => x.includes("may hold USDT now: OpenChainTrail's address page reads"))).toBe(false);
    }
  });

  it("says a frozen address, an empty one, and what it could not read, each as that", () => {
    const at = (tokens: TokenBalanceView[] | null, freezes: FreezeView[] | null) => freezeReadingText(freezeReading("tron", PAID, USDT, { tokens, freezes }, 1_766_000_060)!);
    expect(at([usdt("5000000")], [freeze(true)])).toMatch(/it held 5\.00 USDT, and it was on Tether's freeze list \(it could not send USDT in the official contract\)\./);
    expect(at([usdt("5000000")], [freeze(true)])).not.toMatch(/tell them quickly/);
    expect(at([], [freeze(false)])).toMatch(/it held no USDT, and it was not on Tether's freeze list\./);
    expect(at([usdt("5000000")], [freeze(true, "disagrees")])).toMatch(/whether it was on Tether's freeze list is not known \(the sources disagreed\)/);
    // No freeze list read: the time is when the answer came, and no source is named.
    expect(at(null, null)).toMatch(/on 2025-12-17 19:34 UTC: its USDT balance could not be read, and Tether's freeze list was not read\. Read then from the token's contract: /);
  });

  it("says plainly when the report did not get the reading, and states neither", () => {
    const [b] = freezeRouteBlocks(tron, "not_read");
    expect(b?.kind === "callout" && b.text).toMatch(new RegExp(`^The balance and Tether's freeze list at ${PAID} were not read for this report \\(the read did not finish\\): it states neither\\. Tether can freeze USDT`));
    // A read that brought neither the balance nor the list is worded the same, never as a reading.
    const empty = { address: PAID, symbol: "USDT", decimals: 6, issuer: "Tether", amount: null, state: "unread", readAt: 1_797_256_800, source: null } as const;
    expect(freezeRouteBlocks(tron, empty)).toEqual(freezeRouteBlocks(tron, "not_read"));
    // A report that reads nothing keeps what can be done; a backward or Bitcoin trace has no freeze route.
    expect(freezeRouteBlocks(tron)[0]).toMatchObject({ kind: "callout" });
    expect(freezeRouteBlocks(toTrace(tronBackward as unknown as AccountTraceView), "not_read")).toEqual([]);
    expect(freezeTarget(toTrace(btcForward as unknown as TraceView))).toBeNull();
  });

  it("gives a report the read the screen made, waits a short while for one not in yet, and asks once", async () => {
    forgetFreezeReads();
    let asked = 0;
    const view = { tokens: [usdt("21836000000")], freezes: [freeze(false)] } as never;
    const ask = () => {
      asked += 1;
      return new Promise<never>((done) => setTimeout(() => done(view), 30));
    };
    // Not in within the wait: said as not read; the same read is joined the next time.
    expect(await freezeReadingFor(tron, 1, ask)).toBe("not_read");
    const r = await freezeReadingFor(tron, 500, ask);
    expect(r).toMatchObject({ amount: 21836000000n, state: "not_frozen", address: PAID });
    expect(await freezeReadingFor(tron, 500, ask)).toEqual(r);
    expect(asked).toBe(1);
    // A read that failed is not a reading, and is asked for again the next time.
    forgetFreezeReads();
    expect(await freezeReadingFor(tron, 500, () => Promise.reject(new Error("no")))).toBe("not_read");
    expect(await freezeReadingFor(tron, 500, ask)).toMatchObject({ state: "not_frozen" });
    expect(await freezeReadingFor(toTrace(btcForward as unknown as TraceView), 500, ask)).toBeNull();
  });
});
