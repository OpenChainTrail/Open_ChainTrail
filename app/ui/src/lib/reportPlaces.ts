// Every place a trace found, one entry each (ADR-0167): what it is, how much, how that is known and the way there.
// A transaction is printed in full once, in the Transfers table, and named by its number (T1, T2 …) everywhere
// else in the part; before, a trace of twenty places printed the same ids over eleven pages. What two places have
// word for word in common is said at the first of them and pointed to from the next. Nothing is left out: an id
// the table does not print stands here in full.

import { bridgeExitText, cap } from "./bridge";
import { amountBasis, exactAmount } from "./export";
import { formatInt, formatShare, formatUtc } from "./format";
import { type LeadGroup, groupLeads } from "./leadGroups";
import { leadCategory } from "./leadNames";
import { linksAt, linksText } from "./links";
import { labelCaution, labelStatement } from "./labelBasis";
import { CONFIDENCE_MEANING, CONFIDENCE_NAMES, atStartText, describeClaim, knownAtStop } from "./meaning";
import { type MLead, type Trace, assetKey, certainPart, foundBySpend, isAllocated, isAtStart, labelRecord, leadKind, leadShare, saysConfidence } from "./model";
import { nameFromText } from "./namedBy";
import type { Block } from "./report";
import { placesHeading, transferNumbers } from "./reportParts";
import { leadPayment, paidFrom } from "./routeTable";
import { leadCanBeAsked } from "./story";
import { heldMeaning } from "./swaps";
import type { Confidence } from "../api/types";

/** Places given with all that is known of them; the smaller ones keep their first lines and the way there. */
export const DETAIL_LEADS = 40;

/** A place: the leads at one address with one outcome, and what they come to together. */
export type Place = LeadGroup<MLead, bigint> & { equiv: bigint; first: MLead };

/** The trace's places, largest first: the numbers the report gives them. */
export function placesOf(t: Trace): Place[] {
  const desc = (a: { equiv: bigint }, b: { equiv: bigint }) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0);
  return groupLeads<bigint, MLead>(t.leads.map((lead, index) => ({ lead, index })).sort((a, b) => desc(a.lead, b.lead)))
    .map((g) => ({ ...g, equiv: g.members.reduce((s, x) => s + x.lead.equiv, 0n), first: g.members[0]!.lead }))
    .sort(desc);
}

/** What stands for a transaction here: its number in the Transfers table, "the payment" for a start, else null. */
export type NameTx = (txid: string) => string | null;

export function txNames(t: Trace, printed: boolean): NameTx {
  const numbers = printed ? transferNumbers(t) : new Map<string, string>();
  const starts = [...new Set(t.starts.map((s) => s.txid))];
  return (txid) => {
    const i = starts.indexOf(txid);
    if (i >= 0) return starts.length > 1 ? `payment ${i + 1}` : "the payment";
    return numbers.get(txid) ?? null;
  };
}

const TX = /(transaction )?((?:0x)?[0-9a-f]{64})(?![0-9a-f])/g;

/** `text` with every transaction the Transfers table prints named by its number. */
export const withNumbers = (text: string, name: NameTx): string => text.replace(TX, (whole, word: string | undefined, id: string) => {
    const short = name(id);
    return short === null ? whole : short.startsWith("T") ? `${word ?? ""}${short}` : short;
  });

/** The way to a place, as numbers in the order the trace followed them. A trace back is said so: its arrows would
 * read as the money's. */
export function pathLine(t: Trace, l: MLead, name: NameTx): string {
  const spend = foundBySpend(t, l);
  // The transaction that showed a service moved the money on from it: it is no step to the place.
  const path = spend ? l.path.filter((x) => x !== spend.txid) : l.path;
  const steps = path.map((x) => name(x) ?? x);
  if (steps.length === 0) return "the start itself";
  const coin = l.vout !== null && l.vout !== undefined && l.txid === path[path.length - 1] ? ` (output ${l.vout})` : "";
  return t.direction === "backward" ? `back from ${steps.join(", then ")}${coin}` : `${steps.join(" → ")}${coin}`;
}

type Line = Extract<Block, { kind: "place" }>["lines"][number];

/** Says a long text once: the next place with the same one points to the first. */
class Said {
  private texts = new Map<string, number>();
  private evidence: { n: number; items: string[] }[] = [];

  text(label: string, text: string, n: number): string {
    const key = `${label}|${text}`;
    const at = this.texts.get(key);
    if (at !== undefined && text.length > 60) return `the same as at ${at}`;
    if (at === undefined) this.texts.set(key, n);
    return text;
  }

