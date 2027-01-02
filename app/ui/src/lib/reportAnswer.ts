// The first page of a report on one trace (ADR-0192): one sentence, one picture of where the money went, whom to
// ask, and the biggest route; and the payments the pages after it list. Every word comes from what the trace
// says (`placeRows`, `moneyAnswer`, `serviceTransfers`, `routeSteps`); nothing here decides anything.

import type { EntityCategory } from "../api/types";
import { busyHeadline, busyStartNote, busyStoppedText, stoppedAtStart } from "./busyStart";
import { exactAmount } from "./export";
import { formatInt, formatUnits, plural, shortId, whose } from "./format";
import { LABELLED_GLYPH, categoryGlyph, drawnGlyph, glyphPath } from "./glyphs";
import { lateCell } from "./late";
import { CRIME_CATEGORIES, categoryName, insideSentence } from "./meaning";
import { type MAsset, type MLabelSeen, type MLead, type Trace, severalStarts, traceLabels } from "./model";
import { nameInTitle, shortLabel } from "./names";
import { type PastService, SERVICE_ENDS, endingKind, nextSteps } from "./nextSteps";
import { payoutChainNotes } from "./payoutChain";
import type { Block, LeadFact, SplitRow } from "./report";
import { askedService, outcomeTone, payerNotKnown, routeSteps } from "./reportParts";
import { mainRouteLead } from "./reportSections";
import type { BarTone } from "./reportStyle";
import { type PaidFrom, type RouteRow, paidFrom, serviceTransfers } from "./routeTable";
import { type PlaceRow, placeName, placeRows, sharesCaution, shortSteps } from "./shortAnswer";
import { type StoryAnswer, leadCanBeAsked, limitSaid, outcomeGroup, placesOf, sharesNote, storyAnswer, unnamedService } from "./story";
import { moneyAnswer, paidUnits } from "./storyMoney";
import { aboutDollars } from "./worth";
import { CHAIN_NAMES } from "./assets";

/** Places the picture shows one by one; the smaller ones are one row. */
export const SPLIT_ROWS = 5;
/** Payments printed one by one for a company; every one is in the Excel file. */
export const PAYMENTS_SHOWN = 12;
/** The same for services with no name, a line each. */
export const LINES_SHOWN = 40;
/** Points of the biggest route on the first page. */
const STRIP_POINTS = 5;
/** Steps of it told one by one. */
const STEPS_SHOWN = 12;

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const two = (n: number) => String(n).padStart(2, "0");

/** "3 August 2017", in UTC. */
export function dayWords(seconds: number): string {
  const d = new Date(seconds * 1000);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}

/** "3 August 2017, 04:28", in UTC. */
export function timeWords(seconds: number | null): string {
  if (seconds === null) return "Time not known";
  const d = new Date(seconds * 1000);
  return `${dayWords(seconds)}, ${two(d.getUTCHours())}:${two(d.getUTCMinutes())}`;
}

/** The days of several payments: one day, or the first and the last. */
export function daysWords(times: readonly (number | null)[]): string {
  const known = times.filter((x): x is number => x !== null);
  if (known.length === 0) return "";
  const [a, b] = [dayWords(Math.min(...known)), dayWords(Math.max(...known))];
  if (a === b) return a;
  // "25 to 26 November 2026", "24 March to 8 May 2021": what both share is said once.
  const [x, y] = [a.split(" "), b.split(" ")];
  const same = x[2] === y[2] ? (x[1] === y[1] ? 1 : 2) : 3;
  return `${x.slice(0, same).join(" ")} to ${b}`;
}

/** An amount as a picture says it: whole from a thousand on, two decimals from one on, else its first digits. */
export function roughUnits(value: bigint, decimals: number, up = false): string {
  if (value <= 0n) return "0";
  const whole = value / 10n ** BigInt(decimals);
  const keep = Math.min(decimals, whole >= 1000n ? 0 : whole > 0n ? 2 : decimals - value.toString().length + (up ? 1 : 2));
  const unit = 10n ** BigInt(decimals - Math.max(0, keep));
  return formatUnits(((value + (up ? unit - 1n : unit / 2n)) / unit) * unit, decimals, 0);
}

const about = (t: Trace, amount: bigint, asset: MAsset = t.seedAsset) => `${roughUnits(amount, asset.decimals)} ${asset.symbol}`;
const article = (words: string) => (/^[aeiou]/i.test(words) ? "an" : "a");
export const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** A share as a whole percent: never 0% of something, nor 100% of a part. */
export function wholePercent(part: bigint, total: bigint): string {
  if (total <= 0n || part <= 0n) return "0%";
  if (part >= total) return "100%";
  if (part * 100n < total) return "<1%";
  if (part * 100n > total * 99n) return ">99%";
  return `${(part * 200n + total) / (total * 2n)}%`;
}

/** One payment into (traced back: out of) a place, as whoever runs it can look it up. */
export interface Payment {
  time: number | null;
  amount: string;
  /** In the traced asset, for sums. */
  equiv: bigint;
  /** The whole payment on the blockchain, where the traced money is a part of it. */
  whole: string | null;
  from: string | null;
  to: string | null;
  tx: string | null;
  /** The point on the other side of it: payments that share one are one line of the picture. */
  other: string | null;
  /** The address before, possibly the customer's own at the company. */
  deposit: PaidFrom | null;
  note: string | null;
}

