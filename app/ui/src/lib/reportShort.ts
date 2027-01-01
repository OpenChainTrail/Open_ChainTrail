// The short report (ADR-0061, ADR-0167): a trace on two pages, to hand over (to an exchange, a bank, a
// lawyer) beside the full report. Page one is complete by itself: the payment, the answer in a sentence with a
// row for each place, who to ask with every address, and what to know before relying on it. Page two has the
// way of the largest part, its steps numbered. Every fact, figure and caution is the full report's own:
// the short report leaves things out and says so, and it states nothing the full report does not.

import { CHAIN_NAMES } from "./assets";
import { busyHeadline, busyStartNote, busyStoppedText, stoppedAtStart } from "./busyStart";
import { isDemo } from "./demo";
import { exactAmount, otherLimitNotes, partialNotes } from "./export";
import { feePayerAt, feePayerNotes } from "./feePayer";
import { formatInt, formatShare, formatUtc, plural } from "./format";
import { freezeRouteBlocks } from "./freezeRoute";
import type { AnyTrace } from "./graph";
import { listedCustomerText } from "./labelNotes";
import { lateCell } from "./late";
import { linkedNotes, linksText } from "./links";
import { CONFIDENCE_NAMES } from "./meaning";
import { type MLead, type Trace, isAllocated, saysConfidence, toTrace } from "./model";
import { moneyAnswer } from "./storyMoney";
import { nameQualityNote, namedByCell } from "./namedBy";
import { nameInTitle, shortLabel } from "./names";
import { nextSteps, type PastService, RECOVERY_SCAM, endsAtSame, pastByTrail, warnsOfRecovery } from "./nextSteps";
import { paysIntoAt, paysIntoNotes } from "./paysInto";
import { payoutChainNotes } from "./payoutChain";
import { aboutBlocks } from "./reportAbout";
import {
  type AnswerRow,
  type Block,
  type ReportDoc,
  type TraceContext,
  busyStartBlocks,
  factsFigure,
  feePayerBlocks,
  finishReport,
  importedBlocks,
  lookBlocks,
  lookalikeBlocks,
  madeWithMeta,
  matchedStartBlocks,
  nameNotChecked,
  noteBlocks,
  pastServiceBlocks,
  payoutMatchBlocks,
  paysIntoBlocks,
  swapBlocks,
} from "./report";
import { askedService, busyStartAsk, busyStartRows, graphBlocks, listingBlocks, nothingFollowed, outcomeTone, payoutChainRows, routeChanges, routeInferred, routeSteps, routeTitle, statBlocks } from "./reportParts";
import { paymentBlocks, wholeAmount, wholeWords } from "./reportPayment";
import { mainRouteLead } from "./reportSections";
import { paidFrom, serviceTransfers } from "./routeTable";
import { type StoryAnswer, answerDocumentNote, leadCanBeAsked, limitSaid, sharesNote, storyAnswer } from "./story";
import { headRow, nameCaution, placeName, placeRows, sharesCaution } from "./shortAnswer";
import { swapPayeeNotes, swapPayeesLine } from "./swapPayees";

/** The pages the short report is laid out to fit. */
export const SHORT_PAGES = 2;

/** How much of the route and how many addresses to ask about a short report shows. */
export interface ShortFit {
  steps: number;
  services: number;
  /** Page two starts where page one is complete: not where the person's details or warnings fill it. */
  split?: boolean;
  /** The cautions a line each, their whole words left to the full report: the last thing given up. */
  brief?: boolean;
  /** What the report is, without a heading over it: where page one would lose an address to ask about for it. */
  bare?: boolean;
}

/** Addresses to ask about, at most: page one holds no more beside what must stand on it. */
export const SHORT_ASKED = 7;
/** Steps of the route, from the roomiest down; 0 tells it in words. */
export const SHORT_STEPS = [8, 6, 5, 4, 3, 2, 1, 0];