  /** The evidence of a place: what an earlier one has whole, by its number, then what is this one's own. */
  list(items: string[], n: number): string {
    const has = (a: string[], b: string[]) => b.every((x) => a.includes(x));
    const before = this.evidence.filter((e) => has(items, e.items)).sort((a, b) => b.items.length - a.items.length || a.n - b.n)[0];
    this.evidence.push({ n, items });
    if (!before || before.items.join("; ").length <= 60) return items.join("; ");
    const own = items.filter((x) => !before.items.includes(x));
    return own.length === 0 ? `the same as at ${before.n}` : `the same as at ${before.n}; and ${own.join("; ")}`;
  }
}

export interface PlaceOptions {
  /** The report prints the Transfers table: its numbers stand for the ids. */
  transfers: boolean;
  /** How each place is known and the way there; without it, its first lines alone. */
  details: boolean;
  /** Places given in full whatever their size (a note or a picture is on them). */
  inFull: (p: Place) => boolean;
  /** Printed under a place: the person's notes and pictures of it. */
  under: (p: Place, n: number) => Block[];
}

const amountText = (t: Trace, l: Pick<MLead, "amount" | "equiv" | "asset">): string => exactAmount(t, l.amount, l.asset);

/** The first lines of a place: its amount and share, and in a line what else a table row would say. */
function placeMeta(t: Trace, p: Place, name: NameTx): string {
  const l = p.first;
  const swapped = t.chain !== "bitcoin" && assetKey(l.asset) !== assetKey(t.seedAsset);
  const shared = p.members.filter((x) => isAllocated(t, x.lead)).length;
  const part = certainPart(l);
  const one = p.members.length === 1;
  const when = foundBySpend(t, l)?.arrived ?? leadPayment(t, p.members[0]!.index).time;
  return [
    `${leadKind(t, l)}${l.category ? `, ${leadCategory(l)}` : ""}`,
    // At an end not followed only the amount has a basis: "On-chain fact" there read as if the end were known.
    ...(saysConfidence(l) ? [`${describeClaim(l.claim).kind.toLowerCase()}${l.claim.kind === "fact" ? "" : `, ${CONFIDENCE_NAMES[l.confidence].toLowerCase()} confidence`}`] : []),
    ...(swapped ? [`= ${exactAmount(t, p.equiv)} of the traced amount`] : []),
    one ? `amount ${withNumbers(amountBasis(t, l, true), name)}` : `amount ${shared === 0 ? "on-chain" : shared === p.members.length ? "allocated" : "partly allocated"}`,
    // An account trace's basis says it already.
    ...(one && t.chain === "bitcoin" && part !== null && isAllocated(t, l) ? [`at least ${exactAmount(t, part, l.asset)} of it whatever the rule`] : []),
    ...(when !== null ? [`${one ? "" : "first "}${formatUtc(when)}`] : []),
    `${formatInt(l.hops)} step${l.hops === 1 ? "" : "s"}`,
  ].join(" · ");
}

function placeLines(t: Trace, p: Place, n: number, name: NameTx, said: Said): Line[] {
  const l = p.first;
  const index = p.members[0]!.index;
  const c = describeClaim(l.claim);
  const record = labelRecord(t, l.address, l.claim);
  const from = nameFromText(t, l);
  const caution = record ? labelCaution(record) : (from?.caution ?? null);
  const spend = foundBySpend(t, l);
  // The records request says it of the services it lists; those past a payout chain are told here alone.
  const before = l.pastChain && leadCanBeAsked(t, index) ? paidFrom(t, index) : null;
  const once = (label: string, text: string): Line => ({ label, text: said.text(label, withNumbers(text, name), n) });
  return [
    ...(isAtStart(l) ? [once("Why no share", atStartText(t.direction))] : []),
    ...(saysConfidence(l)
      ? [once("How it is known", `${c.headline}${record ? ` ${labelStatement(record)}` : ""}`)]
      : [once("What is known", heldMeaning(t, index) ?? knownAtStop(l.kind, t.direction))]),
    ...(from ? [once("Where the name is from", from.says)] : []),
    ...(linksAt(t, l).length > 0 ? [once("Linked company", linksText(linksAt(t, l)))] : []),
    ...(caution ? [once("Caution", caution)] : []),
    ...(c.evidence.length > 0 ? [{ label: "Evidence", text: said.list(c.evidence.map((e) => withNumbers(e, name)), n) }] : []),
    ...(c.url ? [once("Source", `${c.url}${c.asOf ? ` (as of ${c.asOf})` : ""}`)] : []),
    ...(spend
      ? [{ label: "Found by", text: `transaction ${name(spend.txid) ?? spend.txid}${spend.time !== null ? ` (${formatUtc(spend.time)})` : ""}, the last step, which moved the funds on from the address and shows it is a service` }]
      : []),
    ...(before ? [{ label: "Paid from", text: `${before.address}: the deposit address, if the service gathered it into this wallet` }] : []),
    ...(l.bridgeExits ?? []).map((e): Line => {
      const x = bridgeExitText(e);
      return { label: x.kind, text: withNumbers([cap(x.headline), ...x.details].join("; "), name) };
    }),
  ];
}