/** The payments at these ends, the oldest first, each once. */
export function paymentsAt(t: Trace, leads: readonly number[]): Payment[] {
  const back = t.direction === "backward";
  const by = new Map<string, { r: RouteRow; i: number; ends: number[] }>();
  const bare: Payment[] = [];
  for (const i of leads) {
    const rows = serviceTransfers(t, i);
    const l = t.leads[i]!;
    if (rows.length === 0) bare.push({ time: l.first_time, amount: exactAmount(t, l.amount, l.asset), equiv: l.equiv, whole: null, from: null, to: l.address, tx: l.txid ?? null, other: null, deposit: null, note: null });
    for (const r of rows) {
      const seen = by.get(r.edge);
      if (seen) seen.ends.push(i);
      else by.set(r.edge, { r, i, ends: [i] });
    }
  }
  const paid = [...by.values()].map(({ r, i, ends }): Payment => {
    // Only a service gathers its customers' deposits into the address before its own.
    const deposit = SERVICE_ENDS.has(endingKind(t.leads[i]!)) ? paidFrom(t, i) : null;
    // What the ends of this payment got is the first page's figure: a hair less, where a part was too small to follow.
    const got = ends.every((k) => serviceTransfers(t, k).length === 1 && t.leads[k]!.asset.symbol === r.asset.symbol)
      ? ends.reduce((n, k) => ({ amount: n.amount + t.leads[k]!.amount, equiv: n.equiv + t.leads[k]!.equiv }), { amount: 0n, equiv: 0n })
      : r;
    const own = got.amount < r.amount && got.amount * 1000n >= r.amount * 999n ? got : r;
    const whole = r.whole ?? (r.basis === "allocation" ? own.amount : r.amount);
    return {
      time: r.time,
      amount: exactAmount(t, own.amount, r.asset),
      equiv: own.equiv,
      // Whoever looks the payment up finds the whole amount: said however little it differs.
      whole: whole > own.amount && exactAmount(t, whole, r.asset) !== exactAmount(t, own.amount, r.asset) ? exactAmount(t, whole, r.asset) : null,
      from: r.from.address,
      to: r.to.address,
      tx: r.txid,
      other: back ? r.to.node : r.from.node,
      deposit: deposit && deposit.address === r.from.address ? deposit : null,
      note: lateCell(t, i),
    };
  });
  return [...paid, ...bare].sort((a, b) => (a.time ?? Infinity) - (b.time ?? Infinity) || (b.equiv > a.equiv ? 1 : -1));
}

/** A company the trace reached and can be asked, with all its ends. */
export interface Company {
  name: string;
  category: MLead["category"];
  leads: number[];
  equiv: bigint;
  sure: "possibly" | "likely" | "labelled" | "recorded";
  payments: Payment[];
}

/** The companies to ask, the one with the most first. Those past a possible payout chain are not among them: what
 * they got may be other people's money. */
export function companies(t: Trace): Company[] {
  const by = new Map<string, Company>();
  t.leads.forEach((l, i) => {
    if (!leadCanBeAsked(t, i) || l.pastChain || payerNotKnown(t, l) || (unnamedService(l) && !l.restLabel)) return;
    const asked = askedService(t, i);
    // A contract or a busy wallet nobody names is a place, and nobody to write to.
    if (!l.restLabel && ["contract", "busy", "batches"].includes(outcomeGroup(l))) return;
    const recorded = / known from /.test(asked.known);
    const name = recorded || l.restLabel ? shortLabel(asked.title) : (placeName(l)?.name ?? shortLabel(asked.title)).replace(/^Likely /, "");
    const claim = l.restLabel?.claim ?? l.claim;
    const sure = recorded ? "recorded" : claim.kind !== "fact" && claim.confidence === "low" ? "possibly" : claim.kind === "inference" ? "likely" : "labelled";
    const had = by.get(name);
    if (!had) by.set(name, { name, category: l.restLabel?.category ?? l.category, leads: [i], equiv: l.equiv, sure, payments: [] });
    else {
      had.leads.push(i);
      had.equiv += l.equiv;
      if (sure === "possibly" || (sure === "likely" && had.sure !== "possibly")) had.sure = sure;
    }
  });
  const all = [...by.values()].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
  for (const c of all) c.payments = paymentsAt(t, c.leads);
  return all;
}

/** The ends that behave like a service nobody names, other than those past a possible payout chain. */
export const unnamedEnds = (t: Trace): number[] => t.leads.flatMap((l, i) => (unnamedService(l) && !l.pastChain && !l.restLabel ? [i] : []));

const KIND_WORDS: Partial<Record<EntityCategory, [a: string, row: string]>> = {
  swap_service: ["coin-swapping service", "Swaps one coin for another"],
  payment_processor: ["payment company", "Takes payments for shops"],
};

const lowClaim = (c: MLead["claim"] | null | undefined) => c != null && c.kind !== "fact" && c.confidence === "low";
const plainName = (x: Pick<PlaceRow, "name">) => x.name.replace(/^Likely /, "");

/** The places the money went, one company one row: labelled and worked out together, as sure as the less sure of
 * them, so that a name has one word for how sure it is in the whole report. */