/** Where a page one that is complete by itself cannot be had, from the roomiest to the tightest (`shortPdf`). */
export const SHORT_FITS: ShortFit[] = [
  ...[4, 3, 2, 1].flatMap((steps) => [3, 2, 1].map((services) => ({ steps, services }))),
  { steps: 0, services: 1, bare: true },
  { steps: 2, services: 1, brief: true, bare: true },
  { steps: 0, services: 1, brief: true, bare: true },
];

/** Whether the short report has the trace's graph, on page two. */
export type ShortPicture = "last" | "none";

function byEquivDesc(a: MLead, b: MLead): number {
  return b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0;
}

/** Whether the facts were checked, in plain words, with what to do before handing it over. `bad`: a check that
 * found a wrong fact, which a reader must not miss. */
export function shortFacts(t: Trace, ctx: TraceContext, demo = isDemo()): { line: string; text: string; bad: boolean } {
  const f = factsFigure(ctx);
  const name = nameNotChecked(t, ctx);
  const detail = name ? `${f.detail} ${name}` : f.detail;
  const said: Record<string, string> = {
    Checked: "",
    "Wrong facts": " Run the trace again in OpenChainTrail before handing anything over.",
    "Partly checked": " The full report lists what could not be checked.",
    // Every fact of the answer checked, the rest not: said as that, and what a full check adds.
    "Answer's facts checked": " “Verify facts” in OpenChainTrail checks every fact the trace read.",
    "Payment checked": " Hand this over now; “Verify facts” in OpenChainTrail checks every fact, and a copy made after it can follow.",
    // Both ways of it: no check was run, or one that could check nothing. A theft does not wait
    // for a check that may take most of an hour: hand it over, the checked copy follows.
    "Not checked": " Hand it over now; one checked with “Verify facts” can follow.",
  };
  const then = said[f.value] ?? " Run “Verify facts” in OpenChainTrail and save the report again.";
  // The demo's report is not to be handed over at all (its first page says so): no advice on
  // what to do before handing it over.
  return { line: `Were the facts checked? ${f.value}.`, text: demo ? detail : `${detail}${then}`, bad: f.value === "Wrong facts" || f.value === "Result differs" };
}

/** A check that found a wrong fact, or a result that differs: in red, before the answer, never a line among others. */
export function factsWarning(t: Trace, ctx: TraceContext): Block[] {
  const f = shortFacts(t, ctx);
  return f.bad ? [{ kind: "callout", tone: "bad", text: `${f.line} ${f.text}` }] : [];
}

/** The answer at a glance: one sentence, how much that is and how it is known, and a row for each place. */
export function answerBlock(t: Trace, past: PastService = null): Block {
  const a = storyAnswer(t);
  const busy = busyStartNote(t);
  // Nothing was followed past a busy address paid: what to report is the answer, with no share to say.
  if (busy && past === null && stoppedAtStart(t, busy)) return { kind: "answer", text: busyHeadline(busy, false), figure: busyStoppedText(t, false), rows: [] };
  const money = moneyAnswer(t, a, { past, own: false });
  const places = placeRows(t, a);
  const head = money && !a.way ? headRow(places, money.figure.share) : null;
  const known = (r: (typeof places)[number]) => (r.claim && r.claim.kind !== "fact" ? `${r.claim.kind === "attribution" ? "label" : "inferred"}, ${CONFIDENCE_NAMES[r.claim.confidence].toLowerCase()} confidence` : null);
  const permille = (x: bigint) => (a.total > 0n ? Number((x * 1000n) / a.total) : 0);
  const rows: AnswerRow[] = places.map((r) => ({
    name: r.name,
    detail: [r.kind, r.sub, r === head ? null : known(r)].filter(Boolean).join(", "),
    share: r.share,
    permille: permille(r.equiv),
    amount: r.amount,
    tone: outcomeTone(r.outcome),
  }));
  if (a.rest > 0n) rows.push({ name: "Fees and amounts too small to follow", detail: "", share: formatShare(a.rest, a.total), permille: permille(a.rest), amount: "", tone: "rest" });
  const limit = a.outcomes[0]?.group === "open" ? limitSaid(t) : null;
  if (!money) return { kind: "answer", text: a.short, figure: a.headline === a.short ? null : a.headline, rows };
  const mark = head ? known(head) : null;
  // ADR-0066: past a busy address paid every share is an estimate, and that address comes first.
  const first = busy && past === null ? "An estimated share, past a busy wallet: report the address paid first." : null;
  return { kind: "answer", text: money.short, figure: [`${money.figure.amount}: ${money.figure.share}${mark ? ` (${mark})` : ""}.`, first, limit].filter(Boolean).join(" "), rows };
}

