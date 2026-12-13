// The parts of a report a reader needs first (ADR-0047): the answer in one sentence with its
// share bars, a picture of the main route, what to ask which service for, and every transfer.
// Built only from what the trace says (`storyAnswer`, `routeTable`, the flows), in the same
// words as the Story and Route tabs; nothing here decides anything the trace does not.

import { categoryName, describeClaim, roleText } from "./meaning";
import { exactAmount } from "./export";
import { formatInt, formatShare, formatUtc } from "./format";
import { type MLead, type MRole, type Trace, isAllocated } from "./model";
import { type RouteEnd, type RouteRow, routeTable, rowWhat } from "./routeTable";
import { outcomeGroup, storyAnswer } from "./story";
import type { Block, RouteStep } from "./report";

/** Rows of a route picture; a longer route says how many more are in the transfer table. */
export const ROUTE_STEPS = 10;
/** Routes pictured: the largest lead's, and the largest service's when that is another. */
export const ROUTES = 2;
/** Transfers printed in the body; every one is in the workbook's Transfers sheet. */
export const TRANSFER_ROWS = 150;
/** Services listed for a records request. */
export const REQUEST_LEADS = 12;

/** How a role reads in a table cell. */
export function flowRoleText(role: MRole): string {
  switch (role.role) {
    case "seed":
      return "Start of the trace";
    case "swap":
      return "Swap";
    case "bridge":
      return `Cross-chain link (${role.status.replace(/_/g, " ")})`;
    default:
      return roleText(role);
  }
}

/** A step is drawn dashed when it is not wholly an on-chain fact: an inferred role (change),
 * a swap or cross-chain link, or an amount that is an allocation. */
export function stepInferred(r: RouteRow): boolean {
  return r.role.role === "change" || r.role.role === "swap" || r.role.role === "bridge" || r.basis === "allocation";
}

function byEquivDesc(a: MLead, b: MLead): number {
  return b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0;
}

/** Said under the answer's bars. */
export const ANSWER_GUIDE =
  "Shares of the traced amount. Where an end is named by a label, the label is a lead from a third-party source, not proof of ownership; each lead's basis is in the tables below.";

/** The answer first: the Story's headline sentence and a bar for each outcome. */
export function answerBlocks(t: Trace, heading: { level: 2 | 3; text: string } | null = { level: 2, text: "The answer" }, guide = true): Block[] {
  const a = storyAnswer(t);
  const rows = a.outcomes.map((o) => ({
    label: o.label,
    share: formatShare(o.equiv, a.total),
    permille: a.total > 0n ? Number((o.equiv * 1000n) / a.total) : 0,
    detail: o.names.join(", "),
  }));
  if (a.rest > 0n)
    rows.push({
      label: "Fees and small branches",
      share: formatShare(a.rest, a.total),
      permille: a.total > 0n ? Number((a.rest * 1000n) / a.total) : 0,
      detail: "not followed further",
    });
  return [
    ...(heading ? [{ kind: "heading", ...heading } as Block] : []),
    { kind: "text", style: "bold", text: a.headline },
    ...(rows.length > 0 ? [{ kind: "bars", rows } as Block] : []),
    ...(guide ? [{ kind: "text", style: "small", text: ANSWER_GUIDE } as Block] : []),
  ];
}

/** The leads whose routes are pictured: the largest, and the largest exchange or service. */
export function routeLeads(t: Trace): number[] {
  const order = t.leads.map((l, i) => ({ l, i })).sort((a, b) => byEquivDesc(a.l, b.l));
  const picked: number[] = [];
  if (order[0]) picked.push(order[0].i);
  const service = order.find((x) => {
    const g = outcomeGroup(x.l);
    return g === "exchange" || g === "service";
  });
  if (service && !picked.includes(service.i)) picked.push(service.i);
  return picked.slice(0, ROUTES);
}

function point(e: RouteEnd): RouteStep["point"] {
  return { name: e.seed ? `Start: ${e.name}` : e.name, address: e.address && e.address !== e.name ? e.address : null };
}

/** A lead's route as boxes and arrows: start, each hop, the end. Where two rows do not join
 * (the funds took more than one way), the picture shows a gap. */
