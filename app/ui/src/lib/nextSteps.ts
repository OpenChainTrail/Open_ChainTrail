// "What you can do now": for each kind of end a trace can reach, a few
// plain sentences for a victim on what to do next, and the details to give. Written from the
// lead's own claim: a label is called a label, a behaviour-found service "likely", and nothing
// here says more than the lead does. The Story view and the lead details both show it.
//
// Also here: the one sentence said when the paid address is a busy collection wallet, whether a
// lead may offer "Look one step past the sweep", what that short trace found, at which ends the
// person is asked for a name (ADR-0129), and, for backward traces, the main sources and the
// addresses the funds passed through.
//
// Past a service (ADR-0077) every payment is the service's own, made from many customers'
// pooled funds: a trace taken on through a service, or one step past a deposit address's sweep,
// never says that these funds reached whoever the service paid, and never asks anyone there to
// hold them.

import type { Chain } from "../api/types";
import { busyStartNote } from "./busyStart";
import { crossFacts } from "./cross";
import { listedStarts } from "./labelNotes";
import { seedTime } from "./late";
import { readsOnFirst } from "./goOn";
import { leadCanBeAsked, storyAnswer } from "./story";
import { goesOn } from "./goesOn";
import { byItsCode } from "./depositCode";
import { isDocumentedCase } from "./documented";
import { type ExplorerLink, explorerLink } from "./explorer";
import { formatInt, formatShare, formatUnits, formatUtc, shortId, whose } from "./format";
import { suggestNameHref } from "./labelBasis";
import { byItsKey, keyTie } from "./keyName";
import { CRIME_CATEGORIES, categoryName, historyLimit } from "./meaning";
import { type MLead, type Trace, assetKey, groupByAsset, isAllocated, isAtStart, ownLabel } from "./model";
import { type RouteRow, duration, paidFrom, serviceTransfers } from "./routeTable";
import { wholeAmount } from "./reportPayment";
import { askedFor, contactTeam } from "./links";
import { nameInTitle, quoted, shortLabel } from "./names";
import { heldAfterSwap, swapAt, swapNotes } from "./swaps";
import { DEFAULT_MAX_HISTORY, trailMark } from "./route";
import { isBatchPayer, isBusyOnly } from "./leadNames";

/** The kinds of end, for the advice. */
export type EndingKind =
  | "exchange_named"
  /** Not labelled itself, but tied to a labelled exchange (or other service that has customers):
   * it pays into it, is swept with it, or is a contract made like its deposit contracts. */
  | "exchange_likely"
  | "service_named"
  /** Funds sent to a contract, which pools them. */
  | "contract"
  | "service_likely"
  | "mixer"
  | "bridge"
  | "flagged"
  | "at_rest"
  | "limit"
  | "stopped"
  /** Several starts (ADR-0095): money counted at another start, followed from there. */
  | "at_start"
  | "origin";

/** The ends that are a service's own address: a records request goes to whoever runs it. */
const SERVICE_ENDS: ReadonlySet<EndingKind> = new Set<EndingKind>(["exchange_named", "exchange_likely", "service_named", "service_likely"]);

/** Whom to ask for records at this end, where the end is a service's own address: the request is
 * then the main button, and tracing on through the service a quiet one (ADR-0089, addendum of
 * 2026-12-21). Null anywhere else, and past a service, whose payments are its own (ADR-0077). */
export function recordsFrom(l: MLead, past: PastService = null): "exchange" | "service" | null {
  const kind = endingKind(l);
  if (past === null && !l.pastChain && l.restLabel?.category === "exchange") return "exchange";
  if (past === "service" || past === "chain" || l.pastChain || !SERVICE_ENDS.has(kind)) return null;
  return kind === "exchange_named" ? "exchange" : "service";
}

/** Whether the Story opens with words to copy and send: to report a busy address paid, or to whoever runs the
 * answer's own end. That is then the page's main button and the report to hand over the second one; not where
 * reading on is the thing to do. */
export function copyFirst(t: Trace, past: PastService = null): boolean {
  if (readsOnFirst(t)) return false;
  if (past === null && t.chain !== "bitcoin" && busyStartNote(t) !== null) return true;
  const i = storyAnswer(t).outcomes[0]?.leads[0];
  const l = i === undefined ? undefined : t.leads[i];
  return l !== undefined && (nameOffer(t, l, past) !== null || recordsFrom(l, past) !== null) && nextSteps(t, l, past).give.length > 0;
}

/** Said on the start page, under the answer and in the reports: who paid a scammer once is asked to pay again. */
export const RECOVERY_SCAM = "Nobody can reverse a payment. Anyone who asks for a fee to recover it is likely a scammer.";

/** Where it is said: to a person following their payment, never in a documented case or past a service. */
export function warnsOfRecovery(t: Trace, past: PastService = null): boolean {
  return t.direction === "forward" && (past === null || past === "chain") && !isDocumentedCase(t.seed);
}

/** Whom to tell where the trace names no exchange (the start page promises the answer says so): a person's own payment
 * only, and never beside an exchange, which is then the one to write to. It names no office: they differ by country. */
export function whoToTell(t: Trace, past: PastService = null): string | null {
  if (!warnsOfRecovery(t, past)) return null;
  const answer = storyAnswer(t);
  if (answer.way?.category === "exchange") return null;
  const exchange = (i: number) => {
    const kind = endingKind(t.leads[i]!);
    return kind === "exchange_named" || kind === "exchange_likely" || (t.leads[i]!.stopLabel ?? t.leads[i]!.restLabel)?.category === "exchange";
  };
  if (answer.outcomes.some((o) => o.leads.some(exchange))) return null;
  return "Who to tell: if this money was stolen, report the theft where thefts are reported in your country, with “Report to hand over”, and keep the number your report is given. Tell the company you sent the payment from too. The request a company answers to is made through that report.";
}

/** What happened, for a letter: a trace cannot know of a theft or a fraud, so the person's own words, or their place. */
function happenedLines(forward: boolean, happened: string): string[] {
  if (!forward) return [];
  return [happened.trim() ? `What happened, in my words: ${happened.trim()}` : "What happened: [say here in a sentence if the money was stolen or you were deceived into sending it, or delete this line]", ""];
}

/** The name a letter about this end calls its company by, or null. */
function companyOf(l: MLead): string | null {
  return l.restLabel ? shortLabel(l.restLabel.entity) : nameInTitle(l.title);
}

/** How a lead's name is known: a label on the address, or inferred from how the money moved. */
const labelled = (l: MLead): boolean => l.claim.kind === "attribution" || !!l.restLabel;

/** Every end of the trace the letter about `l` is for: those at the same company, by the same name the answer
 * calls it by, or without a name those at the same address. By address, the largest first; `l` is one of them. */
