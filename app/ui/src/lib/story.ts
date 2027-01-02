// The story view (ADR-0041): a trace told in plain words, for someone who has never read a
// transaction graph. The short answer first (where the traced funds ended up), then the route
// to one end step by step, then what the trace establishes and what it does not.
//
// Everything here is written from the report through the same records the other views use
// (`Trace`, `routeTable`, a lead's claim): nothing is worked out that the report does not say.
// Amounts after mixing or a swap are shares under the allocation rule, and say so; a label is
// named as a label; an inference says it is one, with its confidence.

import { sentAcross } from "./cross";
import type { Claim, Confidence, EntityCategory, LabelView } from "../api/types";
import { knownToken } from "./assets";
import { formatShare, formatUnitsShort, formatUtcDate, shortId } from "./format";
import { CONFIDENCE_NAMES, CRIME_CATEGORIES, categoryName, describeClaim, flagged, equalSwapWords, historyLimit, splitWords } from "./meaning";
import { type MAsset, type MLead, type Trace, RULE_NAMES, assetKey, foundBySpend, isAllocated, isAtStart, mostlyCertain, leadKind, leadMeaning, leadName, leadShare, severalStarts } from "./model";
import { formatInt, plural } from "./format";
import { type StartsAnswer, startsAnswer } from "./starts";
import { REST_LABELLED, behaviourWords, isBatchPayer, isBusyOnly, isPlainContract } from "./leadNames";
import { listedFirst } from "./labelNotes";
import { labelName, nameInTitle, quoted, shortLabel } from "./names";
import { type CaseDocument, calledInDocument, documentSays, mostStoppedAt, sameDocumentNote } from "./documented";
import { heldAfterSwap, heldMeaning, sharedSwap, swappedTitle } from "./swaps";
import { type OnTheWay, onTheWay } from "./onTheWay";
import { backwardSummary } from "./nextSteps";
import { lateSentence } from "./late";
import { type RouteEnd, type RouteRow, LONG_GAP, days, duration, type RouteTable, routeTable, skippedList } from "./routeTable";

export { duration };

/** Transfers that follow each other within this many seconds are told as one step. A way of
 * telling, not a heuristic: it decides nothing, and the step says it. */
export const QUICK_STEP = 3600;
/** A rest at an address this long or longer is said before the step that ends it. */
export const REST_SAID = 86_400;

/** What an end of the trace is, for the short answer. */
export type OutcomeGroup = "exchange" | "service" | "contract" | "mixer" | "flagged" | "held" | "swapped" | "open" | "origin" | "past_chain" | "busy" | "batches";

export interface Outcome {
  group: OutcomeGroup;
  /** Tells the outcomes apart (a group can be shown in two parts: `named`). */
  key: string;
  /** The part of a "not followed" group that stopped at an address a label names, when the
   * headline leads with it (ADR-0068): its bar is drawn in the label's category colour, with
   * the label's words. Null for a whole group. */
  named: { entity: string; category: MLead["category"]; count: number; addresses: number } | null;
  /** The leads in it (indexes into `Trace.leads`): the largest place first (an address's leads
   * together), and within a place the largest lead first, so the first is where most of it is. */
  leads: number[];
  /** Their seed equivalents together. */
  equiv: bigint;
  /** One sentence: what share went where. */
  text: string;
  /** The same in a few words, without the share: "Reached exchanges". */
  label: string;
  /** The names of the ends (lead titles), each once, largest first; at most five. */
  names: string[];
  /** The same in the Standard level's words. */
  plainNames: string[];
}

export interface StoryAnswer {
  /** The whole answer in sentences (ADR-0064): the largest group first, whatever it is; a
   * labelled stop inside it when that is most of it; then a second point when exchanges or a
   * labelled stop hold a real share elsewhere. A backward trace that was mostly not traced to
   * a source opens with what the funds passed through. Reports print it whole. */
  headline: string;
  /** The same points in their short forms, for the screen (the whole answer opens below it): a
   * label is still called a label, a guess still a guess. */
  short: string;
  /** One line under the short headline when the trace stopped at a limit (the money may have
   * gone further), else null. */
  sub: string | null;
  /** Where a lead stopped at a labelled address (a seizure address a court names, a sanctioned
   * wallet): that end in one sentence, as a label, when the headline says it; else null. */
  named: string | null;
  /** The labelled address most of a forward trace's money went through, where the answer opens with it
   * (ADR-0141); else null. */
  way: OnTheWay | null;
  outcomes: Outcome[];
  /** Fees, and traced amounts too small to follow (small branches), together. */
  rest: bigint;
  /** What the shares are shares of: the traced amount as the report counts it, less what one
   * start paid into another in a trace from several (`Trace.shareBase`). */
  total: bigint;
  /** A trace from several starts (ADR-0095): how many and their sum, and what they count twice;
   * said before the answer. Null for a trace from one start. */
  starts: StartsAnswer | null;
}

/** How a step's amount is known. */
export type StepBasis =
  | { kind: "fact" }
  | { kind: "allocation"; rule: string }
  | { kind: "inferred"; what: string; confidence: Confidence };

export interface StoryStep {
  /** Route table rows (transfers) told in this step. */
  rows: RouteRow[];
  /** The step in a few words, for its one line: "DarkSide → Colonial Pipeline ransom". */
  line: string;
  /** The step in one or two sentences. */
  text: string;
  /** Said before the step: how long the funds sat at the address it starts from. */
  rest: string | null;
  time: number | null;
  /** The last transfer's time where the step tells several between the same two points: they can
   * lie months apart, and the first date alone read as the date of all. */
  until: number | null;
  amount: bigint;
  asset: MAsset;
  basis: StepBasis;
}

/** A step's date, or its first and last where it tells transfers of several days. */
export function stepDates(s: StoryStep): string {
  if (s.time === null) return "";
  const from = formatUtcDate(s.time);
  const to = s.until === null ? from : formatUtcDate(s.until);
  return to === from ? from : `${from} to ${to}`;
}

export interface StoryEnd {
  lead: number;
  /** "Endpoint", "Not followed", … */
  kind: string;
  title: string;
  /** The title in the Standard level's words. */
  plain: string;
  /** Where the lead is one of several at its address (coins of one wallet): how many, and
   * what they are together. Null for a lead alone at its place. */
  place: { count: number; amount: bigint; share: string } | null;
  /** What the end means, as the details panel says it. */
  meaning: string;
  /** The same at the Standard level: a limit without the trade's words. */
  meaningPlain: string;
  /** How the end's verdict is known: "On-chain fact", "Inferred", "Label". */
  claimKind: string;
  claimText: string;
  confidence: Confidence;
  amount: bigint;
  asset: MAsset;
  /** Its share of the traced amount; null for money counted at another start (ADR-0095). */
  share: string | null;
}

/** Another way the funds took to the same end, told as its own list (`routeWays`). */
export interface StoryWay {
  /** Its points in order, for its heading. */
  line: string;
  transfers: number;
  steps: StoryStep[];
}

export interface StoryRoute {
  lead: number;
  intro: string;
  /** The main way, step by step. */
  steps: StoryStep[];
  /** The other ways to the same end, each its own list; empty when the funds took one way. */
  others: StoryWay[];
  end: StoryEnd;
  known: string[];
  notKnown: string[];
  /** Traced back, why the numbers of the main way's steps leave some out; null where they do not. */
  gaps: string | null;
}

const SERVICE_ORIGIN = new Set(["mined", "burned"]);

/** Which group a lead belongs to. */
export function outcomeGroup(l: MLead): OutcomeGroup {
  switch (l.kind.kind) {
    case "at_rest":
      return l.swapped ? "swapped" : "held";
    case "unexplored":
      return "open";
    case "mined":
    case "burned":
      return "origin";
    case "endpoint":
      if (l.category === "exchange") return "exchange";
      if (l.category === "mixer") return "mixer";
      if (l.category === "sanctioned" || (l.category && CRIME_CATEGORIES.has(l.category))) return "flagged";
      return isPlainContract(l) ? "contract" : isBatchPayer(l) ? "batches" : isBusyOnly(l) ? "busy" : "service";
  }
}

/** Whether who runs an end of this group could be asked for records: a contract's operator too,
 * where one is known (its code's verified name). */
export function canBeAsked(g: OutcomeGroup): boolean {
  return g === "exchange" || g === "service" || g === "swapped" || g === "busy" || g === "batches" || g === "contract";
}

/** Whether a records request can go to whoever runs this lead's end. */
export function leadCanBeAsked(t: Trace, leadIndex: number): boolean {
  const l = t.leads[leadIndex];
  if (l === undefined) return false;
  // A program that swaps coins keeps no customer's records: who got the other coin is in the swap itself.
  if (l.category === "dex" || l.category === "defi") return false;
  return canBeAsked(l.restLabel ? outcomeGroup({ ...l, kind: { kind: "endpoint" }, category: l.restLabel.category, claim: l.restLabel.claim }) : outcomeGroup(l));
}

function groupLabel(g: OutcomeGroup, forward: boolean): string {
  switch (g) {
    case "exchange":
      return forward ? "Reached exchanges (labelled or detected)" : "Came from exchanges (labelled or detected)";
    case "service":
      // Only of services a label names, or the trace identified, as something else: an end no
      // label names may well be an exchange ("other than exchanges" over a share no label named
      // reads as "not an exchange, so nobody can help").
      return forward ? "Reached services other than exchanges (named by a label or identified)" : "Came from services other than exchanges (named by a label or identified)";
    case "busy":
      return forward ? "Reached busy wallets, owner unknown" : "Came from busy wallets, owner unknown";
    case "batches":
      return "Reached wallets that pay many people in batches, owner unknown";
    case "contract":
      return forward ? "Paid into a contract" : "Came out of a contract";
    case "mixer":
      return forward ? "Went into a mixer" : "Came out of a mixer";
    case "flagged":
      return forward ? "Reached sanctioned or crime-linked addresses" : "Came from sanctioned or crime-linked addresses";
    case "held":
      return "Still held where it arrived";
    case "swapped":
      return "Went into swap services";
    case "open":
      return forward ? "Not followed to its end" : "Not traced further back";
    case "origin":
      return forward ? "Destroyed (burned)" : "Newly created (mined or issued)";
    case "past_chain":
      return "Went on through what is possibly a service's payout chain (inferred)";
  }
}

/** The one exchange these ends are at, in the words of a sentence: a reader who asks "which
 * exchange?" has it in the headline. Null where they are at several. Labelled and inferred stay apart. */
export function oneExchange(t: Trace, leads: readonly number[]): string | null {
  return oneNamed(t, leads, (l) => (l.category === "exchange" || l.category === null ? "an exchange" : null));
}

/** Several ends of which one name holds at least half: that one in the words of a sentence, its leads and the others'. */
export interface MostlyOne {
  one: string;
  leads: number[];
  others: number[];
}

/** Where these ends are at several exchanges and one of them holds at least half: that one in the words
 * of a sentence, its leads and the others'. "Addresses labelled or detected as exchanges" over a trace that
 * went almost whole to one left the reader to look for its name. */
export function mostlyOneExchange(t: Trace, leads: readonly number[]): MostlyOne | null {
  return mostlyOne(t, leads, oneExchange);
}

/** The same for services that are no exchanges: the answer once said "services a label names" of a payment more
 * than half of which reached one swap service, while the trace's own title named it. */
export function mostlyOneService(t: Trace, leads: readonly number[]): MostlyOne | null {
  return mostlyOne(t, leads, oneService);
}

function mostlyOne(t: Trace, leads: readonly number[], say: (t: Trace, leads: readonly number[]) => string | null): MostlyOne | null {
  const by = new Map<string, number[]>();
  for (const i of leads) {
    const name = nameInTitle(t.leads[i]!.title);
    if (name) by.set(name, [...(by.get(name) ?? []), i]);
  }
  const sum = (ls: readonly number[]) => ls.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
  const all = sum(leads);
  const top = [...by.values()].find((ls) => ls.length < leads.length && all > 0n && sum(ls) * 2n >= all);
  const one = top ? say(t, top) : null;
  return top && one ? { one, leads: top, others: leads.filter((i) => !top.includes(i)) } : null;
}

/** The one name the answer opens with, and its ends: what the headline, and the name a trace is saved under,
 * both say. `all`: every named end of the answer's first part has that name. Null where the answer names nobody
 * first: services no label names hold more, or several names and none of them half. */
