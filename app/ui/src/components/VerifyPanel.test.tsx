import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import type { Verification } from "../api/types";
import { toTrace } from "../lib/model";
import { nameOutsideCheck } from "../lib/nameOutsideCheck";
import { VerifyPanel } from "./VerifyPanel";

const none = { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 };
const passed = { passed: true, findings: [], gaps: [], sources: ["one"], verified_at: 1_797_000_000, trace_tip: null, transactions: { ...none, checked: 5, agreed: 5 }, spends: none, addresses: none } as unknown as Verification;
const name = nameOutsideCheck(toTrace(exchange10 as never));

describe("the result of a check, on the page", () => {
  it.each([true, false])("says beside a pass that the name is not covered, folded %s", (folded) => {
    const html = renderToStaticMarkup(<VerifyPanel v={passed} folded={folded} name={name} />);
    const at = html.indexOf("The name ProBit is an inference");
    expect(at).toBeGreaterThan(0);
    // Never behind the line that opens the rest.
    if (folded) expect(at).toBeLessThan(html.indexOf("<details"));
  });
  it("says nothing of it beside a check that found a wrong fact, or where the answer names nobody", () => {
    const wrong = { ...passed, passed: false, findings: [{ severity: "mismatch", subject: "x", detail: "y" }] } as unknown as Verification;
    expect(renderToStaticMarkup(<VerifyPanel v={wrong} name={name} />)).not.toContain("The name ProBit");
    expect(renderToStaticMarkup(<VerifyPanel v={passed} />)).not.toContain("verify-name");
  });
});