export function endsAtSame(t: Trace, l: MLead, past: PastService = null): MLead[][] {
  const name = companyOf(l);
  const same = (x: MLead) => x === l || (!isAtStart(x) && recordsFrom(x, past) !== null && companyOf(x) === name && (name !== null || (x.address !== null && x.address === l.address)));
  const by = new Map<string, MLead[]>();
  for (const [i, x] of t.leads.entries()) if (same(x)) by.set(x.address ?? `lead ${i}`, [...(by.get(x.address ?? `lead ${i}`) ?? []), x]);
  const sum = (ls: MLead[]) => ls.reduce((n, x) => n + x.equiv, 0n);
  return [...by.values()].sort((a, b) => (sum(b) > sum(a) ? 1 : sum(b) < sum(a) ? -1 : 0));
}

/** The end's details for a letter: where the money reached several addresses at one company, the total and then
 * every address, since a company looks each one up and a letter that names one asks about a part of the money. */
function letterDetails(t: Trace, groups: MLead[][], name: string | null): string[] {
  const lines = (d: Detail[]) => d.map((x) => `${x.label}: ${x.value}`);
  if (groups.length === 1) return lines(details(t, groups[0]!, true));
  const all = groups.flat();
  const both = all.some(labelled) && !all.every(labelled);
  const total = groupByAsset(all).map((x) => `${formatUnits(x.amount, x.asset.decimals)} ${x.asset.symbol}`).join(" and ");
  return [
    `In all${name ? ` at ${name}` : ""}: ${total} (${formatShare(all.reduce((n, x) => n + x.equiv, 0n), t.shareBase)} of the amount traced), ${t.direction === "backward" ? "from" : "at"} ${formatInt(groups.length)} ${groups.every((g) => g[0]!.address) ? "addresses" : "places"}. Each one:`,
    ...groups.flatMap((g, i) => ["", `${i + 1} of ${formatInt(groups.length)}${both ? ` (${g.every(labelled) ? "by a label" : "inferred, no label names it"})` : ""}`, ...lines(details(t, g, true))]),
  ];
}

/** A message to whoever runs the address, to paste and send. The copied text was the steps
 * written to the person themselves ("Contact the exchange…"). At a wallet nobody can name there is no one to
 * send a letter to: the same facts are then written for whoever takes the person's report. `last`: lines after
 * the details (what was read of a freeze, `freezeLines`). */
export function requestLetter(t: Trace, l: MLead, asked: "exchange" | "service", first: readonly string[] = [], happened = "", last: readonly string[] = []): string {
  const forward = t.direction === "forward";
  const name = companyOf(l);
  const groups = endsAtSame(t, l);
  const several = groups.length > 1;
  const every = groups.flat();
  // The listing opens the letter, whatever the end's own name (ADR-0165), and says which address where there are several.
  const listed = groups.flatMap((g) => g.filter((x) => x.listed).slice(0, 1));
  const listing =
    listed.length > 0
      ? listed.flatMap((x) => [`Please note first: ${several && x.address ? `the address ${x.address}` : "this address"} is on a sanctions list, as an address of ${x.listed!.person}. A label calls it their deposit address at ${x.listed!.service}.`, ""])
      : listedStarts(t).flatMap((s) => [`Please note first: the address paid, ${s.address}, is on a sanctions list, as an address of ${s.person}. A label calls it their deposit address at ${s.service}.`, ""]);
  const facts = [
    ...happenedLines(forward, happened),
    ...(first.length > 0 ? [...first, ""] : []),
    ...letterDetails(t, groups, name),
    "",
    ...(last.length > 0 ? [...last, ""] : []),
  ];
  const lead = "come from a trace made with OpenChainTrail, a free tool: a lead for you to check, not proof.";
  // A wallet only its activity tells of need not be a service's (ADR-0138): the letter does not call it one.
  if (name === null && isBusyOnly(l))
    return [
      `${forward ? "A payment" : "Funds"} I am reporting:`,
      "",
      ...listing,
      forward
        ? "I followed it on the public blockchain to a busy wallet whose owner I could not find out."
        : "I traced them back on the public blockchain to a busy wallet whose owner I could not find out.",
      `Please find out who runs that address. If it is a company, its records say whose account ${forward ? "was credited: please ask it to keep those records and to hold the funds if it can" : "sent the funds: please ask it to keep those records"}.`,
      "",
      ...facts,
      `The address and the way there ${lead}`,
    ].join("\n");
  const to = name === null ? [] : askedFor(t, l, name);
  const known = several
    ? `${groups.every((g) => g[0]!.address) ? `${formatInt(groups.length)} ` : ""}addresses ${every.every(labelled) ? `labelled ${name}` : every.some(labelled) ? `labelled or detected as ${name}` : `that are likely ${whose(name!)}`}`
    : name === null
      ? `an address that behaves like a ${asked}'s`
      : labelled(l)
        ? `an address labelled ${name}`
        : `an address that is likely ${whose(name)}`;
  const [these, them, run] = several ? ["these addresses", "they are", "runs these addresses"] : ["this address", "it is", "runs this address"];
  return [
    `${to.length === 0 ? `To the ${asked} that ${run}` : to.length === 1 ? `To ${to[0]!}` : `To ${to[0]!} (send the same letter to ${to.slice(1).join(" and ")})`}:`,
    "",
    ...listing,
    forward
      ? `I am reporting a payment. I followed it on the public blockchain to ${known}.`
      : `I am asking about funds that I traced back on the public blockchain to ${known}.`,
    `Please check whether ${these} ${several ? "are" : "is"} yours. If ${them}, please keep the records of the ${several ? "accounts" : "account"} ${forward ? "it was credited to, hold the funds if you can" : "that sent the funds"}, and tell me how to make an official request for them.`,
    "",
    ...facts,
    `${several ? "The names of the addresses" : "The name of the address"} and the way there ${lead}`,
  ].join("\n");
}

export interface Detail {
  label: string;
  value: string;
}

export interface NextSteps {
  kind: EndingKind;
  /** What to do, in order; one sentence each. */
  steps: string[];
  /** Said once, before the steps, when the paid address is a busy collection wallet. */
  busyNote: string | null;
  /** What to give the exchange, the service or whoever takes the report. */
  give: Detail[];
  /** Offer "Look one step past the sweep" (a behaviour-found service, forward). */
  lookPast: boolean;
  /** Where the built-in labels run out (ADR-0086): ways the person can find the name themselves. */
  lookups: Lookup[];
  /** The public form to suggest this end's name with (ADR-0129), or null where none is asked for. */
  suggest: string | null;
}

/** A way to name an end no label names (ADR-0086): a free explorer's page for the address, opened
 * by the person (the app never reads it), or a label from the person's own withdrawal. */
export type Lookup =
  | { kind: "explorer"; link: ExplorerLink; text: string }
  | { kind: "withdrawal"; chain: Chain; text: string };