export function answerName(t: Trace, first: Outcome): { leads: number[]; all: boolean } | null {
  if (first.group !== "exchange" && first.group !== "service") return null;
  const named = first.group === "exchange" ? [...first.leads] : first.leads.filter((i) => !unnamedService(t.leads[i]!));
  const [one, most] = first.group === "exchange" ? [oneExchange(t, named), mostlyOneExchange(t, named)] : [oneService(t, named), mostlyOneService(t, named)];
  const leads = one ? named : (most?.leads ?? null);
  if (!leads) return null;
  const sum = (ls: readonly number[]) => ls.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
  // A label on a service found by behaviour is only a possibility: its part is its own, as the headline counts it.
  const seen = new Set(t.labelsSeen.map((l) => l.address));
  const rest = first.leads.filter((i) => !named.includes(i));
  const other = [rest.filter((i) => seen.has(t.leads[i]!.address ?? "")), rest.filter((i) => !seen.has(t.leads[i]!.address ?? ""))];
  return other.some((ls) => sum(ls) > sum(leads)) ? null : { leads, all: one !== null };
}

/** The sentence where most of it is at one of them (`mostlyOne`). */
function mostlyOneText(t: Trace, group: OutcomeGroup, leads: readonly number[], share: string, forward: boolean): string | null {
  const most = group === "exchange" ? mostlyOneExchange(t, leads) : mostlyOneService(t, leads);
  if (!most) return null;
  const what = group === "exchange" ? "exchanges (labelled or detected)" : "services other than exchanges (named by a label or identified)";
  const of = (ls: readonly number[]) => formatShare(ls.reduce((s, i) => s + t.leads[i]!.equiv, 0n), t.shareBase);
  return `${share} ${forward ? "reached" : "came from"} ${what}: ${of(most.leads)} ${forward ? "at" : "from"} ${most.one}, ${of(most.others)} ${forward ? "at" : "from"} others.`;
}

/** What a service that is no exchange is, for a sentence that names it. */
const SERVICE_KINDS: Partial<Record<EntityCategory, string>> = {
  token_issuer: "a token issuer",
  bridge: "a bridge",
  dex: "a decentralised exchange (DEX)",
  defi: "a DeFi protocol",
  swap_service: "a swap service",
  payment_processor: "a payment processor",
  wallet_service: "a wallet service",
  mining_pool: "a mining pool",
  gambling: "a gambling service",
};

/** As `oneExchange`, for a service that is none, with what it is: "services other than
 * exchanges, each named by a label" sends a reader who has one name to look for it. */
export function oneService(t: Trace, leads: readonly number[]): string | null {
  return oneNamed(t, leads, (l) => (l.category ? (SERVICE_KINDS[l.category] ?? null) : null));
}

/** What a mixer's or a flagged end's label says it is, for a sentence that names it. */
function flaggedKind(l: MLead): string {
  if (l.category === "mixer") return "a mixer";
  return `${l.category === "sanctioned" ? "on a sanctions list" : categoryName(l.category).toLowerCase()}; a label, not a finding`;
}

/** Mixers and flagged ends by the names their labels give, the largest first: "went into a mixer" and
 * "addresses on sanctions lists" left the reader to look for Tornado Cash and for the listed name.
 * At most two names, the rest counted; null where one of them has none (a mixing transaction the trace
 * recognised, which is no one's address). */
export function namedEnds(t: Trace, leads: readonly number[]): string | null {
  const one = oneNamed(t, leads, flaggedKind);
  if (one) return one;
  const by = new Map<string, bigint>();
  for (const i of leads) {
    const l = t.leads[i]!;
    const name = l.claim.kind === "attribution" ? nameInTitle(l.title) : null;
    if (!name) return null;
    by.set(name, (by.get(name) ?? 0n) + l.equiv);
  }
  const names = [...by].sort((a, b) => (b[1] > a[1] ? 1 : b[1] < a[1] ? -1 : 0)).map(([n]) => labelName(n));
  const kinds = [...new Set(leads.map((i) => flaggedKind(t.leads[i]!)))];
  const what = kinds.length === 1 ? (kinds[0] === "a mixer" ? "mixers" : kinds[0]!) : "on sanctions lists or linked to crime by a label; labels, not findings";
  if (names.length === 1) return `addresses labelled ${names[0]} (${what})`;
  const more = names.length - 2;
  return `addresses labelled ${names[0]}${more > 0 ? "," : " and"} ${names[1]}${more > 0 ? ` and ${formatInt(more)} other name${more === 1 ? "" : "s"}` : ""} (${what})`;
}

/** `kind`: what the one place is, null for a lead that is not of the group's kind. */
function oneNamed(t: Trace, leads: readonly number[], kind: (l: MLead) => string | null): string | null {
  const ls = leads.map((i) => t.leads[i]!);
  const names = new Set(ls.map((l) => nameInTitle(l.title) ?? ""));
  const kinds = new Set(ls.map(kind));
  const [name] = names;
  const [what] = kinds;
  if (names.size !== 1 || !name || kinds.size !== 1 || !what) return null;
  const labelled = ls.filter((l) => l.claim.kind === "attribution").length;
  const an = new Set(ls.map((l) => l.address)).size === 1 ? "an address" : "addresses";
  const said = labelName(name);
  if (labelled === ls.length) return `${an} labelled ${said} (${what})`;
  if (labelled === 0) return `${an} likely ${an === "addresses" ? "those" : "one"} of ${said}, ${what} (inferred)`;
  return `addresses labelled or detected as ${said} (${what})`;
}

/** Whether every one of these ends sent the money on to another chain that shows it (ADR-0117). */
export function allAcross(t: Trace, leads: number[]): "all" | "part" | null {
  const each = leads.map((i) => sentAcross(t.leads[i]!));
  if (each.length === 0 || each.includes(null)) return null;
  return each.includes("part") ? "part" : "all";
}

/** What a wallet's activity alone can mean (ADR-0138). */
const BUSY_READING = "perhaps a service's, such as an exchange's, but only how busy they are says so";

/** What a wallet's payments to many people can mean (ADR-0156). */
export const BATCH_WALLETS = "a wallet that pays many people in batches, owner unknown: perhaps a company's, such as an exchange's, but only how it pays says so";

/** `one`: the one exchange or service the ends are at, where they are at one. */
function groupText(g: OutcomeGroup, share: string, forward: boolean, one: string | null = null, across: "all" | "part" | null = null): string {
  switch (g) {
    case "exchange":
      if (one) return `${share} ${forward ? "reached" : "came from"} ${one}.`;
      return forward
        ? `${share} reached addresses labelled or detected as exchanges.`
        : `${share} came from addresses labelled or detected as exchanges.`;
    case "service":
      if (one) return `${share} ${forward ? "reached" : "came from"} ${one}.`;
      return forward
        ? `${share} reached services other than exchanges, each named by a label or identified by the trace.`
        : `${share} came from services other than exchanges, each named by a label or identified by the trace.`;
    case "busy":
      return `${share} ${forward ? "reached" : "came from"} busy wallets, owner unknown: ${BUSY_READING}.`;
    case "batches":
      return `${share} reached ${BATCH_WALLETS}.`;
    case "contract":
      if (forward && across) return `${share} was paid into a contract, which sent ${across === "all" ? "it" : "a part of it"} on to another chain in the same transaction.`;
      return forward
        ? `${share} was paid into a contract: a program on the blockchain that pools many people's funds, so it cannot be followed further reliably.`
        : `${share} came out of a contract: a program on the blockchain that pools many people's funds, so it cannot be traced further back reliably.`;
    case "mixer":
      if (one) return forward ? `${share} reached ${one}, where it cannot be followed reliably.` : `${share} came from ${one}, which cannot be traced back reliably.`;
      return forward
        ? `${share} went into a mixer, where it cannot be followed reliably.`
        : `${share} came out of a mixer, which cannot be traced back reliably.`;
    case "flagged":
      if (one) return `${share} ${forward ? "reached" : "came from"} ${one}.`;
      return forward
        ? `${share} reached addresses on sanctions lists or that a label links to crime.`
        : `${share} came from addresses on sanctions lists or that a label links to crime.`;
    case "held":
      return `${share} is still held where it arrived.`;
    case "swapped":
      return `${share} went into swap services.`;
    case "open":
      return forward ? `${share} was not followed further.` : `${share} was not traced further back.`;
    case "origin":
      return forward ? `${share} was destroyed (burned).` : `${share} was newly created (mined or issued).`;
    case "past_chain":
      return `${share} went on through what is possibly a service's payout chain (inferred).`;
  }
}

/** The services group when some of it is named and some found by behaviour alone: each part
 * with its share, in the results panel's own terms (before: the headline said 87.60% at
 * services, the panel 84.26% "Unidentified service", and the reader saw two numbers for one
 * thing). "Other than exchanges" is said of the named part only. Null when the
 * group is one kind. */
function serviceParts(t: Trace, leads: number[], share: string, forward: boolean): { full: string; short: string } | null {
  const labelled = new Set(t.labelsSeen.map((l) => l.address));
  let unnamed = 0n;
  let anyLabel = false;
  const byCategory = new Map<string, bigint>();
  for (const i of leads) {
    const l = t.leads[i]!;
    if (unnamedService(l)) {
      unnamed += l.equiv;
      if (labelled.has(l.address ?? "")) anyLabel = true;
    } else {
      const name = categoryName(l.category);
      const c = name.charAt(0).toLowerCase() + name.slice(1);
      byCategory.set(c, (byCategory.get(c) ?? 0n) + l.equiv);
    }
  }
  if (unnamed === 0n || byCategory.size === 0) return null;
  const total = t.shareBase;
  const named = [...byCategory.values()].reduce((a, b) => a + b, 0n);
  const cats = [...byCategory.entries()]
    .sort((a, b) => (b[1] > a[1] ? 1 : b[1] < a[1] ? -1 : 0))
    .map(([c, e]) => `${c} ${formatShare(e, total)}`)
    .join(", ");
  const names = leads.filter((i) => !unnamedService(t.leads[i]!));
  const one = oneService(t, names);
  const most = mostlyOneService(t, names);
  const at = (ls: readonly number[]) => formatShare(ls.reduce((s, i) => s + t.leads[i]!.equiv, 0n), total);
  // One name that holds it, or most of it, is said: the title of the trace says it too.
  const who = one ? `${formatShare(named, total)} at ${one}` : most ? `${at(most.leads)} at ${most.one}, ${at(most.others)} at others other than exchanges` : null;
  const verb = forward ? "reached" : "came from";
  const behave = `${formatShare(unnamed, total)} at wallets that behave like a service (an exchange or similar)${anyLabel ? ", a label on some of them only a possibility" : ", which no label names"}`;
  return {
    full: `${share} ${verb} services: ${behave}, and ${who ?? `${formatShare(named, total)} at services other than exchanges that a label names or the trace identified (${cats})`}.`,
    short: `${share} ${verb} services: ${formatShare(unnamed, total)} at ones ${anyLabel ? "found by behaviour" : "no label names"} (an exchange or similar), ${who ?? `${formatShare(named, total)} at named ones other than exchanges`}.`,
  };
}

/** The ends past a possible payout chain (ADR-0099), as one part of the answer: what share went
 * through it, how much of that ended at exchanges (never lost from the answer), and why it is
 * counted apart. */
function pastChainText(t: Trace, leads: number[], share: string): string {
  const atExchanges = leads.filter((i) => outcomeGroup(t.leads[i]!) === "exchange").reduce((s, i) => s + t.leads[i]!.equiv, 0n);
  const of = atExchanges > 0n ? `, ${formatShare(atExchanges, t.shareBase)} of the traced amount to addresses labelled or detected as exchanges` : "";
  return `${groupText("past_chain", share, true).slice(0, -1)}${of}. If it is one, the ends after it are that service's payments to other people, so they are counted apart.`;
}

/** Where money still lies at addresses labels name: whose, as the label says it. The answer to a payment
 * straight to an exchange was once "still held where it arrived", with the exchange's name nowhere. Null where no
 * label names any of them. */
function heldLabelled(t: Trace, leads: number[], share: string): string | null {
  const at = leads.filter((i) => t.leads[i]!.restLabel);
  if (at.length === 0) return null;
  const labels = [...new Map(at.map((i) => [t.leads[i]!.restLabel!.entity, t.leads[i]!.restLabel!])).values()];
  const said = labels.slice(0, HELD_NAMES).map((l) => `${quoted(shortLabel(l.entity))} (${categoryName(l.category).toLowerCase()})`);
  const names = `${said.join(" and ")}${labels.length > HELD_NAMES ? ` and ${formatInt(labels.length - HELD_NAMES)} more` : ""}`;
  const place = `${labelledPlace(t, at)} labelled ${names}, a label and not a finding`;
  if (at.length === leads.length) return `${share} went to ${place}, and is still held there.`;
  const part = formatShare(at.reduce((s, i) => s + t.leads[i]!.equiv, 0n), t.shareBase);
  return `${share} is still held where it arrived, ${part} of the traced amount at ${place}.`;
}

