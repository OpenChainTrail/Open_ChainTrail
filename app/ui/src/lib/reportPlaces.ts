// Every place a trace found, one entry each (ADR-0167): what it is, how much and how sure that is (ADR-0188).
// A transaction is printed in full once, in the Transfers table, and named by its number (T1, T2 …) everywhere
// else in the part; before, a trace of twenty places printed the same ids over eleven pages. What two places have
// word for word in common is said at the first of them and pointed to from the next. An id the table does not
// print stands here in full.

import { bridgeExitText, cap } from "./bridge";
import { exactAmount } from "./export";
import { formatInt, formatShare, formatUtc } from "./format";
import { type LeadGroup, groupLeads } from "./leadGroups";
import { leadCategory } from "./leadNames";
import { linksAt, linksText } from "./links";
import { labelCaution } from "./labelBasis";
import { CONFIDENCE_NAMES, atStartText, describeClaim, knownAtStop } from "./meaning";
import { type MLead, type Trace, assetKey, foundBySpend, isAllocated, isAtStart, labelRecord, leadShare, saysConfidence } from "./model";
import { nameFromText } from "./namedBy";
import type { Block } from "./report";
import { placesHeading, reportName, transferNumbers } from "./reportParts";
import { leadPayment, paidFrom } from "./routeTable";
import { leadCanBeAsked } from "./story";
import { heldMeaning } from "./swaps";

/** Places given with all that is known of them; the smaller ones keep their first lines. */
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

type Line = Extract<Block, { kind: "place" }>["lines"][number];

/** Says a long text once: the next place with the same one points to the first. */
export class Said {
  private texts = new Map<string, number>();

  text(label: string, text: string, n: number): string {
    const key = `${label}|${text}`;
    const at = this.texts.get(key);
    if (at !== undefined && text.length > 60) return `the same as at ${at}`;
    if (at === undefined) this.texts.set(key, n);
    return text;
  }
}

export interface PlaceOptions {
  /** The report prints the Transfers table: its numbers stand for the ids. */
  transfers: boolean;
  /** Why each place is taken for what it is, and its cautions; without it, its facts alone (ADR-0191). */
  details: boolean;
  /** Places given in full whatever their size (a note or a picture is on them). */
  inFull: (p: Place) => boolean;
  /** Printed under a place: the person's notes and pictures of it. */
  under: (p: Place, n: number) => Block[];
}

const amountText = (t: Trace, l: Pick<MLead, "amount" | "equiv" | "asset">): string => exactAmount(t, l.amount, l.asset);

/** The line under a place: how sure its name is, when the money arrived and how far it is. */
function placeMeta(t: Trace, p: Place): string {
  const l = p.first;
  const swapped = t.chain !== "bitcoin" && assetKey(l.asset) !== assetKey(t.seedAsset);
  const one = p.members.length === 1;
  const shared = p.members.filter((x) => isAllocated(t, x.lead)).length;
  const when = foundBySpend(t, l)?.arrived ?? leadPayment(t, p.members[0]!.index).time;
  return [
    ...(l.category ? [cap(leadCategory(l))] : []),
    // At an end not followed only the amount has a basis: "On-chain fact" there read as if the end were known.
    ...(saysConfidence(l) ? [`${cap(describeClaim(l.claim).kind.toLowerCase())}${l.claim.kind === "fact" ? "" : `, ${CONFIDENCE_NAMES[l.confidence].toLowerCase()} confidence`}`] : []),
    ...(swapped ? [`= ${exactAmount(t, p.equiv)} of the traced amount`] : []),
    ...(shared === 0 ? [] : [shared === p.members.length ? "allocated" : "partly allocated"]),
    ...(when !== null ? [`${one ? "" : "first "}${formatUtc(when)}`] : []),
    `${formatInt(l.hops)} step${l.hops === 1 ? "" : "s"}`,
  ].join(" · ");
}

/** What a person has to know of a place, a line each, with `reasons` why it is taken for what it is and its cautions. All of the
 * evidence is in the CSV export and the evidence bundle (ADR-0188). */
