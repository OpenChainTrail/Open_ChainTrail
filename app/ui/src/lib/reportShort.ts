// The short report (ADR-0061): a trace on two pages, to hand over (to an exchange, a bank, a
// lawyer) beside the full report. It holds the answer, the route that matters most, who to ask
// for records, and how to read it. Every sentence and figure is the full report's own
// (`reportParts.ts`, `report.ts`): the short report leaves things out and says so, and it
// states nothing the full report does not. Made of the block kinds the writers already know.

import { feePayerAt, feePayerNotes } from "./feePayer";
import { paysIntoAt, paysIntoNotes } from "./paysInto";
import { CHAIN_NAMES } from "./assets";
import { isDemo } from "./demo";
import { freezeRouteBlocks } from "./freezeRoute";
import { exactAmount, otherLimitNotes, partialNotes } from "./export";
import { formatInt, formatShare, formatUtc } from "./format";
import type { AnyTrace } from "./graph";
import { leadCategory } from "./leadNames";
import { type MLead, type Trace, isAllocated, isAtStart, toTrace } from "./model";
import { amountAbove, paymentBlocks, printsWhole, wholeGuide, wholeLine } from "./reportPayment";
import {
  type Block,
  type ReportDoc,
  type TraceContext,
  busyStartBlocks,
  payoutChainBlocks,
  feePayerBlocks,
  paysIntoBlocks,
  swapBlocks,
  matchedStartBlocks,
  payoutMatchBlocks,
  factsFigure,
  nameNotChecked,
  finishReport,
  importedBlocks,
  noteBlocks,
  lookalikeBlocks,
  lookBlocks,
  madeWithMeta,
  pastServiceBlocks,
} from "./report";
import { swapPayeeNotes, swapPayeesLine } from "./swapPayees";
import { aboutBlocks } from "./reportAbout";
import { RECOVERY_SCAM, warnsOfRecovery, pastByTrail } from "./nextSteps";
import { answerBlocks, askedService, busyStartAsk, busyStartRows, graphBlocks, lateLine, payoutChainRows, listingBlocks, routeChanges, routeInferred, routeSteps, routeTitle, statBlocks } from "./reportParts";
import type { Tone } from "./reportStyle";
import { namedByCell } from "./namedBy";
import { paidFrom, serviceTransfers } from "./routeTable";
import { SECOND_SHARE, answerLead, leadCanBeAsked } from "./story";

/** The pages the short report is laid out to fit. */
export const SHORT_PAGES = 2;

/** How much of the route and how many services a short report shows. */
export interface ShortFit {
  steps: number;
  services: number;
  /** With `services` 0: one row in place of three. */
  one?: boolean;
  /** The closing guide in its short form: the last thing given up, where a trace has every
   * caution a report can carry (details for page one, a freeze note, a look-alike address). */
  brief?: boolean;
  /** "How to read this" before the route, in what is left of page one, where that makes room for the
   * graph after it. */
  guideFirst?: boolean;
}

/** From the roomiest to the tightest: the PDF is laid out with the first that fits
 * `SHORT_PAGES` pages (`exportShortPdf`). */
export const SHORT_FITS: ShortFit[] = [
  { steps: 6, services: 6 },
  { steps: 4, services: 4 },
  { steps: 3, services: 3 },
  { steps: 2, services: 2 },
  // The route's picture before the wide service table: the three largest services then stand in one
  // of fewer columns (`COMPACT_SERVICES`), the others in words.
  { steps: 2, services: 0 },
  // One of them, the large ones after it in words: before the route loses its steps.
  { steps: 2, services: 0, one: true },
  { steps: 1, services: 0 },
  { steps: 1, services: 0, one: true },
  // The tightest: the route in one line of words, its picture left to the full report.
  { steps: 0, services: 0 },
  { steps: 0, services: 0, brief: true },
  { steps: 0, services: 0, one: true, brief: true },
];

/** Where a short report has the trace's graph as a picture: `answer`, right under the answer, where
 * the first page has room for it; `first`, right after who to ask; `last`, at the end; `none`. The file's layout decides (`shortPdf`, `pdfExport.ts`). */
