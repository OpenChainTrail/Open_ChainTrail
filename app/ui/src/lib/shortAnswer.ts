// The answer at a glance (ADR-0167): the places the money went, a row each, under a short headline;
// the cautions as one line each that opens; and the few things to do. Every word here is a shorter form of
// one the trace already says (`story.ts`, `nextSteps.ts`, `namedBy.ts`), whose whole sentence opens behind it:
// a label stays "labelled", an inference "likely", a possibility "possibly".

import type { Claim, Confidence } from "../api/types";
import { formatInt, formatShare, plural, shortId, whose } from "./format";
import { CONFIDENCE_RANK, categoryName } from "./meaning";
import { type MLead, type Trace, saysConfidence } from "./model";
import { nameFromText, groupName, nameQualityNote } from "./namedBy";
import { nameInTitle, quoted, shortLabel, unlistedTitle } from "./names";
import { type NextSteps, type PastService, endsAtSame, recordsFrom, whoToTell } from "./nextSteps";
import { askedFor } from "./links";
import { type Outcome, type StoryAnswer, atLimit, placesOf, unnamedService } from "./story";
import { aboutUnits } from "./storyMoney";

/** A row of the answer: one place, or several of one name. */
export interface PlaceRow {
  key: string;
  outcome: Outcome;
  /** Its leads, the largest first: a press tells the first one's route. */
  leads: number[];
  equiv: bigint;
  share: string;
  /** "Likely Changelly", "Still held where it arrived". */
  name: string;
  /** What it is, for a named one: "swap service". */
  kind: string | null;
  /** "at 3 addresses", "TKmyTR…zzmS". */
  sub: string | null;
  /** How the row is known, where the page says it: the least sure of its leads. */
  claim: Claim | null;
  /** "6.889 BTC", "up to 0.0142 WETH". */
  amount: string;
}

/** Names shown one by one in a group of services; the rest are one row. */
const NAMES_SHOWN = 4;

const sum = (t: Trace, leads: readonly number[]) => leads.reduce((n, i) => n + t.leads[i]!.equiv, 0n);
const rankOf = (c: Claim) => (c.kind === "fact" ? 9 : CONFIDENCE_RANK[c.confidence]);

/** The claim a row wears: the least sure one, an inference before a label of the same confidence. */
function rowClaim(ls: readonly MLead[]): Claim | null {
  const said = ls.filter(saysConfidence).map((l) => l.claim).filter((c) => c.kind !== "fact");
  return said.sort((a, b) => rankOf(a) - rankOf(b) || (a.kind === "inference" ? -1 : 1))[0] ?? null;
}

/** An end's name and what it is, without how it was found: "Likely Bitso (exchange): deposit address". */
export function placeName(l: Pick<MLead, "title" | "category">): { name: string; kind: string | null } | null {
  const name = nameInTitle(l.title);
  if (!name) return null;
  const likely = unlistedTitle(l.title).startsWith("Likely ") ? "Likely " : "";
  const kind = categoryName(l.category);
  return { name: `${likely}${shortLabel(name)}`, kind: kind === kind.toUpperCase() ? kind : kind.toLowerCase() };
}

const several = (n: number) => (n > 1 ? `${formatInt(n)} addresses` : null);

/** Where money still held lies, a label said only for the part of it at the address it names. */
function heldAt(t: Trace, leads: readonly number[], n: number): string | null {
  const at = leads.filter((i) => t.leads[i]!.restLabel);
  if (at.length === 0) return several(n);
  const names = new Set(at.map((i) => shortLabel(t.leads[i]!.restLabel!.entity)));
  const labelled = names.size === 1 ? `labelled ${[...names][0]!}` : "with a label";
  if (n === 1) return `an address ${labelled}`;
  const places = placesOf(t, [...at]);
  if (at.length === leads.length) return `${formatInt(n)} addresses ${labelled}`;
  return `${formatInt(n)} addresses, ${formatShare(sum(t, at), t.shareBase)} at ${places === 1 ? "one" : formatInt(places)} ${labelled}`;
}

