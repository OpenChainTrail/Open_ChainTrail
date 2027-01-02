// Plain-language meaning of the API's enums: categories, confidence levels, lead kinds
// and claims. Wording follows docs/TRACING.md: an inference or label is never a fact.

import type { Chain, Claim, Confidence, EntityCategory, FlowRole, LeadKind, NodeKind, StopReason } from "../api/types";
import { formatInt } from "./format";

export const CATEGORY_NAMES: Record<EntityCategory, string> = {
  exchange: "Exchange",
  token_issuer: "Token issuer",
  mixer: "Mixer",
  bridge: "Bridge",
  dex: "Decentralised exchange (DEX)",
  defi: "DeFi protocol",
  swap_service: "Swap service",
  payment_processor: "Payment processor",
  wallet_service: "Wallet service",
  mining_pool: "Mining pool",
  gambling: "Gambling",
  darknet: "Darknet market",
  scam: "Scam",
  ransomware: "Ransomware",
  hack: "Hack / theft",
  terrorist_financing: "Terrorist financing",
  sanctioned: "Sanctioned",
  individual: "Individual",
  forfeiture: "Named in a forfeiture case",
  unknown_service: "Unidentified service",
};

/** Categories in the order the label form lists them. */
export const CATEGORY_ORDER: EntityCategory[] = [
  "exchange",
  "token_issuer",
  "swap_service",
  "mixer",
  "bridge",
  "dex",
  "defi",
  "payment_processor",
  "wallet_service",
  "mining_pool",
  "gambling",
  "darknet",
  "scam",
  "ransomware",
  "hack",
  "terrorist_financing",
  "sanctioned",
  "individual",
  "forfeiture",
  "unknown_service",
];

export const CRIME_CATEGORIES: ReadonlySet<EntityCategory> = new Set([
  "scam",
  "ransomware",
  "hack",
  "darknet",
  "terrorist_financing",
]);
/** Whether a label on the route makes it a "flagged wallet": one of crime, or of a sanctions list. */
export const flagged = (c: EntityCategory | null | undefined): boolean => !!c && (c === "sanctioned" || CRIME_CATEGORIES.has(c));


export function categoryName(c: EntityCategory | null | undefined): string {
  return c ? CATEGORY_NAMES[c] : "";
}

// ---- confidence -------------------------------------------------------------------------

export const CONFIDENCE_RANK: Record<Confidence, number> = {
  low: 1,
  medium: 2,
  high: 3,
  certain: 4,
};

export const CONFIDENCE_NAMES: Record<Confidence, string> = {
  certain: "Certain",
  high: "High",
  medium: "Medium",
  low: "Low",
};

/** docs/TRACING.md §6. */
export const CONFIDENCE_MEANING: Record<Confidence, string> = {
  certain: "On-chain fact",
  high: "Deterministic protocol match, or several strong signals agree",
  medium: "One strong signal, or several weak ones agree",
  low: "Weak or single weak signal; never followed automatically",
};

// ---- lead kinds -------------------------------------------------------------------------

/** A stop at an address with more movements than the trace reads (the account engine's
 * history limit at the start address or a followed wallet): a limit of the trace, not a
 * failed read, so trying again gives the same result. `null` for any other stop. */
export function historyLimit(stop: StopReason): { limit: number; symbol: string } | null {
  if (stop.reason !== "error") return null;
  const m = /^the address has more than (\d+) movements of (.+); raise the history limit$/.exec(stop.detail);
  return m ? { limit: Number(m[1]), symbol: m[2]! } : null;
}

/** A trace from several starts (ADR-0095): money of one start that went into a payment that is
 * itself another start. Its name on screen and in reports, and the one sentence that says it. */
export const AT_START_NAME = "Counted at another start";
export const AT_START_TEXT =
  "This money came from one of the trace's starts and went into a payment that is itself another start. It is followed from that start, so it is not counted or followed twice.";