export type ShortPicture = "answer" | "first" | "last" | "none";

function byEquivDesc(a: MLead, b: MLead): number {
  return b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0;
}

/** Where the answer's own end took more than this many times what the largest service did, the answer's
 * route is the one pictured: an 11.81% route under an answer of 71.71% read as its route. */
const ROUTE_ANSWER_TIMES = 3n;

/** The lead whose route the short report pictures: the largest exchange or service, the one a
 * records request would go to; without one, or where what reached it is no real share of the
 * traced amount (`SECOND_SHARE`, as in the headline), the answer's own end: a 0.21% side branch
 * was pictured as the main route of a trace whose answer was another end. */
export function shortRouteLead(t: Trace): number | null {
  const order = t.leads
    .map((l, i) => ({ l, i }))
    .filter((x) => !isAtStart(x.l))
    .sort((a, b) => byEquivDesc(a.l, b.l));
  const service = order.find((x) => leadCanBeAsked(t, x.i));
  const there = service ? order.filter((x) => x === service || (service.l.address !== null && x.l.address === service.l.address)).reduce((s, x) => s + x.l.equiv, 0n) : 0n;
  const answer = answerLead(t) ?? order[0]?.i ?? null;
  const end = answer === null ? undefined : t.leads[answer];
  const atEnd = end ? order.filter((x) => x.i === answer || (end.address !== null && x.l.address === end.address)).reduce((s, x) => s + x.l.equiv, 0n) : 0n;
  if (service && there * 100n >= t.shareBase * SECOND_SHARE && there * ROUTE_ANSWER_TIMES >= atEnd) return service.i;
  return answer;
}

/** The service named first under who to ask. */
function largestService(t: Trace): number | null {
  const order = t.leads.map((l, i) => ({ l, i })).filter((x) => leadCanBeAsked(t, x.i)).sort((a, b) => byEquivDesc(a.l, b.l));
  return order[0]?.i ?? null;
}

/** Whether the facts were checked, in plain words, with what to do before handing it over. */
export function shortFactsBlock(t: Trace, ctx: TraceContext, demo = isDemo()): Block {
  const f = factsFigure(ctx);
  const name = nameNotChecked(t, ctx);
  const detail = name ? `${f.detail} ${name}` : f.detail;
  const said: Record<string, { tone: Tone; then: string }> = {
    Checked: { tone: "good", then: "" },
    "Wrong facts": { tone: "bad", then: " Run the trace again in OpenChainTrail before handing anything over." },
    "Partly checked": { tone: "caution", then: " The full report lists what could not be checked." },
    // Every fact of the answer checked, the rest not: said as that, and what a full check adds.
    "Answer's facts checked": { tone: "info", then: " “Verify facts” in OpenChainTrail checks every fact the trace read." },
    "Payment checked": { tone: "info", then: " Hand this over now; “Verify facts” in OpenChainTrail checks every fact, and a copy made after it can follow." },
    // Both ways of it: no check was run, or one that could check nothing. A theft does not wait
    // for a check that may take most of an hour: hand it over, the checked copy follows.
    "Not checked": {
      tone: "caution",
      then: " Hand it over now; one checked with “Verify facts” can follow.",
    },
  };
  const s = said[f.value] ?? { tone: "caution" as Tone, then: " Run “Verify facts” in OpenChainTrail and save the report again." };
  // The demo's report is not to be handed over at all (its first page says so): no advice on
  // what to do before handing it over.
  if (demo) return { kind: "callout", tone: s.tone, text: `Were the facts checked? ${f.value}. ${detail}` };
  return { kind: "callout", tone: s.tone, text: `Were the facts checked? ${f.value}. ${detail}${s.then}` };
}

/** A service with at least this share of the traced amount is named here with its address, however
 * few rows the page has room for: it is never "smaller". */
export const ASK_SHARE_PCT = 5;

