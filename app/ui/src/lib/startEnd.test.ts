// A trace that ends at the very address it starts from, by labels on the addresses spent with it (ADR-0162).

import { describe, expect, it } from "vitest";
import all from "../../fixtures/btc_trace_alloutputs.json";
import type { TraceView } from "../api/types";
import { nextTrace } from "../components/DetailsPanel";
import { toRequest, fromParams } from "./btcForm";
import { rerunRoute } from "./cases";
import { type MLabelSeen, type Trace, ownLabel, toTrace } from "./model";
import { nodeForLead } from "./graph";
import { nameInTitle } from "./names";
import { lookups, nameOffer, nextSteps } from "./nextSteps";
import { traceReport, usedPacks } from "./report";
import { href, parseRoute, sameTrace } from "./route";

const t = toTrace(all as unknown as TraceView);
const i = t.leads.findIndex((l) => l.claim.kind === "inference" && l.claim.heuristic === "label.same_wallet");
const l = t.leads[i]!;
const who = nameInTitle(l.title)!;
const label = (entity: string): MLabelSeen => ({
  address: l.address!,
  entity,
  category: "exchange",
  claim: { kind: "attribution", source: "a-pack", url: null, as_of: null, confidence: "medium" } as never,
});
const own = (entity: string): Trace => ({ ...t, labelsSeen: [...t.labelsSeen.filter((x) => x.address !== l.address), label(entity)] });
const none: Trace = { ...t, labelsSeen: t.labelsSeen.filter((x) => x.address !== l.address), startLabels: [] };

/** Everything the Story, the offer under it and the report say. */
const said = (x: Trace) => [...nextSteps(x, l).steps, nameOffer(x, l)?.line ?? "", JSON.stringify(traceReport(x).blocks)].join("\n");

describe("an end whose address has a label of its own", () => {
  it("the same name: both are said, and no one is asked to look the name up", () => {
    const x = own(who.toUpperCase());
    expect(ownLabel(x, l)?.same).toBe(true);
    expect(nextSteps(x, l).steps[0]).toContain(`A label names this address ${who} itself, and how it moved the funds says the same`);
    expect(lookups(x, l, "exchange_likely")).toEqual([]);
    expect(nameOffer(x, l)).toBeNull();
    expect(said(x)).not.toMatch(/not labelled itself|No label is on this address|No label here names/);
  });

  it("the start's own label, which the trace lists beside itself, counts too", () => {
    expect(ownLabel({ ...none, startLabels: [label(who)] }, l)?.same).toBe(true);
  });

  it("another name: said as another label, never as none", () => {
    const x = own("Somebody Else");
    expect(ownLabel(x, l)).toMatchObject({ same: false, entity: "Somebody Else" });
    expect(nextSteps(x, l).steps[0]).toMatch(/^This address has another label, “Somebody Else”, but how it moved the funds ties it to an address labelled/);
    expect(nameOffer(x, l)?.line).toMatch(new RegExp(`^No label here names ${who}: a label names another address ${who}.*“Somebody Else”`));
    expect(said(x)).not.toMatch(/not labelled itself|No label is on this address/);
  });

  it("none: said so, as before", () => {
    expect(ownLabel(none, l)).toBeNull();
    expect(nextSteps(none, l).steps[0]).toMatch(/^The address is not labelled itself, but/);
    expect(nameOffer(none, l)?.line).toMatch(/^No label is on this address itself/);
  });
});

describe("going on through the service from there", () => {
  const next = nextTrace(t, nodeForLead(t, i)!, l)!;

  it("asks the engine not to end at that address again, in the link, the request and a trace run again", () => {
    expect(next.label).toBe("Trace onward through this service");
    const r = parseRoute(href(next.route));
    if (r.page !== "trace" || !r.params) throw new Error("no trace");
    expect(r.params).toMatchObject({ to: l.address, through: true, pastStart: true });
    const req = toRequest(fromParams(r.params));
    expect(req).toMatchObject({ to: l.address, past_start: true });
    const again = rerunRoute({ kind: "bitcoin" } as never, req as never);
    expect(again?.page === "trace" && again.params?.pastStart).toBe(true);
  });

  it("is another trace than the one it goes on from", () => {
    const base = { txid: l.txid!, to: l.address!, direction: "forward" as const };
    expect(sameTrace(base, { ...base, pastStart: true })).toBe(false);
  });

  it("nothing else asks for it", () => {
    const req = toRequest(fromParams({ txid: l.txid!, to: l.address!, direction: "forward", through: true }));
    expect(req).not.toHaveProperty("past_start");
  });
});

describe("the list behind a borrowed name", () => {
  it("counts as used, though the end itself has no label", () => {
    const view = structuredClone(all) as unknown as TraceView;
    expect(usedPacks(view)).not.toContain("only-behind-the-name");
    view.label_notes = {
      ...view.label_notes,
      names: [{ of: l.address!, address: "bc1qother", label: { pack: "only-behind-the-name", entity: who } }],
    } as never;
    expect(usedPacks(view)).toContain("only-behind-the-name");
  });
});