function rowsOf(t: Trace, a: StoryAnswer): PlaceRow[] {
  const out: PlaceRow[] = [];
  const weight = (x: PlaceRow) => (x.claim === null || x.claim.kind === "fact" ? 0 : lowClaim(x.claim) ? 3 : x.claim.kind === "inference" ? 2 : 1);
  for (const r of placeRows(t, a)) {
    const company = (x: PlaceRow) => !x.outcome.named && ["exchange", "service"].includes(x.outcome.group) && x.kind !== null && !/^Unknown services?$/.test(x.name);
    const had = company(r) ? out.find((x) => company(x) && plainName(x) === plainName(r)) : undefined;
    if (!had) {
      out.push({ ...r });
      continue;
    }
    if (weight(r) > weight(had)) had.claim = r.claim;
    had.leads = [...had.leads, ...r.leads];
    had.equiv += r.equiv;
    had.sub = `at ${plural(placesOf(t, had.leads), "address", "addresses")}`;
  }
  return out;
}

/** How sure a name is, in the one word a row wears. */
function chipOf(t: Trace, r: PlaceRow): SplitRow["chip"] {
  if (r.outcome.named) return r.leads.every((i) => lowClaim(t.leads[i]!.stopLabel?.claim)) ? "Possibly" : "Labelled";
  if (r.claim === null || r.claim.kind === "fact" || ["open", "busy", "contract"].includes(r.outcome.group)) return null;
  if (r.claim.kind === "attribution" && !lowClaim(r.claim)) return "Labelled";
  return lowClaim(r.claim) ? "Possibly" : "Likely";
}

/** The picture in a row's circle, the graph's own. */
function glyphOf(t: Trace, r: PlaceRow): string | null {
  const l = t.leads[r.leads[0]!]!;
  const named = placeName(l) !== null;
  const d = r.outcome.named
    ? LABELLED_GLYPH
    : r.outcome.group === "past_chain" || r.outcome.group === "busy" || r.outcome.group === "batches"
      ? drawnGlyph("unidentified")
      : r.outcome.group === "contract"
        ? drawnGlyph("contract")
        : ["exchange", "service", "mixer", "flagged"].includes(r.outcome.group) && l.category
          ? categoryGlyph(l.category, named)
          : r.outcome.group === "service"
            ? drawnGlyph("unidentified")
            : r.outcome.group === "origin"
              ? drawnGlyph("origin")
              : r.outcome.group === "swapped"
                ? drawnGlyph("swap")
                : r.outcome.group === "held"
                  ? HELD_GLYPH
                  : STOP_GLYPH;
  return d ? glyphPath(d, 20) : null;
}

/** A wallet; two bars; one bar. */
const HELD_GLYPH = "M4 8h16v11H4zM4 8l11-4v4M15 13.5h5";
const STOP_GLYPH = "M9 6v12M15 6v12";
const REST_GLYPH = "M6 12h12";

/** What a row says under its name. */
function rowWords(t: Trace, r: PlaceRow): Pick<SplitRow, "name" | "what" | "when"> {
  const o = r.outcome;
  if (o.group === "past_chain") {
    const found = payoutChainNotes(t)[0]?.found;
    const time = t.flows.find((f) => f.txid === found?.paid_in && f.to === found.address)?.time;
    return { name: "An unknown service", what: "May be a company; the trail is unsure from here", when: time ? dayWords(time) : "" };
  }
  if (o.group === "open" && !o.named) return { name: "Not followed further", what: plural(placesOf(t, o.leads), "address", "addresses"), when: "" };
  if (o.named?.count === 1) return { name: shortLabel(o.named.entity), what: o.group === "open" ? "Not followed further" : "", when: "" };
  const service = !o.named && ["exchange", "service", "mixer", "flagged"].includes(o.group);
  const paid = service ? paymentsAt(t, r.leads) : [];
  const when = paid.length === 0 ? "" : [plural(paid.length, "payment"), daysWords(paid.map((p) => p.time))].filter(Boolean).join(", ");
  const unnamed = service && /^Unknown services?$/.test(r.name);
  if (unnamed) return { name: r.leads.length > 1 && paid.length > 1 ? "Unknown services" : "An unknown service", what: r.sub && !r.sub.startsWith("at ") ? r.sub : "Likely an exchange or similar", when };
  const category = t.leads[r.leads[0]!]!.category;
  const kind = service && r.kind ? ((category && KIND_WORDS[category]?.[1]) ?? cap(r.kind)) : null;
  return { name: cap(r.name.replace(/^(?:Likely|Came from) /, "")), what: [kind, r.sub?.replace(/^at (?=\d)/, "")].filter(Boolean).join(", "), when };
}

