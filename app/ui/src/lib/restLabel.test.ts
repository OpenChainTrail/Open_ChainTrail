import { describe, expect, it } from "vitest";
import held from "../../fixtures/tron_trace_in_part.json";
import type { AccountTraceView, Confidence } from "../api/types";
import { fromAccount } from "./model";
import { nextSteps, recordsFrom, requestLetter, whoToTell } from "./nextSteps";
import { requestBlocks } from "./reportParts";
import { shortRequestBlocks } from "./reportShort";
import { placeRows } from "./shortAnswer";
import { storyAnswer } from "./story";

/** A payment straight to an address of `entity` whose coins have not moved. */
function straight(entity: string, category: string, confidence: Confidence = "high") {
  const view = structuredClone(held) as unknown as AccountTraceView;
  const r = view.report;
  const l = r.leads.find((x) => x.kind.kind === "at_rest")!;
  r.leads = [{ ...l, amount: r.seed_amount, seed_equivalent: r.seed_amount, claim: { kind: "fact" }, hops: 0 }];
  view.busy_start = undefined;
  view.swap_payees = undefined;
  r.labels_seen = entity ? [{ address: l.address!, entity, category, claim: { kind: "attribution", source: "example-pack", confidence, as_of: "2026-01-01", url: null } }] as unknown as typeof r.labels_seen : [];
  return fromAccount(view);
}

describe("money still held at an address a label names", () => {
  const t = straight("Example Exchange", "exchange");

  it("the answer names the label, as a label", () => {
    const a = storyAnswer(t);
    expect(a.short).toMatch(/^100\.00% went to an address labelled “Example Exchange” \(exchange\), a label and not a finding, and is still held there\.$/);
    expect(a.headline).toContain("Example Exchange");
    expect(a.headline).not.toContain("still held where it arrived");
    expect(t.leads[0]!.title).toBe("Still held at an address labelled Example Exchange");
  });

  it("that company is the one to ask, on the page, in the letter and in both reports", () => {
    const l = t.leads[0]!;
    expect(recordsFrom(l)).toBe("exchange");
    const n = nextSteps(t, l);
    expect(n.steps[0]).toContain("Contact Example Exchange's compliance team");
    expect(n.steps.join(" ")).toContain("a lead and not proof");
    expect(requestLetter(t, l, "exchange")).toContain("to an address labelled Example Exchange");
    expect(whoToTell(t)).toBeNull();
    for (const blocks of [requestBlocks(t), shortRequestBlocks(t, 3), shortRequestBlocks(t, 0)]) expect(JSON.stringify(blocks)).toContain("Example Exchange");
  });

  it("a low-confidence label opens no answer, and an address of a crime is nobody to ask", () => {
    for (const plain of [straight("", ""), straight("Example Exchange", "exchange", "low")]) {
      expect(storyAnswer(plain).short).toBe("100.00% is still held where it arrived.");
      expect(recordsFrom(plain.leads[0]!)).toBeNull();
    }
    const thief = straight("Example thief", "scam");
    expect(storyAnswer(thief).short).toContain("labelled “Example thief”");
    expect(recordsFrom(thief.leads[0]!)).toBeNull();
    expect(JSON.stringify(requestBlocks(thief))).not.toContain("Example thief");
  });

  it("where only a part of it lies there, how much", () => {
    const some = { ...t, shareBase: t.shareBase * 2n, leads: [t.leads[0]!, { ...straight("", "").leads[0]!, address: "TElsewhere" }] };
    expect(storyAnswer(some).short).toMatch(/^100\.00% is still held where it arrived, 50\.00% of the traced amount at an address labelled “Example Exchange”/);
    // The answer's row says it as shortly, whichever of the two is the larger.
    for (const leads of [some.leads, some.leads.slice().reverse()]) {
      const x = { ...some, leads };
      expect(placeRows(x, storyAnswer(x)).map((r) => [r.name, r.sub])).toEqual([["Still held where it arrived", "2 addresses, 50.00% at one labelled Example Exchange"]]);
    }
    expect(placeRows(t, storyAnswer(t))[0]!.sub).toBe("an address labelled Example Exchange");
  });
});
