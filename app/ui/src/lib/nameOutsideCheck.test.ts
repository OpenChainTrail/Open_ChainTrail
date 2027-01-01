import { describe, expect, it } from "vitest";
import type { AccountTraceView } from "../api/types";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import type { MLead, Trace } from "./model";
import { fromAccount } from "./model";
import { answerLead } from "./story";
import { nameOutsideCheck } from "./nameOutsideCheck";

const trace = () => fromAccount(ethForward as AccountTraceView);

function answerWith(change: (lead: MLead) => MLead): Trace {
  const base = trace();
  const answer = answerLead(base)!;
  return {
    ...base,
    leads: base.leads.map((lead, index) => (index === answer ? change(lead) : lead)),
  };
}

describe("the name beside a fact check", () => {
  it("returns null when the answer names nobody", () => {
    const result = answerWith((lead) => ({
      ...lead,
      title: "Not a named end",
      claim: { kind: "inference", heuristic: "service.tx_shape", confidence: "high", evidence: [] },
    }));

    expect(nameOutsideCheck(result)).toBeNull();
  });

  it("returns null when a named answer is neither an inference nor a label", () => {
    const result = answerWith((lead) => ({
      ...lead,
      title: "Example Service (exchange)",
      claim: { kind: "fact" },
    }));

    expect(nameOutsideCheck(result)).toBeNull();
  });

  it("says an inferred name and its confidence", () => {
    const result = answerWith((lead) => ({
      ...lead,
      title: "Likely Example Service (exchange)",
      claim: { kind: "inference", heuristic: "service.tx_shape", confidence: "high", evidence: [] },
    }));

    expect(nameOutsideCheck(result)).toBe(
      "The name Example Service is an inference (High confidence), not a fact this check covers.",
    );
  });

  it("says a labelled name and its confidence", () => {
    const result = answerWith((lead) => ({
      ...lead,
      title: "Example Service (exchange)",
      claim: { kind: "attribution", source: "fixture", confidence: "medium", as_of: null },
    }));

    expect(nameOutsideCheck(result)).toBe(
      "The name Example Service is a label (Medium confidence), not a fact this check covers.",
    );
  });

  it("quotes the name of a label at the end", () => {
    const result = answerWith((lead) => {
      const label = {
        address: lead.address ?? "fixture-address",
        entity: "Example Label",
        category: "exchange" as const,
        claim: { kind: "attribution" as const, source: "fixture", confidence: "low" as const, as_of: null },
      };
      return { ...lead, restLabel: label };
    });

    expect(nameOutsideCheck(result)).toBe(
      "The name “Example Label” is a label (Low confidence), not a fact this check covers.",
    );
  });
});