const isLargeShare = (t: Trace, l: MLead) => BigInt(l.equiv) * 100n >= BigInt(t.shareBase) * BigInt(ASK_SHARE_PCT);

/** The services the table has no row for: the large ones in words, one by one, the others counted. */
function otherServices(t: Trace, rest: { l: MLead; i: number }[]): string {
  const large = rest.filter((x) => isLargeShare(t, x.l));
  const said = large.map(({ l, i }) => {
    const at = l.address ?? serviceTransfers(t, i)[0]?.to.address ?? "not known";
    return `${askedService(t, i).title} (${askedService(t, i).known.split(";")[0]!.toLowerCase()}), ${at}, ${formatShare(l.equiv, t.shareBase)} of the traced amount`;
  });
  const small = rest.length - large.length;
  return [
    ...(said.length > 0 ? [`Also to ask: ${said.join("; ")}. Their transactions are in the full report.`] : []),
    ...(small > 0 ? [`${formatInt(small)} smaller service${small === 1 ? " is" : "s are"} in the full report${large.length > 0 ? `, each under ${ASK_SHARE_PCT}%` : ""}.`] : []),
  ].join(" ");
}

const pastChainLine = (l: MLead) => (l.pastChain ? "\nPast a possible payout chain: may be another person's payment" : "");

/** The services a tight page still has as rows. */
export const COMPACT_SERVICES = 3;

/** Who to ask for records: one row for each exchange or service the trace reached, the largest
 * first, with the first transfer into it; the full report lists every transfer. */
