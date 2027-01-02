// The parts of a report a reader needs first (ADR-0047): the answer in one sentence with its
// share bars, a picture of the main route, what to ask which service for, and every transfer.
// Built only from what the trace says (`storyAnswer`, `routeTable`, the flows), in the same
// words as the Story and Route tabs; nothing here decides anything the trace does not.

import { lateCell } from "./late";
import { payoutChainNotes } from "./payoutChain";
import { linkedNotes, linksText } from "./links";
import { nameQualityNote, namedByCell } from "./namedBy";
import { CRIME_CATEGORIES, categoryName, categoryStyle, CONFIDENCE_NAMES, describeClaim, roleText } from "./meaning";
import { leadCategory } from "./leadNames";
import { exactAmount } from "./export";
import { formatInt, formatShare, formatUnitsShort, formatUtc, formatUtcDate } from "./format";
import { stepOf, type MAsset, type MFlow, type MLead, type MRole, type Trace, assetKey, changeAlsoEnd, isAllocated, isAtStart, severalStarts, traceHops } from "./model";
import { busyFirst, busyHeadline, busyStartNote, busyStoppedText, stoppedAtStart } from "./busyStart";
import { feePayerAt, feePayerNotes } from "./feePayer";
import { paysIntoAt, paysIntoNotes } from "./paysInto";
import { byEquivDesc, routeLeads } from "./reportSections";
import { wholeLine } from "./reportPayment";
import { type RouteEnd, type RouteRow, paidFrom, routeTable, rowWhat, serviceTransfers } from "./routeTable";
import { type Outcome, answerDocumentNote, beyondBar, outcomeGroup, unnamedService, leadCanBeAsked, limitSaid, routeWays, storyAnswer, wayLabel, wayTransfers } from "./story";
import { moneyAnswer } from "./storyMoney";
import { heldAfterSwap, swapAt, swapNotes } from "./swaps";
import { PAID_FROM_NOTE } from "./reportEntries";
import type { PastService } from "./nextSteps";
import type { Block, RouteStep, ScenePicture } from "./report";
import { CHAIN_NAMES } from "./assets";
import { graphCaption, graphPicture } from "./reportGraph";
import { listedCustomerText, listingNotes, listingSentence } from "./labelNotes";
import { BAR_COLOURS, type BarTone, INK, TRAIL } from "./reportStyle";

/** Steps of a route picture in the full report; a longer path keeps its first and last steps
 * and says how many are between. */
export const ROUTE_STEPS = 24;
/** Transfers printed in the body; every one is in the workbook's Transfers sheet. */
export const TRANSFER_ROWS = 150;
/** From more transfers than this on, those of one kind between the same two addresses are one row. */
export const TRANSFERS_ONE_BY_ONE = 60;
/** Services listed for a records request. */
export const REQUEST_LEADS = 12;
/** A service that got less than one part in this many of the traced amount is left to the leads table,
 * where a larger one is listed. */
export const REQUEST_LEAST = 10_000n;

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

/** Said under the answer's bars. */
export const ANSWER_GUIDE =
  "Shares of the traced amount. A label is a lead, not proof of ownership; each lead's basis is in the tables below.";

/** Under this share (in thousandths) an outcome is a trifle beside the others. */
const TRIFLE = 10;

/** The blocks of a PDF with a trifling outcome said on one line: a second line of its words pushed that
 * row over the page alone. */
export function trifleRows(blocks: Block[]): Block[] {
  return blocks.map((b) => (b.kind === "bars" ? { ...b, rows: b.rows.map((r) => (r.permille < TRIFLE ? { ...r, label: r.label.replace(" (an exchange or similar)", "") } : r)) } : b));
}

/** The answer first: the Story's headline sentence and a bar for each outcome. `reportFirst`: at a busy
 * address paid, its box opens with what to report. */
export function answerBlocks(t: Trace, heading: { level: 2 | 3; text: string } | null = { level: 2, text: "The answer" }, guide: boolean | string = true, past: PastService = null, reportFirst = true): Block[] {
  const a = storyAnswer(t);
  // In money wherever the trace starts from one whole payment, as the Story is; never "your", also
  // where the person said it is theirs: whoever gets the report did not make the payment.
  const money = moneyAnswer(t, a, { past, own: false });
  // Nothing was followed past a busy address paid: one sentence says what to report and why, as the
  // Story does, in place of "not followed" said by a headline, a bar and a guide.
  const busy = busyStartNote(t);
  // The listing opens the answer (ADR-0165).
  const listed = listedCustomerText(t);
  const first: Block[] = listed ? [{ kind: "text", text: listed, style: "warn" }] : [];
  if (busy && past === null && stoppedAtStart(t, busy))
    return [
      ...(heading ? [{ kind: "heading", ...heading } as Block] : []),
      ...first,
      { kind: "callout", tone: "info", text: `${busyHeadline(busy, false)} ${busyStoppedText(t, false)}` },
    ];
  const sameDocument = answerDocumentNote(t, a);
  const grouped = past === null || past === "chain" ? nameQualityNote(t) : null;
  const linked = past === null || past === "chain" ? linkedNotes(t) : [];
  const rows = a.outcomes.map((o) => ({
    label: o.label,
    share: formatShare(o.equiv, a.total),
    permille: a.total > 0n ? Number((o.equiv * 1000n) / a.total) : 0,
    detail: o.named ? `${categoryName(o.named.category)} (a label, not a finding)` : outcomeNames(o),
    tone: outcomeTone(o),
  }));
  if (a.rest > 0n)
    rows.push({
      label: "Fees and amounts too small to follow",
      share: formatShare(a.rest, a.total),
      permille: a.total > 0n ? Number((a.rest * 1000n) / a.total) : 0,
      detail: "",
      tone: "rest",
    });
  return [
    ...(heading ? [{ kind: "heading", ...heading } as Block] : []),
    ...first,
    { kind: "callout", tone: "info", text: `${busy && past === null && reportFirst ? `${busyFirst(busy, false)} ` : ""}${money ? [money.headline, a.outcomes[0]?.group === "open" ? limitSaid(t) : null].filter((x) => x !== null).join(" ") : a.headline}` },
    ...(rows.length > 0 ? [{ kind: "bars", rows } as Block] : []),
    ...(grouped ? [{ kind: "text", style: "small", text: grouped.replace(/: such a group can .*$/, ".") } as Block] : []),
    ...linked.map((x) => ({ kind: "text", style: "small", text: linksText([x]) }) as Block),
    ...(sameDocument ? [{ kind: "text", style: "small", text: sameDocument } as Block] : []),
    ...(guide ? [{ kind: "text", style: "small", text: guide === true ? ANSWER_GUIDE : guide } as Block] : []),
  ];
}

