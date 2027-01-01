// The report on one trace as a PDF or a web page (ADR-0192): the answer on its first page, then only what a
// company needs to find the payments. Everything else the trace found is in the Excel report and the CSV export.
// Warnings are never left out: what limits the trace stands under its answer, before the picture.

import { busyStartNote, stoppedAtStart } from "./busyStart";
import { plural } from "./format";
import { freezeRouteBlocks } from "./freezeRoute";
import type { AnyTrace } from "./graph";
import { listedCustomerText } from "./labelNotes";
import { linkedNotes, linksText } from "./links";
import { CRIME_CATEGORIES, categoryName } from "./meaning";
import { type MLead, type Trace, severalStarts, toTrace, traceLabels } from "./model";
import { nameQualityNote } from "./namedBy";
import { shortLabel } from "./names";
import { RECOVERY_SCAM, pastByTrail, warnsOfRecovery } from "./nextSteps";
import { exactAmount, otherLimitNotes, partialNotes } from "./export";
import { payoutChainNotes } from "./payoutChain";
import { aboutBlocks, aboutTrimmed } from "./reportAbout";
import { type Company, LINES_SHOWN, PAYMENTS_SHOWN, type Payment, type Way, biggestWay, companies, largestPayments, leadBlock, nextBlock, payBlock, paymentsAt, splitBlock, stripBlock, sureText, timeWords, unnamedEnds, wordsNote } from "./reportAnswer";
import { factsWarning } from "./reportShort";
import { listingBlocks, reportName, requestBlocks } from "./reportParts";
import { paymentBlocks } from "./reportPayment";
import { placesOf } from "./reportPlaces";
import { answerDocumentNote, storyAnswer } from "./story";
import {
  type Block,
  type ReportDoc,
  type TraceContext,
  detailBlocks,
  feePayerBlocks,
  finishReport,
  followedHeading,
  importedBlocks,
  lookBlocks,
  lookalikeBlocks,
  matchedStartBlocks,
  nameNotChecked,
  noteBlocks,
  pastServiceBlocks,
  paysIntoBlocks,
  payoutMatchBlocks,
  pictureBlocks,
  secondSourceBlocks,
  sourceAsked,
  swapBlocks,
  swapPayeeBlocks,
  traceBlocks,
} from "./report";

/** Companies whose payments are listed. */
const COMPANIES_SHOWN = 6;
/** Other places listed. */
const OTHERS_SHOWN = 10;
const IN_EXCEL = "in the Excel report";

const heading = (text: string): Block => ({ kind: "heading", level: 2, text });
const small = (text: string): Block => ({ kind: "text", style: "small", text });

/** Numbers that go on from one list to the next. */
class Count {
  private n = 0;
  next(): string {
    this.n += 1;
    return String(this.n);
  }
}

/** What a report says before its picture: what came in with it, and what its answer does not cover. */
function warnings(t: Trace, ctx: TraceContext, past: ReturnType<typeof pastByTrail>): Block[] {
  const listed = listedCustomerText(t);
  const busy = busyStartNote(t);
  return [
    ...importedBlocks(ctx.imported),
    ...partialNotes(t).map((text): Block => ({ kind: "text", text, style: "warn" })),
    ...otherLimitNotes(t).map((text): Block => ({ kind: "text", text })),
    ...pastServiceBlocks(t, past),
    ...matchedStartBlocks(ctx.matched),
    ...factsWarning(t, ctx),
    ...freezeRouteBlocks(t, ctx.freeze),
    ...(busy && !stoppedAtStart(t, busy) ? [{ kind: "text", text: busy.short, style: "warn" } as Block] : []),
    ...(listed ? [{ kind: "text", text: listed, style: "warn" } as Block] : []),
  ];
}

/** The payment in full. Who a label says paid it stands over the page already. */
function paymentPart(t: Trace, chip: boolean): Block[] {
  return paymentBlocks(t, { short: true }).flatMap((b): Block[] => {
    if (!chip || b.kind !== "text" || b.style !== "small") return [b];
    const text = b.text.replace(/Sent from an address .*?A lead, not proof of who holds it\. ?/, "").trim();
    return text ? [{ ...b, text }] : [];
  });
}

