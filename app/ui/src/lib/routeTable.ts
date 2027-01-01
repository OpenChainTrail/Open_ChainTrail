// The route to a lead as a table (ADR-0036 stage 4c): every transfer by which the traced funds
// reached it, in the order the funds moved, with how each amount is known.
//
// The rows are the lines the graph highlights for the lead (`leadPath`), one row per transfer,
// so the two views show the same thing and share their selection. Nothing is worked out here
// that the report does not say: a row's amount, time and role are the transfer's own, and
// whether an amount is an on-chain fact or an allocation is decided as everywhere else
// (`isAllocated`, `isCertain`).

import type { CrossStatus } from "./cross";
import { leadPath, nodeForLead } from "./graph";
import { CONFIDENCE_NAMES, equalSwapWords } from "./meaning";
import { traceNames } from "./names";
import { stepOf,
  type MAsset,
  type MCrossRef,
  type MEdge,
  type MNode,
  type MRole,
  type Trace,
  allocationTag,
  assetKey,
  certainPart,
  isAllocated,
  isCertain,
  seedOutputTime,
  type WeakNames,
  namedByWeak,
  weakLabelled,
  traceLabels,
} from "./model";

/** How a row's amount is known. */
export type AmountBasis =
  /** The funds were not mixed with others on the way: the amount is as on chain. */
  | "fact"
  /** Account chains: other funds reached an address on the way, but too little to replace any
   * of these: an on-chain fact under every rule. */
  | "fact_any_rule"
  /** After mixing or a swap: the share counted as traced under the trace's rule (Poison: an
   * upper bound), not the same coins. */
  | "allocation";

/** One end of a transfer: a point of the graph. */
/** How a row's amount is known, in words (the Route tab, a ride's card). */
export function basisWords(t: Trace, basis: AmountBasis): string {
  switch (basis) {
    case "fact":
      return "On-chain fact";
    case "fact_any_rule":
      return "On-chain fact whatever the rule";
    case "allocation": {
      const tag = allocationTag(t);
      return tag.charAt(0).toUpperCase() + tag.slice(1);
    }
  }
}

export interface RouteEnd {
  node: string;
  kind: MNode["kind"];
  /** The point's name on the graph (a label, a lead's title, a short id), in one line. */
  name: string;
  /** The same for a line with little room (`traceNames`): a court caption's first words, and
   * the short address where another point of the trace has the same name. */
  line: string;
  /** An address of the trace's chain, when the point is one. */
  address: string | null;
  /** Where the trace starts. */
  seed: boolean;
  /** Named by a label of low confidence (ADR-0083): lines say so, never the name alone. */
  weak?: boolean;
}

export interface RouteRow {
  /** The graph line this row is (the two views share their selection by it). */
  edge: string;
  hop: number;
  /** Its place on this route, 1 at the start of the trace (traced back: at the payment asked about): rows side by side share one, and none is
   * left out, as the Story counts them. Traced back, one can be left out (`skipped`). */
  step: number;
  /** When the transfer was made; for a cross-chain link, when the other chain shows the
   * arrival (null: not known, or not arrived). */
  time: number | null;
  /** The transaction of the trace's chain (a cross-chain link: the transfer into the bridge). */
  txid: string;
  from: RouteEnd;
  to: RouteEnd;
  asset: MAsset;
  /** The traced amount the transfer carried, in its own asset. */
  amount: bigint;
  /** The whole transfer as an explorer shows it (Bitcoin: the output it paid); null where the
   * trace did not record it. More than `amount` where only a part of it is traced. */
  whole: bigint | null;
  /** How much of the traced amount it stands for. */
  equiv: bigint;
  role: MRole;
  peel: boolean;
  basis: AmountBasis;
  /** An allocation: the part that is traced funds whatever the rule, when there is one. */
  certain: bigint | null;
  /** Where the funds on this transfer were first mixed with others (or swapped). */
  mixedIn: string | null;
  /** Seconds from when traced funds last reached the sender on this route to this transfer
   * (a cross-chain link: from the transfer into the bridge to the arrival); null: not known. */
  held: number | null;
  /** A cross-chain link: the transfer into the bridge it stands for, and how far it is known. */
  cross: (MCrossRef & { status: CrossStatus }) | null;
}