/** The listing dates of the trace's sanctions labels beside the traced transfers' dates there:
 * a statement about two dates, never a legal finding. */
export function listingBlocks(t: Trace): Block[] {
  const notes = listingNotes(t);
  if (notes.length === 0) return [];
  return [
    { kind: "heading", level: 2, text: "Sanctions lists: the dates" },
    ...notes.map((n): Block => ({ kind: "text", text: listingSentence(n) })),
    { kind: "text", style: "small", text: "Comparing the two dates is not a legal finding." },
  ];
}

/** An outcome's bar colour: its group's; a labelled stop the headline leads with (ADR-0068)
 * takes its label's kind, in the colours the bars already use, and its words say it is a label. */
export function outcomeTone(o: Outcome): BarTone {
  return o.named ? labelTone(o.named.category) : o.group;
}

function labelTone(c: MLead["category"]): BarTone {
  if (c === "exchange") return "exchange";
  if (c === "mixer") return "mixer";
  if (c === "sanctioned" || (c && CRIME_CATEGORIES.has(c))) return "flagged";
  // A label that names no kind of service (a person, an address in a forfeiture case) has its
  // own colour: the service colour beside "not followed" read as one grey.
  if (c && categoryStyle(c) === null) return "label";
  return "service";
}

/** A trace that followed no transfer, in plain words (never "0 transfers, up to 0 steps"): why the
 * leads say it stayed at its start. */
export function nothingFollowed(t: Trace): { short: string; long: string } {
  const kinds = t.leads.map((l) => l.kind.kind);
  const paid = t.direction === "forward" ? "the address paid" : "the payment itself";
  if (kinds.length > 0 && kinds.every((k) => k === "at_rest"))
    return { short: "Not moved", long: `The money was still at ${paid} when the trace ran: there was no transfer to follow.` };
  if (kinds.length > 0 && kinds.every((k) => k !== "unexplored" && k !== "at_rest"))
    return { short: "Ends at once", long: `The trace ends at ${paid}: no further transfer was followed.` };
  return { short: "Not past the start", long: `The trace did not get past ${paid}: no transfer after it was followed.` };
}

/** An outcome's ends in a line: under "Reached exchanges" the names alone, since what each is stands in
 * the outcome's own words. */
function outcomeNames(o: Outcome): string {
  // Not the bar's own words a second time: a line of each was "Busy wallet, owner unknown" twice.
  // Five of one pattern that differ in a number alone are one.
  const pattern = (n: string) => n.replace(/\d[\d,]*/g, "many");
  const seen = new Map<string, number>();
  for (const n of o.names) seen.set(pattern(n), (seen.get(pattern(n)) ?? 0) + 1);
  const names = o.group === "exchange" ? o.names : [...new Set(o.names.map((n) => (seen.get(pattern(n))! > 1 ? pattern(n) : n)))];
  // What a service nobody names was told by is not what a reader asks of it.
  if (/unknown services/.test(o.label)) return "Likely, not confirmed";
  return names.flatMap((n) => (o.group === "exchange" ? n.replace(/ \(exchange\)(: deposit address)?$/, "") : [beyondBar(o.group, n) ?? []].flat().map(reportName))).join(", ");
}

/** An end's title as a report prints it: what it is, without the pattern it was told by (its place says that). */
export const reportName = (title: string): string => title.replace(/^(Likely|Possibly|Possible) service: .*$/, (_, how: string) => `${how} service, name unknown`).replace(/^(.+\)): (?!deposit address).*$/, "$1");

/** The key figures at the top of a trace (ADR-0058): the traced amount, the largest outcome,
 * how much the trace followed, and whether its facts were checked (`facts`, from the report).
 * Each repeats what a part below says in full; none is a new statement. `amount`: false where the
 * payment stands right above with the same amount, which makes room for the answer on page one. */
export function statBlocks(t: Trace, facts: { value: string; detail: string; accent: string } | null, amount = true): Block[] {
  const a = storyAnswer(t);
  const top = [...a.outcomes].sort((x, y) => (y.equiv > x.equiv ? 1 : y.equiv < x.equiv ? -1 : 0))[0];
  const times = t.flows.flatMap((f) => (f.time !== null ? [f.time] : []));
  // Counted as a lead's hops are (before: the cover said "up to 1 hop" of a lead its details
  // said was 2 hops away, the second the sweep that showed it is a service).
  const hops = traceHops(t);
  const span =
    times.length === 0
      ? ""
      : formatUtcDate(Math.min(...times)) === formatUtcDate(Math.max(...times))
        ? `, on ${formatUtcDate(times[0]!)}`
        : `, ${formatUtcDate(Math.min(...times))} to ${formatUtcDate(Math.max(...times))}`;
  return [
    {
      kind: "stats",
      items: [
        ...(amount ? [{
          label: "Traced amount",
          value: exactAmount(t, t.seedAmount),
          detail: `${severalStarts(t) ? `${formatInt(t.starts.length)} payments, ` : ""}${t.direction === "forward" ? (severalStarts(t) ? "followed forward" : "Followed forward") : severalStarts(t) ? "followed backward" : "Followed backward"} on ${CHAIN_NAMES[t.chain]}`,
          accent: INK,
        }] : []),
        ...(a.way
          ? [{ label: wayLabel(a.way), value: formatShare(a.way.equiv, a.total), detail: "A label, not a finding; the answer says where the trace stopped", accent: BAR_COLOURS[labelTone(a.way.category)], list: true }]
          : top
          ? [{ label: top.label, value: formatShare(top.equiv, a.total), detail: outcomeNames(top), accent: BAR_COLOURS[outcomeTone(top)], list: true }]
          : []),
        {
          label: "Followed",
          value: t.flows.length === 0 ? nothingFollowed(t).short : `${formatInt(t.flows.length)} transfer${t.flows.length === 1 ? "" : "s"}`,
          detail: t.flows.length === 0 ? nothingFollowed(t).long : `Up to ${formatInt(hops)} step${hops === 1 ? "" : "s"}, the payment included${span}`,
          accent: TRAIL,
        },
        ...(facts ? [{ label: "Facts", ...facts }] : []),
      ],
    },
  ];
}