/** Whether an end is one the built-in labels could not name: a behaviour-found service or exchange,
 * or a busy wallet the trace did not go through. */
function unnamedService(kind: EndingKind, l: MLead): boolean {
  if (kind === "service_likely" || kind === "exchange_likely") return true;
  return kind === "stopped" && l.claim.kind !== "attribution" && l.kind.kind === "unexplored" && historyLimit(l.kind.stop) !== null;
}

/** The ways to look further at an unnamed service end (ADR-0086). The explorer's tag is its own and
 * the withdrawal label is the person's statement: each line says so. Never past a service. */
export function lookups(t: Trace, l: MLead, kind: EndingKind): Lookup[] {
  // A label on the address itself says the same name: there is nothing left to look up.
  if (!unnamedService(kind, l) || !l.address || ownLabel(t, l)?.same) return [];
  const out: Lookup[] = [];
  const link = explorerLink(t.chain, l.address);
  if (link)
    out.push({
      kind: "explorer",
      link,
      text: `${link.name} may show a name tag for this address that OpenChainTrail's labels do not have. A tag there is ${link.name}'s own, a lead and not proof: contact that company with this address and the transaction, and put both in your report. Opening the link tells ${link.name} this address.`,
    });
  if (t.direction === "forward") {
    const who = kind === "exchange_likely" ? nameInTitle(l.title) : null;
    out.push({
      kind: "withdrawal",
      chain: t.chain,
      text: `${who ? `Have an account at ${who}?` : "Have an account at the exchange you think this is?"} A withdrawal you once made from it shows one of its wallets. Label that wallet from your own withdrawal, then trace again: where the funds reach it, the trace names the exchange, as your statement.`,
    });
  }
  return out;
}

/** The offer under the Story's answer where the answer's own end is one no label names (ADR-0086,
 * as amended 2026-12-20 and 2026-12-23): what every person can do first (copy what to report), then the
 * explorer's page, then the way to the withdrawal form for the few it fits, with why it helps on click. The same condition as the line under "What you can do now", so it is never shown where a
 * label names the end, backward, or past a service. */
export type NameOffer = {
  chain: Chain;
  line: string;
  /** The exchange inferred for it, where one is. */
  who: string | null;
  /** The free explorer whose page may show a name tag, and what to do with a name found there. */
  explorer: { link: ExplorerLink; then: string } | null;
  more: string;
  /** The public form to suggest the name with, where one is asked for (`suggestName`). */
  suggest: string | null;
};

/** Where to write: the program keeps no contact of its own, since one that is out of date sends a person astray. */
const CONTACT_HINT = " (exchanges list a contact for this on their website)";

export function nameOffer(t: Trace, l: MLead | undefined, past: PastService = null): NameOffer | null {
  if (!l || past !== null) return null;
  const { lookups: found, suggest } = nextSteps(t, l, past);
  const w = found.find((k) => k.kind === "withdrawal");
  if (!w || w.kind !== "withdrawal") return null;
  const x = found.find((k) => k.kind === "explorer");
  const who = endingKind(l) === "exchange_likely" ? nameInTitle(l.title) : null;
  // A label the trace did not stop on (a court's, a low one) is on the address all the same: said here,
  // since "no label" beside a labelled address reads as a contradiction.
  const other = t.labelsSeen.find((s) => s.address === l.address && s.entity);
  // The name its key gives it is no label: told by `who`, or as what it is.
  const said = other && byItsKey(other.claim) ? (who ? "" : ` Its key points to ${quoted(shortLabel(other.entity))} (${categoryName(other.category).toLowerCase()}; inferred, ${other.claim.kind === "inference" ? other.claim.confidence : "low"} confidence).`) : other ? ` The address carries another label: ${quoted(shortLabel(other.entity))} (${categoryName(other.category).toLowerCase()}; a label, not proof).` : "";
  return {
    chain: w.chain,
    line: `${who ? (byItsCode(l.claim) || byItsKey(l.claim) ? `No label names this address: ${who} is inferred from ${tieOf(l, "")}.` : `${other ? `No label here names ${who}` : "No label is on this address itself"}: a label names another address ${who}, and how the money moved ties this one to it (inferred).`) : other ? "No label says which service this is." : "No label names this end."}${said}`,
    who,
    explorer:
      x?.kind === "explorer"
        ? {
            link: x.link,
            then: `If ${x.link.name} shows a name there, contact that company with this address and the transaction, and put both in your report. A tag there is ${x.link.name}'s own: a lead, not proof. Opening it tells ${x.link.name} this address.`,
          }
        : null,
    more: w.text,
    suggest,
  };
}

/** What ties an unlabelled address to the service it is named after; `moved`: said where that is
 * its payments. */
function tieOf(l: MLead, moved: string): string {
  return byItsCode(l.claim) ? "its contract code" : byItsKey(l.claim) ? keyTie(l.claim) : moved;
}

/** The rules that find a service by how the address itself behaves (TRACING.md §3.3a and §4). */
const SERVICE_FOUND: ReadonlySet<string> = new Set(["service.busy_address", "service.busy_wallet", "service.deposit_address", "account.deposit_address", "service.tx_shape"]);
/** Of those, the ones whose address collects from many people. */
const BUSY = new Set(["service.busy_address", "service.busy_wallet"]);

/** Whether a service is likely at this very address, by the trace's own verdict. */
function serviceLikely(t: Trace, l: MLead): boolean {
  if (endingKind(l) === "service_likely") {
    if (l.claim.kind !== "inference" || !SERVICE_FOUND.has(l.claim.heuristic) || l.claim.confidence === "low") return false;
    // A history limit set below the usual one calls a quiet wallet busy.
    const lowered = t.source.kind === "account" && t.source.view.report.config.max_history < DEFAULT_MAX_HISTORY;
    return !(lowered && l.claim.heuristic === "service.busy_wallet");
  }
  // The address paid, too busy to read: the trace calls it no service, since a busy wallet may also be
  // where whoever was paid collects (ADR-0066). Only at a large service's activity is that reading left out.
  if (t.source.kind !== "account" || l.kind.kind !== "unexplored" || historyLimit(l.kind.stop) === null) return false;
  const start = t.source.view.busy_start;
  return start?.address === l.address && start.claim.kind === "inference" && start.claim.confidence === "high";
}

/** The public form on GitHub to suggest whose address an end is (ADR-0129), or null where no name is
 * asked for. It is asked for only where the trace found that a service is likely at the end's own address,
 * and nothing names it.
 *
 * Never anywhere else, since the wallet may be a private person's, and private people are never named: not
 * where money rests, where the trace reached its limit, at a quiet wallet, or past a service, whose payments go
 * to its customers. Nor where a name of any confidence is known (a label, a service inferred from the sweep, a
 * swap network's own record), nor in a documented case, which everybody opens. */
