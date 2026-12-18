import { describe, expect, it } from "vitest";
import type { FreezeView } from "../api/types";
import { FREEZE_CAVEAT, checkLine, freezeLine, freezeSummaryLines, listingLine } from "./freezes";

const usdt: FreezeView = {
  asset: { symbol: "USDT", decimals: 6, contract: "0xdac17f958d2ee523a2206206994597c13d831ec7" },
  issuer: "Tether",
  listed: true,
  block: 26628957,
  read_at: 1765720000,
  source: "eth-mainnet.g.alchemy.com",
  listing: { block: 26618280, time: 1765600000, tx_hash: "0x57aeda9b6beae1dd662ac41b88f140a01a131bf55a07b6d62da90cf9513185bf" },
  check: "agrees",
  checked_by: "mainnet.infura.io",
  check_note: null,
  listing_checked: true,
};

describe("freeze list words", () => {
  it("states a listing as a fact about the contract, with the block", () => {
    const line = freezeLine(usdt);
    expect(line).toContain("On Tether's USDT freeze list (at block 26,628,957");
    expect(line).toContain("cannot send USDT");
    expect(listingLine(usdt)).toMatch(/^Put on the list in transaction 0x57aeda.* \(block 26,618,280\) on 2025-12-13, confirmed/);
    expect(listingLine(usdt)).toContain("confirmed by mainnet.infura.io");
    expect(listingLine(usdt)).toContain("not necessarily the latest");
    expect(checkLine(usdt)).toContain("gave the same answer");
  });

  it("never says who holds the address or why", () => {
    for (const text of [freezeLine(usdt), listingLine(usdt) ?? "", checkLine(usdt), ...freezeSummaryLines([usdt])])
      expect(text).not.toMatch(/thie|criminal|scam|hack|launder|sanction|stolen/i);
    expect(FREEZE_CAVEAT).toContain("says nothing about who holds");
  });

  it("gives no answer when the sources disagree", () => {
    const d = { ...usdt, check: "disagrees" as const };
    expect(freezeLine(d)).toContain("no answer is given");
    expect(freezeLine(d)).not.toContain("On Tether's");
    expect(listingLine(d)).toBeNull();
  });

  it("does not state a listing the second source does not confirm", () => {
    const c = { ...usdt, listing_checked: false };
    const line = listingLine(c)!;
    expect(line).not.toMatch(/^Put on the list/);
    expect(line).not.toContain("confirmed by");
    expect(line).toContain("eth-mainnet.g.alchemy.com places the listing in transaction 0x57aeda");
    expect(line).toContain("mainnet.infura.io does not confirm it there");
    expect(line).toMatch(/^When it was put on the list is not given/);
    // The current state, which both sources gave, stays.
    expect(freezeLine(c)).toContain("On Tether's USDT freeze list");
    const copied = freezeSummaryLines([c])[0]!;
    expect(copied).toContain("does not confirm it there");
    expect(copied).not.toContain("Put on the list");
    // Not asked (no archive, no key): as before.
    expect(listingLine({ ...usdt, listing_checked: null })).toMatch(
      /^Put on the list in transaction .* on 2025-12-13 \(not checked by a second source\)\. An address/,
    );
    expect(freezeSummaryLines([{ ...usdt, listing_checked: null }]).join(" ")).toContain("(not checked by a second source)");
  });

  it("says when nobody checked it, and Tron has no block", () => {
    const t = { ...usdt, block: null, listing: null, check: "not_checked" as const, checked_by: null, check_note: "offline" };
    expect(freezeLine(t)).toMatch(/^On Tether's USDT freeze list \(read /);
    expect(checkLine(t)).toContain("not checked by a second source (offline)");
    expect(listingLine(t)).toBeNull();
  });

  it("summarises for a freeze request", () => {
    const off = { ...usdt, listed: false, listing: null };
    const usdc = { ...off, issuer: "Circle", asset: { ...off.asset, symbol: "USDC" } };
    expect(freezeSummaryLines([off, usdc])).toEqual(["Not on Tether's USDT or Circle's USDC freeze list (at block 26,628,957, read 2025-12-14 13:46 UTC)."]);
    expect(freezeSummaryLines([usdt, usdc])[0]).toContain("On Tether's USDT freeze list");
    expect(freezeSummaryLines(null)).toEqual([]);
  });
});