/** The pictures of the whole trace (ADR-0058): its graph, drawn as on the Graph tab, and the
 * 3D scene where this computer could draw one. `table`: the report has its transfers part. */
export function graphBlocks(t: Trace, scene: ScenePicture | null, narrow = false): Block[] {
  const picture = graphPicture(t, narrow);
  const out: Block[] = [];
  if (picture) {
    out.push({ kind: "graph", title: "The flow of funds", picture, caption: graphCaption(picture) });
  }
  if (scene)
    out.push({
      kind: "image",
      title: "The trace in 3D",
      ...scene,
      caption: [
        "The app's 3D view of the same trace at the moment the report was made: the start at the centre, each ring one step further from it. A picture only: neither a position nor a colour states anything the graph and the tables do not.",
      ],
    });
  return out;
}

/** The transactions of the routes the reports picture ([`routeLeads`]), the start's first: what
 * the evidence bundle's "answers as received" are for (ADR-0072). Lowercase, without `0x`. */
export function mainRouteTxids(t: Trace): string[] {
  const out = new Set<string>();
  const add = (id: string | null | undefined) => {
    const hex = id?.trim().replace(/^0x/i, "").toLowerCase();
    if (hex && /^[0-9a-f]{64}$/.test(hex)) out.add(hex);
  };
  add(/(?:0x)?([0-9a-fA-F]{64})/.exec(t.seed)?.[1]);
  for (const i of routeLeads(t)) {
    for (const r of routeTable(t, i)?.rows ?? []) add(r.txid);
    add(t.leads[i]?.txid);
  }
  return [...out];
}

function point(e: RouteEnd): RouteStep["point"] {
  // A name from a label of low confidence says so, as every list on screen does (ADR-0083).
  const name = e.weak ? `${e.name} (Low)` : e.name;
  return { name: e.seed ? `Start: ${name}` : name, address: e.address && e.address !== e.name ? e.address : null };
}

/** The main way's steps in the order the funds took them: transfers between the same two
 * points are one step (the funds took it in several transactions). A way is a run of points
 * (`routeWays`); it may pass a point twice (out to a swap and back), so the walk takes, at each
 * point, the step made first. A transfer that stays at a point is no step of it. */
function waySteps(main: RouteRow[]): RouteRow[][] {
  const groups = new Map<string, RouteRow[]>();
  for (const r of main) {
    if (r.from.node === r.to.node) continue;
    const key = `${r.from.node}|${r.to.node}`;
    groups.set(key, [...(groups.get(key) ?? []), r]);
  }
  // In the order their first transfer was made (the way's own order).
  const left = [...groups.values()];
  const into = new Set(left.map((g) => g[0]!.to.node));
  // From the point nothing of the way pays: its start.
  let at: string | undefined = (left.find((g) => !into.has(g[0]!.from.node)) ?? left[0])?.[0]!.from.node;
  const out: RouteRow[][] = [];
  while (left.length > 0) {
    const k = left.findIndex((g) => g[0]!.from.node === at);
    if (k < 0) break;
    const [g] = left.splice(k, 1);
    out.push(g!);
    at = g![0]!.to.node;
  }
  // Nothing is dropped: a step the walk did not reach follows, after a gap.
  return [...out, ...left];
}

/** The traced amount a step carried, per asset where it carried more than one. */
function stepAmount(t: Trace, rows: RouteRow[]): string {
  const sums = new Map<string, { asset: RouteRow["asset"]; amount: bigint }>();
  for (const r of rows) {
    const key = `${r.asset.symbol}|${r.asset.contract ?? ""}`;
    const s = sums.get(key) ?? sums.set(key, { asset: r.asset, amount: 0n }).get(key)!;
    s.amount += r.amount;
  }
  return [...sums.values()].map((x) => exactAmount(t, x.amount, x.asset)).join(" and ");
}

/** What a route picture leaves out, and where it is: the short report carries no transfer
 * table and names the Excel report; that one names its table, or the files that hold
 * every transfer when the table prints only the first ones. */
function elsewhere(t: Trace, short: boolean, printed = true): string {
  if (short) return "in the Excel report";
  return printed && t.flows.length <= TRANSFER_ROWS ? "in the transfer table" : "in the Excel workbook's Transfers sheet and the CSV export";
}

/** A lead's route as boxes and arrows: the largest single way the funds took to the lead
 * (`routeWays`, as the Story tells it), from its start to its end, in order. A way longer than
 * `max` steps keeps its first and last steps and says how many are between; the other ways
 * are said in one line (`notes`). `short`: for the short report, which holds no transfer table; `printed`: the full report has its own. */