/** An address with at least this share of the traced amount is named here, however few entries the page
 * has room for: it is never "smaller". */
export const ASK_SHARE_PCT = 5;

const isLargeShare = (t: Trace, equiv: bigint) => equiv * 100n >= t.shareBase * BigInt(ASK_SHARE_PCT);

/** An address to ask about: every lead at it that a service can be asked of. */
export interface Asked {
  leads: { l: MLead; i: number }[];
  equiv: bigint;
}

/** The addresses to ask about, in the order to ask: every one at the company that got the most, whatever its
 * share, then the others by share. */
export function askedPlaces(t: Trace, wanted: (l: MLead) => boolean): Asked[] {
  const by = new Map<string, Asked>();
  t.leads.forEach((l, i) => {
    if (!leadCanBeAsked(t, i) || !wanted(l)) return;
    // Two assets at one address are not added up.
    const key = `${l.address ?? i}|${l.asset.symbol}|${l.asset.contract ?? ""}|${l.title}`;
    const had = by.get(key) ?? by.set(key, { leads: [], equiv: 0n }).get(key)!;
    had.leads.push({ l, i });
    had.equiv += l.equiv;
  });
  const all = [...by.values()].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
  for (const a of all) a.leads.sort((x, y) => byEquivDesc(x.l, y.l));
  const first = all[0]?.leads[0]!.l;
  if (!first) return [];
  const same = new Set(endsAtSame(t, first).flat());
  return [...all.filter((a) => a.leads.some((x) => same.has(x.l))), ...all.filter((a) => !a.leads.some((x) => same.has(x.l)))];
}

export const knownAs = (t: Trace, { l, i }: { l: MLead; i: number }) => {
  const [kind = "", ...more] = askedService(t, i).known.split("; ");
  const sure = saysConfidence(l) && l.claim.kind !== "fact" && !kind.includes(" known from ") ? `, ${CONFIDENCE_NAMES[l.confidence].toLowerCase()} confidence` : "";
  return [`${kind}${sure}`, ...more].join("; ");
};

/** The addresses that have no entry of their own: the large ones in words, one by one, the others counted. */
function otherAsked(t: Trace, rest: Asked[]): string {
  const large = rest.filter((x) => isLargeShare(t, x.equiv));
  const said = large.map((x) => {
    const { l, i } = x.leads[0]!;
    return `${shortTitle(t, x.leads[0]!)} (${knownAs(t, x.leads[0]!).split(";")[0]!.toLowerCase()}), ${l.address ?? serviceTransfers(t, i)[0]?.to.address ?? "not known"}, ${formatShare(x.equiv, t.shareBase)} of the traced amount`;
  });
  const small = rest.length - large.length;
  return [
    ...(said.length > 0 ? [`Also to ask: ${said.join("; ")}. Their transactions are in the full report.`] : []),
    ...(small > 0 ? [`${formatInt(small)} smaller ${small === 1 ? "one is" : "ones are"} in the full report${large.length > 0 ? `, each under ${ASK_SHARE_PCT}%` : ""}.`] : []),
  ].join(" ");
}

