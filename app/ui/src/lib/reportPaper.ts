// The report on one trace as a PDF or a web page (ADR-0192): the answer on its first page, then only what a
// company needs to find the payments. Everything else the trace found is in the Excel report and the CSV export.
// Warnings are never left out: what limits the trace stands under its answer, before the picture.

import { busyStartNote, stoppedAtStart } from "./busyStart";
import { formatInt, plural } from "./format";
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
import { aboutBlocks, aboutEmpty, aboutTrimmed } from "./reportAbout";
import { type Company, FLAGGED, LINES_SHOWN, PAYMENTS_SHOWN, type Payment, type Way, biggestWay, cap, companies, dayWords, labelWords, labelledAs, largestPayments, leadBlock, leadFacts, nextBlock, paidLabel, payBlock, paymentsAt, splitBlock, stripBlock, sureText, timeWords, unnamedEnds, walletsName, wordsNote } from "./reportAnswer";
import { askedPlaces, factsWarning } from "./reportShort";
import { listingBlocks, reportName, requestBlocks } from "./reportParts";
import { paymentBlocks } from "./reportPayment";
import { placesOf } from "./reportPlaces";
import { answerDocumentNote, documentClaimText, outcomeGroup, storyAnswer, unnamedService } from "./story";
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
/** Payments to other places, up to which each is printed whole. */
const OTHERS_WHOLE = 3;
/** Labelled addresses on the way listed. */
const METS_SHOWN = 10;
/** Other places listed. */
const OTHERS_SHOWN = 5;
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
    ...freezeRouteBlocks(t, ctx.freeze).map((b): Block => (b.kind === "callout" ? { ...b, text: b.text.replace(/ at an address on an official request\. The address(?:es)? the traced payments? .*? may hold \S+ now\./, " on an official request.") } : b)),
    ...(busy && !stoppedAtStart(t, busy) ? [{ kind: "text", text: busy.short, style: "warn" } as Block] : []),
    ...(listed ? [{ kind: "text", text: listed, style: "warn" } as Block] : []),
  ];
}

/** The payment in full. `top`: the label over the page, of who paid it or of the address paid, which is not said again. */
function paymentPart(t: Trace, top: string | null, way: Way | null): Block[] {
  // A whole transaction was traced: the address its biggest route went to, before the others it paid.
  const first = t.direction === "forward" && t.starts.length === 1 && !t.starts[0]!.address ? way?.moves[0] : undefined;
  const to = first && !("gap" in first) && first.tx === t.starts[0]!.txid && /^[0-9A-Za-z]{26,}$/.test(first.to) ? first.to : null;
  const paid = top?.startsWith("Paid to") ? null : paidLabel(t);
  const label = paid ? [small(`Paid to ${labelledAs(paid)}.`)] : [];
  return [...paymentBlocks(t, { short: true }).flatMap((b): Block[] => {
    if (to && b.kind === "fields") return [{ ...b, rows: b.rows.map((r) => (r.label === "To" ? { ...r, value: `${to}\nand the other addresses the transaction paid`, mono: true } : r)) }];
    if (b.kind !== "text" || b.style !== "small") return [b];
    // How many addresses paid stands beside them.
    const own = top && !top.startsWith(FLAGGED) ? b.text.replace(/Sent from an address .*?A lead, not proof of who holds it\. ?/, "") : b.text;
    const text = own.replace(/This transaction spent from .*? Bitcoin does not record which of them paid which output\. ?/, "").replace(/, and every share is a share of that/, "").trim();
    return text ? [{ ...b, text }] : [];
  }), ...label];
}

/** What its payments come to, over the list: a reader adds them up otherwise. */
function totalText(t: Trace, c: Company): string {
  if (c.payments.length < 2 || !c.payments.every((p) => p.amount.endsWith(` ${t.seedAsset.symbol}`))) return "";
  return `${plural(c.payments.length, "payment")}, ${exactAmount(t, c.payments.reduce((n, p) => n + p.equiv, 0n))} in all, largest first.`;
}

