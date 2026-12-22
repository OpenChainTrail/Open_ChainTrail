import { describe, expect, it } from "vitest";
import { staysUnder } from "./traceRun";

describe("a result under a link that does not run by itself", () => {
  const shown = { req: { txid: "aa", vout: 1, direction: "forward" } };
  it("stays only under the very trace that made it", () => {
    expect(staysUnder(shown, { txid: "aa", vout: 1, direction: "forward" })).toBe(true);
    expect(staysUnder(shown, { txid: "bb", vout: 1, direction: "forward" })).toBe(false);
    expect(staysUnder(shown, { txid: "aa", vout: 1, direction: "backward" })).toBe(false);
    expect(staysUnder(shown, { txid: "aa", vout: 2, direction: "forward" })).toBe(false);
  });
  it("goes when the link asks for nothing readable, and nothing shown stays nothing", () => {
    expect(staysUnder(shown, null)).toBe(false);
    expect(staysUnder(null, { txid: "aa", vout: 1, direction: "forward" })).toBe(false);
  });
});
