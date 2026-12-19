// The story view (ADR-0041): a trace told in plain words, for someone who has never read a
// transaction graph. The short answer first (where the traced funds ended up), then the route
// to one end step by step, then what the trace establishes and what it does not.
//
// Everything here is written from the report through the same records the other views use
// (`Trace`, `routeTable`, a lead's claim): nothing is worked out that the report does not say.
// Amounts after mixing or a swap are shares under the allocation rule, and say so; a label is
// named as a label; an inference says it is one, with its confidence.

import type { Claim, Confidence, LabelView } from "../api/types";
import { knownToken } from "./assets";
import { formatShare, formatUnitsShort, formatUtcDate, shortId } from "./format";
import { CONFIDENCE_NAMES, CRIME_CATEGORIES, categoryName, describeClaim, leadKindExplanation, leadKindName, stopReasonText } from "./meaning";
import { type MAsset, type MLead, type Trace, RULE_NAMES, isAllocated } from "./model";
import { backwardSummary } from "./nextSteps";
import { type RouteEnd, type RouteRow, LONG_GAP, days, routeTable } from "./routeTable";

/** Transfers that follow each other within this many seconds are told as one step. A way of
 * telling, not a heuristic: it decides nothing, and the step says it. */
export const QUICK_STEP = 3600;
/** A rest at an address this long or longer is said before the step that ends it. */
export const REST_SAID = 86_400;

/** What an end of the trace is, for the short answer. */
export type OutcomeGroup = "exchange" | "service" | "mixer" | "flagged" | "held" | "open" | "origin";

export interface Outcome {
  group: OutcomeGroup;
  /** The leads in it, largest first (indexes into `Trace.leads`). */
  leads: number[];
  /** Their seed equivalents together. */
  equiv: bigint;
  /** One sentence: what share went where. */
  text: string;
  /** The same in a few words, without the share: "Reached exchanges". */
  label: string;
  /** The names of the ends (lead titles), each once, largest first; at most five. */
  names: string[];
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
  outcomes: Outcome[];
  /** Fees, and traced amounts too small to follow (small branches), together. */
  rest: bigint;
  /** The traced amount, as the report counts it. */
  total: bigint;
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
  amount: bigint;
  asset: MAsset;
  basis: StepBasis;
}

export interface StoryEnd {
  lead: number;
  /** "Endpoint", "Not followed", … */
  kind: string;
  title: string;
  /** What the end means, as the details panel says it. */
  meaning: string;
  /** How the end's verdict is known: "On-chain fact", "Inferred", "Label". */
  claimKind: string;
  claimText: string;
  confidence: Confidence;
  amount: bigint;
  asset: MAsset;
  share: string;
}

export interface StoryRoute {
  lead: number;
  intro: string;
  steps: StoryStep[];
  end: StoryEnd;
  known: string[];
  notKnown: string[];
}

const SERVICE_ORIGIN = new Set(["mined", "burned"]);

/** Which group a lead belongs to. */
export function outcomeGroup(l: MLead): OutcomeGroup {
  switch (l.kind.kind) {
    case "at_rest":
      return "held";
    case "unexplored":
      return "open";
    case "mined":
    case "burned":
      return "origin";
    case "endpoint":
      if (l.category === "exchange") return "exchange";
      if (l.category === "mixer") return "mixer";
      if (l.category === "sanctioned" || (l.category && CRIME_CATEGORIES.has(l.category))) return "flagged";
      return "service";
  }
}

function groupLabel(g: OutcomeGroup, forward: boolean): string {
  switch (g) {
    case "exchange":
      return forward ? "Reached exchanges (labelled or detected)" : "Came from exchanges (labelled or detected)";
    case "service":
      return forward ? "Reached services other than exchanges (named by a label or found by behaviour)" : "Came from services other than exchanges (named by a label or found by behaviour)";
    case "mixer":
      return forward ? "Went into a mixer" : "Came out of a mixer";
    case "flagged":
      return forward ? "Reached sanctioned or crime-linked addresses" : "Came from sanctioned or crime-linked addresses";
    case "held":
      return "Still held where it arrived";
    case "open":
      return forward ? "Not followed to its end" : "Not traced further back";
    case "origin":
      return forward ? "Destroyed (burned)" : "Newly created (mined or issued)";
  }
}