/** What only the company can say or do, as a list to answer. */
function asksOf(t: Trace, c: Company): string[] {
  const many = new Set(c.payments.map((p) => (t.direction === "backward" ? p.from : p.to))).size > 1;
  const swaps = c.category === "swap_service";
  return [
    many ? "Are these addresses yours?" : "Is this address yours?",
    c.payments.length > 1 ? "Please keep the records of the accounts behind these payments." : "Please keep the records of the account behind this payment.",
    ...(t.direction === "backward" ? [] : [swaps ? "Where did you send the money after the swap?" : "Is any of the money still there, and can you hold it?"]),
  ];
}

/** The payment a company is asked about, in the box that asks: who reads only the box can look it up. Of several the
 * largest, the others follow under it. */
function askRows(p: Payment, below: number, several: boolean): { label: string; value: string; mono?: boolean }[] {
  const { rows, note } = payBlock(p, "");
  return [
    { label: several ? "Largest" : "Payment", value: `${p.amount}${p.time === null ? "" : `, ${timeWords(p.time)} UTC`}` },
    ...rows.map((r) => ({ ...r, mono: !r.value.includes(" ") })),
    ...(note ? [{ label: "", value: note }] : []),
    ...(below > 0 ? [{ label: "", value: `${below === 1 ? "Another payment is" : `${formatInt(below)} other payments are`} below.` }] : []),
  ];
}

/** The payments of one company, and what it is asked. */
function companyBlocks(t: Trace, c: Company, count: Count, first: boolean, lead: Extract<Block, { kind: "lead" }>): Block[] {
  const back = t.direction === "backward";
  const n = c.payments.length;
  const { shown, left } = largestPayments(c.payments, PAYMENTS_SHOWN);
  const likely = c.sure === "likely" || c.sure === "possibly" ? ` ${c.sure}` : "";
  const question = back ? `Which account${n > 1 ? "s" : ""} sent ${n > 1 ? `these ${n} payments` : "this payment"}?` : `Which account${n > 1 ? "s" : ""} received ${n > 1 ? `these ${n} payments` : "this payment"}?`;
  const chip = lead.chip?.text ?? "";
  const about = `${back ? "The money went to" : "The money comes from"} ${severalStarts(t) ? "" : "a payment of "}${lead.sub.replace(/ (?:paid|received)/, "")}${chip.startsWith(FLAGGED) ? `. ${chip}` : chip ? `, ${chip.charAt(0).toLowerCase()}${chip.slice(1)}` : ""}.`;
  const asked = first && c.category !== "bridge" ? shown[0] : undefined;
  const rest = asked ? shown.slice(1) : shown;
  const total = totalText(t, c);
  const intro = [asked ? "" : sureText(c), asked && total ? `With the one above: ${total.replace(/, largest first\.$/, ".")}` : total].filter(Boolean).join(" ");
  return [
    ...(asked ? [{ kind: "ask", question, text: `${sureText(c)} ${about}`, rows: askRows(asked, rest.length, n > 1), asks: asksOf(t, c) } as Block] : []),
    ...(rest.length > 0 ? [heading(`${asked ? "Other payments" : "Payments"}${likely} ${back ? "from" : "to"} ${c.name}`), ...(intro ? [small(intro)] : [])] : []),
    ...rest.map((p) => payBlock(p, count.next())),
    ...(left > 0 ? [small(`${plural(left, "smaller payment")} ${left === 1 ? "is" : "are"} ${IN_EXCEL}.`)] : []),
  ];
}

/** Who asks, where the person said so. */
function replyBlocks(ctx: TraceContext): Block[] {
  const a = ctx.about ? aboutTrimmed(ctx.about) : null;
  const rows = [{ label: "Name", value: a?.name ?? "" }, { label: "Reference", value: a?.reference || ctx.caseTitle || "" }].filter((r) => r.value);
  // With more than these two, "About this report" has them on the page before.
  return rows.length > 0 && (!ctx.about || aboutEmpty(ctx.about)) ? [heading("Asked by"), { kind: "fields", rows }] : [];
}