export function suggestName(t: Trace, l: MLead, past: PastService = null): string | null {
  if (past !== null || !l.address || isDocumentedCase(t.seed) || !serviceLikely(t, l)) return null;
  const labelled = [...t.labelsSeen, ...t.startLabels].some((x) => x.address === l.address);
  const inferred = l.category !== null && l.category !== "unknown_service";
  const swapped = t.source.view.swaps?.some((s) => s.leads.includes(t.leads.indexOf(l)));
  return labelled || inferred || swapped ? null : suggestNameHref(t.chain, l.address);
}

/** Where a trace is past a service (ADR-0077): "sweep", one step past a deposit address's
 * sweep ("Look one step past the sweep"); "service", taken on through a service ("Trace onward
 * through this service", or onward from such a trace); "chain", taken on from an end reached through
 * what is possibly a service's payout chain (ADR-0098). Null: none. */
export type PastService = "sweep" | "service" | "chain" | null;

/** The route's flags for it: a look past a sweep wins (it is also through the service). */
export function pastServiceOf(p: { look?: boolean; through?: boolean; chained?: boolean } | null | undefined): PastService {
  return p?.look ? "sweep" : p?.through ? "service" : p?.chained ? "chain" : null;
}

/** The same from the trail a trace carries, which a saved one keeps without its link. */
export function pastByTrail(t: Trace): PastService {
  return trailMark(t.config.continuedFrom);
}

/** The rules that find a deposit address the service sweeps (ADR-0077: the only places a look
 * one step past the sweep can name anyone). A busy wallet is not one of them: its next payment is
 * the service's own, made from pooled funds, never a sweep of this deposit. */
const SWEPT = new Set(["service.deposit_address", "account.deposit_address"]);

/** Whether the trace stopped at a sweep of deposits: a deposit address, or a consolidation of
 * many addresses (never a batch payout, which pays the service's customers). */
export function stoppedAtSweep(l: MLead): boolean {
  if (l.claim.kind !== "inference") return false;
  if (SWEPT.has(l.claim.heuristic)) return true;
  return l.claim.heuristic === "service.tx_shape" && l.claim.evidence.some((e) => e.startsWith("consolidation of"));
}

function heuristic(l: MLead): string | null {
  return l.claim.kind === "inference" ? l.claim.heuristic : null;
}

/** Which kind of end a lead is, for the advice. */
export function endingKind(l: MLead): EndingKind {
  switch (l.kind.kind) {
    case "at_rest":
      return "at_rest";
    case "mined":
    case "burned":
      return "origin";
    case "unexplored":
      if (l.kind.stop.reason === "at_start") return "at_start";
      return l.kind.stop.reason === "hop_limit" || l.kind.stop.reason === "budget" ? "limit" : "stopped";
    case "endpoint":
      if (l.category === "mixer") return "mixer";
      if (l.category === "bridge" || (l.bridgeExits?.length ?? 0) > 0) return "bridge";
      if (l.category === "sanctioned" || (l.category && CRIME_CATEGORIES.has(l.category))) return "flagged";
      if (l.claim.kind === "attribution") return l.category === "exchange" ? "exchange_named" : "service_named";
      if (heuristic(l) === "account.contract") return "contract";
      // "Likely Zero Hash (wallet service): deposit address" has its name as an exchange's has.
      return l.category && l.category !== "unknown_service" ? "exchange_likely" : "service_likely";
  }
}

/** The sentence for a busy collection wallet, or null. */
export function busyWalletNote(l: MLead, forward = true): string | null {
  const h = heuristic(l);
  if (l.kind.kind !== "endpoint" || !h || !BUSY.has(h)) return null;
  return forward
    ? "The address paid is a busy wallet. If a service runs it, such as an exchange, only the service's own records say which customer these funds belong to."
    : "The address the funds came from is a busy wallet. If a service runs it, such as an exchange, only the service's own records say whose account sent them.";
}

/** The step that says so; left out once the look has been made (`components/NextSteps.tsx`). */
export const LOOK_STEP = "You can also look one step past the sweep: a short new trace of where this deposit address was swept, which may reach an address labelled as an exchange.";

/** Whether a lead offers "Look one step past the sweep": a forward trace stopped at an unnamed
 * deposit address or at a sweep of deposits (ADR-0077). Never at a busy wallet: the next payment
 * of a hot wallet is the service's own, so following it would name whoever the service paid
 * (a swap service's later payment to Bittrex was once reported as these funds
 * reaching Bittrex, with a request to hold them). */
export function offersLookPast(t: Trace, l: MLead): boolean {
  // Unnamed only: a lead already tied to a labelled exchange has its name.
  const unnamed = l.category === null || l.category === "unknown_service";
  return t.direction === "forward" && l.kind.kind === "endpoint" && unnamed && stoppedAtSweep(l);
}

/** The address the trace starts at (the seed's recipient), where the graph says. */
export function startAddress(t: Trace): string | null {
  return t.graph.nodes.find((n) => n.seed && n.address)?.address ?? null;
}

/** How long after the payment into the deposit address its sweep was made (the first step of a
 * look past the sweep), in seconds; null where a time is not known. */
export function sweepGap(t: Trace): number | null {
  const start = seedTime(t);
  const firsts = t.flows.filter((f) => f.hop === 1 && f.time !== null).map((f) => f.time!);
  if (start === null || firsts.length === 0) return null;
  return Math.max(0, Math.min(...firsts) - start);
}

/** "3 hours after it arrived", or nothing where a time is not known. */
function gapWords(t: Trace): string {
  const g = sweepGap(t);
  return g === null ? "" : ` ${duration(g)} after it arrived`;
}