function groupText(g: OutcomeGroup, share: string, forward: boolean): string {
  switch (g) {
    case "exchange":
      return forward
        ? `${share} reached addresses labelled or detected as exchanges.`
        : `${share} came from addresses labelled or detected as exchanges.`;
    case "service":
      return forward
        ? `${share} reached services that are not known exchanges: wallets a label names as a service, or that behave like one.`
        : `${share} came from services that are not known exchanges: wallets a label names as a service, or that behave like one.`;
    case "mixer":
      return forward
        ? `${share} went into a mixer, where it cannot be followed reliably.`
        : `${share} came out of a mixer, which cannot be traced back reliably.`;
    case "flagged":
      return forward
        ? `${share} reached addresses on sanctions lists or that a named source links to crime.`
        : `${share} came from addresses on sanctions lists or that a named source links to crime.`;
    case "held":
      return `${share} is still held where it arrived.`;
    case "open":
      return forward ? `${share} was not followed further.` : `${share} was not traced further back.`;
    case "origin":
      return forward ? `${share} was destroyed (burned).` : `${share} was newly created (mined or issued).`;
  }
}

/** "Still held", with what it counts: only the traced share sits there by the trace's count,
 * while the address may hold more, from other funds (review rerun: a victim saw the scammer's
 * address hold 119k USDT and the trace say "<0.01% still held"). For a token its issuer can
 * freeze, that it can. */
export function heldText(t: Trace, share: string): string {
  const parts = [
    `${share} is still held where it arrived.`,
    "This counts only the traced funds as the trace's rule shares them out: an address on the route can hold more than this now, from other funds.",
  ];
  const token = t.chain !== "bitcoin" ? knownToken(t.chain, t.seedAsset.contract) : undefined;
  if (token?.issuer) parts.push(`${token.issuer} can freeze ${token.symbol} still at an address: report it quickly, with the address.`);
  return parts.join(" ");
}

/** One plain sentence where the amounts stop being the reader's own coins (review 4: a victim
 * saw 2,000 USDT become 520.22 here and 286.28 there, each a "pro-rata share", with no sentence
 * saying why). Null when every lead's amount is an on-chain amount. */
export function sharesNote(t: Trace): string | null {
  if (!t.leads.some((l) => isAllocated(t, l))) return null;
  const who = t.direction === "forward" ? "On the way, these funds were mixed with other money" : "On the way back, these funds were mixed with other money";
  if (t.chain !== "bitcoin" && t.rule === "poison")
    return `${who}. From there on, each amount is the most that can be these funds (an upper bound), not an exact amount.`;
  if (t.chain === "bitcoin" || t.rule === "pro_rata")
    return `${who} (a busy wallet, or a transaction with other people's coins). From there on, each amount is these funds' proportional share of what was paid out, not the exact coins.`;
  return `${who}. From there on, each amount is these funds' share as the ${RULE_NAMES[t.rule]} rule counts it, not the exact coins.`;
}

/** Why the trace stopped, in words: the limit with its value where the trace has one. */
function stopWhy(t: Trace, l: MLead): string {
  if (l.kind.kind !== "unexplored") return "";
  switch (l.kind.stop.reason) {
    case "hop_limit":
      return `its hop limit of ${t.config.maxHops} hop${t.config.maxHops === 1 ? "" : "s"}`;
    case "budget":
      return "its budget of transactions to read";
    default:
      return stopReasonText(l.kind.stop);
  }
}

/** The "not followed" outcome: how much, where the trail stopped and why, and what would
 * follow it further. Says nothing about where the funds went after. */