/** Whose address it is and what kind of company, in the answer's own words; how it was found is in the full report. */
export function shortTitle(t: Trace, { l, i }: { l: MLead; i: number }): string {
  const p = placeName(l);
  const asked = askedService(t, i).title;
  if (asked !== l.title || !p) return asked;
  return `${p.name}${p.kind && !p.name.endsWith(")") ? ` (${p.kind})` : ""}`;
}

/** `said`: whose word the name is stands among the cautions of the same page. */
function askedBlock(t: Trace, x: Asked, n: string, said: boolean): Block {
  const { l, i } = x.leads[0]!;
  // Two coins left at one address are two leads with the same transfers into it.
  const into = [...new Map(x.leads.flatMap((y) => serviceTransfers(t, y.i)).map((r) => [r.edge, r])).values()];
  const first = into.reduce<(typeof into)[number] | undefined>((a, b) => (!a || b.amount > a.amount ? b : a), undefined);
  const possibly = feePayerAt(feePayerNotes(t), i) ?? paysIntoAt(paysIntoNotes(t), i);
  // The address before the service's wallet: the deposit address where the service gathered it.
  const before = paidFrom(t, i);
  const late = lateCell(t, i);
  const time = first ? first.time : l.first_time;
  const amount = x.leads.reduce((s, y) => s + y.l.amount, 0n);
  const shared = x.leads.some((y) => isAllocated(t, y.l));
  const whole = first ? wholeAmount(t, first.amount, first.whole, first.asset) : null;
  const txid = first?.txid ?? l.txid;
  const line = (label: string, text: string | null | undefined | false) => (text ? [{ label, text }] : []);
  return {
    kind: "place",
    n,
    title: shortTitle(t, x.leads[0]!),
    figure: `${exactAmount(t, amount, l.asset)} · ${formatShare(x.equiv, t.shareBase)}`,
    address: l.address ?? first?.to.address ?? null,
    meta: [
      `${knownAs(t, x.leads[0]!)}${said ? "" : namedByCell(t, l)}`,
      shared ? "amount is a share, the money was mixed (allocated)" : "amount on-chain",
      ...(time !== null && time !== undefined ? [formatUtc(time)] : []),
    ].join(" · "),
    lines: [
      ...line(t.direction === "backward" ? "Paid out by" : "Paid in by", txid && `${txid}${into.length > 1 ? ` (the largest of ${formatInt(into.length)} transfers)` : ""}${whole ? `, ${wholeWords(t)} ${whole}` : ""}`),
      ...line("Paid from", before && `${before.address}: the deposit address, if the service gathered it into the wallet above`),
      ...line("Late", late),
      ...line("Possibly", possibly?.cell),
      ...line("Caution", l.pastChain && "past a possible payout chain: may be another person's payment"),
    ],
  };
}