/** Where the money went, a row each, the largest first. */
export function splitRows(t: Trace, a: StoryAnswer = storyAnswer(t)): SplitRow[] {
  const bound = t.chain !== "bitcoin" && t.rule === "poison" && t.direction === "forward" ? "up to " : "";
  const permille = (x: bigint) => (a.total > 0n ? Number((x * 1000n) / a.total) : 0);
  const row = (equiv: bigint, x: Omit<SplitRow, "share" | "permille" | "amount">): SplitRow & { equiv: bigint } => ({ ...x, equiv, share: `${bound}${wholePercent(equiv, a.total)}`, permille: permille(equiv), amount: `${bound}${about(t, equiv)}` });
  const all = rowsOf(t, a).map((r) => row(r.equiv, { ...rowWords(t, r), chip: chipOf(t, r), tone: outcomeTone(r.outcome), glyph: glyphOf(t, r) }));
  if (a.rest > 0n)
    all.push(row(a.rest, { name: t.direction === "forward" ? "Fees and small payments" : "Smaller payments", what: t.minAmount > 0n ? `Each under ${roughUnits(t.minAmount, t.seedAsset.decimals, true)} ${t.seedAsset.symbol}, not followed` : "Not followed", when: "", chip: null, tone: "rest", glyph: glyphPath(REST_GLYPH, 20) }));
  all.sort((x, y) => (y.equiv > x.equiv ? 1 : y.equiv < x.equiv ? -1 : 0));
  const shown = all.length > SPLIT_ROWS ? all.slice(0, SPLIT_ROWS - 1) : all;
  const left = all.slice(shown.length);
  if (left.length > 0) shown.push(row(left.reduce((n, x) => n + x.equiv, 0n), { name: `${formatInt(left.length)} smaller places`, what: left.map((x) => x.name).join(", "), when: "", chip: null, tone: "rest", glyph: glyphPath(REST_GLYPH, 20) }));
  return shown.map((x) => ({ name: x.name, what: x.what, when: x.when, chip: x.chip, tone: x.tone, glyph: x.glyph, share: x.share, permille: x.permille, amount: x.amount }));
}

/** What the headline says of the ends that are no service with a name or an owner to guess at. */
function plainEnd(t: Trace, r: PlaceRow): { words: string; bold: string | null } | null {
  const back = t.direction === "backward";
  const many = placesOf(t, r.leads) > 1;
  const named = r.outcome.named;
  if (named?.count === 1) {
    const name = shortLabel(named.entity);
    if (r.leads.every((i) => lowClaim(t.leads[i]!.stopLabel?.claim))) return { words: `possibly ${back ? "came from" : "went to"} ${name}`, bold: name };
    // A name with a comma of its own ("Colonial Pipeline ransom 2021, seized") is marked off from the sentence.
    return { words: `${back ? "came from" : "went to"} ${many ? `${formatInt(placesOf(t, r.leads))} addresses` : "an address"} labelled ${name.includes(",") ? `“${name}”` : name}`, bold: name };
  }
  switch (r.outcome.group) {
    case "flagged":
      // A label, and said as one: never that this money is anybody's crime.
      if (r.claim?.kind !== "attribution" || /^Unknown/.test(r.name)) return null;
      return { words: `${back ? "came from" : "went to"} ${many ? "addresses" : "an address"} labelled ${r.name}${t.leads[r.leads[0]!]!.category === "sanctioned" ? ", on a sanctions list" : ""}`, bold: r.name };
    case "open":
      return { words: back ? "came from further back than this trace read" : "went further than this trace followed", bold: null };
    case "held":
      return { words: "is still where it arrived", bold: null };
    case "origin":
      return { words: back ? "was newly created (mined or issued)" : "was destroyed (burned)", bold: null };
    case "busy":
      return { words: `${back ? "came from" : "went to"} ${many ? "busy wallets" : "a busy wallet"}, owner unknown`, bold: null };
    default:
      return null;
  }
}

/** "Most of this Bitcoin likely went to Changelly, a coin-swapping service.": where the most went.
 * Null where the answer needs its own words (`moneyAnswer`, `storyAnswer`). */
function plainHead(t: Trace, a: StoryAnswer, past: PastService): { text: string; bold: string | null } | null {
  if ((past !== null && past !== "chain") || busyStartNote(t) || (t.chain !== "bitcoin" && t.rule === "poison")) return null;
  const rows = rowsOf(t, a).sort((x, y) => (y.equiv > x.equiv ? 1 : y.equiv < x.equiv ? -1 : 0));
  const r = rows[0];
  if (!r) return null;
  const money = t.chain === "bitcoin" ? "this Bitcoin" : "this money";
  const much = (x: bigint) => (x >= a.total ? `All of ${money}` : x * 100n > a.total * 99n ? `Almost all of ${money}` : x * 2n > a.total ? `Most of ${money}` : `The largest part of ${money}`);
  const went = t.direction === "forward" ? "went to" : "came from";
  const service = !r.outcome.named && ["exchange", "service"].includes(r.outcome.group);
  if (!service) {
    const end = plainEnd(t, r);
    return end && { text: `${much(r.equiv)} ${end.words}.`, bold: end.bold };
  }
  if (r.claim === null || r.claim.kind === "fact") return null;
  if (/^Unknown services?$/.test(r.name)) {
    const bold = r.leads.length > 1 ? "unknown services" : "an unknown service";
    return { text: `${much(r.equiv)} ${lowClaim(r.claim) ? "possibly" : "likely"} ${went} ${bold}.`, bold };
  }
  if (r.kind === null) return null;
  const name = plainName(r);
  const category = t.leads[r.leads[0]!]!.category;
  const kind = (category && KIND_WORDS[category]?.[0]) ?? r.kind;
  const how = r.claim.kind === "attribution" && !lowClaim(r.claim) ? `${went} ${placesOf(t, r.leads) > 1 ? "addresses" : "an address"} labelled ${name}` : `${lowClaim(r.claim) ? "possibly" : "likely"} ${went} ${name}`;
  return { text: `${much(r.equiv)} ${how}, ${article(kind)} ${kind}.`, bold: name };
}