function openText(t: Trace, leads: number[], share: string): string {
  const forward = t.direction === "forward";
  const ls = leads.map((i) => t.leads[i]!);
  const whys = [...new Set(ls.map((l) => stopWhy(t, l)).filter((w) => w !== ""))];
  // By place: several leads can stop at one address, and "the largest part" is that address's
  // whole part (review 4: a place that held 68% was printed with one of its leads' 3.6%).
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
      : `at ${places} places (the largest part, ${formatShare(top.equiv, t.seedAmount)}, at ${where})`;
  const reason = whys.length > 0 ? `the trace reached ${whys.join(" and ")}` : "the trace stopped";
  const limits = ls.some((l) => l.kind.kind === "unexplored" && (l.kind.stop.reason === "hop_limit" || l.kind.stop.reason === "budget"));
  const next = limits
    ? forward
      ? " A higher limit, or a new trace from there, can follow it further."
      : " A higher limit, or a new trace from there, can trace it further back."
    : "";
  return forward
    ? `${share} was not followed further: ${reason} ${at}.${next}`
    : `${share} was not traced further back: ${reason} ${at}.${next}`;
}

/** A lead end's heading: its kind, then its title, without saying the kind twice (a "Not
 * followed" lead's title already starts "Not followed: …"). */
export function endHeading(end: { kind: string; title: string }): string {
  return end.title.toLowerCase().startsWith(end.kind.toLowerCase()) ? end.title : `${end.kind}: ${end.title}`;
}

/** Where the traced funds ended up, largest share first. */
export function storyAnswer(t: Trace): StoryAnswer {
  const forward = t.direction === "forward";
  const total = t.seedAmount;
  const labelled = new Set(t.labelsSeen.map((l) => l.address));
  const by = new Map<OutcomeGroup, number[]>();
  t.leads.forEach((l, i) => {
    const g = outcomeGroup(l);
    by.set(g, [...(by.get(g) ?? []), i]);
  });
  const outcomes: Outcome[] = [...by.entries()].map(([group, leads]) => {
    leads.sort((a, b) => (t.leads[b]!.equiv > t.leads[a]!.equiv ? 1 : t.leads[b]!.equiv < t.leads[a]!.equiv ? -1 : a - b));
    const equiv = leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
    const names = [...new Set(leads.map((i) => t.leads[i]!.title))].slice(0, 5);
    const share = formatShare(equiv, total);
    // Services no label names: say so, so that "a service" is never read as "an exchange"
    // (review 3: a victim read "reached other services" as "reached an exchange").
    const unnamed =
      group === "service" && leads.every((i) => unnamedService(t.leads[i]!) && !labelled.has(t.leads[i]!.address ?? ""));
    const text =
      group === "open"
        ? openText(t, leads, share)
        : group === "held"
          ? heldText(t, share)
          : unnamed
            ? unnamedServiceText(share, forward)
            : groupText(group, share, forward);
    const label = unnamed
      ? forward
        ? "Reached services no label names (found by behaviour)"
        : "Came from services no label names (found by behaviour)"
      : groupLabel(group, forward);
    return { group, leads, equiv, names, text, label };
  });
  outcomes.sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
  const inLeads = outcomes.reduce((s, o) => s + o.equiv, 0n);
  const rest = total > inLeads ? total - inLeads : 0n;
  const limited = t.leads.some((l) => l.kind.kind === "unexplored" && (l.kind.stop.reason === "hop_limit" || l.kind.stop.reason === "budget"));
  const said = headlinePoints(t, outcomes);
  return {
    headline: said.full.join(" "),
    short: said.short.join(" "),
    sub: limited
      ? forward
        ? "The trace stopped at its limits, so some of the money may have gone further."
        : "The trace stopped at its limits, so some of the money may have come from further back."
      : null,
    named: said.named,
    outcomes,
    rest,
    total,
  };
}

/** Percent of the traced amount a second point needs before the headline says it: the
 * exchanges, or a labelled stop, where they are not the largest group. Below it they are in
 * the bars and the lists, not in the answer's first lines (review 4: a 2% side branch with a
 * low-confidence label was the headline of a trace whose 79% end stood two lines lower). */
export const SECOND_SHARE = 10n;