/** Names said of money still held at labelled addresses, at most. */
const HELD_NAMES = 2;

/** "Still held", with what it counts: only the traced share sits there by the trace's count,
 * while the address may hold more, from other funds (before: a victim saw the scammer's
 * address hold 119k USDT and the trace say "<0.01% still held"). For a token its issuer can
 * freeze, that it can. */
export function heldText(t: Trace, share: string, leads: number[] = []): string {
  const parts = [
    heldLabelled(t, leads, share) ?? `${share} is still held where it arrived.`,
    "This counts only the traced funds as the trace's rule shares them out: an address on the route can hold more than this now, from other funds.",
  ];
  const token = t.chain !== "bitcoin" ? knownToken(t.chain, t.seedAsset.contract) : undefined;
  if (token?.issuer) parts.push(`${token.issuer} can freeze ${token.symbol} still at an address: report it quickly, with the address.`);
  return parts.join(" ");
}

/** One plain sentence where the amounts stop being the reader's own coins (a victim
 * saw 2,000 USDT become 520.22 here and 286.28 there, each a "pro-rata share", with no sentence
 * saying why). Null when every lead's amount is an on-chain amount. */
export function sharesNote(t: Trace): string | null {
  if (!t.leads.some((l) => isAllocated(t, l))) return null;
  const equal = Math.max(0, ...t.graph.edges.map((e) => (e.role.role === "swap" ? (e.role.equal ?? 0) : 0)));
  return equal > 0
    ? `${mixedNote(t)} A swap on the way ${t.direction === "forward" ? "paid out" : "took in"} ${equal} assets whose worth beside each other is not known, so each is counted as an equal share: check that swap before relying on the shares after it.`
    : mixedNote(t);
}

function mixedNote(t: Trace): string {
  const who = t.direction === "forward" ? "On the way, these funds were mixed with other money" : "On the way back, these funds were mixed with other money";
  const certain = mostlyCertain(t);
  if (certain)
    return `${certain} of what the ends got is certain: these funds, whatever the way of counting. On the way${t.direction === "forward" ? "" : " back"} a little other money was mixed in, so the small rest is a proportional share.`;
  if (t.chain !== "bitcoin" && t.rule === "poison")
    return `${who}. From there on, each amount is the most that can be these funds (an upper bound), not an exact amount.`;
  if (t.chain === "bitcoin" || t.rule === "pro_rata")
    return `${who} (a busy wallet, or a transaction with other people's coins). From there on, each amount is these funds' proportional share of what was paid out, not the exact coins.`;
  return `${who}. From there on, each amount is these funds' share as the ${RULE_NAMES[t.rule]} rule counts it, not the exact coins.`;
}

/** What the trace did where a lead stopped, as the end of "the trace …": the limit with its
 * value where the trace has one (before: "the trace reached data error" read as nonsense). */
function stopWhy(t: Trace, l: MLead): string {
  if (l.kind.kind !== "unexplored") return "";
  const stop = l.kind.stop;
  const busy = historyLimit(stop);
  if (busy) return `found the address too busy to follow (more than ${formatInt(busy.limit)} movements of ${busy.symbol}, more than this trace reads)`;
  switch (stop.reason) {
    case "hop_limit":
      // The payment itself is step 1 wherever steps are numbered: without it "Step 3" under "2 steps" reads as a mistake.
      return `reached its limit of ${t.config.maxHops} step${t.config.maxHops === 1 ? "" : "s"} ${t.direction === "forward" ? "after" : "before"} the payment`;
    case "budget":
      return "used up its budget of transactions to read";
    case "error":
      return `could not read the data it needed (${stop.detail})`;
    case "stopped":
      return "was stopped by you";
    case "unlisted":
      return `stopped where the data source does not list the funds (${stop.detail})`;
    case "at_start":
      // Not a stop of the trace: the money goes on from the start it reached (never in the
      // "not followed" group, which leaves these leads out).
      return "follows it from the other start it reached";
  }
}

/** Whether a lead stopped at a limit a higher setting or a new trace can pass. */
export function atLimit(l: MLead): boolean {
  return l.kind.kind === "unexplored" && (l.kind.stop.reason === "hop_limit" || l.kind.stop.reason === "budget");
}

/** Which of its own limits stopped the trace, for a report whose answer is said in money: that
 * sentence says only "was not followed further", which read as if the trail ended there. */
export function limitSaid(t: Trace): string | null {
  const whys = [...new Set(t.leads.filter(atLimit).map((l) => stopWhy(t, l)))];
  if (whys.length === 0) return null;
  return `The trace ${whys.join(" and ")}, so some of the money may have ${t.direction === "forward" ? "gone further" : "come from further back"}.`;
}

const AS_FAR_BACK = "That is as far as this trace went.";

/** The "not followed" outcome: how much, where the trail stopped and why, and what would
 * follow it further. Says nothing about where the funds went after. `after`: said after the
 * labelled stop of the same group (ADR-0068), as "Another …", of the rest of the group. `saidWhere`:
 * the sentence before named the places and their shares: only why the trace went no further, since
 * a total beside those shares read as a second answer. */
function openText(t: Trace, leads: number[], share: string, after: { saidWhy: string[] } | null = null, saidWhere = false): string {
  const forward = t.direction === "forward";
  const ls = leads.map((i) => t.leads[i]!);
  const whys = [...new Set(ls.map((l) => stopWhy(t, l)).filter((w) => w !== ""))];
  // By place: several leads can stop at one address, and "the largest part" is that address's
  // whole part (before: a place that held 68% was printed with one of its leads' 3.6%).
  const byPlace = new Map<string, { lead: MLead; equiv: bigint }>();
  for (const l of ls) {
    const key = l.address ?? l.txid ?? "";
    const p = byPlace.get(key);
    if (p) p.equiv += l.equiv;
    else byPlace.set(key, { lead: l, equiv: l.equiv });
  }
  const places = byPlace.size;
  // The first of equal places stays first (the leads come largest first).
  const top = [...byPlace.values()].reduce((a, b) => (b.equiv > a.equiv ? b : a));
  const largest = top.lead;
  const where = largest.address
    ? `address ${shortId(largest.address, 8, 6)}`
    : largest.txid
      ? `transaction ${shortId(largest.txid, 8, 6)}`
      : "an unnamed place";
  const at =
    places === 1
      ? `at ${where}`
      : saidWhere
        ? `at ${places} places`
        : `at ${places} places (the largest part, ${formatShare(top.equiv, t.shareBase)}, at ${where})`;
  // After the labelled stop that said why already: only where, unless other reasons apply.
  const said = after !== null && whys.every((w) => after.saidWhy.includes(w));
  const reason = whys.length > 0 ? `the trace ${whys.join(" and ")}` : "the trace stopped";
  const next = ls.some(atLimit)
    ? forward
      ? " A higher limit, or a new trace from there, can follow it further."
      : " A higher limit, or a new trace from there, can trace it further back."
    : "";
  const lead = after ? `Another ${share}` : share;
  const how = said ? `, ${at}` : `: ${reason} ${at}`;
  if (saidWhere) return `${AS_FAR_BACK.slice(0, -1)}${how}.${next}`;
  return forward ? `${lead} was not followed further${how}.${next}` : `${lead} was not traced further back${how}.${next}`;
}

/** A lead end's heading: its kind, then its title, without saying the kind twice (a "Not
 * followed" lead's title already starts "Not followed: …"). */
/** A lead's kind at the Standard level: "Endpoint" is the trade's word for where the money ended. */
export function plainKind(kind: string, direction: Trace["direction"]): string {
  return kind === "Endpoint" ? (direction === "backward" ? "Where it came from" : "Where it ended") : kind;
}

export function endHeading(end: { kind: string; title: string }): string {
  const title = end.title.toLowerCase();
  // "Not followed: Not traced further back" said it twice.
  const said = title.startsWith(end.kind.toLowerCase()) || (end.kind === "Not followed" && /^(?:not traced further|the trace stopped here)/.test(title));
  return said ? end.title : `${end.kind}: ${end.title}`;
}

/** Where the traced funds ended up, largest share first. */
export function storyAnswer(t: Trace): StoryAnswer {
  const forward = t.direction === "forward";
  const total = t.shareBase;
  const labelled = new Set(t.labelsSeen.map((l) => l.address));
  const by = new Map<OutcomeGroup, number[]>();
  t.leads.forEach((l, i) => {
    // Money counted at another start is no end: it is in the ends that start's money reached.
    if (isAtStart(l)) return;
    const g = l.pastChain ? "past_chain" : outcomeGroup(l);
    by.set(g, [...(by.get(g) ?? []), i]);
  });
  const byEquiv = byPlaceThenEquiv(t);
  // A group's short form where it is not its sentence's first point (the services in parts).
  const shorts = new Map<OutcomeGroup, string>();
  const groups: Outcome[] = [...by.entries()].map(([group, leads]): Outcome => {
    leads.sort(byEquiv);
    const equiv = leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
    const names = [...new Set(leads.map((i) => t.leads[i]!.title))].slice(0, 5);
    const plainNames = [...new Set(leads.map((i) => leadName(t.leads[i]!)))].slice(0, 5);
    const share = formatShare(equiv, total);
    // Services no label names: say so, so that "a service" is never read as "an exchange"
    // (before: a victim read "reached other services" as "reached an exchange").
    const unnamed =
      group === "service" && leads.every((i) => unnamedService(t.leads[i]!) && !labelled.has(t.leads[i]!.address ?? ""));
    const parts = group === "service" && !unnamed ? serviceParts(t, leads, share, forward) : null;
    // All found by behaviour, a label on some the trace did not stop on (a low-confidence one).
    const possibly = group === "service" && !unnamed && leads.every((i) => unnamedService(t.leads[i]!));
    const text =
      group === "open"
        ? openText(t, leads, share)
        : group === "past_chain"
          ? pastChainText(t, leads, share)
        : group === "held"
          ? heldText(t, share, leads)
        : group === "swapped" && heldAfterSwap(t, leads)
          ? `${share} ${heldAfterSwap(t, leads)}. What was paid out for it is said under this answer.`
          : unnamed
            ? unnamedServiceText(share, forward)
            : possibly
              ? `${share} ${forward ? "reached" : "came from"} addresses that behave like a service (an exchange or similar); a label on some of them is only a possibility.`
              : parts
              ? parts.full
              : ((group === "exchange" || group === "service") && mostlyOneText(t, group, leads, share, forward)) || groupText(group, share, forward, group === "exchange" ? oneExchange(t, leads) : group === "service" ? oneService(t, leads) : group === "mixer" || group === "flagged" ? namedEnds(t, leads) : null, group === "contract" ? allAcross(t, leads) : null);
    const label = unnamed
      ? forward
        ? "Unknown services (an exchange or similar)"
        : "From unknown services (an exchange or similar)"
      : possibly
        ? forward
          ? "Reached services found by behaviour (an exchange or similar; a label only a possibility)"
          : "Came from services found by behaviour (an exchange or similar; a label only a possibility)"
        : parts
          ? forward
            ? "Reached services, named and unnamed"
            : "Came from services, named and unnamed"
          : group === "swapped" && sharedSwap(t, leads)
            ? swappedTitle(sharedSwap(t, leads)!)
            : groupLabel(group, forward);
    if (parts) shorts.set(group, parts.short);
    const late = group === "exchange" || group === "service" ? lateSentence(t, leads) : null;
    return { group, key: group, named: null, leads, equiv, names, plainNames, text: late ? `${text} ${late}` : text, label };
  });
  groups.sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
  const inLeads = groups.reduce((s, o) => s + o.equiv, 0n);
  const rest = total > inLeads ? total - inLeads : 0n;
  const limited = t.leads.some(atLimit);
  const led = endBeforeScraps(t, groups);
  const said = headlinePoints(t, groups, shorts, led);
  // The leads that stopped at an address a label names are their own bar inside "not followed"
  // (ADR-0068, and one name for one end: the lists and the panel call them the same), right
  // beside the rest of that group: first where the headline leads with them, else the larger first.
  const outcomes: Outcome[] = groups.flatMap((o) => {
    if (o.group !== "open") return [o];
    // At the address the answer opens with, what came back to it is part of where the trace stopped:
    // its own bar was a second, smaller share under the same name.
    const stops = o.leads.filter((i) => t.leads[i]!.stopLabel && t.leads[i]!.address !== said.way?.address);
    if (stops.length === 0) return [o];
    const others = o.leads.filter((i) => !stops.includes(i));
    const first = t.leads[stops[0]!]!.stopLabel!;
    const entities = [...new Set(stops.map((i) => t.leads[i]!.stopLabel!.entity))];
    const categories = new Set(stops.map((i) => t.leads[i]!.stopLabel!.category));
    const stopEquiv = stops.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
    const one = entities.length === 1;
    const n: Named = { entity: first.entity, category: first.category, claim: first.claim, group: "open", equiv: stopEquiv, share: formatShare(stopEquiv, total), leads: stops };
    const part: Outcome = {
      group: "open",
      key: "open:named",
      named: { entity: first.entity, category: categories.size === 1 ? first.category : null, count: entities.length, addresses: new Set(stops.map((i) => t.leads[i]!.address)).size },
      leads: stops,
      equiv: stopEquiv,
      names: entities.map((e) => shortLabel(e)).slice(0, 5),
      plainNames: entities.map((e) => shortLabel(e)).slice(0, 5),
      text: one
        ? said.split?.entity === first.entity && said.named
          ? said.named
          : namedLead(t, n).full
        : forward
          ? `${n.share} stopped at ${entities.length} addresses that labels name (labels, not findings), where the trace did not follow it further.`
          : `${n.share} came from ${entities.length} addresses that labels name (labels, not findings), where the trace did not trace it further back.`,
      label: stopLabelWords(forward, entities, new Set(stops.map((i) => t.leads[i]!.address)).size),
    };
    if (others.length === 0) return [part];
    const equiv = others.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
    const elsewhere: Outcome = {
      ...o,
      leads: others,
      equiv,
      names: [...new Set(others.map((i) => t.leads[i]!.title))].slice(0, 5),
      plainNames: [...new Set(others.map((i) => leadName(t.leads[i]!)))].slice(0, 5),
      text: openText(t, others, formatShare(equiv, total)),
      label: forward ? "Not followed to its end, at other places" : "Not traced further back, at other places",
    };
    return said.splitFirst || stopEquiv >= equiv ? [part, elsewhere] : [elsewhere, part];
  });
  return {
    headline: said.full.join(" "),
    short: said.short.join(" "),
    sub: limited
      ? forward
        ? "The trace stopped at its limits, so some of the money may have gone further."
        : "The trace stopped at its limits, so some of the money may have come from further back."
      : null,
    named: said.named,
    way: said.way,
    outcomes,
    rest,
    total,
    starts: startsAnswer(t),
  };
}