/** The biggest route, a move at a time. */
function wayBlocks(t: Trace, way: Way, printed: readonly string[]): Block[] {
  // What the report prints in full elsewhere is not printed again: the payment traced, and those of the company asked.
  const told = new Set([...t.starts.map((s) => s.txid), ...printed]);
  const left = way.moves.map((m, k) => ({ m, k })).filter(({ m }) => "gap" in m || !(m.several || told.has(m.tx)));
  if (!left.some(({ m }) => !("gap" in m))) return [];
  const numbers = way.moves.flatMap((m) => ("gap" in m ? [] : [m.n]));
  const steps = way.moves.flatMap((m, k) => (!("gap" in m) && !left.some((x) => x.k === k) ? [m.n] : []));
  return [
    heading(t.direction === "backward" ? "How the money got here" : "How the money got there"),
    ...(steps.length > 0 ? [small(`${steps.length > 1 ? "Steps" : "Step"} ${steps.length > 1 ? `${steps.slice(0, -1).join(", ")} and ${steps.at(-1)}` : steps[0]} of ${Math.max(...numbers)} ${steps.length > 1 ? "are" : "is"} printed above.`)] : []),
    ...left.map(({ m }): Block =>
      "gap" in m
        ? small(m.gap.replace(/^\(|\)$/g, ""))
        : {
            kind: "pay",
            n: "",
            title: `Step ${m.n}: ${m.when}`,
            figure: m.amount,
            rows: [
              { label: "From", value: m.from },
              { label: "To", value: m.to },
              { label: "Transaction", value: m.tx },
            ],
            note: m.note ?? "",
          },
    ),
  ];
}

/** The wallets nobody names that can be asked about, where no company can: as "Report to hand over" has them. */
function walletsToAsk(t: Trace, asked: readonly Company[], past: ReturnType<typeof pastByTrail>): number[] {
  if (past === "service" || busyStartNote(t) || asked.some((c) => c.category !== "bridge")) return [];
  return askedPlaces(t, (l) => !l.pastChain && (unnamedService(l) || ["busy", "batches"].includes(outcomeGroup(l)))).flatMap((x) => x.leads.map((y) => y.i));
}

/** Services nobody names, or the busy wallets to ask about: as entries where each has an address, else a line for each payment. */
function unnamedBlocks(t: Trace, count: Count, ends = unnamedEnds(t), named: string | null = null): Block[] {
  if (ends.length === 0) return [];
  const all = paymentsAt(t, ends);
  const back = t.direction === "backward";
  const title = heading(named ?? (ends.length === 1 ? (back ? "From an unknown service" : "To an unknown service") : back ? "From unknown services" : "To unknown services"));
  const addressed = !all.some((p) => (back ? p.from : p.to) === null);
  const few = all.length <= PAYMENTS_SHOWN / 2;
  const { shown, left } = largestPayments(all, few || named ? PAYMENTS_SHOWN : LINES_SHOWN);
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
    return [heading("An unknown service, possibly"), payBlock(p, count.next()), small(`What left this address may be other people's money, so it is only ${IN_EXCEL}.`)];
  });
}