/** What the headline says, in order, each point in its full and its short form (ADR-0064).
 *
 * 1. The first point is the largest group of ends, whatever it is: never a smaller one because
 *    it is better news.
 * 2. A labelled stop (`namedEntity`) is said with the first point only when it lies in that
 *    group and is at least half of it; where it is all of a group of services, its sentence
 *    is the group's.
 * 3. One second point follows when exchanges, or a labelled stop, hold at least `SECOND_SHARE`
 *    percent elsewhere: the larger of the two.
 * 4. A backward trace whose largest group is "not traced further back" opens with what the
 *    funds passed through, when the trace found that: it is what the trace does establish. */
function headlinePoints(t: Trace, outcomes: Outcome[]): { full: string[]; short: string[]; named: string | null } {
  const forward = t.direction === "forward";
  const total = t.seedAmount;
  const main = outcomes[0];
  if (!main) return { full: ["The trace found no end for these funds."], short: ["The trace found no end for these funds."], named: null };
  const share = (equiv: bigint) => formatShare(equiv, total);
  const full: string[] = [];
  const short: string[] = [];
  let named: string | null = null;
  const n = namedEntity(t);
  const withMain = n !== null && n.group === main.group && n.equiv * 2n >= main.equiv;
  // "Of that" only after the sentence of the group it lies in.
  const nFull = n ? namedEnd(t, n, withMain && n.group === "open") : null;
  const nShort = n ? namedShort(t, n, withMain && n.group === "open") : null;

  if (!forward && main.group === "open") {
    const through = backwardSummary(t)?.through ?? [];
    if (through.length > 0) {
      const list = through.map((c) => `${c.name}, ${c.share}`).join("; ");
      full.push(`Most of the funds passed through: ${list}.`);
      const top = through[0]!;
      short.push(`Most of the funds passed through ${top.name} (${top.share}).`);
    }
  }
  if (withMain && n!.group === "service" && n!.equiv === main.equiv) {
    // The labelled service is the whole group: its sentence is the group's.
    full.push(nFull!);
    short.push(nShort!);
    named = nFull;
  } else {
    full.push(main.text);
    short.push(outcomeShort(main.group, share(main.equiv), forward, main.text));
    if (withMain) {
      full.push(nFull!);
      short.push(nShort!);
      named = nFull;
    }
  }
  // One second point: the exchanges or a labelled stop elsewhere, the larger, when it is a
  // real share of the traced amount.
  const enough = (equiv: bigint) => total > 0n && equiv * 100n >= total * SECOND_SHARE;
  const exchanges = outcomes.find((o) => o.group === "exchange" && o !== main && enough(o.equiv));
  const other = n !== null && !withMain && enough(n.equiv) ? n : null;
  if (other && (!exchanges || other.equiv > exchanges.equiv)) {
    full.push(nFull!);
    short.push(nShort!);
    named = nFull;
  } else if (exchanges) {
    full.push(exchanges.text);
    short.push(exchanges.text);
  }
  return { full, short, named };
}

/** An outcome's sentence cut to its first point (the reasons open below it). */
function outcomeShort(g: OutcomeGroup, share: string, forward: boolean, text: string): string {
  if (g === "open") return forward ? `${share} was not followed further.` : `${share} was not traced further back.`;
  if (g === "held") return `${share} is still held where it arrived.`;
  return text;
}

/** `namedEnd` in a few words: still "labelled", and for a service found by behaviour still
 * "possibly". A stop the trace did not follow past says so, as its bar and its details do. */
function namedShort(t: Trace, n: Named, within: boolean): string {
  const forward = t.direction === "forward";
  if (n.group === "service")
    return forward
      ? `${n.share} reached a service a label calls “${n.entity}” (possibly, to be confirmed).`
      : `${n.share} came from a service a label calls “${n.entity}” (possibly, to be confirmed).`;
  const of = within ? `Of that, ${n.share} of the traced amount` : n.share;
  return forward
    ? `${of} stopped at an address labelled “${n.entity}”${within ? "" : ", not followed further"}.`
    : `${of} came from an address labelled “${n.entity}”${within ? "" : ", not traced further back"}.`;
}

