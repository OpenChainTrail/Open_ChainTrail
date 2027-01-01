// What a trace from several payments may read goes with their number (ADR-0178), until the person sets it.
import { describe, expect, it } from "vitest";
import { customLimits as accountLimits, fromParams as accountForm, toAccountRequest, withDefaults as accountDefaults, withPayments as withAccountPayments } from "./accountForm";
import { customLimits, fromParams, toRequest, withDefaults, withPayments } from "./btcForm";
import { DEFAULT_MAX_HOPS, FORWARD_MAX_HOPS, parseRoute, sameAccountTrace, sameTrace, usualAddresses, usualTxs } from "./route";

const id = (n: number) => n.toString(16).padStart(64, "0");
const row = (n: number) => ({ txid: id(n), vout: "0", to: "" });
const paid = (n: number) => `0x${n.toString(16).padStart(40, "a")}`;

describe("a Bitcoin trace from several payments", () => {
  const one = fromParams({ txid: id(1), vout: 0, direction: "forward" });

  it("may read more for each payment after the first, and the form shows it as usual, not as set", () => {
    expect(one.maxTxs).toBe(String(usualTxs(1, "forward")));
    const three = withPayments(one, { more: [row(2), row(3)] });
    expect(three.maxTxs).toBe(String(usualTxs(3, "forward")));
    expect(usualTxs(3, "forward")).toBeGreaterThan(usualTxs(1, "forward"));
    expect(customLimits(three)).toEqual([]);
    expect(toRequest(three)).toMatchObject({ max_txs: usualTxs(3, "forward") });
    // A row that holds nothing is no payment, and a row taken away takes its part with it.
    expect(withPayments(three, { more: [row(2), { txid: "", vout: "", to: "" }] }).maxTxs).toBe(String(usualTxs(2, "forward")));
    expect(withPayments(three, { more: [] }).maxTxs).toBe(String(usualTxs(1, "forward")));
  });

  it("keeps a limit the person set", () => {
    const set = withPayments({ ...one, maxTxs: "40" }, { more: [row(2), row(3)] });
    expect(set.maxTxs).toBe("40");
    expect(customLimits(set)).toEqual(["max transactions 40"]);
    expect(withDefaults(set).maxTxs).toBe(String(usualTxs(3, "forward")));
    expect(toRequest({ ...set, maxTxs: "" })).toMatchObject({ max_txs: usualTxs(3, "forward") });
  });

  it("is the same trace with the usual limit written in its link or not", () => {
    const link = parseRoute(`#/trace?txid=${id(1)}&vout=0&more=${id(2)}:0,${id(3)}:0`);
    if (link.page !== "trace" || !link.params?.more) throw new Error("not a trace of three payments");
    expect(fromParams(link.params)).toMatchObject({ maxTxs: String(usualTxs(3, "forward")), linkLimits: false });
    expect(sameTrace(link.params, { ...link.params, maxTxs: usualTxs(3, "forward") })).toBe(true);
    expect(sameTrace(link.params, { ...link.params, maxTxs: usualTxs(1, "forward") })).toBe(false);
  });

  it("traced back has the limits of that direction, and goes back to its own when turned round", () => {
    const back = withPayments(one, { direction: "backward" });
    expect(back).toMatchObject({ maxHops: String(DEFAULT_MAX_HOPS), maxTxs: String(usualTxs(1, "backward")) });
    expect(customLimits(back)).toEqual([]);
    expect(withPayments(back, { direction: "forward" })).toEqual(one);
    // Steps the person set stay as they are.
    expect(withPayments({ ...one, maxHops: "5" }, { direction: "backward" }).maxHops).toBe("5");
    expect(fromParams({ txid: id(1), direction: "backward" })).toMatchObject({ maxHops: String(DEFAULT_MAX_HOPS), linkLimits: false });
    expect(one.maxHops).toBe(String(FORWARD_MAX_HOPS));
  });

  it("never asks for more than a trace takes", () => {
    expect(usualTxs(1_000, "forward")).toBe(5_000);
    expect(usualAddresses(Array.from({ length: 1_000 }, (_, n) => paid(n)))).toBe(2_000);
  });
});

describe("an account trace from several payments", () => {
  const first = { chain: "ethereum" as const, hash: `0x${id(1)}`, to: paid(1), direction: "forward" as const };
  const one = accountForm(first);

  it("may read more for each further address paid; a second payment to one address has the same history", () => {
    const same = withAccountPayments(one, { more: [{ hash: `0x${id(2)}`, to: paid(1).toUpperCase().replace("0X", "0x") }] });
    expect(same.maxAddresses).toBe(one.maxAddresses);
    const other = withAccountPayments(one, { more: [{ hash: `0x${id(2)}`, to: paid(2) }] });
    expect(other.maxAddresses).toBe(String(usualAddresses([paid(1), paid(2)])));
    expect(usualAddresses([paid(1), paid(2)])).toBeGreaterThan(usualAddresses([paid(1)]));
    expect(accountLimits(other, "ETH")).toEqual([]);
    expect(toAccountRequest("ethereum", other, 18)).toMatchObject({ max_addresses: usualAddresses([paid(1), paid(2)]) });
  });

  it("keeps a limit the person set, and goes back to the usual one", () => {
    const set = withAccountPayments({ ...one, maxAddresses: "20" }, { more: [{ hash: `0x${id(2)}`, to: paid(2) }] });
    expect(set.maxAddresses).toBe("20");
    expect(accountDefaults(set).maxAddresses).toBe(String(usualAddresses([paid(1), paid(2)])));
  });

  it("is the same trace with the usual limit written in its link or not", () => {
    const more = [{ hash: `0x${id(2)}`, to: paid(2) }];
    expect(sameAccountTrace({ ...first, more }, { ...first, more, maxAddresses: usualAddresses([paid(1), paid(2)]) })).toBe(true);
    expect(accountForm({ ...first, more })).toMatchObject({ maxAddresses: String(usualAddresses([paid(1), paid(2)])), linkLimits: false });
  });
});