/** A group that is not named services, in a few words. */
function plainRow(t: Trace, o: Outcome): { name: string; sub: string | null } {
  const n = placesOf(t, o.leads);
  const forward = t.direction === "forward";
  const first = t.leads[o.leads[0]!]!;
  const moved = forward ? "it may have moved on" : "it came from further back";
  // "Not followed further" alone reads as if the money were still there.
  if (o.named) return { name: o.label, sub: o.group === "open" || o.leads.some((i) => atLimit(t.leads[i]!)) ? moved : null };
  switch (o.group) {
    case "held":
      return { name: "Still held where it arrived", sub: heldAt(t, o.leads, n) };
    case "busy":
      return forward ? { name: n > 1 ? "Busy wallets, owner unknown" : "A busy wallet, owner unknown", sub: several(n) } : { name: o.label, sub: several(n) };
    case "batches":
      return { name: n > 1 ? "Wallets that pay many people, owner unknown" : "A wallet that pays many people, owner unknown", sub: several(n) };
    case "past_chain":
      return { name: "Possibly a service's payments to other people", sub: `${plural(n, "place")} after one address` };
    case "contract": {
      const called = /^Sent to (a contract.+)$/.exec(first.title)?.[1];
      return n === 1 && called ? { name: called.charAt(0).toUpperCase() + called.slice(1), sub: null } : { name: o.label, sub: n > 1 ? `${formatInt(n)} contracts` : null };
    }
    case "open": {
      const told = /^(We stopped here after [^;]+); (.+)$/.exec(o.plainNames[0] ?? "");
      if (told && o.plainNames.length === 1) return { name: told[1]!, sub: `${n > 1 ? `${formatInt(n)} places, ` : ""}${told[2]!.replace(/^the money /, "it ")}` };
      return { name: o.label, sub: `${n > 1 ? `${formatInt(n)} places, ` : ""}${moved}` };
    }
    default:
      return { name: o.label, sub: n > 1 ? several(n) : null };
  }
}

/** The places of the answer, in its order: the bars' groups, where a group of services is split by name so
 * that each row says whose it is and how that is known. */
export function placeRows(t: Trace, a: StoryAnswer): PlaceRow[] {
  const bound = t.chain !== "bitcoin" && t.rule === "poison" && t.direction === "forward";
  const row = (o: Outcome, key: string, leads: number[], name: string, kind: string | null, sub: string | null, claim: Claim | null): PlaceRow => {
    const equiv = sum(t, leads);
    return { key, outcome: o, leads, equiv, share: formatShare(equiv, a.total), name, kind, sub, claim, amount: `${bound ? "up to " : ""}${aboutUnits(equiv, t.seedAsset.decimals)} ${t.seedAsset.symbol}` };
  };
  return a.outcomes.flatMap((o): PlaceRow[] => {
    if (o.named || !["exchange", "service", "mixer", "flagged"].includes(o.group)) {
      const { name, sub } = plainRow(t, o);
      const chain = o.group === "past_chain" && t.source.kind === "bitcoin" ? t.source.view.payout_chains?.[0]?.claim : null;
      return [row(o, o.key, o.leads, name, null, sub, chain ?? (o.group === "past_chain" ? null : rowClaim(o.leads.map((i) => t.leads[i]!))))];
    }
    const by = new Map<string, number[]>();
    for (const i of o.leads) {
      const l = t.leads[i]!;
      const p = placeName(l);
      const key = p ? `${p.name}|${p.kind}` : unnamedService(l) ? "unnamed" : `?${l.title}`;
      by.set(key, [...(by.get(key) ?? []), i]);
    }
    const parts = [...by.entries()].sort((x, y) => (sum(t, y[1]) > sum(t, x[1]) ? 1 : -1));
    const shown = parts.length > NAMES_SHOWN ? parts.slice(0, NAMES_SHOWN - 1) : parts;
    const others = parts.slice(shown.length).flatMap(([, ls]) => ls);
    // One company under two names ("Binance", "Likely Binance"): the address tells the rows apart.
    const entity = (ls: readonly number[]) => nameInTitle(t.leads[ls[0]!]!.title);
    const rows = shown.map(([key, leads]) => {
      const l = t.leads[leads[0]!]!;
      const p = placeName(l);
      const n = placesOf(t, leads);
      const twin = p !== null && shown.some(([k, ls]) => k !== key && entity(ls) === entity(leads));
      const at = n > 1 ? `at ${formatInt(n)} addresses` : twin && l.address ? shortId(l.address, 6, 4) : null;
      const claim = rowClaim(leads.map((i) => t.leads[i]!));
      if (p) return row(o, `${o.key}:${key}`, leads, p.name, p.kind, at, claim);
      const said = leads.length === 1 && l.possiblySays ? `${l.possiblySays} (possibly)` : null;
      if (key === "unnamed") return row(o, `${o.key}:${key}`, leads, n > 1 ? "Unknown services" : "Unknown service", "an exchange or similar", said ?? at, claim);
      return row(o, `${o.key}:${key}`, leads, l.title, null, at, claim);
    });
    if (others.length > 0)
      rows.push(row(o, `${o.key}:others`, others, o.group === "exchange" ? "Other exchanges" : o.group === "service" ? "Other services" : "Others", null, plural(others.length, t.chain === "bitcoin" ? "coin" : "payment"), rowClaim(others.map((i) => t.leads[i]!))));
    return rows;
  });
}