/** A bar's words for leads that stopped at addresses labels name: the Story's, the results
 * panel's and the money answer's (one name for one end). */
export function stopLabelWords(forward: boolean, entities: string[], addresses = 1): string {
  const at = addresses > 1 ? `${formatInt(addresses)} addresses` : "an address";
  if (entities.length === 1)
    return forward
      ? `Stopped at ${at} labelled ${labelName(entities[0]!)}, not followed further`
      : `Came from ${at} labelled ${labelName(entities[0]!)}, not traced further back`;
  return forward
    ? `Stopped at ${entities.length} addresses that labels name, not followed further`
    : `Came from ${entities.length} addresses that labels name, not traced further back`;
}

/** The words of the bar for the address the answer opens with (ADR-0141). */
export function wayLabel(way: OnTheWay): string {
  return `Reached an address labelled ${labelName(way.entity)}, then went on`;
}

/** What a documented case's own document says of where this trace went, or null. */
export const traceDocument = (t: Trace): CaseDocument | null =>
  documentSays(t.seed, [...t.leads.flatMap((l) => (l.address ? [l.address] : [])), ...t.graph.nodes.flatMap((n) => (n.address ? [n.address] : []))], mostStoppedAt(t));

/** The document's claim in a report, in one piece, marked as one. */
export function documentClaimText(t: Trace): string | null {
  const says = traceDocument(t);
  return says && `${says.short} That is the document's claim, not a finding of this trace.`;
}

/** Where the label the answer opens with is read from the case's own document (`sameDocumentNote`): the
 * address on the way where one opens it, else the first end's. */
export function answerDocumentNote(t: Trace, a: StoryAnswer): string | null {
  if (a.way) return sameDocumentNote(t, { claim: a.way.claim, address: a.way.address, stopLabel: null });
  const first = a.outcomes[0]?.leads[0];
  return sameDocumentNote(t, first === undefined ? undefined : t.leads[first]);
}

/** The ends whose route goes through that address, the largest first: the first is the one its bar tells. */
export function wayLeads(t: Trace, way: OnTheWay): number[] {
  return t.leads
    .flatMap((l, i) => (!isAtStart(l) && routeTable(t, i)?.rows.some((r) => r.from.address === way.address) ? [{ i, equiv: l.equiv }] : []))
    .sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : a.i - b.i))
    .map((x) => x.i);
}

/** Where a lead is, to add up the leads at one place: its address, else its transaction. */
function placeKey(l: MLead, i: number): string {
  return l.address ?? l.txid ?? `#${i}`;
}

/** Orders leads so the largest place comes first (several leads can sit at one address: forty
 * coins of one wallet, each 3.6%, are one place holding 68%), and within a place the largest
 * lead; equal ones in the report's order. */
function byPlaceThenEquiv(t: Trace): (a: number, b: number) => number {
  const place = new Map<string, bigint>();
  t.leads.forEach((l, i) => {
    if (!isAtStart(l)) place.set(placeKey(l, i), (place.get(placeKey(l, i)) ?? 0n) + l.equiv);
  });
  const cmp = (x: bigint, y: bigint) => (y > x ? 1 : y < x ? -1 : 0);
  return (a, b) => {
    const [la, lb] = [t.leads[a]!, t.leads[b]!];
    const [ka, kb] = [placeKey(la, a), placeKey(lb, b)];
    if (ka !== kb) {
      const c = cmp(place.get(ka) ?? la.equiv, place.get(kb) ?? lb.equiv);
      if (c !== 0) return c;
      // Two places of the same size: the one whose first lead comes first in the report.
      return a - b;
    }
    return cmp(la.equiv, lb.equiv) || a - b;
  };
}

/** One choice of the Story's "Route to" list: a place (an address's leads of one name), told
 * by the route of its largest lead. */
export interface RouteChoice {
  /** The lead whose route is told when it is chosen. */
  lead: number;
  /** Every lead at the place. */
  leads: number[];
  /** Their share together; null for money counted at another start. */
  share: string | null;
  equiv: bigint;
}

/** The ends to choose a route to (`among`: of one row of the answer): the largest places first, at most `max`, and the place of the
 * lead being told. A place is an address's leads of one name and asset (`groupLeads`' rule), so
 * twenty coins at one source are one line with their share together, never twenty of 3.6%. */
export function routeChoices(t: Trace, chosen: number | null, max: number, among?: readonly number[]): RouteChoice[] {
  const by = new Map<string, RouteChoice>();
  t.leads.forEach((l, i) => {
    if ((isAtStart(l) && i !== chosen) || (among && !among.includes(i))) return;
    const key = l.address ? `${l.title}|${l.address}|${l.asset.contract ?? ""}` : `#${i}`;
    const c = by.get(key);
    if (!c) by.set(key, { lead: i, leads: [i], share: null, equiv: l.equiv });
    else {
      c.leads.push(i);
      c.equiv += l.equiv;
      if (l.equiv > t.leads[c.lead]!.equiv) c.lead = i;
    }
  });
  const all = [...by.values()].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : a.lead - b.lead));
  const top = all.slice(0, max);
  const mine = chosen !== null ? all.find((c) => c.leads.includes(chosen)) : undefined;
  if (mine && !top.includes(mine)) top.push(mine);
  return top.map((c) => ({
    ...c,
    // The one being told stays chosen in the list, also where it is not its place's largest.
    lead: chosen !== null && c.leads.includes(chosen) ? chosen : c.lead,
    share: c.leads.every((i) => isAtStart(t.leads[i]!)) ? null : formatShare(c.equiv, t.shareBase),
  }));
}

/** How many places a trace's leads are at (an address's leads are one place). */
export function placeCount(t: Trace): number {
  return new Set(t.leads.flatMap((l, i) => (isAtStart(l) ? [] : [placeKey(l, i)]))).size;
}

/** The places among these leads (by index). */
export function placesOf(t: Trace, leads: readonly number[]): number {
  return new Set(leads.map((i) => placeKey(t.leads[i]!, i))).size;
}

/** A lead so small that its share reads "<0.01%": counted apart from the places, never hidden. */
export function isDust(t: Trace, l: MLead): boolean {
  return !isAtStart(l) && l.equiv * 10_000n < t.shareBase;
}

/** "14 places it went, and 4 amounts under 0.01%" (a few base
 * units of dust are not "places" to a reader). */
export function leadsCountText(t: Trace): string {
  const leads = t.leads.filter((l) => !isAtStart(l)).length;
  const all = placeCount(t);
  const real = new Set(t.leads.flatMap((l, i) => (isAtStart(l) || isDust(t, l) ? [] : [placeKey(l, i)]))).size;
  const dust = t.leads.filter((l) => isDust(t, l)).length;
  // Every lead dust (a trace of dust): say the places as they are.
  const places = real === 0 ? all : real;
  const small = real === 0 ? 0 : dust;
  const what = t.direction === "forward" ? (places === 1 ? "place it went" : "places it went") : places === 1 ? "place it came from" : "places it came from";
  const counted = leads - small;
  return `${plural(places, what, what)}${counted > places ? ` (${plural(counted, t.chain === "bitcoin" ? "coin" : "payment")})` : ""}${small > 0 ? `, and ${plural(small, "amount")} under 0.01%` : ""}`;
}

/** "The 18 places it went, one by one": the list beside the Story. */
export const listWords = (t: Trace): string => `The ${leadsCountText(t).replace(/^1 /, "")}, one by one`;

/** The line said aloud when a trace ends (and shown above its result): how many places, and the
 * answer's first bar in the Story's own words, so the spoken summary never says "0 endpoints"
 * of a trace whose headline names where most of the money stopped. */
export function finishedSummary(t: Trace, stopped: boolean): string {
  const a = storyAnswer(t);
  const first = a.outcomes[0];
  const way = a.way ? ` ${formatShare(a.way.equiv, a.total)}: ${wayLabel(a.way)}. Where the trace stopped:` : "";
  const bar = first ? `${way} ${formatShare(first.equiv, a.total)}: ${first.label}.` : "";
  return `${listedFirst(t)}Trace ${stopped ? "stopped" : "finished"}: ${leadsCountText(t)}.${bar} Results are in the panel after the graph.`;
}

/** The lead the answer starts from: the largest lead of the largest place of its first bar,
 * which is the headline's first point (ADR-0080). The board opens on it and the Story tells its route. */
export function answerLead(t: Trace): number | null {
  return storyAnswer(t).outcomes[0]?.leads[0] ?? null;
}

/** The labelled stop the answer names inside "not followed", as its bar says it, or null. */
export function namedStop(t: Trace): { label: string; share: string } | null {
  const a = storyAnswer(t);
  const o = a.outcomes.find((x) => x.key === "open:named");
  return o ? { label: o.label, share: formatShare(o.equiv, a.total) } : null;
}

/** Percent of the traced amount a second point needs before the headline says it: the
 * exchanges, or a labelled stop, where they are not the largest group. Below it they are in
 * the bars and the lists, not in the answer's first lines (before: a 2% side branch with a
 * low-confidence label was the headline of a trace whose 79% end stood two lines lower). */
export const SECOND_SHARE = 10n;

/** What an end's name says beyond the words of its bar: null where it says nothing more. */
export function beyondBar(group: OutcomeGroup, name: string): string | null {
  if (group === "busy" && name.startsWith("Busy wallet")) return null;
  if (group === "batches" && name.startsWith("Wallet that pays")) return null;
  if (group === "held" && name.startsWith("Funds at rest")) return null;
  // The bar says the service and the chain already.
  if (group === "swapped") return null;
  if (group === "held" && name.startsWith(REST_LABELLED)) return `an address labelled ${name.slice(REST_LABELLED.length + 1)}`;
  if (group === "contract" && name.startsWith("Sent to a contract")) return /^Sent to a (contract that calls itself .+)$/.exec(name)?.[1] ?? null;
  if (group === "service") return name.replace(/^Likely service: /, "").replace(/^wallet paid out in a batch payout to (\S+) addresses$/, "paid $1 addresses at once");
  return name;
}