/** A label on who paid, or on the address paid: the first thing a reader has to know of the payment. */
type Lead = Extract<Block, { kind: "lead" }>;

function startChip(t: Trace): Lead["chip"] {
  const sender = t.direction === "forward" ? t.source.view.label_notes?.senders?.[0] : undefined;
  const paid = paidLabel(t);
  // One the trace only met there leads where it is a crime's or a sanctions list's: else it stands with the payment.
  const l = sender ?? t.startLabels[0] ?? (paid && (paid.category === "sanctioned" || CRIME_CATEGORIES.has(paid.category)) ? paid : null);
  if (!l) return null;
  const words = labelledAs(l);
  const unsure = l.claim.kind !== "fact" && l.claim.confidence === "low";
  return { text: `${sender ? "From" : "Paid to"} ${words}`, name: shortLabel(l.entity) || categoryName(l.category), what: labelWords(l.category, unsure), bad: l.category === "sanctioned" || CRIME_CATEGORIES.has(l.category) };
}

/** The label of the address paid: the one the trace was given, else among those it met. */
export function paidLabel(t: Trace): MLabelSeen | null {
  const at = t.starts[0]?.address;
  return t.startLabels[0] ?? (at && t.starts.every((s) => s.address === at) ? traceLabels(t).find((l) => l.address === at) : null) ?? null;
}

/** "an address labelled “DarkSide” (ransomware, unsure)". */
export const labelledAs = (l: Pick<MLabelSeen, "entity" | "category" | "claim">) =>
  `an address labelled “${l.entity || categoryName(l.category)}” (${insideSentence(categoryName(l.category))}${l.claim.kind !== "fact" && l.claim.confidence === "low" ? ", unsure" : ""})`;

/** What the report calls a wallet with a label of crime between the two ends: never that the money is that crime's. */
export const FLAGGED = "Flagged wallet on the route";

/** "Ransomware, labelled": what a name on the way is, and how sure. */
export const labelWords = (category: EntityCategory, unsure: boolean) => `${categoryName(category)}, ${unsure ? "unsure" : "labelled"}`;

/** Where the most went, as a fact: what the picture's first row says. */
function mostFact(t: Trace, a: StoryAnswer): LeadFact | null {
  const r = rowsOf(t, a).sort((x, y) => (y.equiv > x.equiv ? 1 : y.equiv < x.equiv ? -1 : 0))[0];
  const row = splitRows(t, a).find((x) => r && x.name === rowWords(t, r).name);
  if (!r || !row) return null;
  // Money that stayed, was made, or was not followed went to nobody: the name says it alone.
  const place = r.outcome.named !== null || !["open", "held", "origin", "swapped"].includes(r.outcome.group);
  const much = r.equiv >= a.total ? "All" : r.equiv * 100n > a.total * 99n ? "Almost all" : r.equiv * 2n > a.total ? "Most" : "Largest part";
  const share = `${row.share} of the money`;
  return { label: place ? `${much} ${t.direction === "forward" ? "went to" : "came from"}` : `${much} of it`, value: row.name, more: row.chip ? `${row.chip}, ${share}` : cap(share), bad: false };
}

/** The top of the report: the payment, who paid it where a label says so, and where the most went. */
export function leadFacts(t: Trace, lead: Lead, met: boolean): LeadFact[] {
  const back = t.direction === "backward";
  const times = daysWords(t.starts.map((s) => s.time));
  const first = t.starts[0];
  const symbol = t.seedAsset.symbol;
  const part = t.starts.length === 1 && first!.traced < first!.amount ? `part of ${paidUnits(first!.amount, t.seedAsset.decimals)} ${symbol}` : "";
  const money: LeadFact = {
    label: back ? "Received" : "Paid",
    value: `${paidUnits(t.seedAmount, t.seedAsset.decimals)} ${symbol}`,
    more: cap([severalStarts(t) ? `${formatInt(t.starts.length)} payments` : "", times, part, aboutDollars(t, t.seedAmount) ? `${aboutDollars(t, t.seedAmount)} then` : ""].filter(Boolean).join(", ")),
    bad: false,
  };
  const busy = busyStartNote(t);
  const most = busy && stoppedAtStart(t, busy) ? null : mostFact(t, storyAnswer(t));
  const label: LeadFact | null = lead.chip && { label: met ? FLAGGED : lead.chip.text.startsWith("From") ? "From" : "Paid to", value: lead.chip.name, more: lead.chip.what, bad: lead.chip.bad };
  return [money, ...(label?.label === "From" || (label?.label === "Paid to" && !back) ? [label, most] : [most, label])].filter((x) => x !== null);
}