/** What such a place is, in a few words. */
function otherName(l: MLead): string {
  const stop = /^(?:Stopped at|Came from) a labelled address[^:]*: (.+?)(?: \((?:this trace's limit|not followed)[^()]*\))?$/.exec(l.title)?.[1];
  if (stop) return `${l.stopLabel && l.stopLabel.claim.kind !== "fact" && l.stopLabel.claim.confidence === "low" ? "Possibly" : "Labelled"} ${shortLabel(stop)}, not followed further`;
  if (l.kind.kind === "unexplored") return "Not followed further";
  if (l.kind.kind === "at_rest") return l.restLabel ? `Still there, labelled ${shortLabel(l.restLabel.entity)}` : "Still there";
  return reportName(l.title);
}

/** The places that are no service to ask: where money still lies, what was not followed. */
const otherPlaces = (t: Trace, told: ReadonlySet<number>) => placesOf(t).filter((p) => !p.members.some((m) => told.has(m.index)) && !p.first.pastChain);

/** The other places where they are so few that each payment to them is printed whole. */
function fewOthers(t: Trace, told: ReadonlySet<number>): ReturnType<typeof placesOf> {
  const all = otherPlaces(t, told);
  const payments = paymentsAt(t, all.flatMap((p) => p.members.map((m) => m.index)));
  return payments.length <= OTHERS_WHOLE && payments.every((p) => p.tx) ? all : [];
}

function otherBlocks(t: Trace, told: ReadonlySet<number>, count: Count): Block[] {
  const all = otherPlaces(t, told);
  if (all.length === 0) return [];
  const shown = all.slice(0, OTHERS_SHOWN);
  const left = all.length - shown.length;
  const names = shown.map((p) => otherName(p.first));
  // All of one kind: said once, over them.
  const one = names.length > 1 && names.every((n) => n === names[0]) ? names[0]! : null;
  const few = fewOthers(t, told);
  if (few.length > 0)
    return [...new Set(names)].flatMap((name) => [heading(name), ...paymentsAt(t, few.filter((p) => otherName(p.first) === name).flatMap((p) => p.members.map((m) => m.index))).map((p) => payBlock(p, count.next()))]);
  return [
    heading(one ?? `Where ${told.size > 0 ? "else " : ""}it ${t.direction === "backward" ? "came from" : "went"}`),
    {
      kind: "lines",
      columns: [
        ...(one ? [] : [{ title: "What it is", width: 0.32 }]),
        { title: "Address", width: one ? 0.75 : 0.43, mono: true },
        { title: "Amount", width: 0.25, right: true },
      ],
      rows: shown.map((p, i) => [...(one ? [] : [names[i]!]), p.first.address ?? "–", exactAmount(t, p.amount, p.first.asset)]),
    },
    ...(left > 0 ? [small(`${plural(left, "smaller place")} ${left === 1 ? "is" : "are"} ${IN_EXCEL}.`)] : []),
  ];
}

/** Labels of crime and of sanctions lists met on the way: a reader must not miss them. */
const metLabels = (t: Trace) =>
  traceLabels(t).filter((s) => (s.category === "sanctioned" || s.category === "mixer" || CRIME_CATEGORIES.has(s.category)) && !t.leads.some((l) => l.address === s.address) && !t.starts.some((x) => x.address === s.address));
const unsure = (s: { claim: MLead["claim"] }) => (s.claim.kind !== "fact" && s.claim.confidence === "low" ? ", unsure" : "");

function onTheWay(t: Trace): Block[] {
  const met = metLabels(t);
  if (met.length === 0) return [];
  return [
    heading(met.length > 1 ? "Flagged wallets on the route" : FLAGGED),
    {
      kind: "lines",
      columns: [
        { title: "Label", width: 0.5 },
        { title: "Address", width: 0.5, mono: true },
      ],
      rows: met.slice(0, METS_SHOWN).map((s) => [`${shortLabel(s.entity) || "(not named)"} (${categoryName(s.category).toLowerCase()}${unsure(s)})`, s.address]),
    },
  ];
}

/** What the report leads with where the biggest route passed an address with a crime's or a sanctions list's label,
 * and who paid has none: the reason somebody asks. */
function withMet(t: Trace, lead: Extract<Block, { kind: "lead" }>, way: Way | null): Extract<Block, { kind: "lead" }> {
  if (!way || (lead.chip && !lead.chip.text.startsWith("Paid to"))) return lead;
  const on = new Set(way.moves.flatMap((m) => ("gap" in m ? [] : [m.from, m.to])));
  const met = metLabels(t).find((s) => on.has(s.address) && s.category !== "mixer");
  if (!met) return lead;
  const name = shortLabel(met.entity);
  if (lead.chip) return lead.chip.name === name || lead.notes.some((n) => n.startsWith("Also on the route:")) ? lead : { ...lead, notes: [...lead.notes, `Also on the route: ${name} (${categoryName(met.category).toLowerCase()}${unsure(met) || ", labelled"}).`] };
  return { ...lead, chip: { name, what: labelWords(met.category, met.claim.kind !== "fact" && met.claim.confidence === "low"), text: `${FLAGGED}: “${name}” (${categoryName(met.category).toLowerCase()}${unsure(met)})`, bad: true }, notes: lead.notes.filter((n) => !n.startsWith("Also on the route:") || !n.includes(name)) };
}

/** Short lines that belong to the names of the answer. */
function nameNotes(t: Trace, ctx: TraceContext, past: ReturnType<typeof pastByTrail>): Block[] {
  const known = past === null || past === "chain";
  const grouped = known ? nameQualityNote(t) : null;
  return [grouped && !/ has not confirmed that|not confirmed by the service/.test(grouped) ? grouped.replace(/: such a group can .*$/, ".") : null, ...(known ? linkedNotes(t).map((x) => linksText([x])) : []), ctx.verification || ctx.recorded ? nameNotChecked(t, ctx) : null].flatMap((x) => (x ? [small(x)] : []));
}

/** A finding in a box of its own, not in the red of a warning, under a heading of a few words. */
const boxed = (blocks: Block[], tone: "info" | "caution"): Block[] =>
  blocks.map((b) => (b.kind === "text" && b.style === "warn" ? { kind: "callout", tone, text: b.text } : b.kind === "heading" ? { ...b, text: b.text.replace(/: where .*$/, "") } : b));

/** How the trace was made, in small print at the end: what a reader needs to make it again. */
function detailLines(t: Trace, ctx: TraceContext): Block[] {
  const left = new Set(["Fees", "Too small to follow", "Transfers"]);
  return detailBlocks(t, ctx, sourceAsked(ctx), false).flatMap((b): Block[] => {
    if (b.kind === "heading") return [];
    if (b.kind !== "fields") return [b];
    const rows = b.rows.filter((r) => !left.has(r.label));
    return [small(rows.map((r) => `${r.label}: ${r.value.replace(", peel steps not counted", "").replace(", by the rule “Pro-rata”", "").replace(/\.$/, "").replace(/^Not asked$/, "not asked")}.`).join(" "))];
  });
}

/** A report on one trace, to read or to hand over. */
export function paperReport(view: AnyTrace, ctx: TraceContext = {}, generatedAt = new Date()): ReportDoc {
  const t = toTrace(view);
  const past = ctx.past ?? pastByTrail(t);
  const known = past === null || past === "chain";
  const asked = past === "service" ? [] : companies(t);
  const way = biggestWay(t);
  const ref = ctx.about ? aboutTrimmed(ctx.about).reference : "";
  const first = withMet(t, leadBlock(t, past), way);
  // The day it was made, and the person's own reference where a short one was given: what a reader files it under.
  const lead = { ...first, made: [dayWords(generatedAt.getTime() / 1000), ref && ref.length <= 24 ? `Ref. ${ref}` : ""].filter(Boolean).join(" · "), facts: leadFacts(t, first, (first.chip?.text ?? "").startsWith(FLAGGED)) };
  const split = splitBlock(t, past);
  const wallets = walletsToAsk(t, asked, past);
  const next = nextBlock(t, past, asked, wallets);
  const busy = wallets.filter((i) => !unnamedService(t.leads[i]!));
  const count = new Count();
  const named = nameNotes(t, ctx, past);
  const shown = asked.slice(0, COMPANIES_SHOWN);
  const told = new Set([...shown.flatMap((c) => c.leads), ...busy, ...(past === "service" ? [] : unnamedEnds(t))]);
  const notes = (ctx.annotations ?? []).length > 0 || ctx.traceNote || ctx.caseNotes;
  const unasked = asked.slice(shown.length);
  const followed = ctx.followed ?? [];
  const pictures = (ctx.pictures ?? []).filter((p) => !p.left_out).flatMap((p) => pictureBlocks(p, "Your pictures"));
  return finishReport("Trace report", generatedAt, ctx.app ?? t.source.view.data?.app_version ?? null, [
    lead,
    ...warnings(t, ctx, past),
    ...(split ? [split] : []),
    ...(next ? [next] : []),
    ...(split ? [[wordsNote(t), documentClaimText(t), answerDocumentNote(t, storyAnswer(t))].filter(Boolean).join(" ")].filter(Boolean).map(small) : []),
    ...boxed(swapBlocks(t), "info"),
    ...(known ? boxed(payoutMatchBlocks(t), "caution") : []),
    ...(known ? boxed([...feePayerBlocks(t), ...paysIntoBlocks(t)], "caution") : []),
    ...(past === null ? boxed(swapPayeeBlocks(t), "caution") : []),
    ...(way && way.points.length > 2 ? [heading("The biggest route"), stripBlock(way)] : []),
    ...paymentPart(t, lead.chip?.text ?? null, way),
    ...aboutBlocks(ctx.about),
    ...lookBlocks(ctx.look),
    ...(warnsOfRecovery(t, past) ? [{ kind: "text", text: RECOVERY_SCAM } as Block] : []),
    { kind: "pagebreak" },
    ...(busyStartNote(t) && past !== "service" ? requestBlocks(t, past).slice(0, 1).concat(busyEntry(t, count)) : []),
    // A company past the busy wallet has a name: it does not stand under the wallets still to identify.
    ...(busyStartNote(t) && past !== "service" && shown[0] && shown[0].category !== "bridge" ? [heading("Who to ask")] : []),
    ...shown.flatMap((c, k) => [...companyBlocks(t, c, count, k === 0, lead), ...(k === 0 ? named : [])]),
    ...(unasked.length > 0 ? [small(`${plural(unasked.length, "smaller service")} ${unasked.length === 1 ? "is" : "are"} ${IN_EXCEL}.`)] : []),
    ...(shown.some((c) => c.category !== "bridge") ? replyBlocks(ctx) : []),
    ...pastChainBlocks(t, count),
    ...(past === "service" ? [] : unnamedBlocks(t, count)),
    ...unnamedBlocks(t, count, busy, `${cap(walletsName(t, busy).word)}, owner unknown`),
    ...otherBlocks(t, told, count),
    ...(way && way.moves.length > 1 ? wayBlocks(t, way, [...shown.flatMap((c) => c.leads), ...(past === "service" ? [] : unnamedEnds(t)), ...fewOthers(t, told).flatMap((p) => p.members.map((m) => m.index))].flatMap((i) => paymentsAt(t, [i]).flatMap((p) => p.tx ?? []))) : []),
    ...onTheWay(t),
    ...(shown.length > 0 ? [] : named),
    ...listingBlocks(t),
    ...lookalikeBlocks(t),
    ...(pictures.length > 0 ? [heading("Your pictures"), ...pictures] : []),
    ...(notes ? noteBlocks(t, ctx) : []),
    ...secondSourceBlocks(ctx),
    ...detailLines(t, ctx),
    ...followed.flatMap((f): Block[] => [{ kind: "pagebreak" }, ...traceBlocks(f.trace, { heading: followedHeading(f), caseTitle: ctx.caseTitle, annotations: ctx.annotations, verification: f.verification, inCase: ctx.inCase, pictures: f.pictures })]),
  ]);
}

/** The payments into a busy address that was paid: the first to ask about (ADR-0066). */
function busyEntry(t: Trace, count: Count): Block[] {
  const at = busyStartNote(t)!.found.address;
  return t.starts.filter((s) => s.address === at).map((s) => payBlock({ time: s.time, amount: exactAmount(t, s.amount), equiv: s.amount, whole: null, from: s.from ?? null, to: at, tx: s.txid, other: null, deposit: null, note: "No name is known for this address" }, count.next()));
}