/** Who to ask for records: an entry for each address at a service, with the payment into it. */
export function shortRequestBlocks(t: Trace, services: number, brief = false): Block[] {
  const main = askedPlaces(t, (l) => !l.pastChain);
  const beyond = askedPlaces(t, (l) => l.pastChain === true);
  // Past a possible payout chain it may be another person's payment: here only where there is nothing else.
  const asked = main.length > 0 ? main : beyond;
  const paid = busyStartRows(t);
  // The address before a possible payout chain comes first where most of the money went through it, or where no
  // other service was reached; else it stands among the cautions, in full.
  const chains = payoutChainRows(t).filter((c) => main.length === 0 || c.share > main[0]!.equiv);
  const shown = asked.slice(0, Math.max(1, services - paid.length - chains.length));
  // The name of the answer's own end is explained in "What to know": not at each of its addresses again.
  const top = asked === main && asked[0] && storyAnswer(t).outcomes[0]?.leads.includes(asked[0].leads[0]!.i) ? asked[0].leads[0]!.l : null;
  const same = new Set(top ? endsAtSame(t, top).flat() : []);
  const names = new Set(shown.map((x) => { const s = askedService(t, x.leads[0]!.i).title; return shortLabel(nameInTitle(s) ?? s); }));
  const one = names.size === 1 && paid.length === 0 && chains.length === 0 ? [...names][0]! : null;
  const out: Block[] = [{ kind: "heading", level: 2, text: `Who to ask${one && one.length < 40 && nameInTitle(askedService(t, shown[0]!.leads[0]!.i).title) ? `: ${one}` : ""}` }];
  if (paid.length > 0) out.push({ kind: "text", text: busyStartAsk(t, asked.length > 0) });
  if (asked.length + paid.length + chains.length === 0) {
    const possibly = [...new Set([...feePayerNotes(t), ...paysIntoNotes(t)].map((x) => x.found.entity))];
    out.push({ kind: "text", text: possibly.length > 0 ? `Ask ${possibly.join(" and ")} about the address above: it is possibly an address there (inferred). No label or behaviour names another service.` : "No company was identified. If one is, you can contact them to confirm the wallet and ask about next steps." });
    // As on the answer page: money that has not moved on is the urgent thing to say.
    const end = t.leads[storyAnswer(t).outcomes[0]?.leads[0] ?? -1];
    if (end?.address && t.direction === "forward" && !end.swapped && !end.pastChain && nextSteps(t, end, null).kind === "at_rest")
      out.push({ kind: "text", style: "bold", text: `The money at ${end.address} is still there, so a freeze may still be possible. Act quickly: it can move at any time.` });
    return out;
  }
  if (asked.length > 0)
    out.push({
      kind: "text",
      style: "small",
      text: brief ? "Ask for the account behind each address, and to confirm the address is theirs. It usually takes an official request or a court order." : `Ask for the account behind each address, and to confirm the address is theirs: a label is not proof and an inferred service is a guess from behaviour. A company usually says who holds an account only on an official request or a court order.${t.direction === "backward" ? " In a backward trace these are the services the funds came from." : ""}`,
    });
  let n = 0;
  const row = ([who, address, txid, time, amount]: string[]): Block => {
    const [title = "", meta = ""] = who!.split("\n");
    return { kind: "place", n: String((n += 1)), title: title || "The address paid", figure: amount!, address: address || null, meta: [meta, time].filter(Boolean).join(" · "), lines: [{ label: "Paid in by", text: txid! }] };
  };
  out.push(...paid.map(row), ...chains.map((c) => row(c.row)));
  if (asked === beyond && chains.length > 0 && asked.length > 0) out.push({ kind: "text", text: "Ask these only once it is ruled out that the chain is a service's: they may be other people's payments." });
  out.push(...shown.map((x) => askedBlock(t, x, String((n += 1)), main.length > 0 && same.has(x.leads[0]!.l))));
  if (asked.length > shown.length) out.push({ kind: "text", style: "small", text: otherAsked(t, asked.slice(shown.length)) });
  return out;
}

/** What lies past a possible payout chain, on page two: worth asking only if the chain is one person's. */
function beyondBlocks(t: Trace): Block[] {
  const beyond = askedPlaces(t, (l) => l.pastChain === true);
  if (beyond.length === 0 || askedPlaces(t, (l) => !l.pastChain).length === 0) return [];
  const share = formatShare(payoutChainRows(t).reduce((s, c) => s + c.share, 0n), t.shareBase);
  return [
    { kind: "heading", level: 2, text: "Smaller amounts, if the payout chain was one person's" },
    { kind: "text", style: "small", text: `Only worth asking if the ${share} turns out not to be a service's payments to other people. ${otherAsked(t, beyond)}` },
  ];
}

/** The most characters of what stands behind a name: page one has to hold every address too. */
const OPENING = 330;