/** The groups that are ends: somebody, or some contract, has the money there. */
const REAL_ENDS: ReadonlySet<OutcomeGroup> = new Set<OutcomeGroup>(["exchange", "service", "busy", "batches", "contract", "mixer", "flagged", "held", "swapped"]);

/** ADR-0145: "46.75% was not followed further" was fifty-four scraps added up, while one address had taken 40.69%.
 * Where "not followed" is the largest group of a forward trace but not most of it, no label names a stop in it nor an address on
 * the way, and a single end is larger than every single place in it (and `SECOND_SHARE` percent or more), that
 * end's group goes first, here and in the bars. Returns whether it did. */
function endBeforeScraps(t: Trace, groups: Outcome[]): boolean {
  const open = groups[0];
  if (t.direction !== "forward" || open?.group !== "open" || open.equiv * 2n > t.shareBase || open.leads.some((i) => t.leads[i]!.stopLabel) || onTheWay(t)) return false;
  const largest = (o: Outcome) => furthestBack(t, o.leads)[0]?.equiv ?? 0n;
  const ends = groups
    .map((o, at) => ({ at, equiv: REAL_ENDS.has(o.group) ? largest(o) : 0n }))
    .sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : a.at - b.at));
  const end = ends[0]!;
  if (end.equiv <= largest(open) || end.equiv * 100n < t.shareBase * SECOND_SHARE) return false;
  groups.unshift(...groups.splice(end.at, 1));
  return true;
}

/** The groups of ends that say where a trace stopped, not whose the end is. */
const NAMES_NO_END: ReadonlySet<OutcomeGroup> = new Set<OutcomeGroup>(["open", "busy", "batches", "held"]);

/** Small parts at such ends may stay unsaid: at none of them is there anyone to ask or to warn of. */
const UNSAID: ReadonlySet<OutcomeGroup> = new Set<OutcomeGroup>(["contract", "origin", "past_chain", "service"]);

/** Whether anything says whose this end is: a label on it, one it still rests at, or a name inferred for it. A program
 * that swaps coins is nobody: it keeps no customer's records. */
const hasName = (l: MLead): boolean =>
  l.category !== "dex" &&
  l.category !== "defi" &&
  (l.claim.kind === "attribution" || Boolean(l.restLabel ?? l.possiblySays) || (l.category !== null && l.category !== "unknown_service") || Boolean(l.swapped));

/** Whether an answer names nobody: its largest part is at ends without a name, no labelled address opens it, and
 * no end has a name, however small its share: past a busy wallet a few percent at an exchange is the one place to ask. */
export function namesNobody(t: Trace, a: StoryAnswer): boolean {
  const main = a.outcomes[0];
  if (!main || a.way) return false;
  if (a.outcomes.some((o) => o.leads.some((i) => hasName(t.leads[i]!)))) return false;
  return a.outcomes.every((o) => (!o.named && (NAMES_NO_END.has(o.group) || (o.group === "service" && o.leads.every((i) => unnamedService(t.leads[i]!))))) || (o !== main && UNSAID.has(o.group) && o.equiv * 100n < a.total * SECOND_SHARE));
}

/** What the headline says, in order, each point in its full and its short form (ADR-0064, as
 * amended by ADR-0068).
 *
 * 1. The first point is the largest group of ends, whatever it is: never a smaller one because
 *    it is better news.
 * 2. A labelled stop (`namedEntity`) is said with the first point only when it lies in that
 *    group and is at least half of it. Where it is all of a group of services, its sentence
 *    is the group's. Where the group is "not followed", the labelled stop is said first, as
 *    where most of that group stopped, and the rest of the group follows as "Another …"
 *    (ADR-0068: "99.92% was not followed further" alone reads as a failure, while the trace
 *    had reached the address the case is about; ADR-0080: the rest, never a total holding the
 *    stop too). `split` is that stop.
 * 3. One second point follows when exchanges, or a labelled stop, hold at least `SECOND_SHARE`
 *    percent elsewhere: the larger of the two.
 * 4. A backward trace whose largest group is "not traced further back" says how far back it got
 *    and then, as "on the way back", what the funds passed through, when the trace found that:
 *    it is what the trace does establish. A labelled address among them is said first
 *    (ADR-0068), and before the limit where the document of a documented case names one. The two shares answer different questions, and the words say which.
 * 5. A forward trace whose largest group names no end opens with the labelled address most of the money
 *    went through, where there is one (ADR-0141): the same order, for the same reason.
 * 6. Else, where that group is "not followed" and is a sum of scraps, an end that alone is larger than any of
 *    them is said first and the sum second (ADR-0145, `endBeforeScraps`). */
function headlinePoints(
  t: Trace,
  outcomes: Outcome[],
  shorts: Map<OutcomeGroup, string>,
  beforeScraps = false,
): { full: string[]; short: string[]; named: string | null; split: Named | null; splitFirst: boolean; way: OnTheWay | null } {
  const forward = t.direction === "forward";
  const total = t.shareBase;
  const main = outcomes[0];
  if (!main) return { full: ["The trace found no end for these funds."], short: ["The trace found no end for these funds."], named: null, split: null, splitFirst: false, way: null };
  const share = (equiv: bigint) => formatShare(equiv, total);
  const full: string[] = [];
  const short: string[] = [];
  let named: string | null = null;
  let split: Named | null = null;
  const n = namedEntity(t);
  const withMain = n !== null && n.group === main.group && n.equiv * 2n >= main.equiv;

  // A backward trace that was not traced to a source: what it passed through is said after
  // where it was traced back to, as "on the way back", so the two shares are not read as two
  // answers to one question ("72.00% passed through … 71.71% was not traced further back").
  // Where it did name a source, only an address a label links to a crime is said as well: "came from an
  // exchange" alone lost the name the case is known by. The source keeps its own sentence and stays first.
  const passed = forward ? null : passedThrough(t);
  const through = main.group === "open" || passed?.crime ? passed : null;
  // A forward trace that names no end: the labelled address most of the money went through is what it does
  // establish, so it is said first, then where the trace stopped (ADR-0141).
  const way = !withMain && NAMES_NO_END.has(main.group) ? onTheWay(t) : null;
  if (way) {
    const what = way.category ? `${categoryName(way.category).toLowerCase()}; ` : "";
    full.push(`${share(way.equiv)} of the traced amount reached an address labelled ${quoted(way.entity)} (${what}a label, not a finding), then went on.`);
    short.push(`${share(way.equiv)} reached an address labelled ${labelName(way.entity)}, then went on.`);
    named = full[0]!;
  }
  if (withMain && n!.group === "open") {
    // Where most of "not followed" stopped is an address a label names: that first, then the
    // whole group (ADR-0068).
    const lead = namedLead(t, n!);
    full.push(lead.full);
    short.push(lead.short);
    named = lead.full;
    split = n;
    // The rest of that group, as "another" share: never a total that holds the labelled stop
    // too ("84.92% reached … In all, 99.92% was not followed further" read as two
    // answers, the panel beside it a third).
    const inside = new Set(n!.leads);
    const others = main.leads.filter((i) => !inside.has(i));
    if (others.length > 0) {
      const rest = others.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
      full.push(openText(t, others, share(rest), { saidWhy: lead.whys }));
      short.push(forward ? `Another ${share(rest)} was not followed further.` : `Another ${share(rest)} was not traced further back.`);
    }
  } else if (withMain && n!.group === "service" && n!.equiv === main.equiv) {
    // The labelled service is the whole group: its sentence is the group's.
    full.push(namedEnd(t, n!, false));
    short.push(namedShort(t, n!, false));
    named = full[full.length - 1]!;
  } else {
    // The same answer first as in the short form, then why the trace stopped there
    // (one address alone is named by that sentence itself).
    // Only where the trace found no source: a source with a name is said by it, whatever lay on the way.
    const back = through && main.group === "open" ? tracedBackShort(t, main) : null;
    full.push(back && furthestBack(t, main.leads).length > 1 ? `${back.slice(0, -AS_FAR_BACK.length)}${openText(t, main.leads, share(main.equiv), null, true)}` : main.text);
    short.push(back ?? shorts.get(main.group) ?? outcomeShort(t, main, share(main.equiv)));
    // Beside what went through an address the share is of another question, and says so.
    if (way) for (const said of [full, short]) said.push(`When the trace stopped, ${said.pop()!}`);
    if (withMain) {
      full.push(namedEnd(t, n!, false));
      short.push(namedShort(t, n!, false));
      named = full[full.length - 1]!;
    }
  }
  if (through) {
    // Where a documented case's document names an address on the way back, and none of the ends,
    // that is what the trace of it shows: said first, and where the trace stopped after it.
    const ends = t.leads.flatMap((l) => (l.address ? [l.address] : []));
    const named = documentSays(t.seed, through.addresses) !== null && documentSays(t.seed, ends) === null;
    // Beside a source with a name, an address on the way is said in the headline only where it says more:
    // the document's name for it, or a crime ("Defendant property" after "Silk Road" took it two lines).
    const crime = n !== null && n.category !== null && CRIME_CATEGORIES.has(n.category);
    // Where the source is only an exchange or a service, the crime goes first and the source right after it:
    // "93.55% came from exchanges" told first what matters least of coins that came out of a ransom. A source
    // that is itself on a sanctions list or a wrongdoer's stays first.
    const leads = named || (through.crime && !crime && (main.group === "exchange" || main.group === "service"));
    const opening = (said: string) => said.replace(/^On the way(?: back)?, (.)/, (_, c: string) => c.toUpperCase());
    full.splice(leads ? 0 : full.length, 0, leads && !named ? opening(through.full) : through.full);
    if (!withMain || leads || (through.crime && !crime)) short.splice(leads ? 0 : short.length, 0, leads ? opening(through.short) : through.short);
  }
  // The larger sum the end was said before: never left for the bars to say.
  if (beforeScraps) {
    const scraps = outcomes.find((o) => o.group === "open")!;
    full.push(scraps.text);
    short.push(outcomeShort(t, scraps, share(scraps.equiv)));
  }
  // One second point: the exchanges or a labelled stop elsewhere, the larger, when it is a
  // real share of the traced amount.
  const enough = (equiv: bigint) => total > 0n && equiv * 100n >= total * SECOND_SHARE;
  const exchanges = outcomes.find((o) => o.group === "exchange" && o !== main && enough(o.equiv));
  const other = n !== null && !withMain && n.entity !== way?.entity && enough(n.equiv) ? n : null;
  if (other && (!exchanges || other.equiv > exchanges.equiv)) {
    full.push(namedEnd(t, other, false));
    short.push(namedShort(t, other, false));
    named = full[full.length - 1]!;
    if (other.group === "open") split = other;
  } else if (exchanges) {
    full.push(exchanges.text);
    short.push(exchanges.text);
  }
  return { full, short, named, split, splitFirst: split !== null && split === n && withMain, way };
}

/** What a backward trace passed through on its way to the seed, for the headline, said after
 * where the funds were traced back to: an address a label names first (before: the SDNY
 * headline led with an unlabelled address while the labelled defendant address it passed
 * through stood third), then the others. Null when the trace found none. */
function passedThrough(t: Trace): { full: string; short: string; addresses: string[]; crime: boolean } | null {
  const through = backwardSummary(t)?.through ?? [];
  if (through.length === 0) return null;
  const addresses = through.map((c) => c.address);
  const labels = new Map(t.labelsSeen.map((l) => [l.address, l]));
  const of = (c: { equiv: bigint; share: string }) => (c.equiv >= t.shareBase ? "all of it" : `${c.share} of the traced amount`);
  // The name a case's document gives an address says more than any label on the way: it goes first.
  const inDocument = through.find((c) => calledInDocument(t.seed, c.address));
  const labelled = through.filter((c) => labels.get(c.address)?.entity);
  const crimes = labelled.filter((c) => CRIME_CATEGORIES.has(labels.get(c.address)!.category));
  const first = inDocument ?? crimes[0] ?? labelled[0];
  if (!first) {
    const list = through.map((c) => `${c.name}, ${c.share}`).join("; ");
    const top = through[0]!;
    return { full: `On the way back, the funds went through: ${list}.`, short: `On the way, ${of(top)} went through ${shortId(top.address, 8, 6)}.`, addresses, crime: false };
  }
  const others = through.filter((c) => c !== first);
  const also = others.length > 0 ? ` The funds also went through: ${others.map((c) => `${c.name}, ${c.share}`).join("; ")}.` : "";
  // The one the headline speaks of first: it is the one printed in full under it.
  const order = [first.address, ...others.map((c) => c.address)];
  if (inDocument) {
    const { called, paper } = calledInDocument(t.seed, first.address)!;
    const at = `went through the address the ${paper} calls ${quoted(called)}`;
    return {
      full: `On the way back, ${of(first)} ${at} (${shortId(first.address, 8, 6)}; the document's claim, not a finding).${also}`,
      short: `On the way, ${of(first)} ${at}.`,
      addresses: order,
      crime: false,
    };
  }
  const label = labels.get(first.address)!;
  // The words of the report: flagged only where the label is of crime or a sanctions list.
  const wallet = flagged(label.category) ? "a flagged wallet" : "an address";
  const what = label.category ? `${categoryName(label.category).toLowerCase()}; ` : "";
  const head = `On the way back, ${of(first)} went through ${wallet} labelled ${quoted(label.entity)} (${shortId(first.address, 8, 6)}; ${what}a label, not a finding).`;
  return {
    full: `${head}${also}`,
    short: `On the way, ${of(first)} went through ${wallet} labelled ${labelName(label.entity)}.`,
    addresses: order,
    crime: crimes.length > 0,
  };
}