const AT_START_TEXT_BACK =
  "Traced back from one of the trace's starts, this money came out of a payment that is itself another start. It is traced back from that start, so it is not counted or traced twice.";

/** The sentence for money counted at another start, by the trace's direction. */
export function atStartText(direction: "forward" | "backward"): string {
  return direction === "backward" ? AT_START_TEXT_BACK : AT_START_TEXT;
}

/** What is known at an end the trace did not follow (a report's row): the payment that touches it, and
 * nothing beyond. Money counted at another start is followed from there, which its own row says. */
export function knownAtStop(kind: LeadKind, direction: "forward" | "backward"): string {
  const read = `The payment ${direction === "backward" ? "out of" : "into"} this point is read from the blockchain.`;
  if (kind.kind === "unexplored" && kind.stop.reason === "at_start") return read;
  return `${read} ${direction === "backward" ? "Where its money came from" : "What happened after it"} was not followed.`;
}

/** A lead's title as the app shows it. A history past the trace's limit is "too busy to follow",
 * never a "data error" (the engine's words for it, kept as they are in the saved record). */
export function leadTitle(title: string, kind: LeadKind): string {
  if (kind.kind === "unexplored" && kind.stop.reason === "at_start") return AT_START_NAME;
  const busy = kind.kind === "unexplored" ? historyLimit(kind.stop) : null;
  if (busy) return `Not followed: too busy to follow (more than ${formatInt(busy.limit)} movements of ${busy.symbol})`;
  // The name is the contract's own word for itself, so "not identified" beside it reads as a contradiction.
  const own = /^Sent to a contract: (.+) \(not identified\)$/.exec(title)?.[1];
  if (own) return `Sent to a contract that calls itself ${own}`;
  // One word for a step, on screen and in reports: the engine's "hop limit" stays in its record.
  return kind.kind === "unexplored" && kind.stop.reason === "hop_limit" ? title.replace("hop limit reached", "step limit reached") : title;
}

export function stopReasonText(stop: StopReason): string {
  const busy = historyLimit(stop);
  if (busy) return `too busy to follow: the address has more than ${formatInt(busy.limit)} movements of ${busy.symbol}, more than this trace reads`;
  switch (stop.reason) {
    case "hop_limit":
      return "step limit reached";
    case "budget":
      return "transaction budget used up";
    case "error":
      return `data error: ${stop.detail}`;
    case "stopped":
      return "trace stopped by you";
    case "unlisted":
      return stop.detail;
    case "at_start":
      return "counted at another start of the trace and followed from there";
  }
}

/** Why a Bitcoin route can count more hops than the trace's hop limit: steps along a peel
 * chain (a payment cut off, the change going on) do not count toward it (TRACING.md). Said
 * beside any hop count above the limit, so that "6 hops" under a limit of 4 is not read as
 * a mistake (ADR-0080). Empty for a count within the limit. */
export function hopsBeyond(hops: number, maxHops: number): string {
  return hops > maxHops ? ` (peel-chain steps do not count toward the limit of ${maxHops})` : "";
}

export function routeLimitNote(hops: number, maxHops: number): string {
  return hops > maxHops ? ` (peel steps not counted; limit ${maxHops})` : "";
}

export function leadKindName(kind: LeadKind, chain: Chain = "bitcoin"): string {
  switch (kind.kind) {
    case "endpoint":
      return "Endpoint";
    case "at_rest":
      return "Funds at rest";
    case "mined":
      // Account chains: tokens newly issued, or credits a history does not show as transfers.
      return chain === "bitcoin" ? "Newly mined" : "Origin";
    case "burned":
      return "Destroyed (burned)";
    case "unexplored":
      return kind.stop.reason === "at_start" ? AT_START_NAME : "Not followed";
  }
}

/** How a crime category reads inside a sentence ("attributes to …"). */
const CRIME_WORDS: Record<"scam" | "ransomware" | "hack" | "darknet", string> = {
  scam: "a scam",
  ransomware: "ransomware",
  hack: "a hack or theft",
  darknet: "a darknet market",
};