export function routeSteps(t: Trace, leadIndex: number): { steps: RouteStep[]; more: number } | null {
  const table = routeTable(t, leadIndex);
  if (!table || table.rows.length === 0) return null;
  // Transfers between the same two points in the same asset are one arrow: the funds took
  // that step in several transactions (each is in the transfer table).
  const sorted = [...table.rows].sort((a, b) => a.hop - b.hop || (a.time ?? 0) - (b.time ?? 0));
  const groups = new Map<string, RouteRow[]>();
  for (const r of sorted) {
    const key = `${r.from.node}|${r.to.node}|${r.asset.symbol}|${r.asset.contract ?? ""}`;
    groups.set(key, [...(groups.get(key) ?? []), r]);
  }
  const all = [...groups.values()];
  const shown = all.slice(0, ROUTE_STEPS);
  const steps: RouteStep[] = [];
  let at: string | null = null;
  for (const rows of shown) {
    const r = rows[0]!;
    // A step that does not start where the last ended: a gap, then its own start.
    if (at !== r.from.node) steps.push({ point: point(r.from), link: null });
    const last = steps[steps.length - 1]!;
    const times = rows.flatMap((x) => (x.time !== null ? [x.time] : []));
    const whats = [...new Set(rows.map(rowWhat))];
    const txids = [...new Set(rows.map((x) => x.txid))];
    last.link = {
      amount: `${exactAmount(t, rows.reduce((s, x) => s + x.amount, 0n), r.asset)}${rows.length > 1 ? ` in ${formatInt(rows.length)} transfers` : ""}`,
      what: whats.length === 1 ? whats[0]! : whats.join("; "),
      when:
        times.length === 0
          ? "time not known"
          : Math.min(...times) === Math.max(...times)
            ? formatUtc(times[0]!)
            : `${formatUtc(Math.min(...times))} to ${formatUtc(Math.max(...times))}`,
      tx:
        txids.length === 1
          ? `transaction ${txids[0]}`
          : `transactions ${txids[0]} and ${formatInt(txids.length - 1)} more (in the transfer table)`,
      inferred: rows.some(stepInferred),
      basis: rows.some((x) => x.basis === "allocation") ? "amount allocated" : "amount on-chain",
    };
    steps.push({ point: point(r.to), link: null });
    at = r.to.node;
  }
  return { steps, more: all.slice(ROUTE_STEPS).reduce((s, g) => s + g.length, 0) };
}

/** A picture of the main route(s). */
export function routeBlocks(t: Trace): Block[] {
  const out: Block[] = [];
  for (const i of routeLeads(t)) {
    const r = routeSteps(t, i);
    const l = t.leads[i]!;
    if (!r) continue;
    if (out.length === 0) out.push({ kind: "heading", level: 2, text: "The main route" });
    out.push({
      kind: "route",
      title: `Route ${t.direction === "backward" ? "from" : "to"} the lead “${l.title}” (${formatShare(l.equiv, t.seedAmount)} of the traced amount)`,
      steps: r.steps,
      more: r.more,
    });
  }
  if (out.length > 0)
    out.push({
      kind: "text",
      style: "small",
      text: "Solid arrow: the transfer and its amount are on-chain facts. Dashed arrow: something in it is not: an inferred step (change), a swap or cross-chain link, or an amount allocated under the trace's rule. The amount is the traced amount the transfer carried.",
    });
  return out;
}

/** The transfers into a lead's address: those a records request names. */
function arrivals(t: Trace, leadIndex: number): RouteRow[] {
  const table = routeTable(t, leadIndex);
  if (!table || table.rows.length === 0) return [];
  const last = table.rows.reduce((a, b) => (b.hop > a.hop ? b : a));
  const into = table.rows.filter((r) => r.to.node === last.to.node);
  return into.sort((a, b) => (a.time ?? 0) - (b.time ?? 0));
}

/** What to ask which service for: for each exchange or service the trace reached, its address
 * and each transfer into it (transaction, time, traced amount), with the basis of the name. */