/** The first steps at an end past a service (ADR-0077), or null where the usual ones stand. */
function pastServiceSteps(t: Trace, l: MLead, kind: EndingKind, past: PastService, reportIt: string): string[] | null {
  if (!past || t.direction !== "forward") return null;
  if (kind === "limit" || kind === "stopped" || kind === "origin" || kind === "at_start") return null;
  const name = l.title;
  const labelled = l.claim.kind === "attribution";
  if (past === "chain")
    return [
      "This end was reached through a run of payments that is possibly a service paying its customers. If it is, the payment here went to somebody else: ask first about the address the run started from.",
      reportIt,
      ...(labelled ? [`“${name}” is a label: a lead, not proof.`] : []),
    ];
  // One step past a sweep: the wallet the deposit address was swept into is the service's own,
  // so its label likely names the service that runs the deposit address.
  // Only where it took nearly all of it (`lookPastResult`): one of several places paid is no holder.
  const holder = past === "sweep" && l.claim.kind === "attribution" ? lookPastResult(t).reached && lookPastResult(t).leads.includes(t.leads.indexOf(l)) : true;
  if (past === "sweep" && holder && l.hops <= 1 && (kind === "exchange_named" || kind === "exchange_likely")) {
    const who = kind === "exchange_likely" ? (nameInTitle(name) ?? "the exchange") : (nameInTitle(name) ?? name);
    const deposit = startAddress(t);
    return [
      `The deposit address${deposit ? ` ${deposit}` : ""} was swept${gapWords(t)} into this address, ${labelled ? "labelled" : "found to be"} ${who}: ${who} likely runs that deposit address. ${contactTeam(askedFor(t, l, who))} and ask whose account the payment into it was credited to.`,
      reportIt + " The exchange knows who holds the account and usually says so only on an official request.",
      `${labelled ? "The name is a label" : "The name is inferred"} and the deposit address is ${whose(who)} only by its sweep: a lead, not proof.`,
    ];
  }
  const what =
    kind === "at_rest"
      ? "it shows money the service sent here, not that these funds are at this address"
      : `it shows where the service sent money, not that these funds went to ${kind === "service_likely" || kind === "contract" ? "this address" : name}`;
  return [
    `This trace went on past a service, which pools many customers' funds: the payment here was the service's own, made from that pool, so ${what}.`,
    "Ask the service first: its own records show what happened to the deposit. " + reportIt,
    ...(labelled ? [`“${name}” is a label: a lead, not proof.`] : []),
  ];
}

/** The amount in full, as an explorer shows it: whoever gets the text searches for it. */
function amountText(l: Pick<MLead, "amount" | "asset">, allocated: boolean): string {
  const amount = `${formatUnits(l.amount, l.asset.decimals)} ${l.asset.symbol}`;
  return allocated ? `${amount} (a share counted by the allocation rule, not an exact on-chain amount)` : amount;
}

/** The transfers' own amounts as an explorer shows them, where only a part of one is traced: a
 * service finds a deposit by this amount, never by a share. */
function wholeDetail(t: Trace, rows: RouteRow[]): Detail | null {
  const first = rows.find((r) => wholeAmount(t, r.amount, r.whole, r.asset) !== null);
  if (!first) return null;
  const text = wholeAmount(t, first.amount, first.whole, first.asset)!;
  const label = t.chain === "bitcoin" ? "Whole output on chain, from all senders together" : "Whole transfer on chain";
  return rows.length === 1
    ? { label, value: text }
    : { label, value: `${text} in transaction ${first.txid}; the report gives each one's` };
}

/** `ls`: the lead, or several at one address. `all`: every transaction, for a text that is sent (the page
 * beside the short form shows the route). */
function details(t: Trace, ls: readonly MLead[], all = false): Detail[] {
  const l = ls[0]!;
  const at = ls.map((x) => t.leads.indexOf(x)).filter((i) => i >= 0);
  const out: Detail[] = [];
  const some = (ids: string[]) => (!all && ids.length > 3 ? `${ids.slice(0, 3).join(", ")} and ${ids.length - 3} more (in the route)` : ids.join(", "));
  const once = (rows: RouteRow[]) => [...new Map(rows.map((r) => [r.edge, r])).values()];
  if (l.address) out.push({ label: "Address", value: l.address });
  else if (all) out.push({ label: "Address", value: "not recorded in this trace; the transaction shows it" });
  // The transfers the service itself recorded: into its address going forward, out of it going
  // backward. The lead's own id is a fallback only (on Bitcoin it names the coin, which going
  // backward is when the service's wallet was funded, not when it paid out).
  const rows = once(at.flatMap((i) => serviceTransfers(t, i)));
  const backward = t.direction === "backward";
  if (rows.length > 0) {
    const ids = [...new Set(rows.map((r) => r.txid))];
    out.push({
      label: backward ? (ids.length > 1 ? "Transactions out of this address" : "Transaction out of this address") : ids.length > 1 ? "Transactions into this address" : "Transaction into this address",
      value: some(ids),
    });
    const times = rows.flatMap((r) => (r.time !== null ? [r.time] : []));
    if (times.length > 0) {
      const lo = Math.min(...times);
      const hi = Math.max(...times);
      out.push({ label: "Time", value: lo === hi ? formatUtc(lo) : `${formatUtc(lo)} to ${formatUtc(hi)}` });
    }
  } else {
    if (l.txid) out.push({ label: "Transaction", value: l.txid });
    if (l.first_time !== null) out.push({ label: "Time", value: formatUtc(l.first_time) });
  }
  out.push({ label: "Amount", value: groupByAsset([...ls]).map((x) => amountText(x, ls.some((y) => assetKey(y.asset) === assetKey(x.asset) && isAllocated(t, y)))).join(" and ") });
  const whole = wholeDetail(t, rows);
  if (whole) out.push(whole);
  // A service finds the account by the address its customer paid. Where the end is a wallet
  // the service gathers deposits into, that address is the one before it on the route.
  const from = new Map<string, RouteRow[]>();
  if (SERVICE_ENDS.has(endingKind(l)))
    for (const i of at) {
      const p = paidFrom(t, i);
      if (p) from.set(p.address, once([...(from.get(p.address) ?? []), ...p.into]));
    }
  for (const [address, into] of from) {
    const ids = [...new Set(into.map((r) => r.txid))];
    out.push({ label: "Paid from (the deposit address, if the service gathered it into this wallet)", value: address });
    out.push({ label: ids.length > 1 ? "Transactions into that address" : "Transaction into that address", value: some(ids) });
    // One line per coin or token: a sum across them is no amount at all.
    for (const s of groupByAsset(into)) {
      const exact = into.every((r) => assetKey(r.asset) !== assetKey(s.asset) || r.basis !== "allocation");
      out.push({ label: "Amount into that address", value: `${formatUnits(s.amount, s.asset.decimals)} ${s.asset.symbol}${exact ? " (on-chain)" : " (a share counted by the allocation rule)"}` });
    }
  }
  return out;
}

/** What a victim can do at this end, in plain words. `past`: the trace is past a service
 * (ADR-0077), so its ends are the service's own payments, never these funds' deposits. */