/** The report's first lines: the payment, and the answer in one sentence. */
export function leadBlock(t: Trace, past: PastService): Lead {
  const a = storyAnswer(t);
  const busy = busyStartNote(t);
  const back = t.direction === "backward";
  const word = back ? "received" : "paid";
  const times = daysWords(t.starts.map((s) => s.time));
  const worth = aboutDollars(t, t.seedAmount);
  const paid = `${paidUnits(t.seedAmount, t.seedAsset.decimals)} ${t.seedAsset.symbol}`;
  const first = t.starts[0];
  const part = t.starts.length === 1 && first!.traced < first!.amount ? `, part of ${paidUnits(first!.amount, t.seedAsset.decimals)} ${t.seedAsset.symbol}` : "";
  const sub = `${severalStarts(t) ? `${formatInt(t.starts.length)} payments, ${paid} in all, ` : `${paid} `}${word}${part}${times ? ` ${/ to /.test(times) ? "from" : "on"} ${times}` : ""}${worth ? `, ${worth} then` : ""}`;
  const head = (): { text: string; bold: string | null; notes: string[] } => {
    if (busy && past === null && stoppedAtStart(t, busy)) return { text: busyHeadline(busy, false), bold: null, notes: [busyStoppedText(t, false)] };
    const plain = plainHead(t, a, past);
    const limit = a.outcomes[0]?.group === "open" ? (limitSaid(t)?.replace(/, so some of .*$/, ".").replace(/^The trace reached/, "The trace stopped at").replace(" and used up its budget", " and its budget") ?? null) : null;
    const way = plain && a.way ? `Also on the route: ${shortLabel(a.way.entity)}, labelled.` : null;
    const notes = [way, busy && past === null ? "The shares past the busy wallet are estimates. Report the address paid first." : null, limit].filter((x) => x !== null);
    if (plain) return { ...plain, notes };
    const text = moneyAnswer(t, a, { past, own: false })?.short ?? a.short;
    const top = rowsOf(t, a)[0];
    const name = top ? rowWords(t, top).name : "";
    return { text, bold: name && text.includes(name) ? name : null, notes };
  };
  const chip = startChip(t);
  const h = head();
  // The facts at the top say where the most went. What they do not say stays a line under them.
  const more = plainHead(t, a, past) === null && (past !== null || (busy !== null && stoppedAtStart(t, busy)) || / another chain/.test(h.text));
  return { kind: "lead", report: `${CHAIN_NAMES[t.chain]} trace report`, made: "", facts: [], sub, chip, ...h, notes: more ? [h.text, ...h.notes] : h.notes };
}

/** Where the money went (traced back: came from) as one picture. Null where nothing was followed. */
export function splitBlock(t: Trace, past: PastService): Extract<Block, { kind: "split" }> | null {
  const busy = busyStartNote(t);
  if (busy && past === null && stoppedAtStart(t, busy)) return null;
  const rows = splitRows(t);
  if (rows.length === 0) return null;
  const back = t.direction === "backward";
  // Money that passed from one start into another is counted once: the shares are of that.
  const once = severalStarts(t) && t.shareBase < t.seedAmount;
  return { kind: "split", back, amount: `${paidUnits(once ? t.shareBase : t.seedAmount, t.seedAsset.decimals)} ${t.seedAsset.symbol}`, word: once ? "counted once" : back ? "received" : "paid", rows };
}

/** "busy wallet", "wallets that pay many people": what these ends nobody names are, and how many places. */
export function walletsName(t: Trace, ends: readonly number[]): { n: number; word: string } {
  const n = new Set(ends.map((i) => t.leads[i]!.address ?? i)).size;
  const kinds = new Set(ends.map((i) => (unnamedService(t.leads[i]!) ? "service" : outcomeGroup(t.leads[i]!))));
  const many = n === 1 ? "" : "s";
  const one = kinds.size === 1 ? [...kinds][0] : null;
  if (one === "batches") return { n, word: n === 1 ? "wallet that pays many people" : "wallets that pay many people" };
  return { n, word: one === "service" ? `unknown service${many}` : one === "busy" ? `busy wallet${many}` : `unknown wallet${many}` };
}