/** Where a backward trace got to, by address, the largest part first. */
function furthestBack(t: Trace, leads: number[]): { id: string; address: string | null; equiv: bigint }[] {
  const at = new Map<string, { id: string; address: string | null; equiv: bigint }>();
  for (const i of leads) {
    const l = t.leads[i]!;
    const id = l.address ?? l.txid ?? "";
    const p = at.get(id) ?? { id, address: l.address, equiv: 0n };
    p.equiv += l.equiv;
    at.set(id, p);
  }
  return [...at.values()].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
}

/** A backward trace's "not traced further back" in the words of what the trace did: the addresses it
 * got back to (each is in full right under the headline),
 * the two largest at most. */
function tracedBackShort(t: Trace, o: Outcome): string {
  const places = furthestBack(t, o.leads);
  const from = (p: { id: string; address: string | null; equiv: bigint }) =>
    `${formatShare(p.equiv, t.shareBase)} was traced back to ${p.address ? "" : "transaction "}${shortId(p.id, 8, 6)}`;
  // A second part too small to name is only counted.
  const second = places[1] && places[1].equiv * 100n >= t.shareBase ? places[1] : null;
  const more = places.length - (second ? 2 : 1);
  const rest = more === 0 ? "" : `, ${second ? "and " : "with "}smaller parts to ${plural(more, "more address", "more addresses")}`;
  const named = second ? `${from(places[0]!)}${rest ? "," : " and"} ${from(second).replace(" was traced back to ", " to ")}` : from(places[0]!);
  return `${named}${rest}. ${AS_FAR_BACK}`;
}

/** The addresses a backward headline names in their short form, in full and in its order, for the line right under it. None where the headline names a label's
 * address or an exchange. */
export function backwardAddresses(t: Trace): { what: string; address: string }[] {
  if (t.direction !== "backward") return [];
  const main = storyAnswer(t).outcomes[0];
  if (!main || main.group !== "open" || main.named) return [];
  const through = passedThrough(t);
  if (!through) return [];
  const places = furthestBack(t, main.leads).filter((p) => p.address !== null);
  const furthest = places[0]?.address;
  const way = through.addresses[0];
  return [
    ...(furthest ? [{ what: places.length === 1 ? "Traced back to" : "Largest source", address: furthest }] : []),
    ...(way && way !== furthest ? [{ what: flagged(t.labelsSeen.find((l) => l.address === way)?.category) ? "Flagged wallet on the route" : "On the route", address: way }] : []),
  ];
}

/** An outcome's sentence cut to its first point (the reasons open below it). */
function outcomeShort(t: Trace, o: Outcome, share: string): string {
  if (o.group === "open") return t.direction === "forward" ? `${share} was not followed further.` : `${share} was not traced further back.`;
  if (o.group === "swapped" && heldAfterSwap(t, o.leads)) return `${share} ${heldAfterSwap(t, o.leads)}.`;
  if (o.group === "held") {
    return heldLabelled(t, o.leads, share) ?? `${share} is still held where it arrived.`;
  }
  return o.text;
}

/** "An address", or how many: one label can name several addresses the money came from. */
function labelledPlace(t: Trace, leads: readonly number[]): string {
  const n = new Set(leads.map((i) => t.leads[i]!.address)).size;
  return n > 1 ? `${formatInt(n)} addresses` : "an address";
}

/** The labelled stop that leads the headline inside "not followed" (ADR-0068): where it is
 * and what stopped the trace there, the label still a label. */
function namedLead(t: Trace, n: Named): { full: string; short: string; whys: string[] } {
  const forward = t.direction === "forward";
  const what = n.category ? `${categoryName(n.category).toLowerCase()}; ` : "";
  const whys = [...new Set(n.leads.map((i) => stopWhy(t, t.leads[i]!)).filter((w) => w !== ""))];
  const why = whys.length > 0 ? ` ${whys.join(" and ")}` : forward ? " stopped" : " stopped going back";
  // "Stopped at", the words of its bar and of the results panel's "Not followed" ("reached"
  // beside "No endpoint reached" read as a contradiction); the long label is in the full
  // answer, its short name on screen.
  return forward
    ? {
        full: `${n.share} stopped at ${labelledPlace(t, n.leads)} labelled ${quoted(n.entity)} (${what}a label, not a finding), where the trace${why}.`,
        short: `${n.share} stopped at ${labelledPlace(t, n.leads)} labelled ${labelName(n.entity)} and was not followed further.`,
        whys,
      }
    : {
        full: `${n.share} came from ${labelledPlace(t, n.leads)} labelled ${quoted(n.entity)} (${what}a label, not a finding), where the trace${why}.`,
        short: `${n.share} came from ${labelledPlace(t, n.leads)} labelled ${labelName(n.entity)} and was not traced further back.`,
        whys,
      };
}

/** `namedEnd` in a few words: still "labelled", and for a service found by behaviour still
 * "possibly". A stop the trace did not follow past says so, as its bar and its details do. */
function namedShort(t: Trace, n: Named, within: boolean): string {
  const forward = t.direction === "forward";
  if (n.group === "service") {
    // The end stays what the trace found (a busy wallet, inferred); the name is one source's, said
    // with how sure that source is.
    const l = t.leads[n.leads[0]!];
    const says = l?.possiblySays ?? `a label calls it ${quoted(shortLabel(n.entity))}`;
    const what = l ? behaviourWords(l.claim) : "a wallet that behaves like a service";
    return `${n.share} ${forward ? "reached" : "came from"} ${what}; ${says} (possibly, not confirmed).`;
  }
  const of = within ? `Of that, ${n.share} of the traced amount` : n.share;
  return forward
    ? `${of} stopped at ${labelledPlace(t, n.leads)} labelled ${labelName(n.entity)}${within ? "" : " and was not followed further"}.`
    : `${of} came from ${labelledPlace(t, n.leads)} labelled ${labelName(n.entity)}${within ? "" : " and was not traced further back"}.`;
}

/** A service end the trace found by its behaviour, with no label naming it. */
export function unnamedService(l: MLead): boolean {
  return outcomeGroup(l) === "service" && (l.category === null || l.category === "unknown_service");
}

function unnamedServiceText(share: string, forward: boolean): string {
  return forward
    ? `${share} reached addresses that behave like a service (an exchange or similar). Who runs them is not known.`
    : `${share} came from addresses that behave like a service (an exchange or similar). Who runs them is not known.`;
}

/** Leads at an address a label names, where the label did not make the end: stopped by a limit
 * before the trace could call it an end, or a service found by its behaviour whose address
 * carries a label the trace did not stop on (a low-confidence one: before, "Owner unknown"
 * stood with a Gemini label a few lines below). That entity's share in one sentence, as a label with
 * its confidence. `within`: said right after the sentence of the "not followed" group it is
 * part of. */
function namedEnd(t: Trace, n: Named, within: boolean): string {
  const { entity, category, claim, share } = n;
  const what = category ? `${categoryName(category).toLowerCase()}; ` : "";
  if (n.group === "service") {
    const conf = claim.kind === "fact" ? "" : `${CONFIDENCE_NAMES[claim.confidence].toLowerCase()}-confidence `;
    return t.direction === "forward"
      ? `${share} reached a service the trace found by its behaviour; a ${conf}label calls its address ${quoted(entity)} (${what}a label, not a finding): possibly ${entity}, to be confirmed.`
      : `${share} came from a service the trace found by its behaviour; a ${conf}label calls its address ${quoted(entity)} (${what}a label, not a finding): possibly ${entity}, to be confirmed.`;
  }
  const of = within ? `Of that, ${share} of the traced amount` : `${share} of the traced amount`;
  return t.direction === "forward"
    ? `${of} stopped at ${labelledPlace(t, n.leads)} labelled ${quoted(entity)} (${what}a label, not a finding)${within ? "" : "; the trace did not follow it further"}.`
    : `${of} came from ${labelledPlace(t, n.leads)} labelled ${quoted(entity)} (${what}a label, not a finding)${within ? "" : "; the trace did not trace it further back"}.`;
}

/** A labelled entity at ends the label did not make: its share, and which group of ends it
 * lies in (where it lies in both, the one that holds more of it). */
interface Named {
  entity: string;
  category: MLead["category"];
  claim: Claim;
  group: "open" | "service";
  equiv: bigint;
  share: string;
  /** Its leads in that group, largest first. */
  leads: number[];
}

/** The largest labelled entity `namedEnd` can speak of, or null: at least NAMED_SHARE percent
 * of the traced amount. Whether the headline says it is `headlinePoints`' decision. */
function namedEntity(t: Trace): Named | null {
  const labels = new Map(t.labelsSeen.map((l) => [l.address, l]));
  const by = new Map<string, { open: bigint; service: bigint; category: MLead["category"]; claim: Claim; openLeads: number[]; serviceLeads: number[] }>();
  t.leads.forEach((l, i) => {
    const service = unnamedService(l);
    if ((outcomeGroup(l) !== "open" && !service) || !l.address || isAtStart(l) || l.pastChain) return;
    const label = labels.get(l.address);
    if (!label?.entity) return;
    const e = by.get(label.entity) ?? { open: 0n, service: 0n, category: label.category ?? null, claim: label.claim, openLeads: [], serviceLeads: [] };
    if (service) {
      e.service += l.equiv;
      e.serviceLeads.push(i);
    } else {
      e.open += l.equiv;
      e.openLeads.push(i);
    }
    by.set(label.entity, e);
  });
  const sum = (e: { open: bigint; service: bigint }) => e.open + e.service;
  const best = [...by.entries()].sort((a, b) => (sum(b[1]) > sum(a[1]) ? 1 : sum(b[1]) < sum(a[1]) ? -1 : 0))[0];
  if (!best || t.shareBase === 0n || sum(best[1]) * 100n < t.shareBase * NAMED_SHARE) return null;
  const [entity, e] = best;
  // Said of the group that holds more of it, with that group's part only.
  const group = e.service > e.open ? "service" : "open";
  const equiv = group === "service" ? e.service : e.open;
  const leads = (group === "service" ? e.serviceLeads : e.openLeads).sort((a, b) => (t.leads[b]!.equiv > t.leads[a]!.equiv ? 1 : t.leads[b]!.equiv < t.leads[a]!.equiv ? -1 : a - b));
  return { entity, category: e.category, claim: e.claim, group, equiv, share: formatShare(equiv, t.shareBase), leads };
}

/** Percent of the traced amount a labelled stop needs before the headline names it. */
export const NAMED_SHARE = 1n;

/** A point of the route in words: its name (a label or a lead's title) and short address. */
export function endName(e: RouteEnd): string {
  const short = e.address ? shortId(e.address, 8, 6) : null;
  if (!e.address) return e.name;
  if (e.name === short || e.name === e.address) return `address ${short}`;
  // A label of low confidence is said as a label, never as the name alone (ADR-0083).
  if (e.weak) return `an address labelled ${quoted(e.name)} (Low, ${short})`;
  return `${e.name} (${short})`;
}

function amountText(amount: bigint, asset: MAsset): string {
  return `${formatUnitsShort(amount, asset.decimals)} ${asset.symbol}`;
}

function rowBasis(t: Trace, r: RouteRow): StepBasis {
  if (r.role.role === "change") return { kind: "inferred", what: r.role.split ? "change back to the sender, or a share of a split" : "likely change back to the sender", confidence: r.role.confidence };
  if (r.basis === "allocation") return { kind: "allocation", rule: RULE_NAMES[t.rule].toLowerCase() };
  return { kind: "fact" };
}