export function routeSteps(t: Trace, leadIndex: number, max = ROUTE_STEPS, short = false, printed = true): { steps: RouteStep[]; notes: string[]; counted: string } | null {
  const table = routeTable(t, leadIndex);
  if (!table || table.rows.length === 0) return null;
  const [main = [], ...rest] = routeWays(table.rows);
  const all = waySteps(main);
  if (all.length === 0) return null;
  const where = elsewhere(t, short, printed);
  // The last step matters most: a route cut to one step keeps that one, with the start before it.
  const head = all.length > max ? Math.floor(max / 2) : all.length;
  const tail = all.length > max ? max - head : 0;
  const shown = [...all.slice(0, head), ...all.slice(all.length - tail)];
  // Counted in transfers: "step" is the trace's own count, on the Route tab and in the tables.
  const between = betweenText(all.slice(head, all.length - tail).reduce((n, r) => n + r.length, 0), where, changesText(all, (k) => k >= head && k < all.length - tail), inferredText(all, (k) => k >= head && k < all.length - tail));
  const steps: RouteStep[] = [];
  let at: string | null = null;
  if (head === 0) steps.push({ point: point(all[0]![0]!.from), link: null });
  shown.forEach((rows, k) => {
    const r = rows[0]!;
    // A step that does not start where the last ended: the steps left out are between.
    if (at !== r.from.node) {
      if (k === head && steps.length > 0) steps[steps.length - 1]!.gap = between;
      steps.push({ point: point(r.from), link: null });
    }
    const last = steps[steps.length - 1]!;
    const times = rows.flatMap((x) => (x.time !== null ? [x.time] : []));
    const whats = [...new Set(rows.map(rowWhat))];
    const txids = [...new Set(rows.map((x) => x.txid))];
    last.link = {
      n: k < head ? k + 1 : all.length - shown.length + k + 1,
      amount: `${stepAmount(t, rows)}${rows.length > 1 ? ` in ${formatInt(rows.length)} transfers` : ""}`,
      asset: r.asset,
      sum: String(rows.filter((x) => assetKey(x.asset) === assetKey(r.asset)).reduce((n, x) => n + x.amount, 0n)),
      time: times.length === 0 ? null : Math.min(...times),
      what: whats.length === 1 ? whats[0]! : whats.join("; "),
      when:
        times.length === 0
          ? "time not known"
          : Math.min(...times) === Math.max(...times)
            ? formatUtc(times[0]!)
            : `${formatUtc(Math.min(...times))} to ${formatUtc(Math.max(...times))}`,
      tx: txids.length === 1 ? `transaction ${txids[0]}` : `transactions ${txids[0]} and ${formatInt(txids.length - 1)} more (${where})`,
      inferred: rows.some(stepInferred),
      basis: rows.some((x) => x.basis === "allocation") ? "share" : "",
    };
    steps.push({ point: point(r.to), link: null });
    at = r.to.node;
  });
  // Every step but the last few left out (a short report's tightest fit): the way's end is
  // still drawn, after the note of what is between.
  if (tail === 0 && all.length > max) {
    const end = all[all.length - 1]![0]!;
    steps[steps.length - 1]!.gap = between;
    steps.push({ point: point(end.to), link: null });
  }
  const notes: string[] = [];
  const others = rest.reduce((s, w) => s + w.length, 0) + main.filter((r) => r.from.node === r.to.node).length;
  if (others > 0) {
    const n = rest.length;
    notes.push(
      n > 0
        ? `This is the largest single path ${t.direction === "backward" ? "from" : "to"} this lead. The traced funds also took ${n === 1 ? "another path" : `${formatInt(n)} other paths`} (${formatInt(others)} more transfer${others === 1 ? "" : "s"}): ${where}.`
        : `${formatInt(others)} more transfer${others === 1 ? "" : "s"} on this path stayed at ${others === 1 ? "its" : "their"} sender (change): ${where}.`,
    );
  }
  return { steps, notes, counted: wayTransfers(main, t.direction === "forward") };
}

/** A pictured route's title: whose end it is, and its share. Where more of the money reached the
 * same address by other ways, that is said too: one coin's 3.60% beside an answer of 68.31%
 * read as another end. */
export function routeTitle(t: Trace, i: number): string {
  const l = t.leads[i]!;
  const there = l.address ? t.leads.filter((x) => x.address === l.address && !isAtStart(x)) : [l];
  const all = there.reduce((s, x) => s + x.equiv, 0n);
  const share = `${formatShare(l.equiv, t.shareBase)} of the traced amount`;
  const back = t.direction === "backward";
  return `${back ? "From" : "To"} ${reportName(l.title)} (${there.length > 1 ? `${share} by this way; ${formatShare(all, t.shareBase)} ${back ? "came from" : "reached"} this address in all` : share})`;
}

function betweenText(n: number, where: string, changed: string[], inferred: string): string {
  const became = changed.length > 0 ? `. On the way ${changed.join("; then ")}` : "";
  return `(${formatInt(n)} more transfer${n === 1 ? "" : "s"} of this path between these two points${became}${inferred ? `. ${inferred}` : ""}: ${where})`;
}

/** Whether a guess stands among the steps `left` says are left out: a payment followed as likely change is an
 * inference the whole rest of the route hangs on, so a route printed without it says that it is there. */
function inferredText(all: RouteRow[][], left: (k: number) => boolean): string {
  const guessed = all.filter((rows, k) => left(k) && rows.some((r) => r.role.role === "change")).length;
  if (guessed === 0) return "";
  return `${guessed === 1 ? "One of these steps is" : `${formatInt(guessed)} of these steps are`} inferred, not an on-chain fact: the likely change of a payment, which its payer keeps`;
}

const wrapped = (a: MAsset, b: MAsset) => a.decimals === b.decimals && (`W${a.symbol}` === b.symbol || a.symbol === `W${b.symbol}`);

/** Where the funds became something else on a way (a swap, another chain), in words, for the steps `said`
 * says are left out: a reader who sees one asset go in and another come out must be told why. */