export function shortRequestBlocks(t: Trace, services: number, one = false): Block[] {
  const leads = t.leads
    .map((l, i) => ({ l, i }))
    .filter((x) => leadCanBeAsked(t, x.i))
    // Past a possible payout chain it may be another person's payment: asked after the others.
    .sort((a, b) => Number(a.l.pastChain ?? false) - Number(b.l.pastChain ?? false) || byEquivDesc(a.l, b.l));
  const out: Block[] = [{ kind: "heading", level: 2, text: "Who to ask for records" }];
  const columns = [
    { title: "Service and how it is known", width: 0.24, strong: true },
    { title: "Address", width: 0.22, mono: true },
    { title: "First transaction", width: 0.24, mono: true },
    { title: "Time (UTC)", width: 0.12 },
    { title: "Traced amount", width: 0.18 },
  ];
  // The address paid is itself a busy wallet: the first one to ask about, however tight the page.
  const paid = busyStartRows(t).slice(0, 1);
  // The address before a possible payout chain has its place by its share, as the services do.
  const chain = payoutChainRows(t)[0] ?? null;
  const before = chain ? leads.filter(({ l }) => !l.pastChain && l.equiv >= chain.share).length : 0;
  // A page with few rows says it in one line: the services that are named come first.
  const chainRow = chain !== null && before < services;
  const chainLine = (): void => {
    if (chain && !chainRow) out.push({ kind: "text", style: "small", text: `Find out who runs ${chain.row[1]}: possibly a service's own address (inferred), ${formatShare(chain.share, t.shareBase)}.` });
  };
  const busy = paid;
  if (chain && leads.length === 0) {
    out.push({ kind: "table", columns, rows: [...paid, chain.row] });
    return out;
  }
  if (busy.length > 0) {
    if (paid.length > 0) out.push({ kind: "text", text: busyStartAsk(t, leads.length > 0) });
    if (leads.length === 0 || services === 0) out.push({ kind: "table", columns, rows: busy });
    if (leads.length === 0) return out;
  }
  if (leads.length > 0 && services === 0) {
    // A row for one under 1% takes the room the main route's picture needs: it is among the smaller ones, counted.
    const kept = one ? 1 : Math.max(1, leads.slice(0, COMPACT_SERVICES).filter(({ l }) => l.equiv * 100n >= t.shareBase).length);
    const rows = leads.slice(0, kept).map(({ l, i }) => {
      const into = serviceTransfers(t, i)[0];
      const time = into ? into.time : l.first_time;
      const asked = askedService(t, i);
      return [
        `${asked.title}\n${asked.known}${pastChainLine(l)}${lateLine(t, i)}`,
        `${l.address ?? into?.to.address ?? "not known"}\n${into?.txid ?? l.txid ?? "not known"}${time !== null && time !== undefined ? `\n${formatUtc(time)}` : ""}`,
        `${exactAmount(t, l.amount, l.asset)} (${isAllocated(t, l) ? "allocated" : "on-chain"})\n${formatShare(l.equiv, t.shareBase)}`,
      ];
    });
    out.push({
      kind: "table",
      columns: [
        { title: "Service and how it is known", width: 0.22, strong: true },
        { title: "Address, then the first transaction and its time (UTC)", width: 0.6, mono: true },
        { title: "Traced amount", width: 0.18 },
      ],
      rows,
    });
    if (leads.length > kept) out.push({ kind: "text", style: "small", text: otherServices(t, leads.slice(kept)) });
    chainLine();
    return out;
  }
  if (leads.length === 0) {
    out.push({ kind: "text", text: "The trace reached no exchange or other service that could be asked for records." });
    return out;
  }
  out.push({
    kind: "text",
    style: "small",
    text: `An exchange or service can say who holds the account behind an address, usually only on an official request or a court order. How each is known is stated: a label is a third party's statement and an inferred service is a guess from behaviour, so confirm who runs it before a request is sent.${leads.slice(0, services).some(({ i }) => paidFrom(t, i)) ? " “Paid from” is the address one step before a service's wallet: the deposit address, if the service gathered it into that wallet." : ""}${t.direction === "backward" ? " In a backward trace these are the services the funds came from." : ""}`,
  });
  const paysInto = paysIntoNotes(t);
  const feePayer = feePayerNotes(t);
  const kept = chainRow ? services - 1 : services;
  const rows = [...busy, ...leads.slice(0, Math.max(1, kept)).map(({ l, i }) => {
    const asked = askedService(t, i);
    const possibly = feePayerAt(feePayer, i) ?? paysIntoAt(paysInto, i);
    const who = `${asked.title}${l.category ? `\n${leadCategory(l)}` : ""}\n${asked.known}${namedByCell(t, l)}${pastChainLine(l)}${lateLine(t, i)}${possibly ? `\n${possibly.cell}` : ""}`;
    const into = serviceTransfers(t, i);
    const first = into[0];
    // The address before the service's wallet: the deposit address where the service gathered it.
    const before = paidFrom(t, i);
    const txid = first?.txid ?? l.txid ?? "";
    const time = first ? first.time : l.first_time;
    return [
      who,
      `${l.address ?? first?.to.address ?? ""}${before ? `\npaid from ${before.address}` : ""}`,
      `${txid}${into.length > 1 ? `\nand ${formatInt(into.length - 1)} more in the full report` : ""}`,
      time !== null && time !== undefined ? formatUtc(time) : "not known",
      `${exactAmount(t, l.amount, l.asset)} (${isAllocated(t, l) ? "allocated" : "on-chain"})${first ? wholeLine(t, first.amount, first.whole, first.asset, into.length > 1) : ""}\n${formatShare(l.equiv, t.shareBase)} of the traced amount`,
    ];
  })];
  if (chain && chainRow) rows.splice(busy.length + before, 0, chain.row);
  if (printsWhole(rows)) out.push({ kind: "text", style: "small", text: wholeGuide(t) });
  out.push({
    kind: "table",
    columns,
    rows,
  });
  if (leads.length > Math.max(1, kept)) out.push({ kind: "text", style: "small", text: otherServices(t, leads.slice(Math.max(1, kept))) });
  chainLine();
  return out;
}

/** Said under the answer's bars: this report has no table of the leads. */
export const SHORT_ANSWER_GUIDE =
  "Shares of the traced amount. A label is a third party's lead, not proof of ownership; the full report gives each one's basis.";

/** Under the graph: this report has no table of the transfers to send the reader to. */
export function shortGraphCaption(forward: boolean): string {
  return `${forward ? "From the start on the left" : "From the sources on the left to the start on the right"}; a line is as thick as its share of the traced amount. The full report lists every transfer.`;
}