/** The payments of one company, and what it is asked. */
function companyBlocks(t: Trace, c: Company, count: Count, first: boolean): Block[] {
  const back = t.direction === "backward";
  const n = c.payments.length;
  const { shown, left } = largestPayments(c.payments, PAYMENTS_SHOWN);
  const lead = leadBlock(t, null);
  const likely = c.sure === "likely" ? " likely" : "";
  const question = back ? `Which account${n > 1 ? "s" : ""} sent ${n > 1 ? `these ${n} payments` : "this payment"}?` : `Which account${n > 1 ? "s" : ""} received ${n > 1 ? `these ${n} payments` : "this payment"}?`;
  const about = `${back ? "The money went to" : "The money comes from"} ${severalStarts(t) ? "" : "a payment of "}${lead.sub.replace(/ (?:paid|received)/, "")}${lead.chip && !back ? `, ${lead.chip.text.charAt(0).toLowerCase()}${lead.chip.text.slice(1)}` : ""}.`;
  return [
    ...(first && c.category !== "bridge" ? [{ kind: "ask", question, text: `${sureText(c)} ${about}`, tx: t.starts.length === 1 ? t.starts[0]!.txid : null } as Block] : []),
    heading(`Payments${likely} ${back ? "from" : "to"} ${c.name}`),
    ...(first && c.category !== "bridge" ? [] : [small(sureText(c))]),
    ...shown.map((p) => payBlock(p, count.next())),
    ...(left > 0 ? [small(`${plural(left, "smaller payment")} ${left === 1 ? "is" : "are"} ${IN_EXCEL}.`)] : []),
  ];
}

/** Where a company writes back: the person's own details, or lines to fill in. */
function replyBlocks(ctx: TraceContext): Block[] {
  const a = ctx.about ? aboutTrimmed(ctx.about) : null;
  return [heading("Please reply to"), { kind: "fields", rows: [{ label: "Name", value: a?.name || " " }, { label: "Contact", value: " " }, { label: "Reference", value: a?.reference || ctx.caseTitle || " " }] }];
}

/** The biggest route, a move at a time. */
function wayBlocks(t: Trace, way: Way): Block[] {
  const letter = (k: number) => String.fromCharCode(65 + k);
  return [
    heading(t.direction === "backward" ? "How the money got here" : "How the money got there"),
    ...way.moves.map((m, k): Block =>
      "gap" in m
        ? small(m.gap.replace(/^\(|\)$/g, "").replace(/in the full report/, IN_EXCEL))
        : {
            kind: "pay",
            n: letter(k),
            title: m.when,
            figure: m.amount,
            rows: [
              { label: "From", value: m.from },
              { label: "To", value: m.to },
              ...(m.several ? [{ label: "Payments", value: `${m.several.n} of the ${m.several.of} listed in this report` }] : [{ label: "Transaction", value: m.tx.replace(/in the full report/, IN_EXCEL) }]),
            ],
            note: m.note ?? "",
          },
    ),
  ];
}

/** Services nobody names: as entries where each has an address, else a line for each payment. */
function unnamedBlocks(t: Trace, count: Count): Block[] {
  const ends = unnamedEnds(t);
  if (ends.length === 0) return [];
  const all = paymentsAt(t, ends);
  const back = t.direction === "backward";
  const title = heading(ends.length === 1 ? (back ? "From a service with no name" : "To a service with no name") : back ? "From services with no name" : "To services with no name");
  const addressed = !all.some((p) => (back ? p.from : p.to) === null);
  const few = all.length <= PAYMENTS_SHOWN / 2;
  const { shown, left } = largestPayments(all, few ? PAYMENTS_SHOWN : LINES_SHOWN);
  const more = left > 0 ? [small(`${plural(left, "smaller payment")} ${left === 1 ? "is" : "are"} ${IN_EXCEL}.`)] : [];
  if (few) return [title, ...shown.map((p) => payBlock(p, count.next())), ...more];
  const same = new Set(shown.map((p) => p.amount.replace(/^[\d.,]+ /, ""))).size === 1;
  const unit = shown[0]!.amount.replace(/^[\d.,]+ /, "");
  return [
    title,
    {
      kind: "lines",
      columns: [
        { title: "Time (UTC)", width: 0.2 },
        { title: addressed ? "Address, then transaction" : "Transaction", width: 0.63, mono: true },
        { title: same ? unit : "Amount", width: 0.17, right: true },
      ],
      rows: shown.map((p) => [timeWords(p.time), `${addressed ? `${back ? p.from : p.to}\n` : ""}${p.tx ?? ""}`, same ? p.amount.slice(0, -unit.length - 1) : p.amount]),
    },
    ...more,
  ];
}