function changesText(all: RouteRow[][], left: (k: number) => boolean): string[] {
  const short = (rows: RouteRow[]) => {
    const { asset } = rows[0]!;
    const same = rows.filter((r) => r.asset.symbol === asset.symbol && r.asset.contract === asset.contract);
    return `${formatUnitsShort(same.reduce((s, r) => s + r.amount, 0n), asset.decimals)} ${asset.symbol}`;
  };
  return all.flatMap((rows, k) => {
    const r = rows[0]!;
    if (r.role.role === "bridge") return left(k) ? ["the funds crossed to another chain (a cross-chain link)"] : [];
    const next = all[k + 1];
    if (r.role.role !== "swap" || r.to.kind !== "swap" || !next || (!left(k) && !left(k + 1))) return [];
    // Ether wrapped or unwrapped is the same money under another name: not worth a line.
    if (wrapped(r.asset, next[0]!.asset) && rows.length === 1 && next.length === 1 && r.amount === next[0]!.amount) return [];
    return [`${short(rows)} was swapped for ${short(next)} (${r.to.line})`];
  });
}

/** The same for a route told in one sentence, without a picture: every one of them. */
export function routeChanges(t: Trace, leadIndex: number): string[] {
  const table = routeTable(t, leadIndex);
  return table ? changesText(waySteps(routeWays(table.rows)[0] ?? []), () => true) : [];
}

/** Likewise the guesses on it: empty where every step is on-chain. */
export function routeInferred(t: Trace, leadIndex: number): string {
  const table = routeTable(t, leadIndex);
  return table ? inferredText(waySteps(routeWays(table.rows)[0] ?? []), () => true) : "";
}

/** A picture of the main route(s). `table`: the report has its transfers part. */
export function routeBlocks(t: Trace, after: (lead: number) => Block[] = () => [], table = true): Block[] {
  const out: Block[] = [];
  for (const i of routeLeads(t)) {
    const r = routeSteps(t, i, ROUTE_STEPS, false, table);
    // The investigator's pictures of this route (ADR-0075) come after it, or here when it is not drawn.
    if (!r) {
      out.push(...after(i));
      continue;
    }
    if (out.length === 0) out.push({ kind: "heading", level: 2, text: t.leads[i]!.equiv * 10n < t.shareBase ? "The largest single route" : "The main route" });
    out.push({
      kind: "route",
      title: routeTitle(t, i),
      steps: r.steps,
      notes: r.notes,
    });
    out.push(...after(i));
  }
  return out;
}

const REQUEST_COLUMNS = [
  { title: "Service and how it is known", width: 0.24, strong: true },
  { title: "Address", width: 0.22, mono: true },
  { title: "Transaction", width: 0.24, mono: true },
  { title: "Time (UTC)", width: 0.13 },
  { title: "Traced amount", width: 0.17 },
];


/** The transfers into a lead's address: those a records request names. */
/** The address a forward trace starts at, where it is itself a busy wallet (ADR-0066): the first
 * one to ask about, since only whoever runs it can say whose account was credited. It is not
 * identified, and the row says so. One row for each payment into it; empty where it is not one. */
export function busyStartRows(t: Trace): string[][] {
  const n = busyStartNote(t);
  if (!n) return [];
  return t.starts
    .filter((s) => s.address === n.found.address)
    .map((s, k) => [
      k === 0
        ? `The address paid\nNot identified: ${n.large ? "it behaves like a service's busy wallet (inferred)" : "a busy wallet, a service's or one that whoever was paid collects money in (inferred)"}`
        : "",
      k === 0 ? n.found.address : "",
      s.txid,
      s.time !== null ? formatUtc(s.time) : "not known",
      `${exactAmount(t, s.amount)} (on-chain, the payment itself)`,
    ]);
}

/** Said over that row: why the address paid is the one to ask about. */
export function busyStartAsk(t: Trace, others: boolean): string {
  const paid = t.starts.length > 1 ? "these payments" : "this payment";
  return `${others ? "Report the address paid first" : "Report the address paid; the trace reached no exchange or other service past it"}. No name is known for it. An official request can find out who runs it and whose account ${paid} went to.`;
}

/** The address paid just before a possible payout chain, to ask about in its place by share: if the chain is a service's, only its records say what became of the money. */
export function payoutChainRows(t: Trace): { row: string[]; share: bigint }[] {
  return payoutChainNotes(t).map(({ found, leads }) => {
    const flow = t.flows.find((f) => f.txid === found.paid_in && f.to === found.address);
    const share = leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
    const row = [
      `Possibly a service's own address\nNot identified: money went on from it as a service pays its customers (inferred)`,
      found.address,
      found.paid_in,
      flow?.time != null ? formatUtc(flow.time) : "not known",
      `${exactAmount(t, share)} (${flow && isAllocated(t, flow) ? "share" : "on-chain"})`,
    ];
    return { row, share };
  });
}

/** The service at a lead's end as "who to ask" names it, and how it is known: a coin a swap service
 * holds has no label there, the service's record says whose it is (ADR-0104, ADR-0125). */
export function askedService(t: Trace, leadIndex: number): { title: string; known: string } {
  const l = t.leads[leadIndex]!;
  const swap = heldAfterSwap(t, [leadIndex]) ? swapAt(swapNotes(t), leadIndex) : null;
  if (swap) return { title: swap.found.service, known: `Swap service, known from ${swap.basis}` };
  if (l.restLabel) return { title: l.restLabel.entity, known: `${describeClaim(l.restLabel.claim).kind}; the money is still held there` };
  const unknown = l.category === "unknown_service" || l.category === null;
  return { title: reportName(l.title), known: unknown ? `${describeClaim(l.claim).kind}, name not known` : describeClaim(l.claim).kind };
}