export interface RouteTable {
  lead: number;
  rows: RouteRow[];
  /** Steps the trace counted on the way that are no row here, by their numbers: rows are numbered
   * as in the workbook and the reports, so a number left out has to be said. */
  skipped: number[];
  /** The first row whose amount is an allocation; null when every amount is an on-chain fact. */
  allocatedFrom: number | null;
  /** Rows share a hop: the funds reached the lead by more than one route, or split on the way. */
  branches: boolean;
  /** When the trace's own start happened, if the report says. */
  startTime: number | null;
  /** Seconds from the first dated row to the last; null when fewer than two are dated. */
  span: number | null;
}

const DAY = 86_400;
/** Funds that sat at least this long before moving on are pointed out. */
export const LONG_GAP_DAYS = 30;
export const LONG_GAP = LONG_GAP_DAYS * DAY;

/** A length of time in plain words. */
export function days(seconds: number): string {
  const d = Math.round(seconds / DAY);
  return d < 1 ? "less than a day" : d === 1 ? "1 day" : d < 60 ? `${d} days` : `${Math.round(d / 30.4)} months`;
}

/** A length of time in plain words, from minutes to months. */
export function duration(seconds: number): string {
  if (seconds < 60) return "under a minute";
  const m = Math.round(seconds / 60);
  if (m < 60) return m === 1 ? "1 minute" : `${m} minutes`;
  const h = Math.round(seconds / 3600);
  if (h < 24) return h === 1 ? "1 hour" : `${h} hours`;
  return days(seconds);
}

/** Bitcoin lines do not carry where their funds were mixed; the report's flows do. */
function mixedIn(t: Trace, e: MEdge, to: MNode | undefined): string | null {
  if (t.chain !== "bitcoin") return e.mixed_in;
  const address = to?.address ?? null;
  return t.flows.find((f) => f.txid === e.txid && f.to === address && !!f.mixed_in)?.mixed_in ?? null;
}

/** The whole on-chain amount of the transfers a graph line stands for: its own flows', each
 * transfer once; null where they cannot be told apart or were not recorded. */
function wholeOf(t: Trace, e: MEdge, from: MNode | undefined, to: MNode | undefined): bigint | null {
  if (e.role.role === "seed") return t.starts.find((s) => s.txid === e.txid && s.address === (e.to ?? to?.address))?.amount ?? null;
  const bitcoin = t.chain === "bitcoin";
  const [a, b] = bitcoin ? [from?.address ?? null, to?.address ?? null] : [e.from ?? null, e.to ?? null];
  const same = t.flows.filter((f) => f.txid === e.txid && f.to === b && (f.from === a || (bitcoin && a === null)) && assetKey(f.asset) === assetKey(e.asset));
  // One line can stand for several flows; where the line is one of several, its own by amount.
  const sum = same.reduce((x, f) => x + f.amount, 0n);
  const own = sum === e.amount ? same : same.filter((f) => f.amount === e.amount);
  if (own.length === 0 || (sum !== e.amount && own.length > 1)) return null;
  if (own.some((f) => f.transfer === null)) return null;
  const whole = new Map<string, bigint>();
  for (const f of own) {
    // Bitcoin: several coins spent into one output are one output. Accounts: two transfers of
    // one amount between the same two addresses cannot be told from one listed twice.
    const key = bitcoin ? (f.to_coin ?? "") : String(f.transfer);
    if (!bitcoin && whole.has(key)) return null;
    whole.set(key, f.transfer!);
  }
  return [...whole.values()].reduce((x, v) => x + v, 0n);
}

function end(n: MNode | undefined, id: string, names: Map<string, string>, weak: WeakNames): RouteEnd {
  const name = (n?.label ?? id).replace(/\n/g, " ");
  return {
    node: id,
    kind: n?.kind ?? "address",
    name,
    line: names.get(id) ?? name,
    address: n?.address ?? null,
    seed: n?.seed ?? false,
    ...(n && namedByWeak(weak, n) ? { weak: true } : {}),
  };
}