/** A service end the trace found by its behaviour, with no label naming it. */
function unnamedService(l: MLead): boolean {
  return outcomeGroup(l) === "service" && (l.category === null || l.category === "unknown_service");
}

function unnamedServiceText(share: string, forward: boolean): string {
  return forward
    ? `${share} reached addresses that behave like a service (an exchange or similar); no label names them.`
    : `${share} came from addresses that behave like a service (an exchange or similar); no label names them.`;
}

/** Leads at an address a label names, where the label did not make the end: stopped by a limit
 * before the trace could call it an end, or a service found by its behaviour whose address
 * carries a label the trace did not stop on (a low-confidence one: review 3 saw "Owner unknown"
 * with a Gemini label a few lines below). That entity's share in one sentence, as a label with
 * its confidence. `within`: said right after the sentence of the "not followed" group it is
 * part of. */
function namedEnd(t: Trace, n: Named, within: boolean): string {
  const { entity, category, claim, share } = n;
  const what = category ? `${categoryName(category).toLowerCase()}; ` : "";
  if (n.group === "service") {
    const conf = claim.kind === "fact" ? "" : `${CONFIDENCE_NAMES[claim.confidence].toLowerCase()}-confidence `;
    return t.direction === "forward"
      ? `${share} reached a service the trace found by its behaviour; a ${conf}label calls its address “${entity}” (${what}a label, not a finding): possibly ${entity}, to be confirmed.`
      : `${share} came from a service the trace found by its behaviour; a ${conf}label calls its address “${entity}” (${what}a label, not a finding): possibly ${entity}, to be confirmed.`;
  }
  const of = within ? `Of that, ${share} of the traced amount` : `${share} of the traced amount`;
  return t.direction === "forward"
    ? `${of} stopped at an address labelled “${entity}” (${what}a label, not a finding)${within ? "" : "; the trace did not follow it further"}.`
    : `${of} came from an address labelled “${entity}” (${what}a label, not a finding)${within ? "" : "; the trace did not trace it further back"}.`;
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
}

/** The largest labelled entity `namedEnd` can speak of, or null: at least NAMED_SHARE percent
 * of the traced amount. Whether the headline says it is `headlinePoints`' decision. */
function namedEntity(t: Trace): Named | null {
  const labels = new Map(t.labelsSeen.map((l) => [l.address, l]));
  const by = new Map<string, { open: bigint; service: bigint; category: MLead["category"]; claim: Claim }>();
  for (const l of t.leads) {
    const service = unnamedService(l);
    if ((outcomeGroup(l) !== "open" && !service) || !l.address) continue;
    const label = labels.get(l.address);
    if (!label?.entity) continue;
    const e = by.get(label.entity) ?? { open: 0n, service: 0n, category: label.category ?? null, claim: label.claim };
    if (service) e.service += l.equiv;
    else e.open += l.equiv;
    by.set(label.entity, e);
  }
  const sum = (e: { open: bigint; service: bigint }) => e.open + e.service;
  const best = [...by.entries()].sort((a, b) => (sum(b[1]) > sum(a[1]) ? 1 : sum(b[1]) < sum(a[1]) ? -1 : 0))[0];
  if (!best || t.seedAmount === 0n || sum(best[1]) * 100n < t.seedAmount * NAMED_SHARE) return null;
  const [entity, e] = best;
  // Said of the group that holds more of it, with that group's part only.
  const group = e.service > e.open ? "service" : "open";
  const equiv = group === "service" ? e.service : e.open;
  return { entity, category: e.category, claim: e.claim, group, equiv, share: formatShare(equiv, t.seedAmount) };
}

/** Percent of the traced amount a labelled stop needs before the headline names it. */
export const NAMED_SHARE = 1n;