/** Whether a name says whom to ask about this end: a wallet nobody names is still to identify, and nobody to write to. */
export function askedByName(t: Trace, leadIndex: number): boolean {
  const l = t.leads[leadIndex]!;
  // A wallet nobody names that is possibly an address at a company (ADR-0100, ADR-0150): that company is asked.
  const possibly = feePayerAt(feePayerNotes(t), leadIndex) ?? paysIntoAt(paysIntoNotes(t), leadIndex);
  return Boolean(l.restLabel) || Boolean(possibly) || Boolean(heldAfterSwap(t, [leadIndex])) || !(unnamedService(l) || ["contract", "busy", "batches"].includes(outcomeGroup(l)));
}

/** Over the wallets nobody names, and the line under it. */
export const IDENTIFY = "Still to identify";
export const IDENTIFY_HOW = "No name is known for these. An official request or a court order can find out who runs them.";

/** How long after the traced payment a service was reached, as a line of its cell. */
export function lateLine(t: Trace, leadIndex: number): string {
  const late = lateCell(t, leadIndex);
  return late ? `\n${late}` : "";
}

/** The heading of a report's list of places. */
export const placesHeading = (t: Pick<Trace, "direction">): string => (t.direction === "backward" ? "Every place it came from" : "Every place it went");

/** Which services a records request lists: those to ask first, or those past a possible payout chain. */
export type RequestPart = "main" | "past_chain";

/** Over the services past a possible payout chain, at the end of a trace's report. */
export const PAST_CHAIN_HEADING = "Services past a possible payout chain";

/** A backward trace's end that has neither a name nor an address, only payments out of it: there is nobody to ask, and the
 * address it paid is not its own. */
export const payerNotKnown = (t: Trace, l: MLead): boolean => t.direction === "backward" && l.address === null && (l.category === null || l.category === "unknown_service");

/** What to ask which service for: for each exchange or service the trace reached, its address
 * and each transfer into it (a backward trace: out of it) (transaction, time, traced amount), with the basis of the name. */