export function leadKindExplanation(
  kind: LeadKind,
  category?: EntityCategory | null,
  direction: "forward" | "backward" = "forward",
  chain: Chain = "bitcoin",
  title = "",
  claim: Claim | null = null,
): string {
  const back = direction === "backward";
  if (chain !== "bitcoin") {
    // Ethereum and Tron: addresses hold balances; nothing is "unspent" and nothing is mined.
    if (kind.kind === "at_rest")
      return "The traced funds are still held by this address (as of the trace): under the allocation rule, none of its later payments carried them.";
    if (kind.kind === "mined")
      return /^Newly issued/.test(title)
        ? "The tokens were issued (minted) in this transfer: this is where they were created. Nothing earlier can be traced."
        : "The address paid out more than its history shows it received: the rest came from credits that are not transfers (rewards, withdrawals, bridge or contract credits). The trace cannot follow them further back.";
    if (kind.kind === "endpoint" && /^Sent to a contract/.test(title))
      return "The funds were sent to a contract. A contract pools many users' funds, so which of its later payments carried them cannot be told; the trace stops here. A verified contract name, if shown, is a fact about the code, not about who runs it.";
    if (kind.kind === "endpoint" && category === "token_issuer")
      return back
        ? "The tokens came from their issuer's wallet (issued or paid out by the issuer). The issuer keeps records of who received them."
        : "The funds reached the token's issuer (for example, tokens redeemed or sent back). The issuer keeps records and can be asked who sent them.";
    if (kind.kind === "endpoint" && /deposit address/.test(title))
      return back
        ? "The funds came from a service's deposit address. The trace stops here."
        : claim?.kind === "inference" && claim.heuristic === "account.deposit_code"
          ? "The funds reached a contract with the same code as a service's other deposit contracts: a customer deposit address. The service can be asked who it belongs to."
          : "The funds reached an address that forwards everything it receives to one service wallet: a customer deposit address. The service can be asked who it belongs to.";
  }
  switch (kind.kind) {
    case "endpoint":
      if (category === "mixer")
        return back
          ? "The funds came out of a mixer or CoinJoin, where many people's coins are combined. Tracing further back would be unreliable, so the trace stops here. There is usually no operator to ask for records."
          : "The funds entered a mixer or CoinJoin, where many people's coins are combined. Following them further would be unreliable, so the trace stops here. There is usually no operator to ask for records.";
      if (category === "sanctioned")
        return back
          ? "The funds came from an address on a sanctions list. The trace stops here."
          : "The funds reached an address on a sanctions list. The trace stops here.";
      if (category === "terrorist_financing")
        return back
          ? "The funds came from an address that a label connects with terrorist financing. That is not necessarily a sanctions listing; read its caution. The trace stops here."
          : "The funds reached an address that a label connects with terrorist financing. That is not necessarily a sanctions listing; read its caution. The trace stops here.";
      if (category === "scam" || category === "ransomware" || category === "hack" || category === "darknet") {
        const what = CRIME_WORDS[category];
        return back
          ? `The funds came from an address that a label attributes to ${what}. The label says how sure it is; it is an attribution, not proof of who controls the address. The trace stops here.`
          : `The funds reached an address that a label attributes to ${what}. The label says how sure it is; it is an attribution, not proof of who controls the address. The trace stops here.`;
      }
      if (claim?.kind === "inference" && claim.heuristic === "label.company_key")
        return `The funds ${back ? "came from" : "reached"} an address whose script holds a key that a service puts into all its shared-signature addresses. The service can be asked whose account it belongs to.`;
      if (claim?.kind === "inference" && claim.heuristic === "label.same_key")
        return `The funds ${back ? "came from" : "reached"} an address without a label of its own. The private key that runs it also runs an address labelled as a service's on another chain, so whoever holds the one holds the other.`;
      if (claim?.kind === "inference" && claim.heuristic === "label.batch_run")
        return "The funds reached a wallet that pays many people, one batch after another, and a label names a coin it spent a few payments later. What the wallet pays belongs to the people it pays, so the trace stops here. The company the label names can be asked whose account the funds were paid into.";
      if (claim?.kind === "inference" && claim.heuristic === "label.change_home")
        return "The funds reached an address that a wallet then spent on other people. The change of that payment went on into coins of the company named here, so the address was likely a customer's deposit there. What the wallet pays belongs to the people it pays, so the trace stops here. The company can be asked whose account the funds were paid into.";
      if (claim?.kind === "inference" && claim.heuristic === "service.swap_vault")
        return "The funds reached an address whose own payments carry the notes a swap network like THORChain writes: likely one of its vaults, which pools what it is paid and pays out on another chain. It has no customer accounts to ask about: where the money went is in the network's own record of the swap.";
      if (category === "bridge")
        return back
          ? "The funds came out of a bridge or a swap network, which pays out from pooled funds on this chain what was paid in on another. It usually has no customer accounts to ask about: where the money came from is on the other chain."
          : "The funds went into a bridge or a swap network, which pools what it is paid here and pays out on another chain. It usually has no customer accounts to ask about: where the money went is on the other chain.";
      return back
        ? "The trace stopped here because the funds came from a known or detected service. A service such as an exchange keeps account records and can be asked who sent this withdrawal."
        : "The trace stopped here because the funds reached a known or detected service. A service such as an exchange keeps account records and can be asked who controls this deposit.";
    case "at_rest":
      return "The funds have not moved since: they are still in this unspent output.";
    case "mined":
      return "The funds were created by mining (a coinbase transaction).";
    case "burned":
      return "The funds were sent to the zero address, which nobody controls: they were destroyed (burned). Tokens are burned when they are redeemed or bridged, so the token's issuer or the bridge may hold records of who burned them.";
    case "unexplored":
      if (kind.stop.reason === "at_start") return atStartText(direction);
      return `The trace did not follow these funds further (${stopReasonText(kind.stop)}). This is a limit of the trace, not an endpoint.`;
  }
}