/** The route to a lead, row by row; null when the lead is not in the trace. */
export function routeTable(t: Trace, leadIndex: number): RouteTable | null {
  const lead = t.leads[leadIndex];
  const at = nodeForLead(t, leadIndex);
  if (!lead || !at) return null;
  const forward = t.direction === "forward";
  const path = leadPath(t, leadIndex);
  const byId = new Map(t.graph.nodes.map((n) => [n.id, n]));
  const names = traceNames(t);
  const weak = weakLabelled(t);
  const edges = t.graph.edges.filter(
    (e) =>
      path.edges.has(e.id) ||
      // The lead's own transfer when it stays at the address (change back to the sender): the
      // graph draws it as a loop, which no route passes through.
      (e.source === e.target && e.target === at.id && e.txid === lead.txid),
  );
  // In the order the funds moved: away from the start when traced forward, towards it when
  // traced back (the sources first); then by time.
  const order = forward ? 1 : -1;
  // A swap's two sides are one transaction at one time: the payment into it is told before what
  // it paid out, whichever way the trace ran (the Story told the payout first).
  const swapSide = (e: MEdge) => (byId.get(e.target)?.kind === "swap" ? 0 : byId.get(e.source)?.kind === "swap" ? 2 : 1);
  edges.sort(
    (a, b) =>
      (a.hop - b.hop) * order ||
      (a.time ?? Number.MAX_SAFE_INTEGER) - (b.time ?? Number.MAX_SAFE_INTEGER) ||
      swapSide(a) - swapSide(b) ||
      (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
  );
  const startTime = lead.path[0] ? (seedOutputTime(t, lead.path[0])?.time ?? null) : null;

  const rows: RouteRow[] = edges.map((e) => {
    const from = byId.get(e.source);
    const to = byId.get(e.target);
    if (e.cross) {
      // The traced part of the transfer into the bridge: known as the lead's amount is.
      const basis: AmountBasis = isAllocated(t, lead) ? "allocation" : lead.mixed_in && isCertain(lead) ? "fact_any_rule" : "fact";
      const deposit = t.flows.find((f) => f.txid === e.txid && f.to === lead.address && f.time !== null)?.time ?? null;
      return {
        edge: e.id,
        hop: e.hop,
        step: 0,
        time: e.time,
        txid: e.txid,
        from: end(from, e.source, names, weak),
        to: end(to, e.target, names, weak),
        asset: e.asset,
        amount: e.amount,
        // The bridge's own record states the deposit (`bridgeExits`).
        whole: null,
        equiv: e.equiv,
        role: e.role,
        peel: false,
        basis,
        certain: null,
        mixedIn: lead.mixed_in,
        held: e.time !== null && deposit !== null && e.time >= deposit ? e.time - deposit : null,
        cross: { ...e.cross, status: e.role.role === "bridge" ? e.role.status : "not_known" },
      };
    }
    const mixed = mixedIn(t, e, to);
    const part = { mixed_in: mixed, asset: e.asset, amount: e.amount, certain: e.certain, carried: e.carried };
    const basis: AmountBasis = isAllocated(t, part) ? "allocation" : t.chain !== "bitcoin" && mixed && isCertain(part) ? "fact_any_rule" : "fact";
    return {
      edge: e.id,
      hop: e.hop,
        step: 0,
      time: e.time,
      txid: e.txid,
      from: end(from, e.source, names, weak),
      to: end(to, e.target, names, weak),
      asset: e.asset,
      amount: e.amount,
      whole: wholeOf(t, e, from, to),
      equiv: e.equiv,
      role: e.role,
      peel: e.peel,
      basis,
      certain: basis === "allocation" ? certainPart(part) : null,
      mixedIn: mixed,
      held: null,
      cross: null,
    };
  });

  // How long the funds sat at each sender: from the latest earlier arrival there on this
  // route (the start of the trace for its first address).
  for (const r of rows) {
    if (r.cross || r.time === null) continue;
    let arrived: number | null = r.from.seed && forward ? startTime : null;
    for (const x of rows) {
      if (x === r || x.cross || x.time === null || x.to.node !== r.from.node || x.from.node === x.to.node) continue;
      if (x.time <= r.time && (arrived === null || x.time > arrived)) arrived = x.time;
    }
    r.held = arrived !== null && arrived <= r.time ? r.time - arrived : null;
  }

  const allocatedFrom = rows.findIndex((r) => r.basis === "allocation");
  const times = rows.filter((r) => r.time !== null).map((r) => r.time!);
  const hops = new Set(rows.map((r) => r.hop));
  const inOrder = [...hops].sort((a, b) => a - b);
  // Traced back, the trace's own number: the one the reports' list of transfers has beside it.
  for (const r of rows) r.step = forward ? inOrder.indexOf(r.hop) + 1 : stepOf(t, r.hop);
  // Such as a wallet moving its own coins between two of these transfers.
  const skipped: number[] = [];
  for (let n = 1; n < Math.max(0, ...hops); n += 1) if (!hops.has(n)) skipped.push(stepOf(t, n));
  return {
    lead: leadIndex,
    skipped,
    rows,
    allocatedFrom: allocatedFrom >= 0 ? allocatedFrom : null,
    branches: hops.size < rows.length,
    startTime,
    span: times.length >= 2 ? Math.max(...times) - Math.min(...times) : null,
  };
}

/** Everything the graph has to draw for every row of a lead's route table to be a line on it:
 * the lead's whole path and the rows' own lines. */
export function routeLines(t: Trace, leadIndex: number): { nodes: Set<string>; edges: Set<string> } {
  const path = leadPath(t, leadIndex);
  const rows = routeTable(t, leadIndex)?.rows ?? [];
  return { nodes: path.nodes, edges: new Set([...path.edges, ...rows.map((r) => r.edge)]) };
}

/** "Steps 2 and 3 are": the numbers left out, as a sentence starts. */
export function skippedList(skipped: readonly number[], unit: "Hop" | "Step" = "Step"): string {
  const one = skipped.length === 1;
  // Three or more in a row as "4 to 9".
  const runs: number[][] = [];
  for (const n of skipped) {
    const last = runs[runs.length - 1];
    if (last && last[last.length - 1] === n - 1) last.push(n);
    else runs.push([n]);
  }
  const parts = runs.flatMap((r) => (r.length > 2 ? [`${r[0]} to ${r[r.length - 1]}`] : r.map(String)));
  const list = parts.length === 1 ? parts[0] : `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}`;
  return `${unit}${one ? "" : "s"} ${list} ${one ? "is" : "are"}`;
}

/** Why the rows' numbers skip some: said wherever they do. */
export function skippedText(skipped: readonly number[], unit: "Hop" | "Step" = "Hop"): string {
  return `${skippedList(skipped, unit)} not in this table: the trace counted ${skipped.length === 1 ? "a move" : "moves"} there such as an address paying itself, named in the lead's path.`;
}

/** What a row is, in a few words. */
export function rowWhat(r: RouteRow): string {
  switch (r.role.role) {
    case "bridge":
      return "Cross-chain link";
    case "seed":
      return "The payment traced back";
    case "swap":
      return `${r.to.kind === "swap" ? "Given in a swap" : "Received from a swap"}${r.role.equal ? ` (${equalSwapWords(r.role.equal)})` : ""}`;
    case "change":
      return r.role.split
        ? `Change back to the sender, or one share of ${/^8/.test(String(r.role.split[0])) ? "an" : "a"} ${r.role.split[0]}/${r.role.split[1]} split (inferred, ${CONFIDENCE_NAMES[r.role.confidence].toLowerCase()} confidence)`
        : `Likely change back to the sender (inferred, ${CONFIDENCE_NAMES[r.role.confidence].toLowerCase()} confidence)`;
    case "source":
      return "Source of the funds";
    case "payment":
      return r.peel ? "Payment (a peel step)" : "Payment";
  }
}

/** The transaction to quote for a lead, the same in every report and file: the first payment into the
 * service (backward: out of it), with its time. `identifiedBy`: the later transaction that showed the address
 * is a service, where that is another one (a sweep: asked about it, an exchange finds its own transfer).
 * A lead that is no service's keeps its own transaction. */
export function leadPayment(t: Trace, leadIndex: number): { txid: string | null; time: number | null; identifiedBy: string | null } {
  const l = t.leads[leadIndex]!;
  const own = { txid: l.txid ?? null, time: l.first_time, identifiedBy: null };
  if (l.kind.kind !== "endpoint") return own;
  const into = serviceTransfers(t, leadIndex)[0];
  if (!into) return own;
  return { txid: into.txid, time: into.time, identifiedBy: l.txid && l.txid !== into.txid && !serviceTransfers(t, leadIndex).some((r) => r.txid === l.txid) ? l.txid : null };
}

/** The transfers a service can look up for a lead's end: in a forward trace each transfer into
 * the end's address (the deposits), in a backward trace each transfer out of it (the payouts that
 * started the funds' way to the seed). Never the lead's own transaction id: on Bitcoin that names
 * the coin, which in a backward trace is the transfer that funded the service's wallet, before
 * any of it went to the seed. Oldest first; empty when the lead has no route. */
export function serviceTransfers(t: Trace, leadIndex: number): RouteRow[] {
  const table = routeTable(t, leadIndex);
  const lead = t.leads[leadIndex];
  if (!table || !lead || table.rows.length === 0) return [];
  const backward = t.direction === "backward";
  const addr = lead.address;
  let rows = addr
    ? table.rows.filter((r) =>
        backward ? r.from.address === addr && r.to.address !== addr : r.to.address === addr && r.from.address !== addr,
      )
    : [];
  if (rows.length === 0) {
    // No address to match: the transfers at the end of the route, at the deepest hop.
    const deepest = table.rows.reduce((a, b) => (b.hop > a.hop ? b : a));
    rows = backward
      ? table.rows.filter((r) => r.from.node === deepest.from.node)
      : table.rows.filter((r) => r.to.node === deepest.to.node);
  }
  // A transfer with no time (not yet confirmed) is the newest: last.
  return [...rows].sort((a, b) => (a.time === null ? (b.time === null ? 0 : 1) : b.time === null ? -1 : a.time - b.time));
}

/** The address a service's wallet was paid from, one step before a forward lead's end, with the
 * transfers into that address. A service finds an account by the address its customer paid (the
 * deposit address); where it gathers deposits into a wallet of its own, the labelled end is that
 * wallet and the deposit address is this one. A fact of the route, said as "paid from": whether
 * it is a deposit address the trace does not know. Null backward, where the end was paid from
 * more than one address, where the route shows no transfer into that address, and where the
 * trace itself takes that address for the sender's own (who paid, or where change went back to):
 * a private wallet is no address to ask a service about. */
export interface PaidFrom {
  address: string;
  /** The transfers into `address` on the lead's route, oldest first. */
  into: RouteRow[];
}

/** Whether the trace takes an address for the payment's sender: it paid, or a transfer into it is
 * marked as likely change. */
function sendersOwn(t: Trace, address: string): boolean {
  return (
    t.starts.some((s) => s.from === address || !!s.payers?.addresses.includes(address)) ||
    t.graph.edges.some((e) => e.role.role === "change" && t.graph.nodes.some((n) => n.id === e.target && n.address === address))
  );
}

export function paidFrom(t: Trace, leadIndex: number): PaidFrom | null {
  if (t.direction !== "forward") return null;
  const lead = t.leads[leadIndex];
  const table = routeTable(t, leadIndex);
  if (!lead?.address || !table) return null;
  const last = table.rows.filter((r) => r.to.address === lead.address && r.from.address !== lead.address);
  const from = [...new Set(last.map((r) => r.from.address))];
  const address = from.length === 1 ? from[0] : null;
  // An address with a label of its own is no customer's deposit address.
  if (!address || sendersOwn(t, address) || traceLabels(t).some((l) => l.address === address)) return null;
  const into = table.rows
    .filter((r) => r.to.address === address && r.from.address !== address)
    .sort((a, b) => (a.time === null ? (b.time === null ? 0 : 1) : b.time === null ? -1 : a.time - b.time));
  return into.length > 0 ? { address, into } : null;
}
