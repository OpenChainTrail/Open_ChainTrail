// One name for one end, everywhere (ADR-0080 addendum): what a lead is called in the lead lists,
// the Route heading, the Story's "Route to" list, the details, the spoken summary and the reports.
//
// Four cases the engine's own title does not say, each worked out from the trace's record and
// nothing else (`labels_seen`, the label's own record), display only:
// - A lead the trace did not follow past (a limit) at an address a label names: "Stopped at a
//   labelled address: <label> (this trace's limit; the money may have moved on)", the Story's own words
//   for it. It is not an end by the trace's rules (the label's category does not end a trace, or
//   its confidence is too low to), so it is "stopped at", never "ended at" or "reached".
// - An end the trace found by behaviour (a busy wallet, a deposit address) whose address carries
//   a label the trace did not stop on: the name is said with who says it and how sure, "…; one
//   low-confidence source calls it Coinbase". The end stays an inferred one.
// - An end found by its activity alone is "Busy wallet, owner unknown", never "Likely service" (ADR-0138).
// - At the Standard level a limit is said in plain words ("we stopped here after 3 steps"); the
//   short form elsewhere is "step limit reached", at Advanced and in reports too: "hop limit" beside
//   "steps" on one page read as two things.

import type { Claim, Direction, EntityCategory, LabelView, LeadKind, StopReason } from "../api/types";
import { formatInt } from "./format";
import { CONFIDENCE_NAMES, categoryName, historyLimit } from "./meaning";
import { shortLabel } from "./names";

/** A label as a trace's record carries it. */
export interface LeadLabel {
  address: string;
  entity: string;
  category: EntityCategory;
  claim: Claim;
}

/** Why a lead was not followed, in a few words. */
export function stopWords(stop: StopReason): string {
  if (historyLimit(stop)) return "too busy to follow";
  switch (stop.reason) {
    case "hop_limit":
      return "step limit reached";
    case "budget":
      return "transaction budget used up";
    case "error":
      return "data error";
    case "stopped":
      return "trace stopped by you";
    case "unlisted":
      return "not listed by the data source";
    case "at_start":
      return "counted at another start";
  }
}

const isLow = (c: Claim) => c.kind !== "fact" && c.confidence === "low";

/** The kind of a lead that stopped at a labelled address, for lists and tables. */
export function labelledStopKind(direction: Direction): string {
  return direction === "forward" ? "Stopped at a labelled address" : "Came from a labelled address";
}

/** Why a stop at the step limit is one, and what it means for the reader. "Stopped at …" is said just before: not
 * twice ("we stopped here"), and not in the engine's words ("step limit reached"). */
function limitWords(direction: Direction): string {
  return direction === "forward" ? "this trace's limit; the money may have moved on" : "this trace's limit; the money came from further back";
}

/** The title of money still held at an address a label names, before the name. */
export const REST_LABELLED = "Still held at an address labelled";

/** The title of a lead not followed past an address a label names. */
export function labelledStopTitle(direction: Direction, label: LeadLabel, stop: StopReason): string {
  const low = isLow(label.claim) ? " (low-confidence label)" : "";
  const why = stop.reason === "hop_limit" ? limitWords(direction) : `${stopWords(stop)}, ${direction === "forward" ? "not followed further" : "not traced further back"}`;
  return `${labelledStopKind(direction)}${low}: ${shortLabel(label.entity)} (${why})`;
}

/** A hop-limit stop in the Standard level's words, or null where the engine's title stands. */
export function plainStopTitle(direction: Direction, kind: LeadKind, maxHops: number): string | null {
  if (kind.kind !== "unexplored" || kind.stop.reason !== "hop_limit") return null;
  const steps = `${maxHops} step${maxHops === 1 ? "" : "s"}`;
  return direction === "forward" ? `We stopped here after ${steps}; the money may have moved on` : `We stopped here after ${steps}; the money came from further back`;
}

/** Who stands behind a label, in two or three words, from its own record (`lib/labelBasis.ts`
 * says the same at length). */
function sourceKind(record: Pick<LabelView, "basis"> | null): string {
  switch (record?.basis ?? null) {
    case "entity_published":
      return "the entity's own list";
    case "official_act":
      return "an official record";
    case "research":
      return "published research";
    case "derived":
      return "OpenChainTrail's own match";
    case "user":
      return "your own label";
    case "ledger":
      return "read from the ledger";
    default:
      return "a third-party label";
  }
}

/** "one low-confidence source (published research) calls it “Coinbase”": a label on an end the
 * trace found by behaviour, said with how sure its source is and who that is. Never the owner. */
export function possiblyWords(label: LeadLabel, record: Pick<LabelView, "basis"> | null): string {
  const conf = label.claim.kind === "fact" ? "" : `${CONFIDENCE_NAMES[label.claim.confidence].toLowerCase()}-confidence `;
  return `one ${conf}source (${sourceKind(record)}) calls it ${shortLabel(label.entity)}`;
}