// ---- flow roles -------------------------------------------------------------------------

/** Said wherever a step is called likely change and it may be a share instead (ADR-0144). */
export function splitWords(split: [number, number] | undefined): string {
  return split ? `The money was divided ${split[0]}% to ${split[1]}%: both parts may be shares paid to two parties, neither of them the sender.` : "";
}

export function roleText(role: FlowRole & { split?: [number, number] }): string {
  switch (role.role) {
    case "payment":
      return "Payment (funds moved to another address)";
    case "source":
      return "Source (funds came from this input)";
    case "change":
      return role.split
        ? `Change returned to the sender, or a share of a split (inferred, ${CONFIDENCE_NAMES[role.confidence].toLowerCase()} confidence). ${splitWords(role.split)}`
        : `Likely change returned to the sender (inferred, ${CONFIDENCE_NAMES[role.confidence].toLowerCase()} confidence)`;
  }
}

// ---- claims -----------------------------------------------------------------------------

const HEURISTIC_NAMES: Record<string, string> = {
  coinjoin: "CoinJoin detection",
  "service.busy_address": "address activity (busy service wallet)",
  "service.busy_wallet": "address activity (busy wallet)",
  "allocation.pro_rata": "pro-rata allocation after the funds were mixed",
  "allocation.pro-rata": "pro-rata allocation after the funds were mixed",
  "allocation.fifo": "FIFO allocation (first in, first out) after the funds were mixed",
  "allocation.lifo": "LIFO allocation (last in, first out) after the funds were mixed",
  "allocation.libr": "LIBR allocation (lowest intermediate balance) after the funds were mixed",
  "allocation.poison": "the Poison rule (an upper bound) after the funds were mixed",
  "account.contract": "a contract check (funds sent to a contract are pooled)",
  "account.deposit_address": "the deposit-address pattern (everything forwarded to one service wallet)",
  "account.deposit_code": "the contract's code (the same as that of a service's deposit contracts)",
  "account.unexplained_credit": "the address's history (a credit without a transfer)",
  "address.lookalike": "the look-alike address check (two addresses that begin and end alike)",
  "service.tx_shape": "transaction shape (service behaviour)",
  "label.same_wallet": "a label on the same wallet",
  "label.change_address": "where the transaction returned its change (an address labelled as the service's own)",
  "service.swap_vault": "the notes in the address's own payments",
  "service.batch_run": "payments to many people, one batch after another",
  "label.batch_run": "a label on a later coin of a wallet that pays many people in batches",
  "label.change_home": "where the wallet's change went (gathered with a company's own coins)",
  "service.same_wallet": "a busy address of the same wallet",
  "label.same_key": "the private key it shares with a labelled address",
  "label.company_key": "a key in its script (one a service puts into all its shared-signature addresses)",
};