/** The one mark that stands beside the figure, where every lead the headline speaks of is in one row. */
export function headRow(rows: readonly PlaceRow[], headShare: string): PlaceRow | null {
  const first = rows[0];
  return first && first.claim !== null && (first.share === headShare || `up to ${first.share}` === headShare) ? first : null;
}

/** A caution in one line, and its whole sentence. */
export interface Caution {
  line: string;
  text: string;
}

const SURE = { high: "quite", medium: "fairly", low: "not very", certain: "quite" } as const;

/** How good the name of the answer's largest end is. Null where nothing is named. */
export function nameCaution(t: Trace, lead: number | undefined): Caution | null {
  const l = lead === undefined ? undefined : t.leads[lead];
  // Only where the end itself is named: "Funds at rest" and "Not followed further" are no names.
  const stop = l ? /^(?:Stopped at|Came from) a labelled address[^:]*: (.+?)(?: \((?:this trace's limit|not followed)[^()]*\))?$/.exec(l.title) : null;
  if (stop) return { line: `${quoted(shortLabel(stop[1]!.replace(/ \([^()]*$/, "")))} is a label: a lead, not proof.`, text: nameFromText(t, l!)?.says ?? "The name is not confirmed by whoever holds the address." };
  if (!l || !(l.claim.kind === "attribution" || (l.kind.kind === "endpoint" && nameInTitle(l.title)))) return null;
  const quality = nameQualityNote(t);
  const from = nameFromText(t, l);
  const name = nameInTitle(l.title);
  const rest = [quality, from ? `${from.says}${from.caution ? ` ${from.caution}` : ""}` : null].filter((x) => x !== null).join(" ");
  if (name && (groupName(t, l) || /not confirmed/.test(rest))) return { line: `${shortLabel(name)} has not confirmed this address is its own.`, text: rest };
  if (l.claim.kind !== "attribution") {
    const sure = l.claim.kind === "inference" ? `, ${l.claim.confidence} confidence` : "";
    return { line: `The name ${name ? shortLabel(name) : ""} is inferred: a lead, not proof.`, text: rest || `No label names this address itself: what ties it to the name was read from the blockchain (inferred${sure}).` };
  }
  return {
    line: `The name ${shortLabel(name ?? l.title)} is a label: a lead, not proof.`,
    text: rest || `We are ${SURE[l.claim.confidence]} sure of it (${l.claim.confidence} confidence). Only whoever runs the address can confirm it is theirs.`,
  };
}

/** Amounts that are shares, in one line. */
export function sharesCaution(shares: string | null): Caution | null {
  if (!shares) return null;
  const certain = /^(>?[\d.]+%) of what the ends got is certain/.exec(shares)?.[1];
  if (certain) return { line: Number(certain.replace(/[>%]/g, "")) >= 99 ? "The amounts are almost exact." : `${certain.replace(/^>/, "More than ")} of the amounts is certain, the rest is an estimate.`, text: shares };
  const bound = shares.includes("(an upper bound)");
  return { line: bound ? "The money was mixed, so each amount is the most it can be." : "The money was mixed, so amounts are estimates.", text: shares };
}

/** What to do about a theft, in one plain line: with the company the payment was sent from, where no exchange is named. */
export const REPORT = "If the money was stolen, report it and attach this report.";
export const REPORT_AND_TELL = "If the money was stolen, report it in your country and attach this report. If you sent it from an exchange or an app, tell them too.";

/** What to do at an end in at most three short lines. The whole of it, with what each rests on, is `nextSteps`,
 * shown behind them. Past a service, and at any end this has no shorter words for, its own sentences stand. */
export function shortSteps(t: Trace, l: MLead, n: NextSteps, past: PastService): string[] {
  const forward = t.direction === "forward";
  const long = n.steps.map((s) => s.replace(/^If these funds were stolen or taken in a scam, report the theft and include a report of this trace \(.+?\) with the details below\./, REPORT));
  // A note on the name is one of the cautions, not a thing to do.
  const acts = long.filter((s) => !/^(?:The name is|This is a lead|The funds (?:reached|came from) an address (?:labelled|that is listed)|“.+” is a label|That it is a vault|A listing is a lead)/.test(s));
  if (past !== null || l.pastChain) return long;
  const name = l.restLabel ? shortLabel(l.restLabel.entity) : nameInTitle(l.title);
  const who = name ? askedFor(t, l, name) : [];
  const team = who.length === 1 ? `${whose(who[0]!)} compliance team` : `the compliance teams of both ${who.join(" and ")}`;
  const official = `${REPORT}${name ? ` ${name} usually names the account holder only on an official request.` : ""}`;
  const places = recordsFrom(l, past) ? endsAtSame(t, l, past).length : 1;
  const these = places > 1 ? (places === 2 ? "both deposits" : `these ${formatInt(places)} deposits`) : "this deposit";
  const tell = whoToTell(t, past) !== null ? REPORT_AND_TELL : REPORT;
  switch (n.kind) {
    case "exchange_named":
    case "exchange_likely":
      if (!name) return acts;
      if (!forward) return [`Ask ${team} whose account sent the money. It usually says so only on an official request, which the report can support.`];
      return [`Ask ${team} to look at ${these}${l.category === "exchange" || l.restLabel ? " and, if they can, hold the money" : ""}.`, l.category === "exchange" ? official : REPORT];
    case "service_named":
      if (!name) return acts;
      return forward ? [`Ask ${who.length === 1 ? `${whose(who[0]!)} support` : `the support of both ${who.join(" and ")}`} to look at this payment.`, tell] : [`Ask ${name}: its records may show who sent the money.`, REPORT];
    case "service_likely":
      return [
        "No company was identified. If one is, you can contact them to confirm the wallet and ask about next steps.",
        forward ? tell : REPORT,
      ];
    case "at_rest":
      if (l.swapped) return acts;
      return ["The money is still there, so a freeze may still be possible. Act quickly: it can move at any time.", tell];
    case "contract":
      return ["A contract pools what it is paid, so the trail stops here.", `${tell} Give the contract's address too.`];
    case "bridge":
      return acts.map((s) => (s.startsWith(REPORT) && tell !== REPORT ? tell : s));
    case "limit":
    case "stopped":
      return forward && whoToTell(t, past) !== null && !acts.some((s) => s.startsWith(REPORT)) ? [...acts, tell] : acts;
    default:
      return acts;
  }
}

/** The confidence a claim says, for a meter. */
export const confidenceOf = (c: Claim): Confidence => (c.kind === "fact" ? "certain" : c.confidence);

/** Whether the end is one of the group the row stands for. */
export const holds = (r: PlaceRow, lead: number | null): boolean => lead !== null && r.leads.includes(lead);

/** A route's step in the words of where it went: the step above it already says where from. Whole where the
 * two do not meet (a move between is not listed) or the line is no plain "from → to". */
export function stepShort(line: string, before: string | null, first: boolean): string {
  const m = /^(.+?) → (.+)$/.exec(line);
  if (!m) return line;
  const [, from, to] = m as unknown as [string, string, string];
  const said =
    to === "a swap"
      ? "Swapped for another coin"
      : to.startsWith("back to the sender")
        ? to.replace(/^back/, "Back")
        : to.startsWith("a bridge to")
          ? to.replace(/^a bridge/, "Into a bridge")
          : /^a /.test(to)
            ? `To ${to}`
            : to;
  if (first) return `The payment, to ${to}`;
  const last = before === null ? null : (/ → (.+)$/.exec(before)?.[1] ?? before).replace(/, (?:through \d+ addresses|\d+ transfers)$/, "");
  return last !== null && !last.toLowerCase().startsWith(from.toLowerCase()) ? line : from === "A swap" ? `Out of the swap, to ${to}` : said;
}

/** The end of a route in a few words: its name and what it is, or why the trace stopped there. */
export function endShort(l: Pick<MLead, "title" | "category" | "kind">, plain: string): string {
  const p = l.kind.kind === "endpoint" ? placeName(l) : null;
  // "Likely service: wallet paid out in a batch payout …": the reason opens with the line.
  return p ? `${p.name}${p.kind ? ` (${p.kind})` : ""}` : l.kind.kind === "endpoint" ? plain.replace(/: .+$/, "") : plain.replace(/; the money (?:may have moved on|came from further back)$/, "").replace(/ \(this trace's limit;[^)]*\)$/, "").replace(/ \(still held as of block \d+\)$/, "");
}

/** "possibly paid out as 260 USDT on Ethereum, …" as a line of its own; how it is known stands beside it. */
export function cellLine(cell: string): string {
  const s = cell.replace(/ \(inferred[^()]*\)/, "").replace(/: ask [^:]+$/, "");
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** The sender's label in one line; the whole of it opens behind it. */
export function senderCaution(text: string): string {
  const [first = text] = /^Sent from an address .+?”/.exec(text) ?? [];
  return first === text ? "It was sent from a labelled address." : `It was ${first.charAt(0).toLowerCase()}${first.slice(1)}.`;
}
