// What a trace from several payments may read goes with their number (ADR-0178), until the person sets it.
import { describe, expect, it } from "vitest";
import { customLimits as accountLimits, fromParams as accountForm, toAccountRequest, withDefaults as accountDefaults, withPayments as withAccountPayments } from "./accountForm";
import { customLimits, fromParams, toRequest, withDefaults, withPayments } from "./btcForm";
import { parseRoute, sameAccountTrace, sameTrace, usualAddresses, usualTxs } from "./route";

const id = (n: number) => n.toString(16).padStart(64, "0");
const row = (n: number) => ({ txid: id(n), vout: "0", to: "" });
const paid = (n: number) => `0x${n.toString(16).padStart(40, "a")}`;

describe("a Bitcoin trace from several payments", () => {
  const one = fromParams({ txid: id(1), vout: 0, direction: "forward" });

  it("may read more for each payment after the first, and the form shows it as usual, not as set", () => {
    expect(one.maxTxs).toBe(String(usualTxs(1)));
    const three = withPayments(one, [row(2), row(3)]);
    expect(three.maxTxs).toBe(String(usualTxs(3)));
    expect(usualTxs(3)).toBeGreaterThan(usualTxs(1));
    expect(customLimits(three)).toEqual([]);
    expect(toRequest(three)).toMatchObject({ max_txs: usualTxs(3) });
    // A row that holds nothing is no payment, and a row taken away takes its part with it.
    expect(withPayments(three, [row(2), { txid: "", vout: "", to: "" }]).maxTxs).toBe(String(usualTxs(2)));
    expect(withPayments(three, []).maxTxs).toBe(String(usualTxs(1)));
  });

  it("keeps a limit the person set", () => {
    const set = withPayments({ ...one, maxTxs: "40" }, [row(2), row(3)]);
    expect(set.maxTxs).toBe("40");
    expect(customLimits(set)).toEqual(["max transactions 40"]);
    expect(withDefaults(set).maxTxs).toBe(String(usualTxs(3)));
    expect(toRequest({ ...set, maxTxs: "" })).toMatchObject({ max_txs: usualTxs(3) });
  });

  it("is the same trace with the usual limit written in its link or not", () => {
    const link = parseRoute(`#/trace?txid=${id(1)}&vout=0&more=${id(2)}:0,${id(3)}:0`);
    if (link.page !== "trace" || !link.params?.more) throw new Error("not a trace of three payments");
    expect(fromParams(link.params)).toMatchObject({ maxTxs: String(usualTxs(3)), linkLimits: false });
    expect(sameTrace(link.params, { ...link.params, maxTxs: usualTxs(3) })).toBe(true);
    expect(sameTrace(link.params, { ...link.params, maxTxs: usualTxs(1) })).toBe(false);
  });

  it("never asks for more than a trace takes", () => {
    expect(usualTxs(1_000)).toBe(5_000);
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
