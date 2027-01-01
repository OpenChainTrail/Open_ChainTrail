// What the app's own pages need to know of a report before one is made: its parts, and whose routes
// it pictures. Apart from `report.ts`, which writes a report and is loaded only when one is saved.

import { type MLead, type Trace, isAtStart } from "./model";
import { routeTable } from "./routeTable";
import { answerLead, leadCanBeAsked } from "./story";

/** A part of a case report that the investigator can leave out. */
export type ReportSection =
  | "limits"
  | "notes"
  | "findings"
  | "request"
  | "leads"
  | "transfers"
  | "lead_details"
  | "labels"
  | "item_notes"
  | "method"
  | "accuracy";

/** The parts, in the order the report has them, with what each holds. */
export const REPORT_SECTIONS: { id: ReportSection; name: string; what: string }[] = [
  {
    id: "limits",
    name: "Limits of this report",
    what: "What the check before the report pointed out: incomplete traces, sources that differ, findings without records",
  },
  { id: "notes", name: "Case notes", what: "Your notes on the case, word for word (left out unless ticked: whoever gets the report reads them)" },
  { id: "findings", name: "Findings", what: "Your findings, each with the records it rests on" },
  {
    id: "request",
    name: "Who to ask",
    what: "For each exchange or service a trace reached: its address and each transfer into it (transaction, time, amount), and how the service is known",
  },
  { id: "leads", name: "Every place the money went", what: "Each place a trace found, largest first: its address, amount, share, confidence and basis" },
  {
    id: "lead_details",
    name: "Why each place is taken for what it is",
    what: "Printed under each place: why it is taken for what it is, and its cautions",
  },
  { id: "transfers", name: "Transfers", what: "Every transfer each trace followed, by step, each transaction with its number (the first 150 rows of a long trace)" },
  { id: "labels", name: "Labelled addresses the trace met", what: "The labelled addresses each trace met and how sure each label is" },
  { id: "item_notes", name: "Notes on traces, addresses and transactions", what: "Your notes on each saved trace and on addresses and transactions, word for word (left out unless ticked)" },
  {
    id: "method",
    name: "Method",
    what: "The rules behind the verdicts in the report: how each decides and what it does not establish",
  },
  {
    id: "accuracy",
    name: "How accurate the method is",
    what: "How the facts are checked, and how the rules this report used did where they were tested (counts from OpenChainTrail's own measurements)",
  },
];

export const ALL_SECTIONS: ReadonlySet<ReportSection> = new Set(REPORT_SECTIONS.map((s) => s.id));

/** Left out until the person ticks them: notes written for themselves went into a report unasked. */
export const OWN_NOTES: ReadonlySet<ReportSection> = new Set<ReportSection>(["notes", "item_notes"]);

/** Left out the first time: a reader wants the answers, and who wants to check the method ticks it (ADR-0188). */
export const LEFT_OUT: ReadonlySet<ReportSection> = new Set<ReportSection>([...OWN_NOTES, "method", "accuracy", "transfers", "lead_details"]);

/** What a report on one trace prints, whose parts nobody ticks: neither every transfer nor the reasons (ADR-0191). */
export const ONE_TRACE: ReadonlySet<ReportSection> = new Set([...ALL_SECTIONS].filter((s) => s !== "transfers" && s !== "lead_details"));

/** What no choice leaves out. */
export const ALWAYS_IN_REPORT =
  "Always in the report: each trace's answer, main route, warnings and details, what a second source says, and which parts were left out.";

/** Routes pictured: the answer's own end's, and the largest service's when that is another. */
export const ROUTES = 2;

export function byEquivDesc(a: MLead, b: MLead): number {
  return b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0;
}

const largestFirst = (t: Trace) => t.leads.map((l, i) => ({ l, i })).filter((x) => !isAtStart(x.l)).sort((a, b) => byEquivDesc(a.l, b.l));

/** The lead whose route is the main one, in every report as on the screen (`answerLead`): the two reports
 * once chose for themselves, and told of two different routes for one trace. Where the answer is money still at
 * the address paid there is no way to tell: then the largest service's, else the largest end's that has one. */
export function mainRouteLead(t: Trace): number | null {
  const ends = largestFirst(t);
  const main = answerLead(t) ?? ends[0]?.i ?? null;
  const goes = (i: number) => (routeTable(t, i)?.rows.length ?? 0) > 0;
  if (main === null || goes(main)) return main;
  return (ends.find((x) => leadCanBeAsked(t, x.i) && goes(x.i)) ?? ends.find((x) => goes(x.i)))?.i ?? main;
}

/** The leads whose routes the full report pictures: the main one, and the largest exchange or service, which a
 * records request goes to. */
export function routeLeads(t: Trace): number[] {
  const main = mainRouteLead(t);
  const service = largestFirst(t).find((x) => leadCanBeAsked(t, x.i));
  return [...new Set([...(main === null ? [] : [main]), ...(service ? [service.i] : [])])].slice(0, ROUTES);
}
