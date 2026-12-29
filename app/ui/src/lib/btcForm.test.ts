import { describe, expect, it } from "vitest";
import type { FieldError } from "./formError";
import { fromParams, toRequest } from "./btcForm";

const H = (c: string) => c.repeat(64);

describe("Bitcoin duplicate payment numbers", () => {
  it("refuses 1 and 01 at more-0", () => {
    const form = fromParams({ txid: H("a"), vout: 1, direction: "forward" });
    const result = toRequest({
      ...form,
      more: [{ txid: H("a"), vout: "01", to: "" }],
    });
    expect(result).toMatchObject({
      field: "more-0",
      message: "Payment 2 is in the list twice: each payment can start the trace once.",
    });
  });

  it("refuses 0 and 00 at more-1", () => {
    const form = fromParams({ txid: H("a"), vout: 0, direction: "forward" });
    const result = toRequest({
      ...form,
      more: [
        { txid: H("b"), vout: "0", to: "" },
        { txid: H("b"), vout: "00", to: "" },
      ],
    });
    expect((result as FieldError<"more-0" | "more-1">).field).toBe("more-1");
  });

  it("accepts 1 and 2 for the same transaction", () => {
    const form = fromParams({ txid: H("a"), vout: 1, direction: "forward" });
    const result = toRequest({
      ...form,
      more: [{ txid: H("a"), vout: "2", to: "" }],
    });
    expect(result).not.toHaveProperty("field");
  });

  it("accepts the same transaction by number and by address", () => {
    const form = fromParams({ txid: H("a"), vout: 1, direction: "forward" });
    const result = toRequest({
      ...form,
      more: [{ txid: H("a"), vout: "", to: "bc1qexample" }],
    });
    expect(result).not.toHaveProperty("field");
  });
});