export function nextSteps(t: Trace, l: MLead, past: PastService = null): NextSteps {
  const kind = endingKind(l);
  const forward = t.direction === "forward";
  const name = l.title;
  // Its name alone, as anyone writes it to them: never "Contact Example (exchange)'s compliance team".
  const called = nameInTitle(name) ?? name;
  const asked = askedFor(t, l, called);
  const steps: string[] = [];
  // Not every trace is about a theft (a sanction, a ransom, a seizure): said for the reader whose it is.
  const reportIt = "If these funds were stolen or taken in a scam, report the theft and include a report of this trace (“Report to hand over (PDF)” on this page) with the details below.";
  const beyond = pastServiceSteps(t, l, kind, past ?? (l.pastChain ? "chain" : null), reportIt);
  if (beyond) {
    const give = details(t, [l]);
    return { kind, steps: beyond, busyNote: null, give, lookPast: false, lookups: [], suggest: null };
  }
  switch (kind) {
    case "exchange_named":
      if (forward) {
        steps.push(
          `${contactTeam(asked)}${CONTACT_HINT} and ask them to look at this deposit and, if they can, hold the funds.`,
          reportIt + " The exchange knows who holds the account and usually says so only on an official request.",
          `The name is a label (${l.claim.kind === "attribution" ? l.claim.source : "a label pack"}), a lead and not proof: the exchange can confirm whether the address is theirs.`,
        );
      } else {
        steps.push(
          `The funds came from an address labelled ${called}. The exchange's records can show whose account sent them; it usually gives them only on an official request, which this report can support.`,
          "The name is a label, a lead and not proof.",
        );
      }
      break;
    case "exchange_likely": {
      const who = nameInTitle(name) ?? (l.category === "exchange" ? "the exchange" : "the service");
      const conf = l.claim.kind === "inference" ? ` (inferred, ${l.claim.confidence} confidence)` : "";
      const tie = tieOf(l, "how it moved the funds");
      const own = ownLabel(t, l);
      const first = own?.same
        ? `A label names this address ${who} itself, and ${tie} says the same${conf}`
        : own
          ? `This address has another label, ${quoted(shortLabel(own.entity))}, but ${tie} ties it to an address labelled ${who}${conf}`
          : `The address is not labelled itself, but ${tie} ties it to an address labelled ${who}${conf}`;
      const itIs = byItsKey(l.claim) ? `likely one of ${whose(who)} addresses` : `likely ${whose(who)} deposit address`;
      steps.push(
        forward
          ? `${first}: it is ${itIs}. ${contactTeam(askedFor(t, l, who))}${l.category === "exchange" ? CONTACT_HINT : ""} and ask them to look at this deposit${l.category === "exchange" ? " and, if they can, hold the funds" : ""}.`
          : `The funds likely came from ${who}${conf}: the address is tied to one labelled ${who} by ${tieOf(l, "how it moved funds")}. Its records may show who sent them.`,
        reportIt,
        `This is a lead, not proof: ${l.category === "exchange" ? "the exchange" : who} can confirm whether the address is theirs.`,
      );
      break;
    }
    case "contract":
      steps.push(
        "The funds were sent to a contract, which pools what it receives: the trail cannot be followed reliably past it.",
        reportIt + " Give the contract's address too.",
      );
      break;
    case "service_named":
      steps.push(
        forward
          ? `${contactTeam(asked, "support or compliance team")} and ask them to look at this transfer.`
          : `The funds came from an address labelled ${called}; its records may show who sent them.`,
        reportIt,
        "The name is a label, a lead and not proof.",
      );
      break;
    case "service_likely": {
      const what = isBatchPayer(l)
        ? "a wallet that pays many people in batches, and nothing shows whose it is. A company may run it, such as an exchange, and so may one person."
        : isBusyOnly(l)
        ? "a busy wallet, and nothing shows whose it is. A service may run it, such as an exchange."
        : "what looks like a service (an exchange or similar), but no label names it.";
      steps.push(
        forward
          ? `The funds reached ${what}`
          : `The funds came from ${what}`,
        reportIt,
        isBatchPayer(l)
          ? "It may still be possible to find out whose it is: commercial analytics firms hold names that free sources do not. If a company runs it, its own records say whose account was credited."
          : "It may still be possible to find out which service this is: commercial analytics firms hold names that free sources do not, and the service's own records say whose account was credited.",
      );
      if (!past && offersLookPast(t, l))
        steps.push(LOOK_STEP);
      break;
    }
    case "mixer":
      steps.push(
        forward
          ? "The funds went into a mixer, which pools many people's funds: the trail cannot be followed reliably past it."
          : "The funds came out of a mixer: where they were before cannot be traced reliably.",
        reportIt + " Specialists sometimes follow mixers by other means.",
      );
      break;
    case "bridge": {
      const arrived = (l.bridgeExits ?? []).find((e) => crossFacts(e).status === "arrived");
      const [way] = goesOn(t, l);
      steps.push(
        way && !arrived
          ? `The funds were swapped for another coin and paid out on another chain: the trail goes on there. Press “${way.label}” to follow it.`
          : arrived
          ? `The funds crossed to another chain through a bridge: the trail goes on there. ${way ? `Press “${way.label}” to follow it.` : "Open the address they arrived at to follow it."}`
          : forward
            ? "The funds went into a bridge to another chain. Where they arrived is not read here, so the trail stops for this trace."
            : "The funds came through a bridge from another chain; the trail stops here for this trace.",
        ...(l.bridgeExits ?? []).flatMap((e) =>
          e.outcome.status === "recorded" && e.outcome.passed_on && BigInt(e.outcome.deposit.amount) < e.transferAmount
            ? ["Only a part of the payment was passed on into the bridge. The rest went elsewhere in the same transaction, a service's fee for example, and is not followed."]
            : [],
        ),
        reportIt + " Give the bridge's name too.",
      );
      if (l.claim.kind === "attribution") steps.push(`“${name}” is a label (${l.claim.source}): a lead, not proof.`);
      if (heuristic(l) === "service.swap_vault" && l.claim.kind === "inference")
        steps.push(`That it is a vault is inferred from the notes in its own payments (${l.claim.confidence} confidence): a lead, not proof. Search the payment's transaction id in the network's own explorer: it shows what was paid out, and to whom.`);
      if (l.claim.kind === "inference" && byItsCode(l.claim)) steps.push(`The name is inferred from its contract code (${l.claim.confidence} confidence): a lead, not proof.`);
      break;
    }
    case "flagged":
      steps.push(
        forward
          ? `The funds reached an address that a named source lists (${l.category ? categoryName(l.category).toLowerCase() : "flagged"}): ${name}.`
          : `The funds came from an address that a named source lists (${l.category ? categoryName(l.category).toLowerCase() : "flagged"}): ${name}.`,
        reportIt + " Say which list or source names it (shown with the label).",
        "A listing is a lead, not proof of who controls the address.",
      );
      break;
    case "at_rest": {
      const at = t.leads.indexOf(l);
      const swap = heldAfterSwap(t, [at]) ? swapAt(swapNotes(t), at) : null;
      if (swap) {
        const on = swap.outs.find((o) => o.next !== null)?.next;
        steps.push(
          `The coin still lies at this address, but it belongs to ${swap.found.service} now: the money went on through a swap, so freezing the coin here would not stop it.${on ? ` Follow the payment out with “${on.label}”.` : ""}`,
          `Contact the support or compliance team of ${swap.found.service} and ask them to look at this payment: they can say what was paid out for it, and to whom.`,
          reportIt,
        );
        break;
      }
      if (l.restLabel && leadCanBeAsked(t, at)) {
        const who = nameInTitle(l.restLabel.entity) ?? l.restLabel.entity;
        const exchange = l.restLabel.category === "exchange";
        steps.push(
          `The funds are still at this address, which a label gives to ${who}. ${contactTeam([who])}${exchange ? CONTACT_HINT : ""} and ask them to look at this ${forward ? "deposit" : "payment"} and, if they can, hold the funds. Act quickly: they can move at any time.`,
          reportIt + ` Only ${whose(who)} own records say whose account was credited.`,
          `The name is a label (${l.restLabel.claim.kind === "attribution" ? l.restLabel.claim.source : "a label pack"}), a lead and not proof: ${who} can confirm whether the address is theirs.`,
        );
        break;
      }
      steps.push(
        "The funds are still at this address, so a freeze may still be possible. Act quickly: they can move at any time.",
        l.asset.contract
          ? "If the address belongs to a service, or the token's issuer can freeze tokens, use “For a freeze request” in the details to copy what to send them."
          : "If the address belongs to a service, use “For a freeze request” in the details to copy what to send them.",
        reportIt,
      );
      break;
    }
    case "limit":
      // A stop at a labelled address: what the label says first, as a label (one name for one end).
      if (l.stopLabel)
        steps.push(
          `${forward ? "The funds reached" : "The funds came from"} an address labelled ${quoted(l.stopLabel.entity)} (${categoryName(l.stopLabel.category).toLowerCase()}): a label, a lead and not proof of who controls it. Its source and caution are in the details.`,
        );
      steps.push(
        forward
          ? "The trace stopped at its limit here, not at the end of the trail: continue from there with “Trace onward from here”."
          : "The trace stopped at its limit here, not at the start of the trail: trace further back from there.",
      );
      break;
    case "stopped":
      if (l.kind.kind === "unexplored" && historyLimit(l.kind.stop))
        steps.push(
          "This address is as busy as a service's wallet: if money was stolen, include this address and the payment into it when you report it. If it is a service's, only its own records say whose account was credited.",
        );
      else steps.push("The trail could not be followed past here. Include this point when you hand over the report: others may have more sources.");
      break;
    case "at_start":
      steps.push(
        forward
          ? "Nothing to do at this point: this money went into a payment that is itself another start of the trace, and is followed from there."
          : "Nothing to do at this point: this money came out of a payment that is itself another start of the trace, and is traced back from there.",
        "Where it ended is among the trace's other ends, counted once.",
      );
      break;
    case "origin":
      steps.push(
        l.kind.kind === "burned"
          ? "These funds were destroyed (burned): there is nothing further to follow."
          : "These funds were newly created here (mined or issued): the trail starts at this point.",
      );
      break;
  }
  const look = !past && offersLookPast(t, l);
  return {
    kind,
    steps,
    busyNote: busyWalletNote(l, forward),
    give: kind === "origin" || kind === "limit" || kind === "at_start" ? [] : details(t, [l]),
    lookPast: look,
    lookups: past ? [] : lookups(t, l, kind),
    suggest: suggestName(t, l, past),
  };
}