function heuristicName(h: string): string {
  if (HEURISTIC_NAMES[h]) return HEURISTIC_NAMES[h];
  if (h.startsWith("change.")) return "change detection";
  return h.replace(/[._]/g, " ");
}

export interface ClaimText {
  /** Short badge text: "On-chain fact", "Inferred", "Label". */
  kind: string;
  /** One sentence in plain words. */
  headline: string;
  evidence: string[];
}

export function describeClaim(claim: Claim): ClaimText {
  switch (claim.kind) {
    case "fact":
      return {
        kind: "On-chain fact",
        headline: "Read directly from the blockchain.",
        evidence: [],
      };
    case "inference":
      return {
        kind: "Inferred",
        headline: `Inferred by ${heuristicName(claim.heuristic)}, ${CONFIDENCE_NAMES[claim.confidence].toLowerCase()} confidence. Not proof.`,
        evidence: claim.evidence,
      };
    case "attribution":
      return {
        kind: "Label",
        headline: `Label, ${CONFIDENCE_NAMES[claim.confidence].toLowerCase()} confidence. A label is a lead, not proof of ownership.`,
        evidence: [],
      };
  }
}

// ---- node meaning (graph styling and legend) --------------------------------------------

export type NodeStyleKey =
  | "seed"
  | "sanctioned"
  | "crime"
  | "mixer"
  | "exchange"
  | "mining"
  | "defi"
  | "contract"
  | "service"
  | "unidentified"
  | "busy"
  | "at_rest"
  | "unexplored"
  | "transaction"
  | "swap"
  | "origin"
  | "remote"
  | "address";

export interface NodeStyleInfo {
  name: string;
  description: string;
}

export const NODE_STYLES: Record<NodeStyleKey, NodeStyleInfo> = {
  seed: { name: "Start of the trace", description: "The address or output you traced from" },
  sanctioned: { name: "Sanctioned", description: "On a sanctions list (OFAC SDN)" },
  crime: {
    name: "Crime-related",
    description: "Scam, ransomware, hack, darknet market or terrorist financing",
  },
  mixer: { name: "Mixer / CoinJoin", description: "Funds were mixed with other people's" },
  exchange: { name: "Exchange", description: "Custodial exchange" },
  mining: { name: "Mining", description: "Mining pool or newly mined coins" },
  defi: { name: "DeFi, DEX, bridge or swap", description: "Swap or cross-chain service" },
  contract: { name: "Contract", description: "A program that pools many people's funds, and no label names it: the trace stops there" },
  service: { name: "Other known service", description: "Payment processor, wallet, gambling, token issuer" },
  unidentified: { name: "Likely service, not identified", description: "Detected by behaviour; owner unknown" },
  busy: { name: "Busy or paying many, owner unknown", description: "Too busy to follow, or paying many people; it need not be a service" },
  at_rest: { name: "Funds at rest", description: "Unspent: the funds are still here" },
  unexplored: { name: "Not followed", description: "The trace stopped at a limit" },
  transaction: { name: "Transaction", description: "A transaction shown as one point" },
  origin: {
    name: "Origin (issued or credited)",
    description: "Tokens newly issued here, or credits a history does not show as transfers (rewards, withdrawals)",
  },
  swap: {
    name: "Swap",
    description: "Traced value exchanged for another asset (a DEX swap); the trace continues in the asset received",
  },
  remote: {
    name: "On another chain",
    description:
      "Who receives on the chain a bridge leads to, as the bridge's record names them. Filled when that chain shows the funds delivered, hollow when it was not read or shows none",
  },
  address: { name: "Address", description: "Unlabelled address the funds passed through" },
};