/** The address a service possibly pays its customers from (ADR-0098): what lies past it is not listed here. */
function pastChainBlocks(t: Trace, count: Count): Block[] {
  return payoutChainNotes(t).flatMap(({ found, leads }): Block[] => {
    const flow = t.flows.find((f) => f.txid === found.paid_in && f.to === found.address);
    const equiv = leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
    const p: Payment = { time: flow?.time ?? null, amount: exactAmount(t, equiv), equiv, whole: flow?.transfer != null && flow.transfer > equiv ? exactAmount(t, flow.transfer, flow.asset) : null, from: flow?.from ?? null, to: found.address, tx: found.paid_in, other: null, deposit: null, note: null };
    return [heading("A service with no name, possibly"), payBlock(p, count.next()), small(`What left this address may be other people's money, so it is only ${IN_EXCEL}.`)];
  });
}

/** What such a place is, in a few words. */
function otherName(l: MLead): string {
  const stop = /^(?:Stopped at|Came from) a labelled address[^:]*: (.+?)(?: \((?:this trace's limit|not followed)[^()]*\))?$/.exec(l.title)?.[1];
  if (stop) return `Labelled ${shortLabel(stop)}, not followed further`;
  if (l.kind.kind === "unexplored") return "Not followed further";
  if (l.kind.kind === "at_rest") return l.restLabel ? `Still there, labelled ${shortLabel(l.restLabel.entity)}` : "Still there";
  return reportName(l.title);
}

/** The places that are no service to ask: where money still lies, what was not followed. */
function otherBlocks(t: Trace, told: ReadonlySet<number>): Block[] {
  const all = placesOf(t).filter((p) => !p.members.some((m) => told.has(m.index)) && !p.first.pastChain);
  if (all.length === 0) return [];
  const shown = all.slice(0, OTHERS_SHOWN);
  const left = all.length - shown.length;
  return [
    heading(`Where ${told.size > 0 ? "else " : ""}it ${t.direction === "backward" ? "came from" : "went"}`),
    {
      kind: "lines",
      columns: [
        { title: "What we know", width: 0.32 },
        { title: "Address", width: 0.43, mono: true },
        { title: "Amount", width: 0.25, right: true },
      ],
      rows: shown.map((p) => [otherName(p.first), p.first.address ?? "–", exactAmount(t, p.amount, p.first.asset)]),
    },
    ...(left > 0 ? [small(`${plural(left, "smaller place")} ${left === 1 ? "is" : "are"} ${IN_EXCEL}.`)] : []),
  ];
}

/** Labels of crime and of sanctions lists met on the way: a reader must not miss them. */
function onTheWay(t: Trace): Block[] {
  const met = traceLabels(t).filter((s) => (s.category === "sanctioned" || s.category === "mixer" || CRIME_CATEGORIES.has(s.category)) && !t.leads.some((l) => l.address === s.address) && !t.starts.some((x) => x.address === s.address));
  if (met.length === 0) return [];
  return [
    heading("Labelled addresses on the way"),
    {
      kind: "lines",
      columns: [
        { title: "Label", width: 0.5 },
        { title: "Address", width: 0.5, mono: true },
      ],
      rows: met.slice(0, OTHERS_SHOWN).map((s) => [`${shortLabel(s.entity) || "(not named)"} (${categoryName(s.category).toLowerCase()})`, s.address]),
    },
  ];
}

/** Short lines that belong to the names of the answer. */
function nameNotes(t: Trace, ctx: TraceContext, past: ReturnType<typeof pastByTrail>): Block[] {
  const known = past === null || past === "chain";
  const grouped = known ? nameQualityNote(t) : null;
  return [grouped ? grouped.replace(/: such a group can .*$/, ".") : null, ...(known ? linkedNotes(t).map((x) => linksText([x])) : []), answerDocumentNote(t, storyAnswer(t)), nameNotChecked(t, ctx)].flatMap((x) => (x ? [small(x)] : []));
}

/** A finding in a box of its own, not in the red of a warning, under a heading of a few words. */
const boxed = (blocks: Block[], tone: "info" | "caution"): Block[] =>
  blocks.map((b) => (b.kind === "text" && b.style === "warn" ? { kind: "callout", tone, text: b.text } : b.kind === "heading" ? { ...b, text: b.text.replace(/: where .*$/, "") } : b));

/** A report on one trace, to read or to hand over. */
export function paperReport(view: AnyTrace, ctx: TraceContext = {}, generatedAt = new Date()): ReportDoc {
  const t = toTrace(view);
  const past = ctx.past ?? pastByTrail(t);
  const known = past === null || past === "chain";
  const asked = past === "service" ? [] : companies(t);
  const lead = leadBlock(t, past);
  const split = splitBlock(t, past);
  const next = nextBlock(t, past, asked);
  const way = biggestWay(t);
  const count = new Count();
  const named = nameNotes(t, ctx, past);
  const shown = asked.slice(0, COMPANIES_SHOWN);
  const told = new Set([...shown.flatMap((c) => c.leads), ...(past === "service" ? [] : unnamedEnds(t))]);
  const notes = (ctx.annotations ?? []).length > 0 || ctx.traceNote || ctx.caseNotes;
  const unasked = asked.slice(shown.length);
  const followed = ctx.followed ?? [];
  const pictures = (ctx.pictures ?? []).flatMap((p) => pictureBlocks(p, "Your pictures"));
  return finishReport("Trace report", generatedAt, ctx.app ?? t.source.view.data?.app_version ?? null, [
    lead,
    ...warnings(t, ctx, past),
    ...(split ? [split] : []),
    ...(next ? [next] : []),
    ...(split ? [small(wordsNote(t, split.rows))] : []),
    ...boxed(swapBlocks(t), "info"),
    ...(known ? boxed(payoutMatchBlocks(t), "caution") : []),
    ...(known ? boxed([...feePayerBlocks(t), ...paysIntoBlocks(t)], "caution") : []),
    ...(past === null ? boxed(swapPayeeBlocks(t), "caution") : []),
    ...(way && way.points.length > 2 ? [heading("The biggest route"), stripBlock(way)] : []),
    ...paymentPart(t, lead.chip !== null),
    ...aboutBlocks(ctx.about),
    ...lookBlocks(ctx.look),
    ...(warnsOfRecovery(t, past) ? [{ kind: "text", text: RECOVERY_SCAM } as Block] : []),
    { kind: "pagebreak" },
    ...(busyStartNote(t) && past !== "service" ? requestBlocks(t, past).slice(0, 1).concat(busyEntry(t, count)) : []),
    ...shown.flatMap((c, k) => companyBlocks(t, c, count, k === 0)),
    ...(unasked.length > 0 ? [small(`${plural(unasked.length, "smaller service")} ${unasked.length === 1 ? "is" : "are"} ${IN_EXCEL}.`)] : []),
    ...(shown.length > 0 ? named : []),
    ...(shown.some((c) => c.category !== "bridge") ? replyBlocks(ctx) : []),
    ...(way && way.moves.length > 1 ? wayBlocks(t, way) : []),
    ...pastChainBlocks(t, count),
    ...(past === "service" ? [] : unnamedBlocks(t, count)),
    ...otherBlocks(t, told),
    ...onTheWay(t),
    ...(shown.length > 0 ? [] : named),
    ...listingBlocks(t),
    ...lookalikeBlocks(t),
    ...(pictures.length > 0 ? [heading("Your pictures"), ...pictures] : []),
    ...(notes ? noteBlocks(t, ctx) : []),
    ...secondSourceBlocks(ctx),
    ...detailBlocks(t, ctx, sourceAsked(ctx), false).map((b) => (b.kind === "fields" ? { ...b, rows: b.rows.filter((r) => r.value !== "Not asked") } : b)),
    ...followed.flatMap((f): Block[] => [{ kind: "pagebreak" }, ...traceBlocks(f.trace, { heading: followedHeading(f), caseTitle: ctx.caseTitle, annotations: ctx.annotations, verification: f.verification, inCase: ctx.inCase, pictures: f.pictures })]),
  ]);
}

/** The payments into a busy address that was paid: the first to ask about (ADR-0066). */
function busyEntry(t: Trace, count: Count): Block[] {
  const at = busyStartNote(t)!.found.address;
  return t.starts.filter((s) => s.address === at).map((s) => payBlock({ time: s.time, amount: exactAmount(t, s.amount), equiv: s.amount, whole: null, from: s.from ?? null, to: at, tx: s.txid, other: null, deposit: null, note: "No name is known for this address" }, count.next()));
}