/** What "Look one step past the sweep" found: whether the wallet the deposit address was swept
 * into is labelled as an exchange (ADR-0077). A lead, never a fact. */
export interface LookPastResult {
  reached: boolean;
  /** No step was taken: the wallet has more movements than a short look reads. */
  tooBusy?: boolean;
  /** It was paid on to several places, none taking nearly all: who was paid, no holder named. */
  split?: boolean;
  text: string;
  /** The exchanges the sweep went into, largest first (indexes into `Trace.leads`). */
  leads: number[];
}

/** The share of the short trace one labelled exchange must take, one step on, to be named as
 * the likely holder of the deposit address (ADR-0077 addendum). */
export const SWEEP_HOLDER_PERCENT = 90n;

const byEquiv = (t: Trace) => (a: number, b: number) => {
  const x = t.leads[a]!.equiv;
  const y = t.leads[b]!.equiv;
  return y > x ? 1 : y < x ? -1 : 0;
};

export function lookPastResult(t: Trace): LookPastResult {
  const exchange = (l: MLead) => l.kind.kind === "endpoint" && l.category === "exchange" && l.claim.kind === "attribution";
  const indexes = t.leads.map((_, i) => i);
  // Only the sweep's own recipient (one step) can name the service; past it, a payment is the
  // service's own (a look made before ADR-0077 went two steps).
  const leads = indexes.filter((i) => exchange(t.leads[i]!) && t.leads[i]!.hops <= 1).sort(byEquiv(t));
  const later = indexes.filter((i) => exchange(t.leads[i]!) && t.leads[i]!.hops > 1).sort(byEquiv(t));
  const deposit = startAddress(t);
  const from = deposit ? `The payment into the deposit address ${shortId(deposit, 8, 6)}` : "The payment into the deposit address";
  const laterNames = [...new Set(later.map((i) => t.leads[i]!.title))];
  const past =
    laterNames.length > 0
      ? ` Past that wallet the service's own payments reached ${laterNames.length === 1 ? "an address" : "addresses"} labelled ${laterNames.join(", ")}: made from pooled funds, they do not show where these funds went.`
      : "";
  if (leads.length === 0) {
    // The short trace took no step: its start has more movements than it reads.
    const busy = t.leads.some((l) => l.kind.kind === "unexplored" && historyLimit(l.kind.stop) !== null);
    if (busy)
      return {
        reached: false,
        tooBusy: true,
        leads,
        text: "This wallet is too busy for a short look past it: it has more movements than the trace reads, so no step was taken and trying again gives the same result. The service stays unnamed here; the service's own records may still identify it.",
      };
    const into = [...new Set(t.flows.filter((f) => f.hop === 1 && f.to).map((f) => f.to!))];
    const where = into.length === 1 ? ` into ${shortId(into[0]!, 8, 6)}, which no label names` : into.length > 1 ? " into addresses no label names" : "";
    return {
      reached: false,
      leads,
      text: `${from} was swept${gapWords(t)}${where}. No labelled exchange took the sweep, so the service stays unnamed here; the service's own records may still identify it.${past}`,
    };
  }
  // What each named exchange took, largest first. A sweep gathers a deposit into the service's
  // own wallet: one party takes nearly all of it. A payment split among several recipients is
  // not that (a service paying its customers looks the same), so it names who was paid and no
  // holder.
  const took = new Map<string, bigint>();
  for (const i of leads) took.set(t.leads[i]!.title, (took.get(t.leads[i]!.title) ?? 0n) + t.leads[i]!.equiv);
  const named = [...took].sort((x, y) => (y[1] > x[1] ? 1 : y[1] < x[1] ? -1 : 0));
  const [top, most] = named[0]!;
  if (t.shareBase <= 0n || most * 100n < t.shareBase * SWEEP_HOLDER_PERCENT) {
    const paid = named.map(([n, v]) => `${n} (${formatShare(v, t.shareBase)})`).join(", ");
    return {
      reached: false,
      split: true,
      leads,
      text: `${from} was paid on${gapWords(t)} to several places, among them ${named.length === 1 ? "an address" : "addresses"} labelled ${paid}. This says who was paid, not who runs the deposit address: no one party took nearly all of it, as a sweep into a service's own wallet would show, and a service paying its customers looks like this. The service stays unnamed here; the service's own records may still identify it.${past}`,
    };
  }
  return {
    reached: true,
    leads: leads.filter((i) => t.leads[i]!.title === top),
    text: `${from} was swept${gapWords(t)} into an address labelled ${top} (${formatShare(most, t.shareBase)} of what this short trace followed), so that exchange likely runs the deposit address: ask whose account it was credited to. A label and an inference: a lead, not proof that these are your funds.${past}`,
  };
}

