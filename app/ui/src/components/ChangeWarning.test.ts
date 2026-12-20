import { describe, expect, it } from "vitest";
import { tracesEveryOutput } from "./ChangeWarning";

describe("the warning before tracing every output (ADR-0081)", () => {
  const txid = "a82d60986dda7b3cde8a480a73d0be6a3b07b4554bfe7a93e87637f5b5ae2c08";
  it("asks only of a forward trace of a whole transaction", () => {
    expect(tracesEveryOutput(txid, "forward", "", "")).toBe(true);
    expect(tracesEveryOutput(txid.toUpperCase(), "forward", "", "")).toBe(true);
    // One output or one address chosen: the payment, nothing to warn of.
    expect(tracesEveryOutput(txid, "forward", "0", "")).toBe(false);
    expect(tracesEveryOutput(txid, "forward", "", "1Ck7SWjetishA4F1bsSyCoVGtHGKedz39Y")).toBe(false);
    // Backward traces the funding, not the outputs; a half-typed id reads nothing.
    expect(tracesEveryOutput(txid, "backward", "", "")).toBe(false);
    expect(tracesEveryOutput(txid.slice(0, 40), "forward", "", "")).toBe(false);
  });
});