/** The weaker of two ways of knowing: an inference over a share over a fact. */
function weaker(a: StepBasis, b: StepBasis): StepBasis {
  const rank = (x: StepBasis) => (x.kind === "fact" ? 0 : x.kind === "allocation" ? 1 : 2);
  return rank(b) > rank(a) ? b : a;
}

/** A point's name for a step's one line: its label (a court caption's first words), or its
 * short address; with its short address where another point reads the same. */
function lineName(e: RouteEnd): string {
  if (!e.address) return e.line;
  const short = shortId(e.address, 8, 6);
  if (e.name === short || e.name === e.address) return short;
  return e.weak ? `${e.line} (Low)` : e.line;
}

function rowLine(r: RouteRow): string {
  switch (r.role.role) {
    case "bridge":
      return `${lineName(r.from)} → a bridge to another chain`;
    case "swap":
      return r.to.kind === "swap" ? `${lineName(r.from)} → a swap` : `A swap → ${lineName(r.to)}`;
    case "change":
      if (r.role.split) return `${lineName(r.from)} → ${lineName(r.to)} (${r.role.split[0]}/${r.role.split[1]} split, or change)`;
      // An address with a name of its own is named: the next step starts there.
      return r.from.node !== r.to.node && r.to.address && r.to.name !== shortId(r.to.address, 8, 6) && r.to.name !== r.to.address
        ? `${lineName(r.from)} → ${lineName(r.to)} (likely change)`
        : `${lineName(r.from)} → back to the sender (likely change)`;
    default:
      return r.from.node === r.to.node ? `Stayed at ${lineName(r.to)}` : `${lineName(r.from)} → ${lineName(r.to)}`;
  }
}

/** " of a 49,900,000 USDT transfer", after the traced part of one; empty where all of it is traced or
 * the trace did not record the whole. A share alone read as what the transaction moved. */
export function ofWhole(r: Pick<RouteRow, "amount" | "whole" | "asset">, bitcoin: boolean): string {
  if (r.whole === null || r.whole <= r.amount) return "";
  const whole = amountText(r.whole, r.asset);
  return whole === amountText(r.amount, r.asset) ? "" : ` of a ${whole} ${bitcoin ? "output" : "transfer"}`;
}

function rowText(r: RouteRow, bitcoin: boolean): string {
  const amount = `${amountText(r.amount, r.asset)}${ofWhole(r, bitcoin)}`;
  switch (r.role.role) {
    case "bridge":
      return `${amount} was sent into a bridge to another chain.`;
    case "swap":
      return `${amount} ${r.to.kind === "swap" ? "was given in a swap" : "came out of a swap"}${r.role.equal ? `, ${equalSwapWords(r.role.equal)}` : ""}.`;
    case "change":
      if (r.role.split) return `${amount} moved from ${endName(r.from)} to ${endName(r.to)}. ${splitWords(r.role.split)} The trace's own rule reads this part as the sender's change (inferred, ${CONFIDENCE_NAMES[r.role.confidence].toLowerCase()} confidence).`;
      return `${amount} went back to the sender, likely as change (inferred, ${CONFIDENCE_NAMES[r.role.confidence].toLowerCase()} confidence).`;
    default:
      return r.from.node === r.to.node
        ? `${amount} stayed at ${endName(r.to)}.`
        : `${amount} moved from ${endName(r.from)} to ${endName(r.to)}.`;
  }
}

/** How far a lead is from the start, said one way wherever a count is shown: a lead's own
 * count is its shortest route; the route told and tabled (the main one, `routeWays`) can be
 * longer, and then both are said, so "2 hops" beside a table that ends at hop 4 is not read as
 * a mistake. */
export function routeLengthText(shortest: number, main: number, unit: "hop" | "step" = "hop"): string {
  if (shortest === 0 && main === 0) return "at the start";
  if (main <= shortest) return plural(shortest, unit);
  return `shortest route ${plural(shortest, unit)}, main route ${main}`;
}

/** `routeLengthText` inside "reached it after …": two counts need words of their own there. */
export function afterLengthText(shortest: number, main: number, unit: "hop" | "step" = "hop"): string {
  return main > shortest && shortest > 0 ? `${plural(shortest, unit)} by the shortest route, ${main} by the main one` : routeLengthText(shortest, main, unit);
}

/** How many steps it took to a lead, beside the Route tab's numbered rows at the Standard level: the
 * trace's own count, and each reason a row can bear a higher number than it (the payment traced has a row
 * of its own, a side route is longer, the last row is on another chain). `shown`: the count said. */
export function rowsLengthText(t: Trace, lead: MLead, table: RouteTable): { text: string; shown: number; apart: string } {
  const own = table.rows.filter((r) => !r.cross);
  const last = Math.max(0, ...own.map((r) => r.step));
  const reach = mainRouteHops(table.rows);
  const payment = own.find((r) => r.hop === 0)?.step ?? 0;
  const across = table.rows.find((r) => r.cross)?.step ?? 0;
  const spend = foundBySpend(t, lead) !== null;
  const apart: string[] = [];
  let shown = Math.max(lead.hops, reach);
  // A start another start paid: a row leads to it, though it is a start itself.
  let text = lead.hops === 0 && reach > 0 ? plural(reach, "step") : afterLengthText(lead.hops, reach, "step");
  if (table.skipped.length > 0 && t.direction === "forward") {
    // Moves within one wallet have no row: the rows are what is counted. (Traced back, the rows keep
    // the trace's own numbers, and which are left out is said.)
    shown = last;
    text = plural(last, "step");
  } else if (payment > 0 && (lead.hops <= reach || spend)) {
    apart.push(t.starts.length > 1 ? `the payments traced, row ${payment}, are not counted` : `the payment traced, row ${payment}, is not counted`);
    if (last > reach + 1) apart.push(`a side route goes on to row ${last}`);
  } else if (payment === 0 && last > shown) apart.push(`a side route goes on to row ${last}`);
  if (across > 0) apart.push(`row ${across} is on the other chain`);
  return { text, shown, apart: apart.join("; ") };
}

/** The number of a told step: its transfers' own, as the Route tab and the reports have them. Both halves of a
 * swap are one transaction and have one number ("1, 2, 3, 4" here beside "1, 2, 2, 3" there read as two
 * routes); a line that tells transfers of several steps says from which to which. */
export function stepNumbers(step: Pick<StoryStep, "rows">): string | null {
  if (step.rows.length === 0) return null;
  const all = step.rows.map((r) => r.step);
  const [a, b] = [Math.min(...all), Math.max(...all)];
  return a === b ? String(a) : `${a}–${b}`;
}

/** Why more numbered steps stand above an end than the limit the trace stopped at, or null where they do
 * not: beside "the trace stops after 3 steps", four steps read as a mistake. */
export function limitCountText(t: Trace, l: MLead, told: number): string | null {
  const max = t.config.maxHops;
  if (l.kind.kind !== "unexplored" || l.kind.stop.reason !== "hop_limit" || told <= max) return null;
  const said = `${plural(told, "step")} are told here`;
  if (l.hops > max) return `${said}: steps where only change moved on do not count toward the limit of ${max}.`;
  if (told === max + 1) return `${said}: the payment traced does not count toward the limit of ${max}.`;
  return `${said} for the trace's ${max}: payments side by side count as one step, and the payment traced as none.`;
}

/** The hop the main route to a lead ends at (the Route table's last hop on that way). */
export function mainRouteHops(rows: RouteRow[]): number {
  const [main = []] = routeWays(rows.filter((r) => !r.cross));
  return main.reduce((m, r) => Math.max(m, r.hop), 0);
}

/** A lead's route split into ways (before: a backward story told a 0.19 BTC
 * side route and the 63.69 BTC main route as one numbered list, its dates going back and
 * forth). A way is a run of points the funds passed in turn. The first is the main way: of the
 * ways from where the funds started to where they ended, the one that carried the most at its
 * narrowest step. Then, from what is left, the next widest, until every transfer is in a way.
 * Several transfers between the same two points are one step of a way. A transfer that stays
 * at a point (change back to the sender) goes with the first way through that point. Within a
 * way, transfers are in the order they were made. A way of telling: it decides nothing. */
export function routeWays(rows: RouteRow[]): RouteRow[][] {
  const loops = rows.filter((r) => r.from.node === r.to.node);
  const legs = new Map<string, { from: string; to: string; rows: RouteRow[]; equiv: bigint }>();
  for (const r of rows) {
    if (r.from.node === r.to.node) continue;
    const key = `${r.from.node}\u0000${r.to.node}`;
    const leg = legs.get(key) ?? legs.set(key, { from: r.from.node, to: r.to.node, rows: [], equiv: 0n }).get(key)!;
    leg.rows.push(r);
    leg.equiv += r.equiv;
  }
  const left = new Set(legs.keys());
  const ways: { rows: RouteRow[]; nodes: Set<string> }[] = [];
  while (left.size > 0) {
    const open = [...left].map((k) => legs.get(k)!);
    const into = new Set(open.map((l) => l.to));
    const outOf = new Set(open.map((l) => l.from));
    let starts = [...outOf].filter((n) => !into.has(n));
    // Only a cycle is left: start at the widest step's sender.
    if (starts.length === 0) starts = [open.reduce((a, b) => (b.equiv > a.equiv ? b : a)).from];
    // The widest way from any start (the largest smallest step), by a widest-path search.
    const width = new Map<string, bigint | null>(starts.map((n) => [n, null]));
    const via = new Map<string, (typeof open)[number]>();
    const done = new Set<string>();
    const wider = (a: bigint | null, b: bigint | null) => (a === null ? b !== null : b !== null && a > b);
    for (;;) {
      let at: string | null = null;
      for (const [n, w] of width) if (!done.has(n) && (at === null || wider(w, width.get(at)!))) at = n;
      if (at === null) break;
      done.add(at);
      const w = width.get(at)!;
      for (const l of open) {
        if (l.from !== at || done.has(l.to)) continue;
        const through = w === null || l.equiv < w ? l.equiv : w;
        if (!width.has(l.to) || wider(through, width.get(l.to)!)) {
          width.set(l.to, through);
          via.set(l.to, l);
        }
      }
    }
    // Where it ends: a point nothing left goes on from, reached widest.
    let end: string | null = null;
    for (const [n, w] of width) if (via.has(n) && !outOf.has(n) && (end === null || wider(w, width.get(end)!))) end = n;
    if (end === null) for (const [n, w] of width) if (via.has(n) && (end === null || wider(w, width.get(end)!))) end = n;
    const taken: (typeof open)[number][] = [];
    for (let n = end, guard = 0; n !== null && via.has(n) && guard <= open.length; guard++) {
      const l = via.get(n)!;
      if (taken.includes(l)) break;
      taken.push(l);
      n = l.from;
    }
    if (taken.length === 0) taken.push(open.reduce((a, b) => (b.equiv > a.equiv ? b : a)));
    for (const l of taken) left.delete(`${l.from}\u0000${l.to}`);
    ways.push({ rows: taken.flatMap((l) => l.rows), nodes: new Set(taken.flatMap((l) => [l.from, l.to])) });
  }
  for (const r of loops) {
    const way = ways.find((w) => w.nodes.has(r.from.node));
    if (way) way.rows.push(r);
    else ways.push({ rows: [r], nodes: new Set([r.from.node]) });
  }
  // In the order the transfers were made; a transfer with no time keeps its place after the
  // one before it in the route's own order.
  const order = new Map(rows.map((r, i) => [r, i]));
  const when = new Map<RouteRow, number>();
  let last = Number.NEGATIVE_INFINITY;
  for (const r of rows) {
    if (r.time !== null) last = r.time;
    when.set(r, r.time ?? last);
  }
  return ways.map((w) => [...w.rows].sort((a, b) => when.get(a)! - when.get(b)! || order.get(a)! - order.get(b)!));
}

/** The steps of one way: transfers that follow each other quickly are one step; a long rest
 * always starts a new one. All transfers of one asset between the same two points are one step too,
 * said as that many transfers (ADR-0080) and standing where the first was made, also where others
 * were made between them: told one by one, a route the graph draws with four arrows read as
 * thirteen steps. */
