import { describe, expect, it } from "vitest";
import type { AccountTraceView } from "../api/types";
import there from "../../fixtures/arb_trace_cctp.json";
import paid from "../../fixtures/eth_trace_cctp.json";
import { arrivalShort, bridgeExitText } from "./bridge";
import { carryLine, carryOns } from "./carryOn";
import { bridgedAmount, continueRoute } from "./cross";
import { type MBridgeExit, fromAccount, leadMeaning } from "./model";
import { nextSteps } from "./nextSteps";
import { storyAnswer } from "./story";
import { moneyAnswer } from "./storyMoney";

// A real payment of 2,755.45 USDC to an app's contract, which passed 745.11 of it on into
// Circle's CCTP in the same transaction; Arbitrum One shows 745.03 minted (ADR-0117).
const t = fromAccount(paid as unknown as AccountTraceView);
const lead = t.leads[0]!;
const exit = lead.bridgeExits![0]!;
const recorded = exit.outcome as Extract<MBridgeExit["outcome"], { status: "recorded" }>;
/** The same exit with the whole of `traced` of the payment traced. */
const tracing = (amount: bigint, passed: string): MBridgeExit => ({
  ...exit,
  amount,
  outcome: { ...recorded, passed_on: { ...recorded.passed_on!, amount: passed } },
});

describe("USDC moved by Circle's CCTP (ADR-0117)", () => {
  it("says what was passed on, burned and minted, and how each part is known", () => {
    const x = bridgeExitText(exit);
    expect(x.headline).toMatch(/^recorded for 0x0e5a2f23fd9ae369dccde755ecf4bf9ab249b713 through Circle CCTP.* for Arbitrum$/);
    const all = x.details.join("\n");
    expect(all).toContain("0x8b5d51af4c4542f241c4e54cfd903ceed145f082 burned the USDC through Circle's CCTP");
    expect(all).toContain("745.109354 USDC of the 2,755.45109 USDC paid was burned; the rest went elsewhere in that transaction.");
    expect(all).toContain("Circle's number 3, as the record names it (on-chain fact; Circle's own numbering, not an EIP-155 chain id); Arbitrum per Circle's documentation (an attribution)");
    expect(all).toContain("Up to 0.074511 USDC may be kept as a fee");
    expect(x.arrival).toContain("745.034844 USDC to 0x0e5a2f23fd9ae369dccde755ecf4bf9ab249b713");
    expect(x.arrival).toContain("the mint by Circle's CCTP whose message is this burn's");
    expect(x.arrival).toContain("0.07451 USDC of what was burned was kept as a fee");
    expect(arrivalShort(exit.arrival)).toContain("Arrived on Arbitrum One: 745.034844 USDC");
  });

  it("goes on with what arrived, and says only the part that went that way", () => {
    expect(bridgedAmount(exit)).toBe(745_109_354n);
    const [c] = carryOns(t);
    expect(c).toMatchObject({ chain: "arbitrum", by: "bridge", equiv: 745_109_354n });
    expect(c!.route.page === "atrace" && c!.route.params?.share).toBeUndefined();
    expect(carryLine(t, c!, fromAccount(there as unknown as AccountTraceView))).toMatch(/^27(\.0\d*)?% of this went on to Arbitrum One through a bridge\. /);
    expect(storyAnswer(t).short).toContain("which sent a part of it on to another chain in the same transaction");
    expect(moneyAnswer(t, storyAnswer(t), { past: null, own: false })?.headline).toContain("was paid into a contract, which sent a part of it on to another chain in the same transaction");
    expect(leadMeaning(t, lead)).toContain("sent a part of them on to another chain through a bridge");
    const link = t.graph.edges.find((e) => e.role.role === "bridge")!;
    expect(link.amount).toBe(745_109_354n);
    expect(nextSteps(t, lead).steps.join(" ")).toContain("Only a part of the payment was passed on into the bridge.");
  });

  it("carries the traced part across less its part of the fee, never more than arrived", () => {
    const half = continueRoute(tracing(1_377_725_545n, "372554677"), null);
    // 745034844 * 372554677 / 745109354, rounded down.
    expect(half?.page === "atrace" && half.params?.share).toBe(String((745_034_844n * 372_554_677n) / 745_109_354n));
    const over = continueRoute(tracing(9_999_999_999n, "9999999999"), null);
    expect(over?.page === "atrace" && over.params?.share).toBeUndefined();
  });
});