/** The title of an end found by behaviour whose address carries a label the trace did not stop on. */
export function possiblyTitle(title: string, label: LeadLabel, record: Pick<LabelView, "basis"> | null): string {
  return `${title}; ${possiblyWords(label, record)}`;
}

const BUSY_RULES = new Set(["service.busy_address", "service.busy_wallet"]);
/** As `BUSY_RULES`, with the rule that finds such a wallet by a payment it made (TRACING.md §3.3b). */
const BUSY_ENDS = new Set([...BUSY_RULES, "service.same_wallet"]);
/** The rule that finds a wallet by its payments to many people, one small batch after another
 * (TRACING.md §3.4b, ADR-0156). It names nobody and says "a wallet", never "a service". */
const BATCHES = "service.batch_run";

type BusyEnd = { claim: Claim; category: EntityCategory | null; possiblySays?: unknown };

/** An end at a wallet that pays many people in batches, with no label that names it. */
export function isBatchPayer(l: BusyEnd): boolean {
  return isBusyOnly(l) && l.claim.kind === "inference" && l.claim.heuristic === BATCHES;
}

/** An end whose only evidence is how much a wallet moves, with no label on it: a busy wallet whose
 * owner is unknown (ADR-0138). Being busy fits an exchange, and also a trading program, a company
 * or one very active person, so it is never counted or named as a service. */
export function isBusyOnly(l: BusyEnd): boolean {
  return busyTitle(l) !== null && !l.possiblySays;
}

/** How busy such an end is, as the engine's evidence counts it: "It has made 41,716 transactions." An end with
 * no name is easier to look into when its size is said. Null where the count was not read. */
export function busySize(l: BusyEnd): string | null {
  if (!isBusyOnly(l) || l.claim.kind !== "inference") return null;
  for (const e of l.claim.evidence) {
    const m = /^address has (at least )?(\d+) transactions\b/.exec(e);
    if (m) return `The wallet has ${m[1] ?? ""}${formatInt(Number(m[2]))} transactions in all.`;
  }
  return null;
}

/** What such an end is called, without what a label adds; null at any other end. */
export function busyTitle(l: BusyEnd): string | null {
  if (l.claim.kind !== "inference" || (!BUSY_ENDS.has(l.claim.heuristic) && l.claim.heuristic !== BATCHES) || (l.category !== null && l.category !== "unknown_service")) return null;
  if (l.claim.heuristic === BATCHES) return "Wallet that pays many people in batches";
  return l.claim.heuristic === "service.same_wallet" ? "Spent from a busy wallet" : "Busy wallet";
}

/** What an end found by behaviour is, in a few words for a sentence that then says a label on it:
 * "a busy wallet" where the busy-wallet rules found it, else "a wallet that behaves like a service". */
export function behaviourWords(claim: { kind: string; heuristic?: string }): string {
  if (claim.kind === "inference" && claim.heuristic === BATCHES) return "a wallet that pays many people in batches";
  return claim.kind === "inference" && claim.heuristic && BUSY_ENDS.has(claim.heuristic) ? "a busy wallet" : "a wallet that behaves like a service";
}


/** An end at a contract no label names: a program that pools what it is paid (a swap or bridge
 * router, a pool), said as that and never counted as "an exchange or similar", which would send
 * a reader to a company that is not there (ADR-0064 addendum). One a label may name stays with
 * the services, where its label is said. */
export function isPlainContract(l: { claim: Claim; category: EntityCategory | null; possiblySays?: unknown }): boolean {
  return l.claim.kind === "inference" && l.claim.heuristic === "account.contract" && !l.possiblySays && (l.category === null || l.category === "unknown_service");
}

/** A lead's category in words, the same in lists, details, reports and the request: a contract
 * no label names is a contract, never "Unidentified service". */
export function leadCategory(l: { claim: Claim; category: EntityCategory | null; possiblySays?: unknown }): string {
  return isPlainContract(l) ? "Contract" : isBatchPayer(l) ? "Pays many people" : isBusyOnly(l) ? "Busy wallet" : categoryName(l.category);
}

/** The wallets a deposit address forwards to, as the engine's evidence names them: "forwarded its whole
 * balance to 0x…", or "to one of 2 wallets: 0x…, 0x…". */
export function sweptInto(evidence: string[]): string[] {
  const said = evidence.map((e) => /forwarded its whole balance to (.+)$/.exec(e)?.[1]).find(Boolean) ?? "";
  return said.match(/\b(?:0x[0-9a-fA-F]{40}|T[1-9A-HJ-NP-Za-km-z]{33}|(?:bc1|[13])[0-9A-Za-z]{25,87})\b/g) ?? [];
}