/** Said at the end: what the short report is and is not. */
export const SHORT_GUIDE = [
  "Leads are leads, not proof. A name on an address is a label from a third-party source or an inference from behaviour, as stated beside it, never a fact read from the blockchain. Transactions, addresses, times and amounts marked on-chain are facts anyone can look up; an amount marked allocated is a share under the trace's rule, where the traced funds were mixed with other funds.",
  "This is the short version. The full report from the same trace (Export, “Save full report (PDF)”) holds every lead and transfer, the graph, the rules behind each inference, the check of the facts and what the trace could not follow. Hand both over where you can.",
];

/** The same in fewer lines, for the tightest fit: nothing it says is left unsaid. */
export const SHORT_GUIDE_BRIEF = [
  "Leads are leads, not proof: a name on an address is a label or an inference, as stated beside it, and an allocated amount is a share under the trace's rule. This is the short version: the full report (Export, “Save full report (PDF)”) holds every lead, transfer and rule and the check of the facts. Hand both over where you can.",
];

/** The most characters of one note the short report prints, and the most notes: the rest is in the full
 * report, and it says so. */
export const SHORT_NOTE_MAX = 400;
export const SHORT_NOTES = 3;

/** The notes the person chose to print, as far as two pages hold them. */
function shortNotes(t: Trace, ctx: TraceContext): Block[] {
  const all = noteBlocks(t, ctx);
  const notes = all.filter((b) => b.kind === "note");
  const cut = notes.slice(0, SHORT_NOTES).map((b) => {
    const letters = [...b.text.trim()];
    return letters.length > SHORT_NOTE_MAX ? { ...b, text: `${letters.slice(0, SHORT_NOTE_MAX).join("").trimEnd()}… (the rest is in the full report)` } : b;
  });
  const left = notes.length - cut.length;
  return [
    ...all.filter((b) => b.kind === "heading"),
    ...cut,
    ...(left > 0 ? [{ kind: "text", style: "small", text: `${formatInt(left)} more note${left === 1 ? " is" : "s are"} in the full report.` } as Block] : []),
  ];
}