function placeLines(t: Trace, p: Place, n: number, name: NameTx, said: Said, reasons: boolean): Line[] {
  const l = p.first;
  const index = p.members[0]!.index;
  const c = describeClaim(l.claim);
  const record = labelRecord(t, l.address, l.claim);
  const from = nameFromText(t, l);
  const caution = record ? labelCaution(record) : (from?.caution ?? null);
  // The records request says it of the services it lists; those past a payout chain are told here alone.
  const before = l.pastChain && leadCanBeAsked(t, index) ? paidFrom(t, index) : null;
  const once = (label: string, text: string): Line => ({ label, text: said.text(label, withNumbers(text, name), n) });
  // That the money was mixed is what "allocated" says already.
  const why = l.claim.kind === "inference" ? c.evidence.find((e) => !e.startsWith("the traced funds were mixed")) : undefined;
  return [
    ...(isAtStart(l) ? [once("Why no share", atStartText(t.direction))] : []),
    ...(!reasons ? [] : saysConfidence(l) ? (why ? [once("Why", why)] : []) : [once("What is known", heldMeaning(t, index) ?? knownAtStop(l.kind, t.direction))]),
    ...(from && reasons ? [once("The name", `${from.says.split(". Of that address: ")[0]!}.`)] : []),
    ...(linksAt(t, l).length > 0 ? [once("Linked company", linksText(linksAt(t, l)))] : []),
    ...(caution && reasons ? [once("Caution", reportCaution(caution))] : []),
    ...(before ? [{ label: "Paid from", text: `${before.address} (possibly the deposit address)` }] : []),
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

/** A caution in a report: how a wallet's addresses were put together is one sentence here, all of it in the CSV export. */
export const reportCaution = (text: string): string =>
  text.replace(/That this address belongs to the wallet is .*?the customer is whoever was given the address\.(?: A grouping by shared spending can join another owner's addresses to a wallet\.)?/, "It was joined to the wallet by shared spending, which can take in another owner's address.");

/** What a place without a name is known by, for one line: the same of two places makes the second a line in a list. */
const kindOf = (t: Trace, l: MLead): string | null => (l.category === null || l.category === "unknown_service" ? `${reportName(l.title)}|${l.kind.kind}|${l.claim.kind}|${l.confidence}|${isAllocated(t, l)}` : null);

/** Every place of the trace, largest first. Those without a name that are like the one before take one line each. */
export function placeBlocks(t: Trace, o: PlaceOptions): Block[] {
  const places = placesOf(t);
  const name = txNames(t, o.transfers);
  const said = new Said();
  const each = t.chain === "bitcoin" ? "coins" : "leads";
  const out: Block[] = [{ kind: "heading", level: 2, text: `${placesHeading(t)} (${formatInt(places.length)})` }];
  if (places.length === 0) return [...out, { kind: "text", text: "None." }];
  const inFull = (p: Place, i: number) => (i < DETAIL_LEADS || p.first.category === "exchange" || o.inFull(p));
  places.forEach((p, i) => {
    const l = p.first;
    const share = leadShare(t, { ...l, equiv: p.equiv }) ?? "not a share";
    const many = p.members.length > 1;
    const full = inFull(p, i);
    const before = places[i - 1];
    if (before && !many && !o.inFull(p) && !l.pastChain && (l.bridgeExits ?? []).length === 0 && linksAt(t, l).length === 0 && kindOf(t, l) !== null && kindOf(t, l) === kindOf(t, before.first)) {
      const why = l.claim.kind === "inference" ? describeClaim(l.claim).evidence.find((e) => !e.startsWith("the traced funds were mixed")) : undefined;
      const when = foundBySpend(t, l)?.arrived ?? leadPayment(t, p.members[0]!.index).time;
      out.push({
        kind: "place",
        n: String(i + 1),
        title: reportName(l.title),
        figure: `${amountText(t, { ...l, amount: p.amount, equiv: p.equiv })} · ${share}`,
        address: l.address,
        meta: [l.address || !why ? null : cap(withNumbers(why, name)), when === null ? null : formatUtc(when)].filter((x) => x !== null).join(" · "),
        lines: [],
        compact: true,
      });
      return;
    }
    out.push({
      kind: "place",
      n: String(i + 1),
      title: reportName(l.title),
      figure: `${amountText(t, { ...l, amount: p.amount, equiv: p.equiv })} · ${share}`,
      address: l.address,
      meta: placeMeta(t, p),
      lines: [
        ...(many ? [{ label: "In all", text: `${formatInt(p.members.length)} ${each}, the largest ${amountText(t, l)} (${formatShare(l.equiv, t.shareBase)})` }] : []),
        ...(full ? joined(placeLines(t, p, i + 1, name, said, o.details)) : []),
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
