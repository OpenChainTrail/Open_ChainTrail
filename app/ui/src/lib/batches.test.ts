import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import trace from "../../fixtures/synthetic-btc_trace_batches.json";
import { isBatchPayer, leadCategory } from "./leadNames";
import { fromBtc, leadMeaning } from "./model";
import { endingKind, nextSteps, whoToTell } from "./nextSteps";
import { nodeStyleKey } from "./meaning";
import { traceBlocks } from "./report";
import { outcomeGroup, storyAnswer } from "./story";

// The service's own answer for a made-up payment into such a wallet (ADR-0156).
const view = trace as unknown as TraceView;
const t = fromBtc(view);
const end = t.leads[0]!;

describe("an end at a wallet that pays many people in batches", () => {
  it("says what the wallet does and that its owner is unknown", () => {
    expect(isBatchPayer(end)).toBe(true);
    expect(end.title).toBe("Wallet that pays many people in batches, owner unknown");
    expect(leadCategory(end)).toBe("Pays many people");
    expect(outcomeGroup(end)).toBe("batches");
    expect(storyAnswer(t).headline).toMatch(/reached a wallet that pays many people in batches, owner unknown/);
    expect(leadMeaning(t, end)).toMatch(/It can also be one person dividing their own money/);
  });

  it("is never called a service or a busy wallet, on screen or in the report", () => {
    const said = [storyAnswer(t).headline, leadMeaning(t, end), ...nextSteps(t, end).steps, JSON.stringify(traceBlocks(view))].join(" ");
    expect(said).not.toMatch(/[Uu]nidentified service|looks like a service|behaves? like a service|[Ll]ikely service|busy wallet/);
    expect(said).toMatch(/pays many people in batches/);
  });

  it("has the same name and colour on the graph, and the answer says whom to tell", () => {
    const point = t.graph.nodes.find((n) => n.lead?.index === 0)!;
    expect(point.label).toBe("Wallet that pays many people in batches");
    expect(nodeStyleKey(point)).toBe("busy");
    expect(whoToTell(t)).toMatch(/^Who to tell/);
  });

  it("asks nobody to suggest a public name: it may be a private person's", () => {
    expect(endingKind(end)).toBe("service_likely");
    expect(nextSteps(t, end).suggest).toBeNull();
  });

  it("carries the company's name where a label on a later coin gives it", () => {
    const lead = view.report.leads[0]!;
    const named = fromBtc({
      ...view,
      report: {
        ...view.report,
        leads: [
          {
            ...lead,
            title: "Likely Example Exchange (exchange): wallet that pays many people in batches",
            category: "exchange",
            claim: { ...lead.claim, heuristic: "label.batch_run" },
          },
        ],
      },
    } as TraceView);
    expect(isBatchPayer(named.leads[0]!)).toBe(false);
    expect(outcomeGroup(named.leads[0]!)).toBe("exchange");
    expect(leadMeaning(named, named.leads[0]!)).toMatch(/a label names a coin it spent a few payments later/);
  });

  it("names the company its change went to, and says whom to ask (ADR-0181)", () => {
    const lead = view.report.leads[0]!;
    const home = fromBtc({
      ...view,
      report: {
        ...view.report,
        leads: [
          {
            ...lead,
            title: "Likely Example Exchange (exchange): the change went to its wallet",
            category: "exchange",
            claim: { ...lead.claim, heuristic: "label.change_home" },
          },
        ],
      },
    } as TraceView);
    const named = home.leads[0]!;
    expect(isBatchPayer(named)).toBe(false);
    expect(storyAnswer(home).headline).toMatch(/Example Exchange/);
    expect(leadMeaning(home, named)).toMatch(/likely a customer's deposit there/);
  });
});