/** Lines that only point to one and the same earlier place, as one line. */
function joined(lines: Line[]): Line[] {
  const out: Line[] = [];
  for (const l of lines) {
    const had = /^the same as at \d+$/.test(l.text) ? out.find((x) => x.text === l.text) : undefined;
    if (had) had.label = `${had.label}, ${l.label.charAt(0).toLowerCase()}${l.label.slice(1)}`;
    else out.push({ ...l });
  }
  return out;
}

/** Every place of the trace, largest first. */
export function placeBlocks(t: Trace, o: PlaceOptions): Block[] {
  const places = placesOf(t);
  const name = txNames(t, o.transfers);
  const said = new Said();
  const each = t.chain === "bitcoin" ? "coins" : "leads";
  const out: Block[] = [{ kind: "heading", level: 2, text: `${placesHeading(t)} (${formatInt(places.length)})` }];
  if (places.length === 0) return [...out, { kind: "text", text: "None." }];
  const inFull = (p: Place, i: number) => o.details && (i < DETAIL_LEADS || p.first.category === "exchange" || o.inFull(p));
  const left = o.details ? places.filter((p, i) => !inFull(p, i)).length : 0;
  const used = (["high", "medium", "low"] as Confidence[]).filter((x) => places.some((p) => saysConfidence(p.first) && p.first.claim.kind !== "fact" && p.first.confidence === x));
  const guide = [
    "Largest first.",
    ...(o.details && o.transfers && t.flows.length > 0 ? ["T1, T2 … are the transactions of the Transfers table, each printed there in full."] : []),
    ...(used.length > 0 ? [`${used.map((x) => `${CONFIDENCE_NAMES[x]} confidence: ${CONFIDENCE_MEANING[x].charAt(0).toLowerCase()}${CONFIDENCE_MEANING[x].slice(1)}`).join(". ")}.`] : []),
    ...(places.length < t.leads.length ? [`${cap(each)} at one address with the same outcome are one place, their amounts added up; each one is in the Excel workbook and the JSON export of this trace.`] : []),
    ...(left > 0 ? [`How it is known is told for the ${formatInt(DETAIL_LEADS)} largest and any that reached an exchange or carry a note; for the other ${formatInt(left)} it is in the Excel workbook and the JSON export.`] : []),
  ];
  out.push({ kind: "text", style: "small", text: guide.join(" ") });
  places.forEach((p, i) => {
    const l = p.first;
    const share = leadShare(t, { ...l, equiv: p.equiv }) ?? "not a share";
    const many = p.members.length > 1;
    const full = inFull(p, i);
    out.push({
      kind: "place",
      n: String(i + 1),
      title: l.title,
      figure: `${amountText(t, { ...l, amount: p.amount, equiv: p.equiv })} · ${share}`,
      address: l.address,
      meta: placeMeta(t, p, name),
      lines: [
        ...(many ? [{ label: "In all", text: `${formatInt(p.members.length)} ${each}, the largest ${amountText(t, l)} (${formatShare(l.equiv, t.shareBase)}). From here on about the largest:` }] : []),
        ...(full ? joined(placeLines(t, p, i + 1, name, said)) : []),
        ...(o.details ? [{ label: "Path", text: pathLine(t, l, name) }] : []),
      ],
    });
    if (full) out.push(...o.under(p, i + 1));
  });
  return out;
}

/** The numbers of the services past a possible payout chain among the places. */
export function pastChainPlaces(t: Trace): string[] {
  return placesOf(t).flatMap((p, i) => (p.first.pastChain && leadCanBeAsked(t, p.members[0]!.index) ? [String(i + 1)] : []));
}