export function categoryStyle(c: EntityCategory): NodeStyleKey | null {
  if (c === "sanctioned") return "sanctioned";
  if (CRIME_CATEGORIES.has(c)) return "crime";
  if (c === "mixer") return "mixer";
  if (c === "exchange") return "exchange";
  if (c === "mining_pool") return "mining";
  if (c === "defi" || c === "dex" || c === "bridge" || c === "swap_service") return "defi";
  if (c === "payment_processor" || c === "wallet_service" || c === "gambling" || c === "token_issuer") return "service";
  if (c === "unknown_service") return "unidentified";
  return null; // individual, forfeiture: shown as a plain address with its label text
}

/** What `nodeStyleKey` needs of a graph node (Bitcoin or account model). */
export interface StyledNode {
  /** Account chains have origins (issued or credited funds), not mining. */
  chain?: Chain;
  seed: boolean;
  kind: NodeKind | "swap" | "remote";
  category: EntityCategory | null;
  lead: { kind: LeadKind; contract?: boolean; busy?: boolean; swapped?: boolean } | null;
}

/** How a point is drawn, with the ends the trace stopped at, at an address a label names, apart. */
export type DrawnStyle = NodeStyleKey | "labelled";

/** The kind of a point as every view colours it: `nodeStyleKey`, or "labelled" for an end not
 * followed at an address a label names (the colour of its bar in the results). */
export function drawnStyle(t: { leads: readonly { stopLabel?: unknown }[] }, n: StyledNode & { lead: { index: number } | null }): DrawnStyle {
  const key = nodeStyleKey(n);
  return key === "unexplored" && n.lead && t.leads[n.lead.index]?.stopLabel ? "labelled" : key;
}

export function drawnName(k: DrawnStyle): string {
  return k === "labelled" ? "Not followed, at a labelled address" : NODE_STYLES[k].name;
}

/** How a graph node is drawn. Seed first, then what it is, then what happened there. */
export function nodeStyleKey(n: StyledNode): NodeStyleKey {
  if (n.seed) return "seed";
  if (n.kind === "swap") return "swap";
  if (n.kind === "remote") return "remote";
  if (n.lead?.contract) return "contract";
  if (n.lead?.swapped) return "defi";
  if (n.lead?.busy && (n.category === null || n.category === "unknown_service")) return "busy";
  if (n.category) {
    const s = categoryStyle(n.category);
    if (s) return s;
  }
  if (n.lead) {
    switch (n.lead.kind.kind) {
      case "at_rest":
        return "at_rest";
      case "unexplored":
        return "unexplored";
      case "mined":
        return n.chain && n.chain !== "bitcoin" ? "origin" : "mining";
      case "burned":
        return "origin";
      case "endpoint":
        break;
    }
  }
  if (n.kind === "transaction") return "transaction";
  return "address";
}

/** Said of a swap's transfer that stands for an equal share, because what the assets are worth beside each other is not
 * known (ADR-0152): a guess, and a token sent along on purpose takes a part of it too. */
export function equalSwapWords(equal: number): string {
  return `counted as one of ${equal} equal shares: what the ${equal} assets of this swap are worth beside each other is not known`;
}

/** A kind inside a sentence: "ransomware", "decentralised exchange (DEX)", and "DeFi protocol" as it is. */
export const insideSentence = (kind: string) => kind.replace(/^[A-Z][a-z]+(?![A-Za-z])/, (w) => w.toLowerCase());
