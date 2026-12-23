import { describe, expect, it } from "vitest";
import { invalidProps } from "../lib/formError";
import { toRequest } from "../lib/btcForm";

const T = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const form = (over = {}) => ({
  txid: T,
  vout: "",
  to: "",
  direction: "forward" as const,
  maxHops: "8",
  maxTxs: "100",
  minBtc: "",
  checkAddresses: true,
  ...over,
});

describe("the Bitcoin trace form's errors name their field", () => {
  it.each([
    [{ txid: `0x${T}` }, "txid", /Ethereum transaction hash/],
    [{ txid: "0x57efff6c3ef1891662c04adfd0fb92aeda736456" }, "txid", /an Ethereum address .*choose the chain above/],
    [{ to: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" }, "to", /a Tron address: choose Tron above/],
    [{ txid: "nope" }, "txid", /Enter a transaction id/],
    [{ vout: "1", to: "bc1qxyz" }, "vout", /either the payment number/],
    [{ vout: "x" }, "vout", /whole number/],
    [{ vout: "99999999999" }, "vout", /too large/],
    [{ minBtc: "abc" }, "minBtc", /amount in BTC/],
    [{ minBtc: "30000000" }, "minBtc", /all bitcoin/],
    [{ maxHops: "0" }, "maxHops", /Most steps must be between 1 and 100/],
    [{ maxTxs: "x" }, "maxTxs", /Max transactions must be a whole number/],
  ])("%o → %s", (over, field, message) => {
    const r = toRequest(form(over));
    expect(r).toMatchObject({ field });
    expect("message" in r ? r.message : "").toMatch(message);
  });

  it("a good form is a request, and only the field in error is marked", () => {
    expect(toRequest(form({ vout: "1" }))).toMatchObject({ txid: T, vout: 1, max_hops: 8 });
    const err = { field: "maxHops", message: "x" };
    expect(invalidProps(err, "maxHops", "e1")).toEqual({ "aria-invalid": true, "aria-describedby": "e1" });
    expect(invalidProps(err, "txid", "e1")).toEqual({});
    expect(invalidProps(null, "txid", "e1")).toEqual({});
  });
});
