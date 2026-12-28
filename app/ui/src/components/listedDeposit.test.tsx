import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import payoutChain from "../../fixtures/btc_trace_payout_chain.json";
import type { TraceView } from "../api/types";
import { toTrace } from "../lib/model";
import { nextTrace } from "./DetailsPanel";
import { LeadsPanel } from "./LeadsPanel";

/** A trace whose largest end is an exchange's address, a listed person's deposit address or not. */
function trace(listed: boolean) {
  const v = structuredClone(payoutChain) as unknown as TraceView;
  const at = [...v.report.leads].sort((a, b) => b.amount - a.amount)[0]!;
  at.kind = { kind: "endpoint" };
  at.title = "An Exchange (exchange)";
  at.claim = { kind: "attribution", source: "test-wallets", confidence: "medium", as_of: null };
  at.category = "exchange";
  const address = at.address!.value;
  const label = (entity: string, category: string, pack: string, role?: string) => ({ address, label: { entity, category, pack, role, confidence: "medium" } });
  v.label_notes = {
    start: [],
    listings: listed ? [{ address, entity: "A PERSON", pack: "test-sdn", listed_from: "2020-03-02", listed_to: null }] : [],
    labels: [label("An Exchange", "exchange", "test-wallets", "deposit address of one customer at the exchange"), ...(listed ? [label("A PERSON", "sanctioned", "test-sdn")] : [])],
  } as unknown as TraceView["label_notes"];
  const t = toTrace(v);
  const lead = t.leads.find((l) => l.address === address)!;
  return { t, lead, node: t.graph.nodes.find((n) => n.address === address)! };
}

// ADR-0165: the service's label ends the trace; the panels still say the listing.
describe("a listed person's deposit address in the panels", () => {
  it("is said first in the words before tracing on past it", () => {
    const { t, lead, node } = trace(true);
    expect(nextTrace(t, node, lead)!.caution).toMatch(/^This address is on a sanctions list \(A PERSON\): check legal and reporting obligations/);
    const plain = trace(false);
    expect(nextTrace(plain.t, plain.node, plain.lead)!.caution).not.toContain("sanctions list");
  });

  it("is in the results panel's sanctions exposure", () => {
    const html = (listed: boolean) => renderToStaticMarkup(<LeadsPanel trace={trace(listed).t} selectedLead={null} onSelectLead={() => {}} />).replace(/<[^>]+>/g, " ");
    expect(html(true)).toMatch(/Sanctions exposure: the funds\s+reached\s+an address\s+on a sanctions list \(\s*A PERSON/);
    expect(html(false)).not.toContain("Sanctions exposure");
  });
});