/** Said first on a trace taken on through a service (ADR-0077): on its Story and in its reports. */
export const THROUGH_SERVICE_TEXT =
  "From the service on, each payment is the service's own, made from many customers' pooled funds. The ends below show where the service sent money, not where these funds went: a lead at most. The service's own records say what happened to the deposit; ask the service first.";

/** The same for a backward trace taken further back past a service ("Trace further back anyway"). */
export const BEHIND_SERVICE_TEXT =
  "This trace went back past a service, which pools many customers' funds. What lies behind it is the service wallet's own sources: where that wallet got money from, not where the traced money came from as separate coins. Each source is a lead at most. The service's own records say whose account sent the payment; ask the service first.";

/** What "Trace further back anyway" says before it is pressed. */
export const BEHIND_SERVICE_CAUTION =
  "A service pools many customers' funds: behind its wallet, which payments in carried these funds is an allocation, not a link. The result shows the wallet's own sources. Records from the service are more reliable. ";

/** Said first on a trace taken on from an end behind a possible payout chain (ADR-0098): the new
 * trace starts after the chain, so nothing in it shows the doubt any more. */
export const PAST_CHAIN_TITLE = "Possibly somebody else's payment.";
export const PAST_CHAIN_TEXT =
  "The trace before this one came to a run of payments that looks like a service paying its customers (inferred). If it is one, the ends below belong to one of those customers, not to where this money went: ask about the address the run started from. If one holder paid out in parts, the ends stand as they are.";

/** The heading and words said first on a trace past a service, or null. */
export function pastServiceNote(t: Trace, past: PastService): { title: string; text: string } | null {
  if (!past) return null;
  if (t.direction !== "forward") return past === "service" ? { title: "Traced further back past a service.", text: BEHIND_SERVICE_TEXT } : null;
  if (past === "chain") return { title: PAST_CHAIN_TITLE, text: PAST_CHAIN_TEXT };
  return past === "sweep"
    ? { title: "One step past the sweep.", text: lookPastResult(t).text }
    : { title: "Traced on past a service.", text: THROUGH_SERVICE_TEXT };
}

/** One address in the backward summary. */
export interface Carrier {
  address: string;
  name: string;
  share: string;
  equiv: bigint;
}

export interface BackwardSummary {
  /** The largest sources (leads), largest first; at most three. */
  sources: Carrier[];
  /** Addresses the funds passed through, by how much of them they carried; at most three. */
  through: Carrier[];
  text: string;
}

/** Pass-throughs below this share of the traced amount are not named. */
export const PASS_THROUGH_MIN_PERCENT = 10n;

function nameOf(t: Trace, address: string): string {
  const n = t.graph.nodes.find((x) => x.address === address && x.entity);
  const short = shortId(address, 8, 6);
  // A name its case's document gives it stands in the node's label ("“Entity A” (complaint)").
  const said = n ? shortLabel(n.entity!) : t.graph.nodes.find((x) => x.address === address && x.label.startsWith("“"))?.label;
  return said ? `${said} (${short})` : short;
}

/** Backward traces: where most of the funds came from and what they passed through. */
export function backwardSummary(t: Trace): BackwardSummary | null {
  if (t.direction !== "backward" || t.shareBase <= 0n) return null;
  const bySource = new Map<string, bigint>();
  for (const l of t.leads) {
    // Money counted at another start is no source: its sources are that start's.
    if (isAtStart(l)) continue;
    const key = l.address ?? l.txid;
    if (key) bySource.set(key, (bySource.get(key) ?? 0n) + l.equiv);
  }
  const sorted = (m: Map<string, bigint>) => [...m].sort((a, b) => (b[1] > a[1] ? 1 : b[1] < a[1] ? -1 : a[0] < b[0] ? -1 : 1));
  const sources = sorted(bySource)
    .slice(0, 3)
    .map(([address, equiv]) => ({ address, equiv, share: formatShare(equiv, t.shareBase), name: nameOf(t, address) }));
  // What an address carried is the larger of what came in and what went out (one side can be
  // cut by the limits), never more than the seed.
  const ins = new Map<string, bigint>();
  const outs = new Map<string, bigint>();
  for (const f of t.flows) {
    if (f.to) ins.set(f.to, (ins.get(f.to) ?? 0n) + f.equiv);
    if (f.from) outs.set(f.from, (outs.get(f.from) ?? 0n) + f.equiv);
  }
  const seedTo = new Set(t.graph.nodes.filter((n) => n.seed).map((n) => n.address));
  const leadAt = new Set(t.leads.filter((l) => !isAtStart(l)).map((l) => l.address).filter(Boolean));
  const carried = new Map<string, bigint>();
  for (const [a, i] of ins) {
    if (seedTo.has(a) || leadAt.has(a)) continue;
    // Backward, an address the trace read funds into (not the seed's, not an end) passed them
    // on towards the seed, even where that step is the seed transfer itself (not a flow).
    const o = outs.get(a) ?? 0n;
    const c = i > o ? i : o;
    carried.set(a, c > t.shareBase ? t.shareBase : c);
  }
  const through = sorted(carried)
    .filter(([, c]) => c * 100n >= t.shareBase * PASS_THROUGH_MIN_PERCENT)
    .slice(0, 3)
    .map(([address, equiv]) => ({ address, equiv, share: formatShare(equiv, t.shareBase), name: nameOf(t, address) }));
  const list = (cs: Carrier[]) => cs.map((c) => `${c.name}, ${c.share}`).join("; ");
  const parts: string[] = [];
  if (sources.length > 0) parts.push(`The largest sources found: ${list(sources)}.`);
  if (through.length > 0) parts.push(`Most of the funds passed through: ${list(through)}.`);
  if (parts.length === 0) return null;
  return { sources, through, text: parts.join(" ") };
}
