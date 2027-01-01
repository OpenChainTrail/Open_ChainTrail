import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView, VerifyRequest } from "../api/types";
import btcForward from "../../fixtures/btc_trace_forward.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import { fromAccount, fromBtc } from "./model";
import { checkKeyOf, checkTarget, quickKeyOf, recallable } from "./factCheck";

const bitcoin = () => fromBtc(btcForward as TraceView);
const ethereum = () => fromAccount(ethForward as AccountTraceView);

describe("fact-check targets and keys", () => {
  it("uses a given target before the trace evidence, then uses that evidence without one", () => {
    const trace = ethereum();
    const given: VerifyRequest = { evidence: "given-evidence" };

    expect(checkTarget(trace, given)).toBe(given);
    expect(checkTarget(trace)).toEqual({ evidence: "e1797627150-1" });
  });

  it("has no target when neither an explicit target nor evidence exists", () => {
    expect(checkTarget(bitcoin())).toBeNull();
  });

  it("requires a target and distinguishes traces by chain, direction, and seed", () => {
    const trace = bitcoin();
    const target: VerifyRequest = { evidence: "evidence-1" };
    const key = checkKeyOf(trace, target);

    expect(checkKeyOf(trace, null)).toBeNull();
    expect(checkKeyOf(trace, target)).toBe(key);
    expect(checkKeyOf({ ...trace }, target)).toBe(key);
    expect(checkKeyOf({ ...trace, chain: "ethereum" }, target)).not.toBe(key);
    expect(checkKeyOf({ ...trace, direction: "backward" }, target)).not.toBe(key);
    expect(checkKeyOf({ ...trace, seed: `${trace.seed}:other` }, target)).not.toBe(key);
  });

  it("gives answer and payment their own quick keys, distinct from the full key", () => {
    const trace = bitcoin();
    const target: VerifyRequest = { evidence: "evidence-1" };
    const full = checkKeyOf(trace, target);
    const answer = quickKeyOf(trace, target);
    const payment = quickKeyOf(trace, target, "payment");

    expect(quickKeyOf(trace, null)).toBeNull();
    expect(answer).toBe(quickKeyOf(trace, target, "answer"));
    expect(answer).not.toBe(full);
    expect(payment).not.toBe(full);
    expect(answer).not.toBe(payment);
  });
});

describe("fact-check recall", () => {
  it("recalls a case trace, but not a case without its trace", () => {
    expect(recallable({ case: "case-1", trace: "trace-1" })).toBe(true);
    expect(recallable({ case: "case-1" })).toBe(false);
  });

  it("recalls evidence except the demo evidence, and not an empty target", () => {
    expect(recallable({ evidence: "evidence-1" })).toBe(true);
    expect(recallable({ evidence: "demo" })).toBe(false);
    expect(recallable({})).toBe(false);
  });
});