/** The short report on one trace. */
export function shortReport(
  view: AnyTrace,
  ctx: TraceContext = {},
  generatedAt = new Date(),
  fit: ShortFit = SHORT_FITS[0]!,
  picture: ShortPicture = "none",
  /** The answer's box and bars may go over the page, `all`: any box may, where nothing else holds
   * the report to its two pages. */
  flow: boolean | "all" = false,
  /** The graph smaller, up to 1: the smallest size that still reads. */
  small = 0,
): ReportDoc {
  const t = toTrace(view);
  const title = "Short trace report";
  // A saved or followed trace knows it from the trail it carries (ADR-0098).
  const past = ctx.past ?? pastByTrail(t);
  const known = past === null || past === "chain";
  const blocks: Block[] = [
    {
      kind: "cover",
      title,
      // The payment's address and transaction stand in full right under the cover.
      subtitle: ctx.heading ?? `${t.direction === "forward" ? "Forward" : "Backward"} trace on ${CHAIN_NAMES[t.chain]}`,
      meta: [
        ...(ctx.caseTitle ? [{ label: "Case", value: ctx.caseTitle }] : []),
        { label: "Chain", value: CHAIN_NAMES[t.chain] },
        { label: "Direction", value: t.direction === "forward" ? "Forward" : "Backward" },
        { label: "Traced", value: t.source.view.generated_at ? formatUtc(t.source.view.generated_at) : "not recorded" },
        { label: "Report made", value: formatUtc(generatedAt.getTime() / 1000) },
        ...madeWithMeta(ctx.app),
      ],
    },
    // The payment the trace is about, first: when, how much, who paid whom, in which transaction.
    ...paymentBlocks(t, { short: true }),
    // The details the person making the report gave, as in the full report (ADR-0068).
    ...aboutBlocks(ctx.about),
  ];
  // Warnings are in no part: what the trace could not finish is said first, as in the full report.
  blocks.push(...importedBlocks(ctx.imported));
  for (const n of partialNotes(t)) blocks.push({ kind: "text", text: n, style: "warn" });
  for (const n of otherLimitNotes(t)) blocks.push({ kind: "text", text: n });
  blocks.push(...pastServiceBlocks(t, past));
  blocks.push(...matchedStartBlocks(ctx.matched));
  blocks.push(...statBlocks(t, factsFigure(ctx), !amountAbove(t)));
  // The urgent part, on page one: a token that can still be frozen (ADR-0084).
  blocks.push(...freezeRouteBlocks(t, ctx.freeze));
  // ADR-0066: a busy wallet at the start is the first thing a reader must know; the basis line is in
  // the full report.
  blocks.push(...busyStartBlocks(t).filter((b) => !(b.kind === "text" && b.style === "small")));
  // Where the answer has no room to stay on one page, what to report first is said once, right above.
  blocks.push(...answerBlocks(t, { level: 2, text: "The answer" }, SHORT_ANSWER_GUIDE, past, flow === false));
  const graph = picture === "none" ? [] : graphBlocks(t, null, true).map((b): Block => (b.kind === "graph" ? { ...b, caption: [shortGraphCaption(t.direction === "forward")], ...(small ? { small } : {}) } : b));
  // Who got the other coin of a swap, all in one small line: the full report names each address.
  const swapped = past === null ? swapPayeeNotes(t) : [];
  const swapLine = swapPayeesLine(t, swapped, true);
  if (swapLine) blocks.push({ kind: "text", style: "small", text: swapped.length > 1 ? `${swapLine} The full report names them.` : swapLine });
  if (picture === "answer") blocks.push(...graph);
  // The look one step past a sweep is a lead beside the answer: after it, never in its place on page one.
  blocks.push(...lookBlocks(ctx.look));
  // ADR-0098: possibly a service on the way, in its one sentence; the full report has the rest.
  blocks.push(...payoutChainBlocks(t).filter((b) => b.kind === "heading" || (b.kind === "text" && b.style === "warn")));
  // ADR-0100: possibly an address at a named exchange, in its one sentence.
  if (known) blocks.push(...paysIntoBlocks(t).filter((b) => b.kind === "heading" || (b.kind === "text" && b.style === "warn")));
  // ADR-0150: possibly a deposit address, by who pays its fees: its short words, the lender and the loan.
  if (known) blocks.push(...feePayerBlocks(t).filter((b) => b.kind !== "text" || b.style === "warn"));
  // ADR-0104, ADR-0125: a payment into a swap service, in its one sentence.
  blocks.push(...swapBlocks(t).filter((b) => b.kind === "heading" || (b.kind === "text" && b.style === "warn")));
  // ADR-0134: the payment out possibly made for a payment into a swap service, in its one sentence and its ids.
  if (known) blocks.push(...payoutMatchBlocks(t).filter((b) => b.kind !== "text" || b.style === "warn"));
  // Sanctions labels' listing dates, as in the full report.
  blocks.push(...listingBlocks(t));
  // The traces followed on from it are in the full report only (ADR-0074): said, never left out unsaid.
  const followed = ctx.followed ?? [];
  if (followed.length > 0)
    blocks.push({
      kind: "text",
      style: "bold",
      text: `The person making this report followed ${formatInt(followed.length)} more trace${followed.length === 1 ? "" : "s"} on from points of this one (${followed.map((f) => `trace ${f.n} from ${f.from}`).join("; ")}). Each is its own result, not part of this answer; the full report has them.`,
    });
  // The investigator's pictures are in the full report only (ADR-0075): said in one line.
  const pictures = [...(ctx.pictures ?? []), ...followed.flatMap((f) => f.pictures ?? [])].filter((p) => !p.left_out).length;
  if (pictures > 0)
    blocks.push({
      kind: "text",
      style: "small",
      text: `The full report has ${formatInt(pictures)} picture${pictures === 1 ? "" : "s"} of this trace's views taken by the person making this report, each with what it shows and its fingerprint.`,
    });
  // Who to ask comes before the route: it is what the reader does next, and its table fills the
  // first page where a route, kept whole, would leave it half empty.
  if (past !== "service" && past !== "chain") blocks.push(...shortRequestBlocks(t, fit.services, fit.one));
  const guide: Block[] = [
    { kind: "heading", level: 2, text: "How to read this" },
    shortFactsBlock(t, ctx),
    ...(warnsOfRecovery(t, past) ? [{ kind: "text", style: "small", text: RECOVERY_SCAM } as Block] : []),
    ...(fit.brief ? SHORT_GUIDE_BRIEF : SHORT_GUIDE).map((text): Block => ({ kind: "text", style: "small", text })),
  ];
  if (fit.guideFirst) blocks.push(...guide);
  if (picture === "first") blocks.push(...graph);
  const lead = shortRouteLead(t);
  const route = lead !== null ? routeSteps(t, lead, Math.max(1, fit.steps), true) : null;
  if (lead !== null && route && fit.steps === 0) {
    const l = t.leads[lead]!;
    const whole = routeSteps(t, lead, Number.MAX_SAFE_INTEGER, true)!;
    const first = whole.steps[0]!.point;
    const last = whole.steps[whole.steps.length - 1]!.point;
    const at = (p: typeof first) => (p.address ? `${p.name} (${p.address})` : p.name);
    // The tightest fit says it right under who to ask, without a heading of its own.
    const tightest = fit.brief === true && fit.services === 0;
    const changed = routeChanges(t, lead);
    const guessed = routeInferred(t, lead);
    const became = `${changed.length > 0 ? ` On the way ${changed.join("; then ")}.` : ""}${guessed ? ` ${guessed}.` : ""}`;
    if (!tightest) blocks.push({ kind: "heading", level: 2, text: "The main route" });
    blocks.push({
      kind: "text",
      // Named in full right above by the tightest fit: not a second time.
      text:
        tightest && lead === largestService(t)
          ? `The funds ${t.direction === "backward" ? "came from it" : "reached it"} by ${whole.counted}.${became}${changed.length > 0 ? " The full report pictures each." : " The full report pictures each with its transaction, amount and time."}`
          : `The route ${t.direction === "backward" ? "from" : "to"} the lead “${l.title}” (${formatShare(l.equiv, t.shareBase)} of the traced amount) runs from ${at(first)} to ${at(last)}: ${whole.counted}.${became} The full report pictures each with its transaction, amount and time.`,
    });
  } else if (lead !== null && route) {
    blocks.push({ kind: "heading", level: 2, text: "The main route" });
    blocks.push({
      kind: "route",
      title: routeTitle(t, lead),
      steps: route.steps,
      notes: route.notes,
    });
    blocks.push({
      kind: "text",
      style: "small",
      text: "Solid arrow: the transfer and its amount are on-chain facts. Dashed arrow: something in it is not: an inferred step, a swap or cross-chain link, or an allocated amount.",
    });
  }
  if (picture === "last") blocks.push(...graph);
  // A look-alike address at the start (ADR-0059) is a caution a reader must not miss: the fact,
  // both addresses, the inferred reading and its limits; the list of movements is in the full report.
  blocks.push(...lookalikeBlocks(t).filter((b) => b.kind !== "list"));
  blocks.push(...shortNotes(t, ctx));
  if (!fit.guideFirst) blocks.push(...guide);
  // Only the answer's own box may go over a page with its bars: a warning does so only as the last resort.
  const answer = blocks.findIndex((b) => b.kind === "callout" && b.tone === "info");
  const laid = flow ? blocks.map((b, i): Block => (b.kind === "bars" || (b.kind === "callout" && (i === answer || flow === "all")) ? { ...b, flow: true } : b)) : blocks;
  return finishReport(title, generatedAt, ctx.app ?? t.source.view.data?.app_version ?? null, laid);
}