/** A point of the route in words: its name (a label or a lead's title) and short address. */
export function endName(e: RouteEnd): string {
  const short = e.address ? shortId(e.address, 8, 6) : null;
  if (!e.address) return e.name;
  if (e.name === short || e.name === e.address) return `address ${short}`;
  return `${e.name} (${short})`;
}

function amountText(amount: bigint, asset: MAsset): string {
  return `${formatUnitsShort(amount, asset.decimals)} ${asset.symbol}`;
}

/** A length of time in plain words, from minutes to months. */
export function duration(seconds: number): string {
  if (seconds < 60) return "under a minute";
  if (seconds < 3600) {
    const m = Math.round(seconds / 60);
    return m === 1 ? "1 minute" : `${m} minutes`;
  }
  if (seconds < 86_400) {
    const h = Math.round(seconds / 3600);
    return h === 1 ? "1 hour" : `${h} hours`;
  }
  return days(seconds);
}

function rowBasis(t: Trace, r: RouteRow): StepBasis {
  if (r.role.role === "change") return { kind: "inferred", what: "likely change back to the sender", confidence: r.role.confidence };
  if (r.basis === "allocation") return { kind: "allocation", rule: RULE_NAMES[t.rule].toLowerCase() };
  return { kind: "fact" };
}

/** The weaker of two ways of knowing: an inference over a share over a fact. */
function weaker(a: StepBasis, b: StepBasis): StepBasis {
  const rank = (x: StepBasis) => (x.kind === "fact" ? 0 : x.kind === "allocation" ? 1 : 2);
  return rank(b) > rank(a) ? b : a;
}

/** A point's name for a step's one line: its label, or its short address. */
function lineName(e: RouteEnd): string {
  if (!e.address) return e.name;
  const short = shortId(e.address, 8, 6);
  return e.name === short || e.name === e.address ? short : e.name;
}

function rowLine(r: RouteRow): string {
  switch (r.role.role) {
    case "bridge":
      return `${lineName(r.from)} → a bridge to another chain`;
    case "swap":
      return r.to.kind === "swap" ? `${lineName(r.from)} → a swap` : `A swap → ${lineName(r.to)}`;
    case "change":
      return `${lineName(r.from)} → back to the sender (likely change)`;
    default:
      return r.from.node === r.to.node ? `Stayed at ${lineName(r.to)}` : `${lineName(r.from)} → ${lineName(r.to)}`;
  }
}

function rowText(r: RouteRow): string {
  const amount = amountText(r.amount, r.asset);
  switch (r.role.role) {
    case "bridge":
      return `${amount} was sent into a bridge to another chain.`;
    case "swap":
      return r.to.kind === "swap" ? `${amount} was given in a swap.` : `${amount} came out of a swap.`;
    case "change":
      return `${amount} went back to the sender, likely as change (inferred, ${CONFIDENCE_NAMES[r.role.confidence].toLowerCase()} confidence).`;
    default:
      return r.from.node === r.to.node
        ? `${amount} stayed at ${endName(r.to)}.`
        : `${amount} moved from ${endName(r.from)} to ${endName(r.to)}.`;
  }
}