/** What to do now, in a line or two. `wallets`: the ends nobody names, to ask about where no company is known. */
export function nextBlock(t: Trace, past: PastService, asked: readonly Company[] = companies(t), wallets: readonly number[] = []): Extract<Block, { kind: "next" }> | null {
  if (past === "service") return null;
  const busy = busyStartNote(t);
  if (busy) return { kind: "next", bold: "Report the address paid.", text: `It is a busy wallet, owner unknown. An official request can find out who runs it and whose account got the ${severalStarts(t) ? "payments" : "payment"}.` };
  const back = t.direction === "backward";
  const list = asked.filter((c) => c.category !== "bridge");
  const c = list[0];
  if (c) {
    const n = c.payments.length;
    const share = c.equiv * 2n < t.shareBase ? ` (${wholePercent(c.equiv, t.shareBase)} of the money)` : "";
    const others = list.slice(1, 4).map((x) => x.name);
    return {
      kind: "next",
      bold: `Ask ${c.name}`,
      text: `whose account${n > 1 ? "s" : ""} ${back ? "sent" : "got"} the ${n > 1 ? `${formatInt(n)} payments` : "payment"}${share}. Send it this report.${others.length > 0 ? ` Then ask ${others.join(", ")}${list.length > 4 ? ` and ${formatInt(list.length - 4)} more` : ""}.` : ""}`,
    };
  }
  const top = mainRouteLead(t);
  const l = top === null ? undefined : t.leads[top];
  const open = l?.kind.kind === "unexplored";
  const { n, word } = walletsName(t, wallets);
  // No company, but wallets whose owner an official request can find: "Report to hand over" names the same ones.
  const NOBODY: Extract<Block, { kind: "next" }> =
    wallets.length > 0
      ? { kind: "next", bold: "No company to ask yet.", text: `The owner${n === 1 ? "" : "s"} of the ${n === 1 ? "" : `${formatInt(n)} `}${word} ${n === 1 ? "is" : "are"} still to be identified, usually by an official request or a court order.${open ? " The trace can also go on in the app." : ""}` }
      : { kind: "next", bold: "Nobody to ask yet.", text: open ? "The trace stopped here and can go on in the app." : "New names are added every week, so trace it again later." };
  if (!l || unnamedService(l) || open) return NOBODY;
  const step = shortSteps(t, l, nextSteps(t, l, past), past)[0];
  if (!step) return NOBODY;
  // A step that names no company asks nobody, and a button is no word for paper.
  if (/^No company was identified/.test(step)) return NOBODY;
  const cut = /^(.+?[.!?]) (.+)$/s.exec(step);
  return { kind: "next", bold: cut?.[1] ?? step, text: (cut?.[2] ?? "").replace(/^Press “[^”]+” to follow it\.$/, "") };
}

/** One move of the biggest route. */
export interface Move {
  amount: string;
  brief: string;
  when: string;
  day: string;
  from: string;
  to: string;
  tx: string;
  note: string | null;
  /** So many payments of the same ends made this move, out of how many. */
  several: { n: number; of: number } | null;
}

/** The biggest route, from the payment to where the money went (traced back: to the payment). */
export interface Way {
  /** The points' names for the picture, and whether the point has one. */
  points: { name: string; note: string; kind: "start" | "address" | "end" }[];
  /** `n`: its number on the whole route, the same as in "Report to hand over". */
  moves: ((Move & { n: number }) | { gap: string })[];
  tone: BarTone;
  glyph: string | null;
  /** Traced back: the payment is more than came this way, so other money joined. */
  joined: boolean;
}

const PLAIN_MOVES = new Set(["Payment", "Source of the funds", "The payment traced back"]);

export function biggestWay(t: Trace, max = STEPS_SHOWN): Way | null {
  const main = mainRouteLead(t);
  const r = main === null ? null : routeSteps(t, main, max, true);
  if (main === null || !r) return null;
  const back = t.direction === "backward";
  const a = storyAnswer(t);
  const row = rowsOf(t, a).find((x) => x.leads.includes(main));
  const same = row && ["exchange", "service"].includes(row.outcome.group) && !row.outcome.named ? paymentsAt(t, row.leads) : [];
  const end = serviceTransfers(t, main)[0];
  const other = end ? (back ? end.to.node : end.from.node) : null;
  // Payments of one service to one address are one line of the picture.
  const together = same.filter((p) => p.other !== null && p.other === other);
  const seed = (i: number) => (back ? i === r.steps.length - 1 : i === 0);
  const last = (i: number) => (back ? i === 0 : i === r.steps.length - 1);
  const named = row ? rowWords(t, row).name : null;
  const points = r.steps.map((s, i): Way["points"][number] => {
    if (seed(i)) return { name: "This payment", note: "", kind: "start" };
    const id = s.point.address;
    const label = placeNameOf(s.point.name);
    if (last(i)) return { name: named ?? label ?? (id ? shortId(id, 6, 4) : s.point.name), note: "", kind: "end" };
    return { name: label ?? (id ? shortId(id, 6, 4) : s.point.name), note: label && id ? shortId(id, 6, 4) : "", kind: "address" };
  });
  const moves = r.steps.slice(0, -1).map((s, i): Way["moves"][number] => {
    const link = s.link;
    if (!link) return { gap: s.gap ?? "" };
    const ends = (k: number) => r.steps[k]!.point.address ?? (seed(k) ? "This payment" : points[k]!.name);
    const ofEnd = (back ? i === 0 : i === r.steps.length - 2) && together.length > 1;
    const sum = together.reduce((n, p) => n + p.equiv, 0n);
    return {
      n: link.n,
      amount: ofEnd ? exactAmount(t, sum) : link.amount,
      brief: ofEnd ? about(t, sum) : `${roughUnits(BigInt(link.sum), link.asset.decimals)} ${link.asset.symbol}`,
      when: ofEnd ? daysWords(together.map((p) => p.time)) : link.time === null ? "Time not known" : `${timeWords(link.time)} UTC`,
      day: ofEnd ? daysWords(together.map((p) => p.time)) : link.time === null ? "" : dayWords(link.time),
      from: ofEnd && back && new Set(together.map((p) => p.from)).size > 1 ? `${named ?? "Services"}, ${plural(new Set(together.map((p) => p.from)).size, "address", "addresses")}` : ends(i),
      to: ofEnd && !back && new Set(together.map((p) => p.to)).size > 1 ? `${named ?? "Services"}, ${plural(new Set(together.map((p) => p.to)).size, "address", "addresses")}` : ends(i + 1),
      tx: ofEnd ? "" : link.tx.replace(/^transactions? /, ""),
      note: PLAIN_MOVES.has(link.what) ? null : link.what.replace(/^Likely change back to the sender \(.*\)$/, "Likely change back to the sender."),
      several: ofEnd ? { n: together.length, of: same.length } : null,
    };
  });
  // How much of what the end got came this way.
  if (row && same.length > together.length && together.length > 0) {
    const all = same.reduce((n, p) => n + p.equiv, 0n);
    const at = points.find((p) => p.kind === "end")!;
    at.note = back ? `${formatInt(together.length)} of the ${formatInt(same.length)} payments` : `${roughUnits(together.reduce((n, p) => n + p.equiv, 0n), t.seedAsset.decimals)} of ${about(t, all)}`;
  }
  const links = r.steps.flatMap((s) => (s.link ? [s.link] : []));
  const [one, two] = [links[0], links.at(-1)];
  const joined = back && one !== undefined && two !== undefined && one.asset.symbol === two.asset.symbol && BigInt(two.sum) * 100n > (together.length > 1 ? together.reduce((n, p) => n + p.equiv, 0n) : BigInt(one.sum)) * 101n;
  return { joined, points, moves, tone: row ? outcomeTone(row.outcome) : "open", glyph: row ? glyphOf(t, row) : null };
}