function waySteps(t: Trace, rows: RouteRow[]): StoryStep[] {
  const groups: RouteRow[][] = [];
  const side = new Set<RouteRow[]>();
  const pair = (r: RouteRow) => ((r.role.role === "payment" || r.role.role === "source") && r.from.node !== r.to.node ? `${r.from.node}\u0000${r.to.node}\u0000${assetKey(r.asset)}` : null);
  const beside = new Map<string, RouteRow[]>();
  for (const r of rows) {
    const k = pair(r);
    if (k !== null) (beside.get(k) ?? beside.set(k, []).get(k)!).push(r);
  }
  for (const r of rows) {
    const k = pair(r);
    const all = k === null ? undefined : beside.get(k);
    if (all && all.length > 1) {
      if (all[0] === r) {
        groups.push(all);
        side.add(all);
      }
      continue;
    }
    const last = groups[groups.length - 1];
    const prev = last?.[last.length - 1];
    const quick =
      prev !== undefined &&
      r.role.role === "payment" &&
      prev.role.role === "payment" &&
      prev.to.node === r.from.node &&
      r.time !== null &&
      prev.time !== null &&
      r.time - prev.time < QUICK_STEP &&
      (r.held === null || r.held < QUICK_STEP) &&
      !side.has(last!);
    if (quick) last!.push(r);
    else groups.push([r]);
  }

  return groups.map((g) => {
    const first = g[0]!;
    const last = g[g.length - 1]!;
    const basis = g.map((r) => rowBasis(t, r)).reduce(weaker);
    let text: string;
    const span = first.time !== null && last.time !== null ? last.time - first.time : null;
    if (side.has(g)) {
      const sum = g.reduce((s, r) => s + r.amount, 0n);
      return {
        rows: g,
        line: `${lineName(first.from)} → ${lineName(first.to)}, ${g.length} transfers`,
        text: `${g.length} transfers, ${amountText(sum, first.asset)} in all, moved from ${endName(first.from)} to ${endName(first.to)}${span !== null && span > 0 ? ` over ${duration(span)}` : ""}.`,
        rest: restText(first),
        time: first.time,
        until: last.time,
        amount: sum,
        asset: first.asset,
        basis,
      };
    }
    const line = g.length === 1 ? rowLine(first) : `${lineName(first.from)} → ${lineName(last.to)}, through ${g.length} addresses`;
    if (g.length === 1) text = rowText(first, t.chain === "bitcoin");
    else {
      text = `${amountText(last.amount, last.asset)} moved through ${g.length} addresses${span !== null ? ` in ${duration(span)}` : ""}, from ${endName(first.from)} to ${endName(last.to)}.`;
    }
    return { rows: g, line, text, rest: restText(first), time: first.time, until: null, amount: last.amount, asset: last.asset, basis };
  });
}

/** The rest before a step, where the funds sat long enough to say so. */
function restText(first: RouteRow): string | null {
  const held = first.held;
  return held !== null && held >= REST_SAID && !first.from.seed
    ? held >= LONG_GAP
      ? `The funds sat at ${endName(first.from)} for ${days(held)} before moving on.`
      : `After ${duration(held)} at ${endName(first.from)}:`
    : null;
}

/** A way's points in the order the funds passed them, for its heading. */
function wayLine(rows: RouteRow[]): string {
  const names: string[] = [];
  const seen = new Set<string>();
  for (const r of rows)
    for (const e of [r.from, r.to])
      if (!seen.has(e.node)) {
        seen.add(e.node);
        names.push(lineName(e));
      }
  return names.length > 4 ? `${names.slice(0, 2).join(" → ")} → … → ${names[names.length - 1]}` : names.join(" → ");
}

/** The other leads of the same name at a lead's address, with it: null when it is alone. */
function placeOf(t: Trace, index: number): StoryEnd["place"] {
  const lead = t.leads[index]!;
  if (!lead.address || isAtStart(lead)) return null;
  const same = t.leads.filter((l) => l.address === lead.address && l.title === lead.title && assetKey(l.asset) === assetKey(lead.asset) && !isAtStart(l));
  if (same.length < 2) return null;
  const equiv = same.reduce((s, l) => s + l.equiv, 0n);
  return { count: same.length, amount: same.reduce((s, l) => s + l.amount, 0n), share: formatShare(equiv, t.shareBase) };
}

const transfersText = (n: number) => (n === 1 ? "1 transfer" : `${n} transfers`);

/** How many transfers a way is, said one way in the Story and the reports. Where the trace starts from
 * a whole transaction, the way's first transfer is the payment itself (step 0): said apart, so the
 * count agrees with the steps the Route tab, the tables and the workbook give this end. */
export function wayTransfers(way: readonly RouteRow[], forward: boolean): string {
  const own = way.filter((r) => r.hop === 0).length;
  return own > 0 && own < way.length ? `the payment itself and ${transfersText(way.length - own)} ${forward ? "after" : "before"} it` : transfersText(way.length);
}

/** What is not known past a lead the trace did not follow, by why it stopped: "trace onward to find out"
 * only where that can work. */
function notFollowedText(l: MLead, forward: boolean): string {
  const what = forward ? "Where the funds went after this point" : "Where the funds came from before this point";
  if (l.kind.kind !== "unexplored") return `${what}.`;
  if (historyLimit(l.kind.stop)) return `${what}: the address has more movements than this trace reads.`;
  switch (l.kind.stop.reason) {
    case "error":
      return `${what}: the data for it could not be read. Trace again later.`;
    case "unlisted":
      return `${what}: the data source does not list it.`;
    case "stopped":
      return `${what}: the trace was stopped before it got there.`;
    default:
      return `${what}. The trace stopped at its limits; ${forward ? "trace onward" : "trace further back"} to find out.`;
  }
}

/** The route to one lead, told step by step; null when the lead is not in the trace. */
export function storyRoute(t: Trace, leadIndex: number): StoryRoute | null {
  const lead = t.leads[leadIndex];
  const table = routeTable(t, leadIndex);
  if (!lead || !table) return null;
  const forward = t.direction === "forward";
  const rows = table.rows;
  const [main = [], ...rest] = routeWays(rows);
  const steps = waySteps(t, main);
  const others: StoryWay[] = rest.map((w) => ({ line: wayLine(w), transfers: w.length, steps: waySteps(t, w) }));

  const seedText = severalStarts(t)
    ? `${t.starts.length} payments (${amountText(t.seedAmount, t.seedAsset)} in all)`
    : amountText(t.seedAmount, t.seedAsset);
  const it = severalStarts(t) ? "them" : "it";
  // Transfers side by side are one line of the list: said where the counts differ. Never "steps":
  // that is the trace's own count, on the Route tab and in the reports.
  const inSteps = steps.length > 0 && steps.length < main.length ? ` (told in ${steps.length === 1 ? "1 line" : `${steps.length} lines`})` : "";
  // Several starts have several dates: each is in the list of starts.
  const date = table.startTime !== null && !severalStarts(t) ? ` on ${formatUtcDate(table.startTime)}` : "";
  const more =
    others.length === 0
      ? ""
      : ` on its main route; ${others.length === 1 ? "another route" : `${others.length} other routes`} (${transfersText(others.reduce((s, w) => s + w.transfers, 0))}) ${others.length === 1 ? "is" : "are"} told below it`;
  // An end at the start itself (nothing could be followed from it) is said as such, never as
  // "0 transfers to this end".
  // Where the lead's own count (its shortest route) is less than the main route's, both are said.
  const reach = mainRouteHops(rows);
  // Where the lead's count is more than the transfers told, the last step is the transaction
  // that showed what the end is (a deposit's sweep): said, so that "1 transfer" here and "2
  // steps" in the lists and reports are not read as two answers. A lead at the step limit says
  // that limit under the way itself: a count beside it, one past the limit, read as another answer.
  const both =
    reach > lead.hops && lead.hops > 0
      ? ` (${routeLengthText(lead.hops, reach)})`
      : lead.hops > main.length && main.length > 0 && !(lead.kind.kind === "unexplored" && lead.kind.stop.reason === "hop_limit")
        ? lead.claim.kind === "inference" && lead.kind.kind === "endpoint"
          ? ` (${lead.hops === main.length + 1 ? "one more transaction was" : `${lead.hops - main.length} more transactions were`} read to see what this end is: ${plural(lead.hops, "step")} in all)`
          : ` (the trace took ${plural(lead.hops, "step")})`
        : "";
  const counted = wayTransfers(main, forward);
  const intro =
    main.length === 0
      ? `The trace starts from ${seedText} ${forward ? "paid" : "received"}${date}; it did not get past ${forward ? "the address paid" : "its start"}.`
      : forward
        ? `The trace starts from ${seedText} paid${date} and follows ${it} forward, ${counted}${inSteps} to this end${both}${more}.`
        : `The trace starts from ${seedText} received${date} and follows where ${it === "it" ? "it" : "they"} came from, ${counted}${inSteps} back to this end${both}${more}.`;

  const claim = describeClaim(lead.claim);
  const end: StoryEnd = {
    lead: leadIndex,
    kind: leadKind(t, lead),
    title: lead.title,
    plain: leadName(lead),
    meaning: heldMeaning(t, leadIndex) ?? leadMeaning(t, lead),
    meaningPlain: heldMeaning(t, leadIndex) ?? leadMeaning(t, lead, true),
    place: placeOf(t, leadIndex),
    claimKind: claim.kind,
    claimText: claim.headline,
    confidence: lead.confidence,
    amount: lead.amount,
    asset: lead.asset,
    share: leadShare(t, lead),
  };

  const facts = rows.filter((r) => r.basis !== "allocation" && r.role.role !== "change" && !r.cross).length;
  const known: string[] = [];
  if (facts > 0)
    known.push(
      facts === rows.length
        ? `Every amount and time on this route, read from the blockchain.`
        : `The amounts of ${facts} of the ${rows.length} transfers and every time on this route, read from the blockchain.`,
    );
  else known.push("The times of every transfer on this route, read from the blockchain.");
  if (lead.claim.kind === "fact") known.push(`${endHeading(end)}. Read from the blockchain.`);

  const notKnown: string[] = [];
  if (table.allocatedFrom !== null)
    notKnown.push(
      `Whether these are the same coins. After the funds were mixed with others, amounts are the share the ${RULE_NAMES[t.rule].toLowerCase()} rule counts as traced.`,
    );
  if (lead.claim.kind === "attribution")
    notKnown.push(`Who controls the end for certain. “${lead.title}” is a label: a lead, not proof.`);
  if (lead.claim.kind === "inference" && lead.kind.kind === "endpoint")
    notKnown.push(`That the end is what it seems. “${lead.title}” is inferred from how the address behaves (${CONFIDENCE_NAMES[lead.confidence].toLowerCase()} confidence).`);
  if (lead.kind.kind === "endpoint" && !SERVICE_ORIGIN.has(lead.kind.kind) && lead.category !== "mixer" && forward)
    notKnown.push("Who the funds belong to after this point. Only the service's own records show that, usually through a legal request.");
  if (isAtStart(lead))
    known.push("Where this money went next is told from the start it reached: its ends are among the trace's other ends.");
  else if (lead.kind.kind === "unexplored")
    notKnown.push(notFollowedText(lead, forward));
  if (rows.some((r) => r.from.address && r.from.name === shortId(r.from.address, 8, 6)))
    notKnown.push("Who controls the unlabelled addresses on the way.");

  const told = new Set(main.map((r) => r.step));
  const left = forward ? [] : table.skipped.filter((n) => !told.has(n));
  const gaps = left.length > 0 ? `${skippedList(left)} not listed: moves such as an address paying itself.` : null;
  return { lead: leadIndex, intro, steps, others, end, known, notKnown, gaps };
}

/** The basis of a step in a few words, for its badge. */
export function basisText(b: StepBasis): string {
  switch (b.kind) {
    case "fact":
      return "On-chain fact";
    case "allocation":
      return `Share counted by the ${b.rule} rule`;
    case "inferred":
      return `Inferred: ${b.what}`;
  }
}

/** For the records request at an end the trace found by behaviour: what the labels on its
 * address suggest, in one line, or null when none does (sanctions are said on their own). A
 * label the trace did not stop on is still a lead to the owner, never the owner (before: "Owner unknown" stood above a Gemini label). */
export function suggestedOwner(labels: LabelView[]): string | null {
  const ls = labels.filter((l) => l.category !== "sanctioned");
  if (ls.length === 0) return null;
  const names = [...new Set(ls.map((l) => l.entity))];
  const each = ls
    .map((l) => `${l.entity} (${l.category_name}, ${CONFIDENCE_NAMES[l.confidence].toLowerCase()} confidence)`)
    .join("; ");
  return `Owner not established: the trace found this service by its behaviour, but ${ls.length === 1 ? "a label on its address says" : "labels on its address say"} ${each}. Possibly ${names.join(" or ")}: confirm who runs it before sending a request.`;
}
