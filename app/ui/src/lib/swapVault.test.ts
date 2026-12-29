import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import trace from "../../fixtures/synthetic-btc_trace_swap_vault.json";
import { leadKindExplanation } from "./meaning";
import { fromBtc } from "./model";
import { endingKind, nameOffer, nextSteps } from "./nextSteps";
import { traceBlocks } from "./report";
import { outcomeGroup, storyAnswer } from "./story";

// The service's own answer for a made-up payment into a busy vault (ADR-0148).
const view = trace as unknown as TraceView;
const t = fromBtc(view);
const end = t.leads[0]!;

describe("a busy end that is a swap network's vault", () => {
  it("has one name everywhere, as inferred", () => {
    expect(view.report.leads[0]!.title).toBe("Likely service (busy wallet)");
    expect(end.title).toBe("Likely THORChain (bridge): vault");
    expect(end.category).toBe("bridge");
    expect(end.confidence).toBe("medium");
    const node = t.graph.nodes.find((n) => n.address === end.address)!;
    expect(node.category).toBe("bridge");
    expect(node.entity).toBe("Likely THORChain (bridge): vault");
    expect(node.label).toBe("Likely THORChain (bridge)");
    expect(node.lead?.title).toBe("Likely THORChain (bridge): vault");
    expect(storyAnswer(t).headline).toMatch(/reached an address likely one of “THORChain”, a bridge \(inferred\)/);
    expect(storyAnswer(t).headline).not.toMatch(/busy wallet/i);
  });

  it("is no exchange and nobody's to name", () => {
    expect(endingKind(end)).toBe("bridge");
    expect(outcomeGroup(end)).toBe("service");
    expect(nameOffer(t, end)).toBeNull();
    expect(nextSteps(t, end).steps.join(" ")).toMatch(/inferred from the notes in its own payments \(medium confidence\)/);
    expect(leadKindExplanation(end.kind, end.category, "forward", "bitcoin", end.title, end.claim)).toMatch(/one of its vaults/);
  });

  it("says that the facts check leaves its payments out", () => {
    expect(end.claim.kind === "inference" && end.claim.evidence.at(-1)).toMatch(/“Verify facts” does not check them/);
    const report = JSON.stringify(traceBlocks(view));
    expect(report).toMatch(/THORChain \(bridge\): vault/);
    expect(report).toMatch(/does not check them/);
  });

  it("stays a busy wallet where nothing was found", () => {
    const { swap_vaults: _, ...without } = view;
    expect(fromBtc(without as TraceView).leads[0]!.title).toMatch(/^Busy wallet/);
  });
});