/** The route to one lead, told step by step; null when the lead is not in the trace. */
export function storyRoute(t: Trace, leadIndex: number): StoryRoute | null {
  const lead = t.leads[leadIndex];
  const table = routeTable(t, leadIndex);
  if (!lead || !table) return null;
  const forward = t.direction === "forward";
  const rows = table.rows;

  // Group transfers that follow each other quickly; a long rest always starts a new step.
  const groups: RouteRow[][] = [];
  for (const r of rows) {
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
      (r.held === null || r.held < QUICK_STEP);
    if (quick) last!.push(r);
    else groups.push([r]);
  }

  const steps: StoryStep[] = groups.map((g) => {
    const first = g[0]!;
    const last = g[g.length - 1]!;
    const basis = g.map((r) => rowBasis(t, r)).reduce(weaker);
    let text: string;
    const line = g.length === 1 ? rowLine(first) : `${lineName(first.from)} → ${lineName(last.to)}, through ${g.length} addresses`;
    if (g.length === 1) text = rowText(first);
    else {
      const span = first.time !== null && last.time !== null ? last.time - first.time : null;
      text = `${amountText(last.amount, last.asset)} moved through ${g.length} addresses${span !== null ? ` in ${duration(span)}` : ""}, from ${endName(first.from)} to ${endName(last.to)}.`;
    }
    const held = first.held;
    const rest =
      held !== null && held >= REST_SAID && !first.from.seed
        ? held >= LONG_GAP
          ? `The funds sat at ${endName(first.from)} for ${days(held)} before moving on.`
          : `After ${duration(held)} at ${endName(first.from)}:`
        : null;
    return { rows: g, line, text, rest, time: first.time, amount: last.amount, asset: last.asset, basis };
  });

  const seedText = amountText(t.seedAmount, t.seedAsset);
  const date = table.startTime !== null ? ` on ${formatUtcDate(table.startTime)}` : "";
  const intro = forward
    ? `The trace starts from ${seedText} paid${date} and follows it forward, ${rows.length === 1 ? "1 transfer" : `${rows.length} transfers`} to this end.`
    : `The trace starts from ${seedText} received${date} and follows where it came from, ${rows.length === 1 ? "1 transfer" : `${rows.length} transfers`} back to this end.`;

  const claim = describeClaim(lead.claim);
  const end: StoryEnd = {
    lead: leadIndex,
    kind: leadKindName(lead.kind, t.chain),
    title: lead.title,
    meaning: leadKindExplanation(lead.kind, lead.category, t.direction, t.chain, lead.title),
    claimKind: claim.kind,
    claimText: claim.headline,
    confidence: lead.confidence,
    amount: lead.amount,
    asset: lead.asset,
    share: formatShare(lead.equiv, t.seedAmount),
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
  if (lead.claim.kind === "fact") known.push(`${end.kind}: ${lead.title}. Read from the blockchain.`);

  const notKnown: string[] = [];
  if (table.allocatedFrom !== null)
    notKnown.push(
      `Whether these are the same coins. After the funds were mixed with others, amounts are the share the ${RULE_NAMES[t.rule].toLowerCase()} rule counts as traced.`,
    );
  if (lead.claim.kind === "attribution")
    notKnown.push(`Who controls the end for certain. “${lead.title}” is a label from the ${lead.claim.source} pack: a lead, not proof.`);
  if (lead.claim.kind === "inference" && lead.kind.kind === "endpoint")
    notKnown.push(`That the end is what it seems. “${lead.title}” is inferred from how the address behaves (${CONFIDENCE_NAMES[lead.confidence].toLowerCase()} confidence).`);
  if (lead.kind.kind === "endpoint" && !SERVICE_ORIGIN.has(lead.kind.kind) && lead.category !== "mixer" && forward)
    notKnown.push("Who the funds belong to after this point. Only the service's own records show that, usually through a legal request.");
  if (lead.kind.kind === "unexplored")
    notKnown.push("Where the funds went after this point. The trace stopped at its limits; trace onward to find out.");
  if (rows.some((r) => r.from.address && r.from.name === shortId(r.from.address, 8, 6)))
    notKnown.push("Who controls the unlabelled addresses on the way.");

  return { lead: leadIndex, intro, steps, end, known, notKnown };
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
 * label the trace did not stop on is still a lead to the owner, never the owner (review 3:
 * "Owner unknown" stood above a Gemini label). */
export function suggestedOwner(labels: LabelView[]): string | null {
  const ls = labels.filter((l) => l.category !== "sanctioned");
  if (ls.length === 0) return null;
  const names = [...new Set(ls.map((l) => l.entity))];
  const each = ls
    .map((l) => `${l.entity} (${l.category_name}, ${CONFIDENCE_NAMES[l.confidence].toLowerCase()} confidence, ${l.pack})`)
    .join("; ");
  return `Owner not established: the trace found this service by its behaviour, but ${ls.length === 1 ? "a label on its address says" : "labels on its address say"} ${each}. Possibly ${names.join(" or ")}: confirm who runs it before sending a request.`;
}