export function requestBlocks(t: Trace): Block[] {
  const leads = t.leads
    .map((l, i) => ({ l, i }))
    .filter((x) => {
      const g = outcomeGroup(x.l);
      return g === "exchange" || g === "service";
    })
    .sort((a, b) => byEquivDesc(a.l, b.l));
  const out: Block[] = [{ kind: "heading", level: 2, text: "For a records request" }];
  if (leads.length === 0) {
    out.push({ kind: "text", text: "The trace reached no exchange or other service that could be asked for records." });
    return out;
  }
  out.push({
    kind: "text",
    style: "small",
    text: `What to ask each service for: the account behind the address, and the deposits listed (transaction, time, amount). How the service is known is stated for each: a label is a third party's statement and an inferred service is a guess from behaviour, so confirm who runs it before sending a request.${t.direction === "backward" ? " In a backward trace these are the services the funds came from." : ""}`,
  });
  const rows: string[][] = [];
  for (const { l, i } of leads.slice(0, REQUEST_LEADS)) {
    const c = describeClaim(l.claim);
    const unknown = l.category === "unknown_service" || l.category === null;
    const who = `${l.title}${l.category ? `\n${categoryName(l.category)}` : ""}\n${c.kind}${unknown ? "; owner not named: identify it first" : ""}`;
    const into = arrivals(t, i);
    const basis = isAllocated(t, l) ? "allocated" : "on-chain";
    if (into.length === 0) {
      rows.push([who, l.address ?? "", l.txid ?? "", l.first_time !== null ? formatUtc(l.first_time) : "", `${exactAmount(t, l.amount, l.asset)} (${basis})`]);
      continue;
    }
    into.forEach((r, k) =>
      rows.push([
        k === 0 ? who : "",
        k === 0 ? (l.address ?? r.to.address ?? "") : "",
        r.txid,
        r.time !== null ? formatUtc(r.time) : "not known",
        `${exactAmount(t, r.amount, r.asset)} (${r.basis === "allocation" ? "allocated" : "on-chain"})`,
      ]),
    );
  }
  out.push({
    kind: "table",
    columns: [
      { title: "Service and how it is known", width: 0.24 },
      { title: "Address", width: 0.22, mono: true },
      { title: "Transaction", width: 0.24, mono: true },
      { title: "Time (UTC)", width: 0.13 },
      { title: "Traced amount", width: 0.17 },
    ],
    rows,
  });
  if (leads.length > REQUEST_LEADS)
    out.push({ kind: "text", style: "small", text: `${formatInt(leads.length - REQUEST_LEADS)} smaller services are in the leads table.` });
  return out;
}

/** Every transfer the trace followed, in hop order (the first ones on long traces). */
export function transferBlocks(t: Trace): Block[] {
  const out: Block[] = [{ kind: "heading", level: 2, text: `Transfers (${formatInt(t.flows.length)})` }];
  if (t.flows.length === 0) {
    out.push({ kind: "text", text: "No transfers." });
    return out;
  }
  const flows = [...t.flows].sort((a, b) => a.hop - b.hop).slice(0, TRANSFER_ROWS);
  out.push({
    kind: "table",
    columns: [
      { title: "Hop", width: 0.05, right: true },
      { title: "Transaction and time (UTC)", width: 0.27, mono: true },
      { title: "From", width: 0.2, mono: true },
      { title: "To", width: 0.2, mono: true },
      { title: "Traced amount", width: 0.14 },
      { title: "What", width: 0.14 },
    ],
    rows: flows.map((f) => [
      String(f.hop),
      `${f.txid}\n${f.time !== null ? formatUtc(f.time) : "time not known"}`,
      f.from ?? "",
      f.to ?? "",
      `${exactAmount(t, f.amount, f.asset)}${f.mixed_in ? " (allocated)" : ""}`,
      `${flowRoleText(f.role)}${f.peel ? "; peel step" : ""}`,
    ]),
  });
  if (t.flows.length > flows.length)
    out.push({
      kind: "text",
      style: "small",
      text: `The first ${formatInt(flows.length)} of ${formatInt(t.flows.length)} transfers, by hop. Every one is in the Excel workbook's Transfers sheet and the CSV export.`,
    });
  return out;
}