/** The whole sentences a text opens with, and where the rest is. */
function opening(text: string): string {
  if (text.length <= OPENING) return text;
  const said = text.match(/.+?[.!?](?= |$)\s*/g) ?? [text];
  let out = said[0]!;
  for (const s of said.slice(1)) {
    if (out.length + s.length > OPENING) break;
    out += s;
  }
  return `${out.trim()} The full report has the rest.`;
}

/** What to know before relying on the answer, a line each with its whole words. */
export function shortCautions(t: Trace, ctx: TraceContext, past: PastService, a: StoryAnswer = storyAnswer(t)): { line: string; text: string }[] {
  const known = past === null || past === "chain";
  const busy = busyStartNote(t);
  const atStart = past === null && stoppedAtStart(t, busy);
  const document = answerDocumentNote(t, a);
  const quality = known ? nameQualityNote(t) : null;
  const name = known && !atStart && !a.way ? nameCaution(t, a.outcomes[0]?.leads[0]) : null;
  const first = (x: string) => /^.+?\.(?= |$)/.exec(x)?.[0] ?? x;
  const cut = (x: string) => ({ line: first(x), text: x.slice(first(x).length).trim() });
  const facts = shortFacts(t, ctx);
  const mixed = atStart ? null : sharesCaution(sharesNote(t));
  return [
    ...(name ? [{ line: name.line, text: [opening(quality && name.text.startsWith(quality) ? quality : name.text), document].filter(Boolean).join(" ") }] : []),
    ...(!name && document ? [{ line: "The name rests on the same record as this case.", text: document }] : []),
    ...(quality && !name?.text.startsWith(quality) ? [cut(quality)] : []),
    ...(known ? linkedNotes(t).map((x) => cut(linksText([x]))) : []),
    ...payoutChainNotes(t).map((n) => ({
      line: `${formatShare(n.leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n), t.shareBase)} may be other people's money (inferred, ${n.found.claim.kind === "inference" ? n.found.claim.confidence : "low"} confidence).`,
      text: `From ${n.found.address} on it went through what is possibly a service's payout chain (inferred). If it is one, the ${plural(n.leads.length, "end")} after it ${n.leads.length === 1 ? "is that service's payment" : "are that service's payments"} to other people. Find out who runs that address first.`,
    })),
    ...(mixed ? [mixed] : []),
    ...(t.source.kind === "account" && t.source.view.lookalike ? [{ line: "An address here looks almost like another one.", text: `${t.source.view.lookalike.address} is possibly there to deceive (inferred, low confidence): compare it with ${t.source.view.lookalike.like} whole, not only the start and the end.` }] : []),
    ...(facts.bad ? [] : [{ line: facts.line, text: facts.text }]),
  ];
}

/** What the report is and how far to rely on it, under its title: a line each, calm (ADR-0186). */
export const SHORT_ABOUT_HEADING = "What this is";
export const SHORT_ABOUT =
  "This report follows money on the public blockchain. Transfers are facts anyone can look up. A name on an address is a lead, not proof of who owns it. “Inferred” is worked out by a rule; “allocated” is an estimated share of mixed money.";

export const SHORT_FULL =
  "This is the short version. The full report from the same trace (Export, “Save full report (PDF)”) has every place and transfer, the rules behind each inference, the check of the facts and what the trace could not follow. Hand both over where you can.";

/** The same where two pages are full. */
export const SHORT_FULL_BRIEF = "This is the short version: the full report (Export, “Save full report (PDF)”) has the rest. Hand both over where you can.";

