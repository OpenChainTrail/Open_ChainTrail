import { describe, expect, it } from "vitest";
import type { AddressView, TraceView } from "../api/types";
import page from "../../fixtures/synthetic-btc_address_company_key.json";
import trace from "../../fixtures/synthetic-btc_trace_company_key.json";
import forward from "../../fixtures/btc_trace_forward.json";
import { byItsKey, keyPacks, keyNameWords } from "./keyName";
import { leadKindExplanation } from "./meaning";
import { fromBtc } from "./model";
import { nameInTitle } from "./names";
import { endingKind, nameOffer, nextSteps } from "./nextSteps";
import { traceBlocks, usedPacks } from "./report";
import { storyAnswer } from "./story";

// The service's own answers for a payment into such an address (ADR-0132), all of it made up.
const view = trace as unknown as TraceView;
const t = fromBtc(view);
const end = t.leads[0]!;
const found = (page as unknown as AddressView).by_key!;

describe("an address named by a company's key", () => {
  it("is told from the engine's own evidence, with the lists it rests on", () => {
    expect(byItsKey(end.claim)).toBe(true);
    expect(keyPacks(end.claim)).toEqual(["synthetic-keys", "synthetic-demo"]);
    for (const l of fromBtc(forward as unknown as TraceView).leads) {
      expect(byItsKey(l.claim)).toBe(false);
      expect(keyPacks(l.claim)).toEqual([]);
    }
  });

  it("the Story names the exchange, as likely and inferred", () => {
    expect(nameInTitle(end.title)).toBe("Example Exchange");
    expect(storyAnswer(t).headline).toMatch(/reached an address likely one of “Example Exchange”, an exchange \(inferred\)\.$/);
  });

  it("says who to ask, that a key ties it to them, and that it is a lead", () => {
    expect(endingKind(end)).toBe("exchange_likely");
    const n = nextSteps(t, end);
    expect(n.steps[0]).toBe(
      "The address is not labelled itself, but a key in its script ties it to an address labelled Example Exchange (inferred, medium confidence): it is likely one of Example Exchange's addresses. Contact Example Exchange's compliance team and ask them to look at this deposit.",
    );
    expect(n.steps.at(-1)).toMatch(/^This is a lead, not proof/);
    expect(n.steps.join(" ")).not.toMatch(/how it moved/);
    expect(nameOffer(t, end)?.line).toMatch(/^No label names this address: Example Exchange is inferred from a key in its script\./);
    expect(leadKindExplanation(end.kind, end.category, "forward", "bitcoin", end.title, end.claim)).toMatch(/holds a key that a service puts into all its shared-signature addresses/);
  });

  it("a report counts the list the name rests on among its packs, and prints what it rests on", () => {
    expect([...usedPacks(view)].sort()).toEqual(["synthetic-demo", "synthetic-keys"]);
    const said = JSON.stringify(traceBlocks(view));
    expect(said).toContain("Likely Example Exchange (exchange)");
    expect(said).toContain("the same in all of 4,210 addresses seen with it (list synthetic-keys");
  });

  it("the address page's words: likely or possibly, what it rests on, and what it does not show", () => {
    const w = keyNameWords(found);
    expect(w.title).toBe("Likely an address of Example Exchange");
    expect(w.short).toBe("Its script holds a key that Example Exchange puts into the shared-signature addresses it gives out.");
    expect(w.more.join(" ")).toContain("a lead, not proof");
    const low = keyNameWords({ ...found, confidence: "low" });
    expect(low.title).toBe("Possibly an address of Example Exchange");
    expect(low.short).toMatch(/but others could have put it there\.$/);
  });
});