export function requestBlocks(t: Trace, past: PastService = null, part: RequestPart = "main", places: readonly string[] = []): Block[] {
  const all = t.leads
    .map((l, i) => ({ l, i }))
    .filter((x) => leadCanBeAsked(t, x.i) && !payerNotKnown(t, x.l))
    .sort((a, b) => byEquivDesc(a.l, b.l));
  // What lies past a possible payout chain may be other people's payments: the first request goes to
  // the others, and these stand in a table of their own at the end (`PAST_CHAIN_HEADING`).
  const beyond = all.filter((x) => x.l.pastChain);
  const later = beyond.length > 0 && beyond.length < all.length ? beyond : [];
  if (part === "past_chain" && later.length === 0) return [];
  const leads = part === "past_chain" ? later : all.filter((x) => !later.includes(x));
  const out: Block[] = [{ kind: "heading", level: 2, text: part === "past_chain" ? PAST_CHAIN_HEADING : "Who to ask" }];
  const identify: Block = { kind: "heading", level: 2, text: IDENTIFY };
  if (part === "past_chain") {
    out.push({ kind: "text", style: "small", text: "These may be other people's payments: ask them last." });
    return [...out, ...requestTable(t, leads, past, [])];
  }
  const paid = busyStartRows(t);
  const chains = payoutChainRows(t);
  if (leads.length === 0 && paid.length + chains.length > 0)
    return [
      identify,
      ...(paid.length > 0 ? [{ kind: "text", text: busyStartAsk(t, false) } as Block] : []),
      { kind: "table", entries: true, columns: REQUEST_COLUMNS, rows: [...paid, ...chains.map((c) => c.row)] },
    ];
  if (leads.length === 0) {
    out.push({ kind: "text", text: "No company was identified, so there is nobody to ask yet." });
    return out;
  }
  // The companies, then the wallets nobody names: a reader writes to the first and hands the second to an official.
  const named = leads.filter((x) => askedByName(t, x.i));
  const unknown = leads.filter((x) => !askedByName(t, x.i));
  const ask = named.length > 0 ? [...out, ...requestTable(t, named, past, [])] : [];
  const rest =
    paid.length + chains.length + unknown.length > 0
      ? [
          identify,
          { kind: "text", ...(paid.length > 0 ? { text: busyStartAsk(t, true) } : { style: "small", text: IDENTIFY_HOW }) } as Block,
          ...(unknown.length > 0 ? requestTable(t, unknown, past, paid, chains) : [{ kind: "table", entries: true, columns: REQUEST_COLUMNS, rows: [...paid, ...chains.map((c) => c.row)] } as Block]),
        ]
      : [];
  out.splice(0, out.length, ...(paid.length > 0 ? [...rest, ...ask] : [...ask, ...rest]));
  if (later.length > 0)
    out.push({ kind: "text", style: "small", text: `Ask last: ${formatInt(later.length)} more ${later.length === 1 ? "service" : "services"}, ${places.length > 0 ? `${places.length === 1 ? "number" : "numbers"} ${ranges(places)} under “${placesHeading(t)}”` : `under “${PAST_CHAIN_HEADING}” at the end of this trace's part`}. These may be other people's payments.` });
  return out;
}

/** "4–6, 10" of 4, 5, 6 and 10. */
export function ranges(numbers: readonly string[]): string {
  const runs: [number, number][] = [];
  for (const n of numbers.map(Number)) {
    const last = runs[runs.length - 1];
    if (last && n === last[1] + 1) last[1] = n;
    else runs.push([n, n]);
  }
  return runs.map(([a, b]) => (a === b ? `${a}` : `${a}–${b}`)).join(", ");
}

/** One address of a records request, on one line however many transfers it got: the largest of them,
 * which is enough for a service to find the account, and what all of them come to. A line for each
 * filled pages of a report, and the one address that mattered was lost among them. */
function requestRow(t: Trace, who: string, address: string, into: readonly RouteRow[]): string[] {
  const largest = into.reduce((a, b) => (b.asset.symbol === a.asset.symbol && b.amount > a.amount ? b : a));
  const amount = (r: RouteRow) => `${exactAmount(t, r.amount, r.asset)} (${r.basis === "allocation" ? "share" : "on-chain"})${wholeLine(t, r.amount, r.whole, r.asset)}`;
  const time = largest.time !== null ? formatUtc(largest.time) : "not known";
  if (into.length === 1) return [who, address, largest.txid, time, amount(largest)];
  // Several assets are not added up: each has its own sum.
  const sums = new Map<string, { sum: bigint; asset: RouteRow["asset"]; allocated: boolean }>();
  for (const r of into) {
    const key = r.asset.contract ?? r.asset.symbol;
    const had = sums.get(key);
    sums.set(key, { sum: (had?.sum ?? 0n) + r.amount, asset: r.asset, allocated: (had?.allocated ?? false) || r.basis === "allocation" });
  }
  const all = [...sums.values()].map((s) => `${exactAmount(t, s.sum, s.asset)} (${s.allocated ? "share" : "on-chain"})`).join(" and ");
  return [who, address, `${largest.txid}\n${LARGEST_OF(into.length)}`, time, `${all}\nin ${formatInt(into.length)} transfers; this one ${amount(largest)}`];
}

/** Said under the one transfer a records request names of several. */
export const LARGEST_OF = (n: number) => `(the largest of ${formatInt(n)} transfers)`;

/** The table of a records request: each service with its transfers, and how many more there are. */
function requestTable(t: Trace, leads: { l: MLead; i: number }[], past: PastService, busy: string[][], chains: readonly { row: string[]; share: bigint }[] = []): Block[] {
  const out: Block[] = [];
  const rows: string[][] = [...busy];
  // ADR-0100: beside a busy wallet no label names, the exchange its own payments went to.
  const paysInto = paysIntoNotes(t);
  const feePayer = feePayerNotes(t);
  const shares = leads.filter((x) => x.l.equiv * REQUEST_LEAST >= t.shareBase);
  const among = shares.length > 0 ? shares : leads;
  // The payments of one unnamed service at one address are one line: twelve of the same told nobody more.
  const alike = new Map<string, { l: MLead; i: number }[]>();
  for (const x of among) {
    const into = serviceTransfers(t, x.i);
    const at = x.l.address ?? into[0]?.to.address;
    const bare = (x.l.category === "unknown_service" || x.l.category === null) && at && into.length > 0;
    const key = bare ? JSON.stringify([x.l.title.replace(/\d+/g, "#"), at, x.l.pastChain, lateLine(t, x.i)]) : String(x.i);
    alike.set(key, [...(alike.get(key) ?? []), x]);
  }
  const groups = [...alike.values()].slice(0, REQUEST_LEADS);
  const listed = groups.map((g) => g[0]!);
  const with_ = new Map(groups.map((g) => [g[0]!.i, g]));
  // The address before a possible payout chain stands by its share among the services, and before every one past it.
  const waiting = [...chains];
  // Two coins left at one address are two leads with the same transfers into it: one line for both.
  const told = new Set<string>();
  for (const { l, i } of listed) {
    while (waiting.length > 0 && (l.pastChain || waiting[0]!.share > l.equiv)) rows.push(waiting.shift()!.row);
    const asked = askedService(t, i);
    const possibly = feePayerAt(feePayer, i) ?? paysIntoAt(paysInto, i);
    const who = `${asked.title}${l.category && l.category !== "unknown_service" ? `\n${leadCategory(l)}` : ""}\n${asked.known}${namedByCell(t, l)}${l.pastChain || past === "chain" ? "\nPast a possible payout chain: may be another person's payment" : ""}${lateLine(t, i)}${possibly ? `\n${possibly.cell}` : ""}`;
    const into = [...new Map((with_.get(i) ?? [{ i }]).flatMap((x) => serviceTransfers(t, x.i)).map((r) => [r.edge, r])).values()];
    const basis = isAllocated(t, l) ? "share" : "on-chain";
    const same = `${who}|${l.address ?? ""}|${into.map((r) => r.edge).join()}`;
    if (l.address && into.length > 0 && told.has(same)) continue;
    told.add(same);
    if (into.length === 0) {
      rows.push([who, l.address ?? "", l.txid ?? "", l.first_time !== null ? formatUtc(l.first_time) : "", `${exactAmount(t, l.amount, l.asset)} (${basis})`]);
      continue;
    }
    rows.push(requestRow(t, who, l.address ?? (t.direction === "backward" ? `not known; it paid ${into[0]!.to.address ?? "the address after it"}` : (into[0]!.to.address ?? "")), into));
    // The address that paid the service's wallet, and the transfers into it: the deposit address
    // where the service gathered deposits into the wallet named above.
    const before = paidFrom(t, i);
    if (before && before.into.length > 0) rows.push(requestRow(t, PAID_FROM_NOTE, before.address, before.into));
  }
  rows.push(...waiting.map((c) => c.row));
  out.push({
    kind: "table",
    entries: true,
    columns: REQUEST_COLUMNS,
    rows,
  });
  const left = leads.length - groups.reduce((n, g) => n + g.length, 0);
  if (left > 0) out.push({ kind: "text", style: "small", text: `${formatInt(left)} smaller ${left === 1 ? "service is" : "services are"} in the list of places.` });
  return out;
}

/** From how many senders on the payments of one transaction to one address are one row: a service's gathering of its
 * addresses filled eight pages of a long report, and its senders are in the Excel workbook and the CSV export. */
export const GATHERED = 4;

/** The transfers as a report's table tells them, by step: in a long trace, those of one kind
 * between the same two addresses are one row (sixty payments of dust from an address to itself were six pages). */
function transferGroups(t: Trace): MFlow[][] {
  // By step, and in a step the transfers of one transaction together.
  const at = new Map<string, number>();
  for (const f of t.flows) if (!at.has(f.txid)) at.set(f.txid, at.size);
  const flows = [...t.flows].sort((a, b) => a.hop - b.hop || at.get(a.txid)! - at.get(b.txid)!);
  const gathering = (f: MFlow) => JSON.stringify([f.hop, f.txid, f.to, f.asset.contract, f.asset.symbol, flowRoleText(f.role), isAllocated(t, f)]);
  const senders = new Map<string, Set<string | null>>();
  for (const f of flows) {
    const key = gathering(f);
    senders.set(key, (senders.get(key) ?? new Set()).add(f.from));
  }
  const long = flows.length > TRANSFERS_ONE_BY_ONE;
  const by = new Map<string, MFlow[]>();
  for (const f of flows) {
    if (f.to && senders.get(gathering(f))!.size >= GATHERED) {
      const key = gathering(f);
      const g = by.get(key);
      if (g) g.push(f);
      else by.set(key, [f]);
      continue;
    }
    if (!long) {
      by.set(String(by.size), [f]);
      continue;
    }
    const key = f.from && f.to ? JSON.stringify([f.hop, f.from, f.to, f.asset.contract, f.asset.symbol, flowRoleText(f.role), isAllocated(t, f), f.peel]) : f.txid + String(by.size);
    const g = by.get(key);
    if (g) g.push(f);
    else by.set(key, [f]);
  }
  return [...by.values()];
}

/** The transaction a row of the table prints: a row of several names the largest one's. */
const rowTx = (g: MFlow[]): string => g.reduce((a, b) => (b.amount > a.amount ? b : a)).txid;

/** The numbers of the transactions the Transfers table prints, in its order: T1 for the first. */
export function transferNumbers(t: Trace): Map<string, string> {
  const out = new Map<string, string>();
  for (const g of transferGroups(t).slice(0, TRANSFER_ROWS)) if (!out.has(rowTx(g))) out.set(rowTx(g), `T${out.size + 1}`);
  return out;
}

/** What a transfer is, where it is more than a payment from one address to another. */
function transferWhat(t: Trace, f: MFlow): string {
  // The table says over itself what likely change is.
  const change = f.role.role === "change" && !(f.role as { split?: unknown }).split;
  const role = f.role.role === "payment" || f.role.role === "source" ? "" : f.role.role === "change" ? `${change ? "Likely change" : "Likely change or a split"} (${f.peel ? "peel step, " : ""}${CONFIDENCE_NAMES[f.role.confidence].toLowerCase()})` : flowRoleText(f.role);
  return [`${role}${changeAlsoEnd(t, f.role, f.to)}`, f.peel && f.role.role !== "change" ? "Peel step" : ""].filter(Boolean).join("\n");
}

/** Every transfer the trace followed, by step (the first ones on long traces). Each transaction has a number,
 * which the places above name it by, and is printed once however many of its transfers stand under it. */
export function transferBlocks(t: Trace): Block[] {
  const out: Block[] = [{ kind: "heading", level: 2, text: `Transfers (${formatInt(t.flows.length)})` }];
  if (t.flows.length === 0) {
    out.push({ kind: "text", text: `None. ${nothingFollowed(t).long}` });
    return out;
  }
  const all = transferGroups(t);
  const shown = all.slice(0, TRANSFER_ROWS);
  const numbers = transferNumbers(t);
  let above: MFlow[] = [];
  const rows = shown.map((g) => {
    const f = g[0]!;
    const tx = rowTx(g);
    // Another transfer of the transaction above, at the same step: its id and time are said there.
    const froms = new Set(g.map((x) => x.from));
    const gathered = froms.size > 1;
    const again = above.length === 1 && g.length === 1 && rowTx(above) === tx && above[0]!.hop === f.hop;
    const sameFrom = again && f.from !== null && above[0]!.from === f.from;
    above = g;
    const times = g.flatMap((x) => (x.time === null ? [] : [x.time]));
    const [from, to] = [formatUtc(Math.min(...times)), formatUtc(Math.max(...times))];
    const when = times.length === 0 ? "time not known" : from === to ? from : `${from} to ${to}`;
    const way = sameFrom ? `→ ${f.to ?? "(receiver not known)"}` : `${gathered ? `from ${formatInt(froms.size)} addresses` : (f.from ?? "(sender not known)")}\n→ ${f.to ?? "(receiver not known)"}`;
    const whole = g.length > 1 ? "" : wholeLine(t, f.amount, f.transfer, f.asset).replace(/^\nof a (.*) (?:output|transfer)$/, "\nshare of $1");
    const several = gathered ? [] : g.length > 1 ? [`in ${formatInt(g.length)} transfers; the transaction is the largest one's`] : [];
    return [
      again ? "" : numbers.get(tx)!,
      again ? way : `${tx}\n${way}`,
      [`${exactAmount(t, g.reduce((s, x) => s + x.amount, 0n), f.asset)}${whole || (isAllocated(t, f) ? " (share)" : "")}`, ...several, again ? "" : `${when} · step ${stepOf(t, f.hop)}`, transferWhat(t, f)].filter(Boolean).join("\n"),
    ];
  });
  out.push({
    kind: "table",
    columns: [
      { title: "No.", width: 0.064, strong: true },
      { title: "Transaction, and from → to", width: 0.656, mono: true },
      { title: "Traced amount, time (UTC), step", width: 0.28, strong: true, right: true },
    ],
    rows,
  });
  const printed = shown.reduce((n, g) => n + g.length, 0);
  if (t.flows.length > shown.length)
    out.push({
      kind: "text",
      style: "small",
      text: `${printed < t.flows.length ? `The first ${formatInt(printed)} of ${formatInt(t.flows.length)} transfers, by step` : `All ${formatInt(t.flows.length)} transfers, by step`}${printed > shown.length ? ", those of one kind in one row" : ""}. Every one is in the Excel workbook's Transfers sheet and the CSV export.`,
    });
  return out;
}