/** Under the graph: this report has no table of the transfers to send the reader to. */
export function shortGraphCaption(forward: boolean): string {
  return `${forward ? "From the start on the left" : "From the sources on the left to the start on the right"}; a line is as thick as its share of the traced amount. The full report lists every transfer.`;
}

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
  fit: ShortFit = { steps: SHORT_STEPS[0]!, services: SHORT_ASKED, split: true },
  picture: ShortPicture = "none",
  /** The graph smaller, up to 1: the smallest size that still reads. */
  small = 0,
): ReportDoc {
  const t = toTrace(view);
  const title = "Short trace report";
  // A saved or followed trace knows it from the trail it carries (ADR-0098).
  const past = ctx.past ?? pastByTrail(t);
  const known = past === null || past === "chain";
  const traced = `${CHAIN_NAMES[t.chain]}, ${t.direction === "forward" ? "forward" : "backward"}`;
  const blocks: Block[] = [
    {
      kind: "cover",
      slim: true,
      title,
      subtitle: `${traced} · made ${formatUtc(generatedAt.getTime() / 1000)}`,
      meta: [...(ctx.caseTitle ? [{ label: "Case", value: ctx.caseTitle }] : []), ...(ctx.heading ? [{ label: "Trace", value: ctx.heading }] : [])],
    },
    ...(fit.bare ? [] : [{ kind: "heading", level: 2, text: SHORT_ABOUT_HEADING } as Block]),
    { kind: "text", style: "small", text: SHORT_ABOUT },
    // The payment the trace is about: when, how much, who paid whom, in which transaction.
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
  blocks.push(...factsWarning(t, ctx));
  // The urgent part, on page one: a token that can still be frozen (ADR-0084).
  blocks.push(...freezeRouteBlocks(t, ctx.freeze));
  // ADR-0066: a busy wallet at the start is the first thing a reader must know; the basis line is in
  // the full report.
  const answer = answerBlock(t, past);
  const alone = answer.kind === "answer" && answer.rows.length === 0;
  if (!alone) blocks.push(...busyStartBlocks(t).filter((b) => !(b.kind === "text" && b.style === "small")));
  // The listing opens the answer (ADR-0165).
  const listed = listedCustomerText(t);
  if (listed) blocks.push({ kind: "text", text: listed, style: "warn" });
  blocks.push(answer);
  // Whether the facts were checked stands with the answer it is about, on page one: never last in a list.
  const facts = shortFacts(t, ctx);
  if (!facts.bad) blocks.push({ kind: "text", style: "small", text: `${facts.line} ${facts.text}`.trim() });
  // Who got the other coin of a swap, all in one small line: the full report names each address.
  const swapped = past === null ? swapPayeeNotes(t) : [];
  const swapLine = swapPayeesLine(t, swapped, true);
  if (swapLine) blocks.push({ kind: "text", style: "small", text: swapped.length > 1 ? `${swapLine} The full report names them.` : swapLine });
  // ADR-0104, ADR-0125, ADR-0134: a payment into a swap service and the payment out, in one sentence and the ids.
  const swaps = swapBlocks(t).filter((b) => b.kind !== "text" || b.style === "warn");
  const payouts = known ? payoutMatchBlocks(t).filter((b) => b.kind !== "text" || b.style === "warn") : [];
  // ADR-0100, ADR-0150: possibly an address at a named exchange, by its own payments or by who pays its fees.
  const possibly = known ? [...paysIntoBlocks(t), ...feePayerBlocks(t)].filter((b) => b.kind !== "text" || b.style === "warn") : [];
  blocks.push(...swaps, ...payouts, ...possibly);
  // The look one step past a sweep is a lead beside the answer: after it, never in its place on page one.
  blocks.push(...lookBlocks(ctx.look));
  if (past !== "service" && past !== "chain") blocks.push(...shortRequestBlocks(t, fit.services, fit.brief));
  const cautions = shortCautions(t, ctx, past).filter((x) => x.line !== facts.line);
  // No heading over nothing.
  if (cautions.length > 0)
    blocks.push(
      { kind: "heading", level: 2, text: "What to know before relying on this" },
      { kind: "points", items: fit.brief ? cautions.map((x) => ({ line: x.line, text: x.text.includes("payout chain") ? x.text : "" })) : cautions },
    );
  if (fit.split) blocks.push({ kind: "pagebreak" });

  // ---- page two ---------------------------------------------------------------------------------
  blocks.push(...shortRoute(t, fit.steps));
  if (picture === "last") blocks.push(...graphBlocks(t, null, true).map((b): Block => (b.kind === "graph" ? { ...b, caption: [shortGraphCaption(t.direction === "forward")], ...(small ? { small } : {}) } : b)));
  if (known) blocks.push(...beyondBlocks(t));
  // Sanctions labels' listing dates, as in the full report.
  blocks.push(...listingBlocks(t));
  // A look-alike address at the start (ADR-0059) is a caution a reader must not miss: the fact,
  // both addresses, the inferred reading and its limits; the list of movements is in the full report.
  blocks.push(...lookalikeBlocks(t).filter((b) => b.kind !== "list"));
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
  blocks.push(...shortNotes(t, ctx));
  const app = madeWithMeta(ctx.app)[0];
  const steps = t.flows.length === 0 ? nothingFollowed(t).long : `It followed ${followedText(t, ctx)}.`;
  blocks.push(
    ...(warnsOfRecovery(t, past) ? [{ kind: "text", text: RECOVERY_SCAM } as Block] : []),
    { kind: "text", style: "small", text: `Traced ${t.source.view.generated_at ? formatUtc(t.source.view.generated_at) : "at a time not recorded"}${app ? ` with ${app.value.startsWith("OpenChainTrail") ? app.value : `OpenChainTrail ${app.value}`}` : ""}. ${steps}${fit.brief ? ` ${SHORT_FULL_BRIEF}` : ""}` },
    ...(fit.brief ? [] : [{ kind: "text", style: "small", text: SHORT_FULL } as Block]),
  );
  return finishReport(title, generatedAt, ctx.app ?? t.source.view.data?.app_version ?? null, blocks);
}

/** "12 transfers: 5 leads, up to 3 steps from the start, 2021-05-08 to 2021-05-28", the full report's own figure. */
function followedText(t: Trace, ctx: TraceContext): string {
  const stats = statBlocks(t, factsFigure(ctx))[0];
  const x = stats?.kind === "stats" ? stats.items.find((i) => i.label === "Followed") : undefined;
  return x ? `${x.value}: ${x.detail}` : plural(t.flows.length, "transfer");
}

/** The way of the largest part: its steps drawn, or in words where there is no room. */
function shortRoute(t: Trace, steps: number): Block[] {
  const lead = mainRouteLead(t);
  const route = lead !== null ? routeSteps(t, lead, Math.max(1, steps), true) : null;
  if (lead === null || !route) return [];
  const l = t.leads[lead]!;
  const back = t.direction === "backward";
  const heading: Block = { kind: "heading", level: 2, text: `${back ? "Where the largest part came from" : "How the largest part got there"}` };
  if (steps > 0)
    return [
      heading,
      { kind: "route", title: routeTitle(t, lead), steps: route.steps, notes: route.notes },
      {
        kind: "text",
        style: "small",
        text: "Solid arrow: the transfer and its amount are on-chain facts. Dashed arrow: something in it is not: an inferred step, a swap or cross-chain link, or an allocated amount.",
      },
    ];
  const whole = routeSteps(t, lead, Number.MAX_SAFE_INTEGER, true)!;
  const [first, last] = [whole.steps[0]!.point, whole.steps[whole.steps.length - 1]!.point];
  const at = (p: typeof first) => (p.address ? `${p.name} (${p.address})` : p.name);
  const changed = routeChanges(t, lead);
  const guessed = routeInferred(t, lead);
  return [
    heading,
    {
      kind: "text",
      text: `The route ${back ? "from" : "to"} “${l.title}” (${formatShare(l.equiv, t.shareBase)} of the traced amount) runs from ${at(first)} to ${at(last)}: ${whole.counted}.${changed.length > 0 ? ` On the way ${changed.join("; then ")}.` : ""}${guessed ? ` ${guessed}.` : ""} The full report pictures each with its transaction, amount and time.`,
    },
  ];
}