/** A point's name where it has one: never the short address the graph gives the others. */
function placeNameOf(name: string): string | null {
  if (/^(?:Start: )?(?:tx )?(?:0x)?[0-9A-Za-z]{2,12}…[0-9A-Za-z]{2,8}$/.test(name)) return null;
  const plain = shortLabel((nameInTitle(name) ?? name).replace(/^(?:Start: |Likely )/, "").replace(/ \([^()]*\)$/, ""));
  return / \(Low\)$/.test(name) ? `${plain} (unsure)` : plain;
}

/** That route across the first page: its first and its last points where it is long. */
export function stripBlock(way: Way): Extract<Block, { kind: "strip" }> {
  const { points, moves } = way;
  const link = (m: Way["moves"][number]) => ("gap" in m ? { over: "", under: "", gap: true } : { over: m.brief, under: m.day.replace(/([A-Z][a-z]{2})[a-z]+ (?=\d{4})/g, "$1 "), gap: false });
  const base = { kind: "strip", tone: way.tone, glyph: way.glyph } as const;
  if (points.length <= STRIP_POINTS) return { ...base, points, links: moves.map(link) };
  const tail = points.length - 2;
  const [first, last] = [moves[0]!, moves[moves.length - 1]!];
  // Counted on the whole route: the steps left out of the list are left out here too.
  const skipped = { over: plural("gap" in first || "gap" in last ? moves.length - 2 : last.n - first.n - 1, "more step"), under: "", gap: true };
  return { ...base, points: [points[0]!, points[1]!, points[tail]!, points[tail + 1]!], links: [link(first), skipped, link(last)] };
}

/** Account chains: every transfer followed was traced whole, so no amount of it is an estimate. */
const wholeTransfers = (t: Trace) => t.chain !== "bitcoin" && t.flows.length > 0 && t.flows.every((f) => f.transfer !== null && (f.transfer - f.amount) * 1000n <= f.transfer);

/** The line under the first page's picture. */
export function wordsNote(t: Trace): string {
  const said = sharesCaution(sharesNote(t))?.line;
  return said && !wholeTransfers(t) ? cap(said.replace(/^The money was mixed: /, "")) : "";
}

/** A payment as an entry of a list. */
export function payBlock(p: Payment, n: string): Extract<Block, { kind: "pay" }> {
  const note = [
    p.whole ? `Part of a payment of ${p.whole}.` : null,
    p.deposit ? "“From” is possibly the customer's own deposit address." : null,
    p.note ? `${cap(p.note)}.`.replace(/\.\.$/, ".") : null,
  ].filter(Boolean).join(" ");
  return {
    kind: "pay",
    n,
    title: p.time === null ? timeWords(p.time) : `${timeWords(p.time)} UTC`,
    figure: p.amount,
    rows: [
      ...(p.from ? [{ label: "From", value: p.from }] : p.tx ? [{ label: "From", value: "the sending addresses in the transaction" }] : []),
      ...(p.to ? [{ label: "To", value: p.to }] : []),
      ...(p.tx ? [{ label: "Transaction", value: p.tx }] : []),
      ...(p.deposit?.into[0] ? [{ label: "Before that", value: p.deposit.into[0].txid }] : []),
    ],
    note,
  };
}

/** The largest payments, the largest first, and how many are left. */
export function largestPayments(all: readonly Payment[], max: number): { shown: Payment[]; left: number } {
  const shown = [...all].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0)).slice(0, max);
  return { shown, left: all.length - shown.length };
}

/** How sure it is that the addresses are the company's. */
export function sureText(c: Company): string {
  const one = new Set(c.payments.map((p) => p.to)).size <= 1;
  const these = one ? "This address is" : "These addresses are";
  if (c.sure === "recorded") return `Known from a public record of ${whose(c.name)} swaps.`;
  return c.sure === "likely" || c.sure === "possibly" ? `${these} ${c.sure} ${whose(c.name)}, not confirmed.` : `${these} labelled ${c.name}, not confirmed.`;
}
