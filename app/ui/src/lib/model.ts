// One model of a trace for the graph, the leads and the details, whatever the chain.
//
// Bitcoin reports (`TraceView`, amounts in sats as numbers) and Ethereum/Tron reports
// (`AccountTraceView`, amounts as decimal strings of base units, several assets) are turned
// into a `Trace` with exact BigInt amounts. Every amount carries its asset, and every
// amount also has its *seed equivalent* (`equiv`: how much of the traced amount it stands
// for, in the seed asset): shares, sizes and "hide small flows" use the equivalent, labels
// use the amount in its own asset. For Bitcoin both are the same number of sats.
//
// Where the models differ it is explicit here:
// - Bitcoin has outputs (`vout`, coins, `seed_outputs`, change); account chains do not.
// - Account traces have assets and an allocation rule; after a swap the value continues in
//   another asset at the same address. A swap is drawn as its own node between the address
//   in the asset given and the same address in the asset received (so the graph stays a
//   left-to-right flow): "swapped 100,000 USDT for 33.3 ETH via …". An address that holds
//   traced funds in two assets is therefore two nodes (one per asset), as the engine
//   replays it per asset.
// - Backward account traces draw the traced payment itself (sender → recipient) at the
//   right end, so every source is linked to the start.
// - A transfer into a bridge that the report has a record for (forward account traces) is
//   drawn on as a cross-chain link: a line from the bridge to a point for who receives on the
//   other chain, with how far that is known (`lib/cross.ts`). That point is not an address of
//   this chain: it has no address here, only `cross`.

import type {
  AccountChain,
  AccountGraphEdge,
  AccountTraceView,
  Address,
  AllocationRule,
  Asset,
  ArrivalOutcome,
  BridgeOutcome,
  Chain,
  Claim,
  Confidence,
  Direction,
  EntityCategory,
  FlowRole,
  GraphNode,
  LabelNotesView,
  LabelView,
  LeadKind,
  ListingView,
  NodeKind,
  StartPayersView,
  SwapVaultView,
  TraceView,
} from "../api/types";
import { NATIVE } from "./assets";
import { type CrossFacts, type CrossStatus, bridgedAmount, crossFacts, crossLabel, sentAcross } from "./cross";
import { formatShare, formatUnitsShort, shortId, tokenSymbol } from "./format";
import { calledInDocument } from "./documented";
import { leadKindExplanation, leadKindName, leadTitle } from "./meaning";
import { REST_LABELLED, labelledStopKind, labelledStopTitle, plainStopTitle, busyTitle, isBatchPayer, isBusyOnly, isPlainContract, possiblyTitle, possiblyWords, stopWords } from "./leadNames";
import { listedTitle, nameInTitle, quoted, shortLabel, unlistedTitle } from "./names";
import { categoryName } from "./meaning";
import { quiet } from "./quiet";
import { href } from "./route";
import { type SwappedEnd, asSwapped } from "./swaps";

export interface MAsset {
  /** As shown (`tokenSymbol`). */
  symbol: string;
  decimals: number;
  /** Token contract; null for the native coin. */
  contract: string | null;
  /** The symbol as the token's contract gives it, where the one shown is cut or changed. */
  full?: string;
}

export const BTC: MAsset = { symbol: "BTC", decimals: 8, contract: null };

/** How a transfer relates to the trace. `swap`: value exchanged into another asset; `seed`:
 * the traced payment itself (drawn at the end of backward account traces); `bridge`: a
 * cross-chain link, not a transfer of this chain. */
/** Likely change that may be one of two shares instead: `split`, the shares in percent (ADR-0144). */
export type SplitRole = Extract<FlowRole, { role: "change" }> & { split?: [number, number] };
export type MRole = SplitRole | Exclude<FlowRole, { role: "change" }> | { role: "swap"; equal?: number } | { role: "seed" } | { role: "bridge"; status: CrossStatus };

/** One transfer into a bridge: the lead at the bridge (index into `Trace.leads`) and which of
 * its `bridgeExits`. */
export interface MCrossRef {
  lead: number;
  exit: number;
}

/** The point a cross-chain link leads to: who receives on the other chain, as far as known,
 * and the transfers into the bridge recorded for them. */
export interface MCross extends CrossFacts {
  links: MCrossRef[];
}

export interface MNodeLead {
  /** Index into `Trace.leads` (the main lead here: an endpoint, else the largest). */
  index: number;
  kind: LeadKind;
  title: string;
  confidence: Confidence;
  /** Seed equivalent of every lead at this node. */
  equiv: bigint;
  /** Other leads at the same node. */
  others: number[];
  /** It is a contract no label names (`isPlainContract`). */
  contract?: boolean;
  /** It is a busy wallet, or one that pays many people, nobody has named: it need not be a service (`isBusyOnly`). */
  busy?: boolean;
  /** A coin a swap service credited: drawn as that service's, not as money still held (`MLead.swapped`). */
  swapped?: boolean;
}

/** What a point's lead is beyond its kind: a contract, or a busy wallet, that nobody has named. */
function endMarks(l: MLead | undefined): Pick<MNodeLead, "contract" | "busy" | "swapped"> {
  if (l?.swapped) return { swapped: true };
  if (!l || l.kind.kind !== "endpoint") return {};
  return isPlainContract(l) ? { contract: true } : isBusyOnly(l) ? { busy: true } : {};
}

export interface MSwap {
  txid: string;
  /** "Example DEX (DEX)" or a verified contract name, as the report names it. */
  via: string;
  /** Contracts the traced value went to and came from in the swap. */
  contracts: string[];
  gave: { asset: MAsset; amount: bigint }[];
  got: { asset: MAsset; amount: bigint }[];
}

export interface MNode {
  id: string;
  /** The trace's chain (the chain of a `remote` point is in `cross`). */
  chain: Chain;
  kind: NodeKind | "swap" | "remote";
  /** An address of the trace's chain; null for a swap, a transaction and a `remote` point. */
  address: string | null;
  txid: string | null;
  label: string;
  seed: boolean;
  hop: number;
  entity: string | null;
  category: EntityCategory | null;
  confidence: Confidence | null;
  lead: MNodeLead | null;
  /** The node's asset; null for a swap (two assets). */
  asset: MAsset | null;
  /** Traced value in, out and ending here (leads), in the node's own asset. */
  amountIn: bigint;
  amountOut: bigint;
  leadAmount: bigint;
  /** The same as seed equivalents. */
  equivIn: bigint;
  equivOut: bigint;
  swap?: MSwap;
  /** A `remote` point: the other end of cross-chain links. */
  cross?: MCross;
  /** Drawn from a trace the person followed on from a point (ADR-0074): its number on the board. */
  followed?: number;
}

export interface MEdge {
  id: string;
  /** Node ids (graph). */
  source: string;
  target: string;
  /** Account chains: the addresses on chain (into a swap: the contract paid). */
  from?: string;
  to?: string;
  txid: string;
  hop: number;
  time: number | null;
  asset: MAsset;
  amount: bigint;
  equiv: bigint;
  /** Account chains: part of `amount` that is traced funds whatever the rule (null: not
   * known, Bitcoin or an older report). */
  certain?: bigint | null;
  role: MRole;
  peel: boolean;
  note: string | null;
  mixed_in: string | null;
  /** The payment the trace starts from, taken over from an earlier trace that counted only a share of
   * it: `amount` is that share, never what the transaction moved. */
  carried?: boolean;
  /** A cross-chain link (`role.role === "bridge"`): the transfer into the bridge it stands for. */
  cross?: MCrossRef;
  /** Drawn from a trace the person followed on from a point (ADR-0074): its number on the board. */
  followed?: number;
}

/** A transfer into a bridge on the way to a lead, and what the bridge recorded for it
 * (account chains, forward; ADR-0025). */
export interface MBridgeExit {
  txid: string;
  from: string;
  asset: MAsset;
  /** Traced part of the transfer. */
  amount: bigint;
  /** The whole transfer. */
  transferAmount: bigint;
  outcome: BridgeOutcome;
  /** Read on the chain the deposit went to (ADR-0026). */
  arrival: ArrivalOutcome | null;
}

export interface MLead {
  kind: LeadKind;
  /** Its name in every list, heading and report (`lib/leadNames.ts`): the engine's title, or
   * the words for a stop at a labelled address or a label on an end found by behaviour. */
  title: string;
  /** The same in the Standard level's plain words, where they differ ("the trace stops after
   * 3 steps" for "hop limit reached"); read through `leadName`. */
  plain?: string;
  /** Not followed past this address (a limit), and a label names it: the label. Not an end by
   * the trace's rules; said as "stopped at a labelled address", in the label's colour. */
  stopLabel?: MLabelSeen | null;
  /** Money still held at an address a label names (never a low-confidence one): the label. */
  restLabel?: MLabelSeen;
  /** A coin a swap service has credited and paid out for, still unspent: whose it is now (`lib/swaps.ts`). */
  swapped?: SwappedEnd;
  /** An end the trace found by behaviour whose address carries a label the trace did not stop
   * on (a low-confidence one): the label, said with its source. The end stays inferred. */
  possibly?: MLabelSeen | null;
  /** That label in words for a sentence: "a low-confidence label calls it Coinbase". */
  possiblySays?: string;
  /** Its address is a listed person's deposit address at a service (ADR-0165): who is listed, and the service. */
  listed?: { person: string; service: string };
  category: EntityCategory | null;
  address: string | null;
  via: string | null;
  txid: string | null;
  /** Bitcoin: the output holding the funds when the lead is one coin. */
  vout?: number | null;
  mixed_in: string | null;
  asset: MAsset;
  amount: bigint;
  equiv: bigint;
  /** Part of `amount` that is traced funds whatever the allocation rule (the rule-independent
   * lower bound, TRACING.md §5; on Bitcoin since ADR-0046); null when not known (older
   * reports). */
  certain?: bigint | null;
  first_time: number | null;
  hops: number;
  confidence: Confidence;
  claim: Claim;
  path: string[];
  /** At a labelled bridge: each transfer into it and the deposit recorded for it. */
  bridgeExits?: MBridgeExit[];
  /** Reached through what is possibly a service's payout chain (ADR-0098): the answer counts it
   * apart from the ends reached another way (ADR-0099). The lead itself is unchanged. */
  pastChain?: boolean;
  /** A lead of a trace the person followed on from a point (ADR-0074): its number on the board. */
  followed?: number;
}

export interface MFlow {
  txid: string;
  hop: number;
  time: number | null;
  from: string | null;
  to: string | null;
  /** Bitcoin coins (txid:vout) the funds moved from and to. */
  from_coin?: string | null;
  to_coin?: string | null;
  asset: MAsset;
  amount: bigint;
  equiv: bigint;
  /** Account chains: the whole transfer as on chain (the traced part is `amount`). */
  transfer: bigint | null;
  /** Account chains: part of `amount` that is traced funds whatever the rule. */
  certain?: bigint | null;
  role: MRole;
  peel: boolean;
  note: string | null;
  mixed_in: string | null;
}

export interface MSmallBranch {
  txid: string;
  /** Bitcoin: the coin's output (null backward). */
  vout: number | null;
  address: string | null;
  asset: MAsset;
  amount: bigint;
  /** The same in the traced asset. */
  equiv: bigint;
  hop: number;
  /** Unknown (null) for account traces: the report does not record it. */
  mixed_in: string | null;
}

export interface MLabelSeen {
  address: string;
  entity: string;
  category: EntityCategory;
  claim: Claim;
}

/** One start of a trace: a Bitcoin output or the payment to one address, or what an account
 * transaction paid one address. A trace has one, or several with one accounting (ADR-0095). */
export interface MStart {
  txid: string;
  /** Bitcoin: the output, where the start is one output (null for a payment of several). */
  vout: number | null;
  /** Who was paid. */
  address: string | null;
  /** Account chains: who paid (the first sender the report names). */
  from: string | null;
  /** As on chain. */
  amount: bigint;
  /** The part of it that is traced (less when continuing with a share). */
  traced: bigint;
  time: number | null;
  /** Who paid the transaction, as the view gives it: every address, where there is more than
   * one. Absent in Bitcoin traces made before it was kept. */
  payers?: StartPayersView | null;
}

export interface Trace {
  chain: Chain;
  direction: Direction;
  /** As the report writes it ("txid:vout", "hash → address (USDT)"). */
  seed: string;
  seedAsset: MAsset;
  seedAmount: bigint;
  /** Every start, the first one first: one, or several (ADR-0095). */
  starts: MStart[];
  /** What shares are shares of: the traced amount less what one start paid into another
   * (the `at_start` leads, as seed equivalents), so that the real ends add up to the whole.
   * The traced amount itself in a trace from one start. */
  shareBase: bigint;
  minAmount: bigint;
  /** The rule as the report names it ("pro-rata", "fifo", …). */
  allocation: string;
  rule: AllocationRule;
  leads: MLead[];
  flows: MFlow[];
  labelsSeen: MLabelSeen[];
  /** Labels of the addresses the trace starts at, where its record has none (the view's
   * `label_notes`): labels, never findings. */
  startLabels: MLabelSeen[];
  /** The dates the sources of the trace's sanctions labels list their addresses. */
  listings: ListingView[];
  /** Each label the trace shows as the label data records it (the view's `label_notes`,
   * ADR-0083): who stands behind it and its caution. Absent in traces saved before it. */
  labelRecords?: { address: string; label: LabelView }[];
  smallBranches: MSmallBranch[];
  fees: bigint;
  belowThreshold: bigint;
  /** Account replay corrections counted twice (TRACING.md §4); 0 for Bitcoin. */
  overAllocated: bigint;
  config: {
    maxHops: number;
    checkAddresses: boolean;
    seedShare: bigint | null;
    mixedIn: string | null;
    continuedFrom: string | null;
  };
  graph: { nodes: MNode[]; edges: MEdge[] };
  generatedAt?: number;
  source: { kind: "bitcoin"; view: TraceView } | { kind: "account"; view: AccountTraceView };
}

// ---- labels the record does not carry ---------------------------------------------------------

/** The labels on the addresses a trace back came through first, where the record leaves them out: traced back
 * from a whole transaction, those that paid it are the engine's start, whose labels it does not report. */
function payerLabels(direction: Direction, notes: LabelNotesView | null | undefined, seen: readonly MLabelSeen[]): MLabelSeen[] {
  if (direction !== "backward") return [];
  return (notes?.senders ?? [])
    .map((l) => ({ address: l.address.value, entity: l.entity, category: l.category, claim: l.claim }))
    .filter((l) => !seen.some((s) => s.address === l.address));
}

function startLabels(notes: LabelNotesView | null | undefined): MLabelSeen[] {
  return (notes?.start ?? []).map((l) => ({ address: l.address.value, entity: l.entity, category: l.category, claim: l.claim }));
}

/** The start's points named by their label where the record names them not at all (a backward
 * trace's start, which the engine never looks up), as the graph names a
 * labelled point it passed: by the label's name, with its category and confidence. */
function withStartLabels(nodes: MNode[], labels: MLabelSeen[]): MNode[] {
  if (labels.length === 0) return nodes;
  const by = new Map(labels.map((l) => [l.address, l]));
  return nodes.map((n) => {
    const l = n.address && !n.entity ? by.get(n.address) : undefined;
    if (!l || l.claim.kind === "fact") return n;
    return { ...n, entity: l.entity, category: l.category, confidence: l.claim.confidence, label: l.entity || n.label };
  });
}

/** A listed person's deposit address at a service in every picture (ADR-0165): the listing's colour and icon, and it opens the name. */
function withListed(nodes: MNode[], notes: LabelNotesView | null | undefined): MNode[] {
  return nodes.map((n) => {
    const at = listedAt(notes, n.address);
    if (!at) return n;
    const name = `Sanctioned person at ${at.service}`;
    return { ...n, entity: name, label: name, category: "sanctioned" };
  });
}

// ---- one name for one end (lib/leadNames.ts) ---------------------------------------------------

/** A lead's name on screen: the plain words at the Standard level, the exact ones at Advanced. */
export function leadName(l: Pick<MLead, "title" | "plain">, advanced: boolean): string {
  return advanced ? l.title : (l.plain ?? l.title);
}

/** A point no label names, under the name its case's own document gives it, said as that document's. */
function calledLabel(seed: string, n: { address: string | null; entity: string | null }): string | null {
  const says = n.entity ? null : calledInDocument(seed, n.address);
  return says && `“${says.called}” (${says.paper})`;
}

/** Leads at a listed person's deposit address at a service say the listing first, wherever their name is printed. */
/** The listed person and the service at `address`, where the label data calls it that person's deposit address there.
 * Only while the listing is in force: one that ended is told with its dates (`listingNotes`), never as the end's name. */
export function listedAt(notes: LabelNotesView | null | undefined, address: string | null): { person: string; service: string } | null {
  const person = notes?.listings?.find((x) => x.address === address && !x.listed_to)?.entity;
  const service = notes?.labels?.find((x) => x.address === address && x.label.category !== "sanctioned" && /^(customer )?deposit address/.test(x.label.role ?? ""))?.label.entity;
  return person && service ? { person, service } : null;
}

function sayListed(leads: MLead[], notes: LabelNotesView | null | undefined): MLead[] {
  if (!notes?.listings?.length) return leads;
  return leads.map((l) => {
    const listed = l.category === "sanctioned" ? null : listedAt(notes, l.address);
    if (!listed) return l;
    const plain = l.plain === undefined ? {} : { plain: listedTitle(listed.person, l.plain) };
    return { ...l, listed, title: listedTitle(listed.person, l.title), ...plain };
  });
}

/** Names every lead once, from the trace's own record: a stop at a labelled address, a label on
 * an end found by behaviour, a limit in plain words. Nothing but the names changes. */
function nameLeads(
  direction: Direction,
  maxHops: number,
  leads: MLead[],
  seen: MLabelSeen[],
  records: { address: string; label: LabelView }[],
): MLead[] {
  const labels = new Map(seen.filter((l) => l.entity && l.claim.kind !== "fact").map((l) => [l.address, l]));
  return leads.map((l) => {
    const label = l.address ? labels.get(l.address) : undefined;
    if (l.kind.kind === "unexplored" && !isAtStart(l)) {
      if (label)
        return {
          ...l,
          stopLabel: label,
          title: labelledStopTitle(direction, label, l.kind.stop),
          plain: labelledStopTitle(direction, label, l.kind.stop),
        };
      const plain = plainStopTitle(direction, l.kind, maxHops);
      return plain ? { ...l, plain } : l;
    }
    if (l.kind.kind === "at_rest" && label && label.claim.kind !== "fact" && label.claim.confidence !== "low")
      return { ...l, restLabel: label, title: `${REST_LABELLED} ${shortLabel(label.entity)}`, plain: `${REST_LABELLED} ${shortLabel(label.entity)}` };
    const byBehaviour = l.kind.kind === "endpoint" && l.claim.kind === "inference" && (l.category === null || l.category === "unknown_service");
    const busy = busyTitle(l);
    if (busy && !label) return { ...l, title: `${busy}, owner unknown` };
    if (byBehaviour && label) {
      const record = label.claim.kind === "attribution" ? (records.find((r) => r.address === label.address && r.label.pack === (label.claim as { source: string }).source)?.label ?? null) : null;
      return { ...l, possibly: label, possiblySays: possiblyWords(label, record), title: possiblyTitle(busy ?? l.title, label, record) };
    }
    return l;
  });
}

/** Said after "likely change" where the address the output paid is also one of the trace's ends
 * (a service found by its behaviour or named by a label): both findings in one line, since the
 * change rule reads one transaction's shape and the end rule the address, and neither rules the
 * other out. Empty where the two do not meet. */
export function changeAlsoEnd(t: Pick<Trace, "leads">, role: { role: string }, to: string | null | undefined): string {
  if (role.role !== "change" || !to) return "";
  const end = t.leads.find((l) => l.kind.kind === "endpoint" && l.address === to);
  if (!end) return "";
  const conf = end.claim.kind === "fact" ? "" : `, ${end.claim.confidence} confidence`;
  return `; the same address is also an end of this trace (${end.title}${conf}): two findings about one address, by different rules`;
}

/** A lead's kind in a word or two, for lists and tables: a stop at a labelled address is called
 * that, never only "Not followed". */
export function leadKind(t: Pick<Trace, "chain" | "direction">, l: Pick<MLead, "kind" | "stopLabel" | "swapped">): string {
  if (l.swapped) return "Swapped";
  return l.stopLabel ? labelledStopKind(t.direction) : leadKindName(l.kind, t.chain);
}

/** What a lead's kind means, in a sentence or two (the details and the Story's end). */
export function leadMeaning(t: Pick<Trace, "chain" | "direction">, l: MLead, plain = false): string {
  // At the Standard level a limit is said without the trade's words (the exact ones at Advanced
  // and in reports).
  if (plain && !l.stopLabel && l.kind.kind === "unexplored" && !isAtStart(l) && (l.kind.stop.reason === "hop_limit" || l.kind.stop.reason === "budget"))
    return `The trace did not ${t.direction === "backward" ? "trace this money further back" : "follow this money further"} (${stopWords(l.kind.stop)}). That is a limit of the trace, not a place the money ${t.direction === "backward" ? "came from" : "ended"}.`;
  if (l.stopLabel && l.kind.kind === "unexplored") {
    const s = l.stopLabel;
    const conf = s.claim.kind === "fact" ? "" : `, ${s.claim.confidence} confidence`;
    const back = t.direction === "backward";
    return `${back ? "These funds came from" : "These funds reached"} an address labelled ${quoted(s.entity)} (${categoryName(s.category).toLowerCase()}${conf}; a label, not a finding), and the trace did not ${back ? "trace them further back" : "follow them further"} (${stopWords(l.kind.stop)}). The trace stopped here; by its rules this is not an end, so the funds may have ${back ? "come from further back" : "moved on"}.`;
  }
  const across = t.direction === "forward" && l.category !== "bridge" ? sentAcross(l) : null;
  if (across)
    return `The funds were paid to a contract, which sent ${across === "all" ? "them" : "a part of them"} on to another chain through a bridge in the same transaction: the bridge's record names who receives there, and that chain shows the delivery.${across === "part" ? " What it did with the rest is not followed." : ""}`;
  if (l.kind.kind === "endpoint" && isBatchPayer(l))
    return "The trace stopped here because the wallet that has this money pays many people, one batch after another. What it pays belongs to the people it pays, so its later payments do not show where this money went. Nobody has named its owner. A company such as an exchange may run it. It can also be one person dividing their own money, which this check holds back where it can see it, but cannot rule out.";
  if (l.kind.kind === "endpoint" && isBusyOnly(l))
    return `The trace stopped here because ${l.claim.kind === "inference" && l.claim.heuristic === "service.same_wallet" ? "a busy wallet spent this money together with its own" : `the funds ${t.direction === "backward" ? "came from" : "reached"} a busy wallet`}. Many people's money may pass through it, so its later payments do not show where this money went. Nobody has named its owner: a service such as an exchange may run it, or one very active person or company.`;
  return leadKindExplanation(l.kind, l.category, t.direction, t.chain, l.title, l.claim);
}

// ---- several starts (ADR-0095) ----------------------------------------------------------------

/** The most starts one trace takes (`ct_trace::btc::MAX_STARTS`). */
export const MAX_STARTS = 200;

/** Money of one start that reached a payment that is itself another start: counted at that
 * start and followed from there. Not an end of the trace and not a limit of it. */
export function isAtStart(l: { kind: LeadKind }): boolean {
  return l.kind.kind === "unexplored" && l.kind.stop.reason === "at_start";
}

/** A trace from several starts. */
export function severalStarts(t: Trace): boolean {
  return t.starts.length > 1;
}

/** What the starts count twice: the sum of the `at_start` leads, in the seed asset. */
export function countedTwice(t: Trace): bigint {
  return t.seedAmount - t.shareBase;
}

/** What a start point of the graph stands for: the traced amount in a trace from one start; in a
 * trace from several, what the starts at this point (its address, or its transaction on
 * Bitcoin) trace. */
export function seedAmountAt(t: Trace, n: { kind: string; address: string | null; txid: string | null }): bigint {
  if (!severalStarts(t)) return t.seedAmount;
  const mine = t.starts.filter((s) => (n.address !== null ? s.address === n.address : n.txid !== null && s.txid === n.txid));
  return mine.reduce((sum, s) => sum + s.traced, 0n);
}

/** The seed as a saved file's name takes it: as the report writes it, or, for a trace from
 * several starts, the first start's transaction and how many starts ("<txid> 3starts"). */
export function fileSeed(t: Trace): string {
  return severalStarts(t) ? `${t.starts[0]!.txid} ${t.starts.length}starts` : t.seed;
}

/** A lead's share of the traced amount as text, of `shareBase`; null for money counted at
 * another start, which has an amount and no share. */
export function leadShare(t: Trace, l: { kind: LeadKind; equiv: bigint }): string | null {
  return isAtStart(l) ? null : formatShare(l.equiv, t.shareBase);
}

function shareBaseOf(seedAmount: bigint, leads: MLead[]): bigint {
  const twice = leads.reduce((s, l) => (isAtStart(l) ? s + l.equiv : s), 0n);
  return twice > 0n && twice < seedAmount ? seedAmount - twice : seedAmount;
}

/** The starts of a Bitcoin trace: the seed text names each ("N starts: txid:vout; txid →
 * address"), the seed outputs give their amounts. One start otherwise, of every seed output. */
function btcStarts(r: TraceView["report"]): MStart[] {
  const outs = r.seed_outputs;
  const one = (list: typeof outs, txid: string, vout: number | null, address: string | null): MStart => ({
    txid,
    vout,
    address: address ?? list[0]?.address?.value ?? null,
    from: null,
    amount: list.reduce((s, o) => s + big(o.amount), 0n),
    traced: list.reduce((s, o) => s + big(o.traced !== undefined && o.traced !== 0 ? o.traced : o.amount), 0n),
    time: list.find((o) => o.time !== null)?.time ?? null,
  });
  const m = /^\d+ starts: (.+)$/.exec(r.seed);
  if (m) {
    const parts = m[1]!.split("; ").map((part) => {
      const out = /^([0-9a-fA-F]{64}):(\d+)$/.exec(part);
      if (out) {
        const list = outs.filter((o) => o.txid === out[1] && o.vout === Number(out[2]));
        return list.length > 0 ? one(list, out[1]!, Number(out[2]), null) : null;
      }
      const pay = /^([0-9a-fA-F]{64}) → (\S+)$/.exec(part);
      if (pay) {
        const list = outs.filter((o) => o.txid === pay[1] && o.address?.value === pay[2]);
        return list.length > 0 ? one(list, pay[1]!, list.length === 1 ? list[0]!.vout : null, pay[2]!) : null;
      }
      return null;
    });
    if (parts.every((x) => x !== null)) return parts as MStart[];
    // A seed text this does not read (a trail cut short): each seed output is a start.
    return outs.map((o) => one([o], o.txid, o.vout, null));
  }
  const first = outs[0];
  if (!first) return [];
  const same = outs.every((o) => o.address?.value === first.address?.value);
  return [{ ...one(outs, first.txid, outs.length === 1 ? first.vout : null, null), address: same ? (first.address?.value ?? null) : null }];
}

/** A point's lead without the money counted at another start: that money is not an end at the
 * point, it goes on from the start it reached. */
function withoutAtStart(lead: MNodeLead | null, leads: MLead[]): MNodeLead | null {
  if (!lead) return null;
  const all = [lead.index, ...lead.others];
  const real = all.filter((i) => leads[i] && !isAtStart(leads[i]!));
  if (real.length === all.length) return lead;
  if (real.length === 0) return null;
  const named = (l: MLead) => l.kind.kind === "endpoint" || l.kind.kind === "mined" || l.kind.kind === "burned";
  const main = real.reduce((a, b) => {
    const [x, y] = [leads[a]!, leads[b]!];
    return (named(y) && !named(x)) || (named(y) === named(x) && y.equiv > x.equiv) ? b : a;
  });
  const l = leads[main]!;
  return {
    index: main,
    kind: l.kind,
    title: l.title,
    confidence: l.confidence,
    equiv: real.reduce((s, i) => s + leads[i]!.equiv, 0n),
    ...endMarks(l),
    others: real.filter((i) => i !== main).sort((a, b) => a - b),
  };
}

// ---- Bitcoin -------------------------------------------------------------------------------

const big = (n: number | string | null | undefined): bigint => BigInt(n ?? 0);

/** An end the trace knew only as a busy wallet, as the vault its own payments show it to be. The payments were
 * read beside the trace, so its record, and with it "Check secondary source", knows nothing of them: said in the evidence. */
function asVault(l: MLead, v: SwapVaultView): MLead {
  if (v.claim.kind !== "inference") return l;
  const evidence = [...v.claim.evidence, "those payments were read beside the trace: “Check secondary source” does not check them"];
  return { ...l, title: v.title, category: "bridge", confidence: v.claim.confidence, claim: { ...v.claim, evidence } };
}

export function fromBtc(view: TraceView): Trace {
  const r = view.report;
  const recorded: MLabelSeen[] = r.labels_seen.map((l) => ({ address: l.address.value, entity: l.entity, category: l.category, claim: l.claim }));
  const payers = payerLabels(r.direction, view.label_notes, recorded);
  const labelsSeen = [...payers, ...recorded];
  const unnamed: MLead[] = r.leads.map((l) => ({
    kind: l.kind,
    title: leadTitle(l.title, l.kind),
    category: l.category,
    address: l.address?.value ?? null,
    via: l.via?.value ?? null,
    txid: l.txid,
    vout: l.vout,
    mixed_in: l.mixed_in ?? null,
    asset: BTC,
    amount: big(l.amount),
    equiv: big(l.amount),
    certain: l.certain === undefined ? null : big(l.certain),
    first_time: l.first_time,
    hops: l.hops,
    confidence: l.confidence,
    claim: l.claim,
    path: l.path,
  }));
  const leads = sayListed(nameLeads(r.direction, r.config.max_hops, unnamed, labelsSeen, view.label_notes?.labels ?? []), view.label_notes);
  for (const s of view.swaps ?? []) for (const i of s.leads) if (leads[i]) leads[i] = asSwapped(leads[i], s);
  // A busy end whose own payments show a swap network's vault is said as that everywhere (ADR-0148).
  for (const v of view.swap_vaults ?? []) for (const i of v.leads ?? []) if (leads[i]) leads[i] = asVault(leads[i], v);
  const vaultAt = (address: string | null) => view.swap_vaults?.find((v) => v.address === address);
  const splits = new Map((view.splits ?? []).map((s) => [s.txid, s.percent]));
  const roleOf = (txid: string, role: FlowRole): MRole => (role.role === "change" && splits.has(txid) ? { ...role, split: splits.get(txid)! } : role);
  if (r.direction === "forward")
    for (const i of new Set((view.payout_chains ?? []).flatMap((c) => c.leads))) if (leads[i]) leads[i] = { ...leads[i], pastChain: true };
  // A busy wallet nobody has named is called that on the graph too, not by the engine's "Likely service" (ADR-0138).
  const busyName = (n: GraphNode): string | null => {
    const l = n.lead ? leads[n.lead.index] : undefined;
    return l && endMarks(l).busy && (n.category === null || n.category === "unknown_service") ? busyTitle(l) : null;
  };
  const node = (n: GraphNode): MNode => ({
    id: n.id,
    chain: "bitcoin",
    kind: n.kind,
    address: n.address,
    txid: n.txid,
    label: vaultAt(n.address)?.title.split(": ")[0] ?? calledLabel(r.seed, n) ?? busyName(n) ?? n.label,
    seed: n.seed,
    hop: n.hop,
    entity: vaultAt(n.address)?.title ?? (busyName(n) ? leads[n.lead!.index]!.title : n.entity),
    category: vaultAt(n.address) ? "bridge" : n.category,
    confidence: n.confidence,
    lead: withoutAtStart(
      n.lead
        ? {
            index: n.lead.index,
            kind: n.lead.kind,
            title: leads[n.lead.index]?.title ?? n.lead.title,
            confidence: leads[n.lead.index]?.confidence ?? n.lead.confidence,
            equiv: big(n.lead.amount),
            ...endMarks(leads[n.lead.index]),
            others: n.lead.others,
          }
        : null,
      leads,
    ),
    asset: BTC,
    amountIn: big(n.amount_in),
    amountOut: big(n.amount_out),
    leadAmount: withoutAtStart(n.lead ? { ...n.lead, equiv: big(n.lead.amount) } : null, leads)?.equiv ?? 0n,
    equivIn: big(n.amount_in),
    equivOut: big(n.amount_out),
  });
  return {
    chain: "bitcoin",
    direction: r.direction,
    seed: r.seed,
    seedAsset: BTC,
    seedAmount: big(r.seed_amount),
    starts: btcStarts(r).map((s) => ({ ...s, payers: view.start_payers?.find((p) => p.tx === s.txid) ?? null })),
    shareBase: shareBaseOf(big(r.seed_amount), leads),
    minAmount: big(r.min_amount),
    allocation: r.allocation,
    rule: "pro_rata",
    leads,
    flows: r.flows.map((f, i) => ({
      txid: f.txid,
      hop: f.hop,
      time: f.time,
      from: f.from?.value ?? null,
      to: f.to?.value ?? null,
      from_coin: f.from_coin,
      to_coin: f.to_coin,
      asset: BTC,
      amount: big(f.amount),
      equiv: big(f.amount),
      transfer: typeof view.output_values?.[i] === "number" ? big(view.output_values[i]) : null,
      role: roleOf(f.txid, f.role),
      peel: f.peel,
      note: f.note,
      mixed_in: f.mixed_in ?? null,
    })),
    labelsSeen,
    startLabels: startLabels(view.label_notes),
    listings: view.label_notes?.listings ?? [],
    labelRecords: view.label_notes?.labels ?? [],
    smallBranches: (r.small_branches ?? []).map((b) => ({
      txid: b.txid,
      vout: b.vout,
      address: b.address?.value ?? null,
      asset: BTC,
      amount: big(b.amount),
      equiv: big(b.amount),
      hop: b.hop,
      mixed_in: b.mixed_in,
    })),
    fees: big(r.stats.fees),
    belowThreshold: big(r.stats.below_threshold),
    overAllocated: 0n,
    config: {
      maxHops: r.config.max_hops,
      checkAddresses: r.config.check_addresses,
      seedShare: r.config.seed_share !== null && r.config.seed_share !== undefined ? big(r.config.seed_share) : null,
      mixedIn: r.config.mixed_in ?? null,
      continuedFrom: r.config.continued_from ?? null,
    },
    graph: {
      nodes: withListed(withStartLabels(view.graph.nodes.map(node), [...startLabels(view.label_notes), ...payers]), view.label_notes),
      edges: view.graph.edges.map((e) => ({
        id: e.id,
        source: e.source,
        target: e.target,
        txid: e.txid,
        hop: e.hop,
        time: e.time,
        asset: BTC,
        amount: big(e.amount),
        equiv: big(e.amount),
        role: roleOf(e.txid, e.role),
        peel: e.peel,
        note: e.note,
        mixed_in: null,
      })),
    },
    generatedAt: view.generated_at,
    source: { kind: "bitcoin", view },
  };
}

// ---- Ethereum and Tron ---------------------------------------------------------------------

export function asset(a: Asset): MAsset {
  const symbol = tokenSymbol(a.symbol);
  return { symbol, decimals: a.decimals, contract: a.contract?.value ?? null, ...(symbol === a.symbol ? {} : { full: a.symbol }) };
}

/** Same asset (native coins have no contract). */
export function assetKey(a: { contract: string | null }): string {
  return a.contract ?? "";
}

const addr = (a: Address | null | undefined): string | null => a?.value ?? null;

/** The prefix of the note the engine writes on the payment into a swap. */
const SWAP_NOTE = "swapped via ";

/** A swap found in the report's graph: the edges of what was given and what was received. */
interface SwapParts {
  id: string;
  txid: string;
  address: string;
  via: string;
  gave: AccountGraphEdge[];
  got: AccountGraphEdge[];
}

function findSwaps(view: AccountTraceView): SwapParts[] {
  const edges = view.graph.edges;
  const forward = view.report.direction === "forward";
  const out: SwapParts[] = [];
  const add = (txid: string, address: string, via: string, gave: AccountGraphEdge[], got: AccountGraphEdge[]) => {
    if (gave.length === 0 || got.length === 0) return;
    const id = `swap:${txid}:${address}`;
    const s = out.find((x) => x.id === id);
    if (s) {
      for (const e of gave) if (!s.gave.includes(e)) s.gave.push(e);
      for (const e of got) if (!s.got.includes(e)) s.got.push(e);
    } else out.push({ id, txid, address, via, gave: [...gave], got: [...got] });
  };
  if (forward) {
    // Traced funds paid to a contract that swapped (`swap` on the edge; reports saved before
    // it existed say so in the note), and that transaction paid the address another asset.
    for (const e of edges) {
      const legacy = !e.swap && e.note?.startsWith(SWAP_NOTE);
      if (e.role.role !== "payment" || !(e.swap || legacy)) continue;
      const got = edges.filter((x) => x.role.role === "swap" && x.tx_hash === e.tx_hash && x.target === e.source);
      const via = e.swap
        ? (e.swap.name ?? `contract ${shortId(e.swap.contract.value, 8, 6)}`)
        : (e.note ?? "").slice(SWAP_NOTE.length);
      add(e.tx_hash, e.source, via, [e], got);
    }
  } else {
    // Backward: what the address gave (role swap), and the funds it got in the same
    // transaction in another asset (role source).
    for (const e of edges) {
      if (e.role.role !== "swap") continue;
      const got = edges.filter(
        (x) =>
          x.role.role === "source" &&
          x.tx_hash === e.tx_hash &&
          x.target === e.source &&
          assetKey(asset(x.asset)) !== assetKey(asset(e.asset)),
      );
      // Named from the contract that paid out (a labelled pool), else the one paid.
      const named = (id: string | undefined) => (id ? view.graph.nodes.find((n) => n.id === id)?.entity : undefined);
      const via =
        e.swap?.name ?? named(got[0]?.source) ?? named(e.target) ?? `contract ${shortId(e.target, 8, 6)}`;
      add(e.tx_hash, e.source, via, [e], got);
    }
  }
  return out;
}

/** Where the money of a start was mixed in the earlier trace it was carried over from: the settings
 * say it for the first start only (`AccountTraceConfig::mixed_in`). */
function startMixing(r: AccountTraceView["report"], x: MStart): string | null {
  return x.txid === (r.seed_tx ?? x.txid) ? (r.config.mixed_in ?? null) : null;
}

const nativeOf = (chain: AccountChain): MAsset => ({ ...NATIVE[chain], contract: null });

export function fromAccount(view: AccountTraceView): Trace {
  const r = view.report;
  const chain = r.chain;
  const forward = r.direction === "forward";
  const seedAsset = asset(r.seed_asset);
  // The report names the seed transfer (older saved reports only in the seed text).
  const seedParts = /^(\S+) → (\S+)/.exec(r.seed);
  const seedHash = r.seed_tx ?? seedParts?.[1] ?? "";
  const recipient = r.seed_to?.value ?? seedParts?.[2] ?? "";
  // Every start: several where the report lists them (ADR-0095), else the one it names.
  const starts: MStart[] =
    r.starts && r.starts.length > 1
      ? r.starts.map((x) => ({
          txid: x.tx,
          vout: null,
          address: x.to.value,
          from: x.from.value,
          amount: big(x.amount),
          traced: big(x.traced),
          time: x.time,
        }))
      : [
          {
            txid: seedHash,
            vout: null,
            address: recipient || null,
            from: r.seed_from?.value ?? null,
            amount: big(r.seed_transfer_amount ?? r.seed_amount),
            traced: big(r.seed_amount),
            time: r.seed_time ?? null,
          },
        ];
  for (const s of starts) s.payers = view.start_payers?.find((p) => p.tx === s.txid) ?? null;
  const several = starts.length > 1;

  // Poison: every amount is an upper bound (ADR-0012), whatever the report says about the
  // funds being mixed. An amount the report calls an on-chain fact is shown as what it is.
  const poison = r.config.rule === "poison";
  const claimOf = (c: Claim, sure = false): Claim =>
    poison && c.kind === "fact" && !sure
      ? {
          kind: "inference",
          heuristic: "allocation.poison",
          confidence: "medium",
          evidence: [
            "Poison rule: every payment made while traced funds were held counts as fully traced, so this amount is an upper bound, not an on-chain fact",
          ],
        }
      : c;
  const certainOf = (v: string | undefined): bigint | null => (v === undefined ? null : big(v));
  const labelsSeen: MLabelSeen[] = r.labels_seen.map((l) => ({ address: l.address.value, entity: l.entity, category: l.category, claim: l.claim }));
  const unnamed: MLead[] = r.leads.map((l) => {
    const certain = certainOf(l.certain);
    const claim = claimOf(l.claim, certain !== null && certain > 0n && certain >= big(l.amount));
    return {
      kind: l.kind,
      title: leadTitle(l.title, l.kind),
      category: l.category,
      address: addr(l.address),
      via: addr(l.via),
      txid: l.tx_hash,
      mixed_in: l.mixed_in ?? null,
      asset: asset(l.asset),
      amount: big(l.amount),
      equiv: big(l.seed_equivalent),
      certain,
      first_time: l.first_time,
      hops: l.hops,
      confidence: claim === l.claim ? l.confidence : "medium",
      claim,
      path: l.path,
      bridgeExits: (l.bridge_exits ?? []).map((e) => ({
        txid: e.tx_hash,
        from: e.from.value,
        asset: asset(e.asset),
        amount: big(e.amount),
        transferAmount: big(e.transfer_amount),
        outcome: e.outcome,
        arrival: e.arrival ?? null,
      })),
    };
  });
  const leads = sayListed(nameLeads(r.direction, r.config.max_hops, unnamed, labelsSeen, view.label_notes?.labels ?? []), view.label_notes);

  // Swaps, and the edges they replace.
  const swaps = findSwaps(view);
  const swapOf = new Map<string, { swap: SwapParts; side: "gave" | "got" }>();
  for (const s of swaps) {
    s.gave.forEach((e) => swapOf.set(e.id, { swap: s, side: "gave" }));
    s.got.forEach((e) => swapOf.set(e.id, { swap: s, side: "got" }));
  }

  // The assets each address holds traced funds in: one node per address and asset.
  const assetsAt = new Map<string, Map<string, MAsset>>();
  const holds = (address: string, a: MAsset) => {
    const m = assetsAt.get(address) ?? assetsAt.set(address, new Map()).get(address)!;
    m.set(assetKey(a), a);
  };
  for (const e of view.graph.edges) {
    const s = swapOf.get(e.id);
    const a = asset(e.asset);
    if (s) holds(s.swap.address, a);
    else {
      holds(e.source, a);
      holds(e.target, a);
    }
  }
  for (const l of leads) if (l.address) holds(l.address, l.asset);
  // Backward: who sent the traced payment (the report says; older saved reports: the
  // sources' first hop, or a lead right there).
  const senders = new Set<string>();
  if (several) {
    // Each start's own payment is drawn below, from its sender to its recipient.
    for (const x of starts) {
      if (!forward && x.from) holds(x.from, seedAsset);
      if (x.address) holds(x.address, seedAsset);
    }
  } else if (!forward && r.seed_from) senders.add(r.seed_from.value);
  else if (!forward) {
    for (const f of r.flows) if (f.hop === 1 && f.role.role === "source") senders.add(f.to.value);
    for (const l of leads) if (l.hops === 0 && l.address && assetKey(l.asset) === assetKey(seedAsset)) senders.add(l.address);
  }
  if (!forward) {
    senders.delete(recipient);
    senders.forEach((s) => holds(s, seedAsset));
  }
  if (recipient) holds(recipient, seedAsset);
  const nodeId = (address: string, a: { contract: string | null }) => {
    const m = assetsAt.get(address);
    if (!m || m.size <= 1) return address;
    return `${address}#${a.contract ?? nativeOf(chain).symbol}`;
  };

  // Nodes.
  const rustNode = new Map(view.graph.nodes.map((n) => [n.id, n]));
  const nodes = new Map<string, MNode>();
  const blank = (id: string, address: string, a: MAsset): MNode => {
    const found = rustNode.get(address);
    // The report's graph names a node after a "Credited without a transfer" lead; the
    // address keeps its own name here (see below).
    const rn = found?.entity?.startsWith("Credited without") ? { ...found, label: shortId(address, 8, 6), entity: null, category: null, confidence: null } : found;
    return {
      id,
      chain,
      kind: "address",
      address,
      txid: null,
      label: calledLabel(r.seed, { address, entity: rn?.entity ?? null }) ?? rn?.label ?? shortId(address, 8, 6),
      seed: false,
      hop: rn?.hop ?? 0,
      entity: rn?.entity ?? null,
      category: rn?.category ?? null,
      confidence: rn?.confidence ?? null,
      lead: null,
      asset: a,
      amountIn: 0n,
      amountOut: 0n,
      leadAmount: 0n,
      equivIn: 0n,
      equivOut: 0n,
    };
  };
  const nodeFor = (address: string, a: MAsset): MNode => {
    const id = nodeId(address, a);
    return nodes.get(id) ?? nodes.set(id, blank(id, address, a)).get(id)!;
  };
  for (const s of swaps) {
    const gave = s.gave.map((e) => ({ asset: asset(e.asset), amount: big(e.amount) }));
    const got = s.got.map((e) => ({ asset: asset(e.asset), amount: big(e.amount) }));
    const contracts = [...new Set([...s.gave.map((e) => e.target), ...s.got.map((e) => e.source)])];
    nodes.set(s.id, {
      id: s.id,
      chain,
      kind: "swap",
      address: null,
      txid: s.txid,
      label: `Swap via ${s.via}`,
      seed: false,
      hop: Math.min(...s.gave.map((e) => e.hop), ...s.got.map((e) => e.hop)),
      entity: null,
      category: null,
      confidence: null,
      lead: null,
      asset: null,
      amountIn: 0n,
      amountOut: 0n,
      leadAmount: 0n,
      equivIn: 0n,
      equivOut: 0n,
      swap: { txid: s.txid, via: s.via, contracts, gave, got },
    });
  }

  // Edges (swap edges re-attached to their swap node).
  const edges: MEdge[] = [];
  for (const e of view.graph.edges) {
    const a = asset(e.asset);
    const s = swapOf.get(e.id);
    let source: MNode;
    let target: MNode;
    if (s && s.side === "gave") {
      source = nodeFor(s.swap.address, a);
      target = nodes.get(s.swap.id)!;
    } else if (s) {
      source = nodes.get(s.swap.id)!;
      target = nodeFor(s.swap.address, a);
    } else {
      source = nodeFor(e.source, a);
      target = nodeFor(e.target, a);
    }
    const amount = big(e.amount);
    const equiv = big(e.seed_equivalent);
    edges.push({
      id: e.id,
      source: source.id,
      target: target.id,
      from: e.source,
      to: e.target,
      txid: e.tx_hash,
      hop: e.hop,
      time: e.time,
      asset: a,
      amount,
      equiv,
      certain: certainOf(e.certain),
      role: s ? { role: "swap", ...(e.swap?.equal ? { equal: e.swap.equal } : {}) } : e.role,
      peel: false,
      note: e.note,
      mixed_in: e.mixed_in,
    });
  }
  // Backward: the traced payment itself, from its sender to the recipient (the start).
  let seedTime: number | null = r.seed_time ?? null;
  if (seedTime === null)
    for (const l of leads) if (l.path[0] === seedHash && l.first_time !== null && l.hops === 0) seedTime = l.first_time;
  if (!forward && several) {
    for (const x of starts) {
      if (!x.from || !x.address) continue;
      const from = nodeFor(x.from, seedAsset);
      const to = nodeFor(x.address, seedAsset);
      edges.push({
        id: `seed|${x.txid}|${x.from}|${x.address}`,
        source: from.id,
        target: to.id,
        from: x.from,
        to: x.address,
        txid: x.txid,
        hop: 0,
        time: x.time,
        asset: seedAsset,
        amount: x.traced,
        equiv: x.traced,
        role: { role: "seed" },
        peel: false,
        note: "One of the payments traced back",
        mixed_in: startMixing(r, x),
        ...(x.traced < x.amount ? { carried: true } : {}),
      });
    }
  } else if (!forward && recipient) {
    const list = [...senders];
    for (const sender of list) {
      const into = r.flows.filter((f) => f.hop === 1 && f.role.role === "source" && f.to.value === sender);
      const here = leads.filter((l) => l.hops === 0 && l.address === sender);
      const share =
        list.length === 1
          ? big(r.seed_amount)
          : into.reduce((s, f) => s + big(f.seed_equivalent), 0n) + here.reduce((s, l) => s + l.equiv, 0n);
      const from = nodeFor(sender, seedAsset);
      const to = nodeFor(recipient, seedAsset);
      edges.push({
        id: `seed|${seedHash}|${sender}|${recipient}`,
        source: from.id,
        target: to.id,
        from: sender,
        to: recipient,
        txid: seedHash,
        hop: 0,
        time: seedTime,
        asset: seedAsset,
        amount: share,
        equiv: share,
        role: { role: "seed" },
        peel: false,
        note: "The payment traced back",
        mixed_in: startMixing(r, starts[0]!),
        ...(starts[0]!.traced < starts[0]!.amount ? { carried: true } : {}),
      });
    }
  }
  for (const e of edges) {
    const s = nodes.get(e.source)!;
    const t = nodes.get(e.target)!;
    s.amountOut += e.amount;
    s.equivOut += e.equiv;
    t.amountIn += e.amount;
    t.equivIn += e.equiv;
    s.hop = Math.min(s.hop, forward ? e.hop - 1 : e.hop);
    t.hop = Math.min(t.hop, forward ? e.hop : e.hop - 1);
  }
  // A swap node's amounts are in two assets: only the equivalents add up.
  for (const s of swaps) {
    const n = nodes.get(s.id)!;
    n.amountIn = 0n;
    n.amountOut = 0n;
  }

  // Leads on their nodes (an endpoint first, else the largest).
  const named = (l: MLead) =>
    l.kind.kind === "endpoint" || l.kind.kind === "mined" || l.kind.kind === "burned";
  // An address "credited without a transfer" keeps its own name: the funds also passed
  // through it, and the credit is one of its leads.
  const credited = (l: MLead) => l.kind.kind === "mined" && !/^Newly issued/.test(l.title);
  leads.forEach((l, i) => {
    // Money counted at another start is not an end at that start's address: it goes on from there.
    if (!l.address || isAtStart(l)) return;
    const n = nodeFor(l.address, l.asset);
    n.leadAmount += l.amount;
    n.hop = Math.min(n.hop, l.hops);
    const plain = endMarks(l);
    if (named(l) && !credited(l)) {
      n.entity = unlistedTitle(l.title);
      n.category = l.category;
      n.confidence = l.confidence;
      // The point's own name: without what a label on it possibly says (that is in its details).
      const whole = unlistedTitle(l.title);
      const own = l.possibly ? (whole.split(";")[0] ?? whole) : whole;
      n.label = (own.split(":")[0] ?? own).trim();
    }
    if (!n.lead) {
      n.lead = { index: i, kind: l.kind, title: l.title, confidence: l.confidence, equiv: l.equiv, others: [], ...plain };
      return;
    }
    const prev = leads[n.lead.index]!;
    if ((named(l) && !named(prev)) || (named(l) === named(prev) && l.equiv > prev.equiv)) {
      n.lead = {
        index: i,
        kind: l.kind,
        title: l.title,
        confidence: l.confidence,
        equiv: n.lead.equiv + l.equiv,
        ...plain,
        others: [...n.lead.others, n.lead.index].sort((a, b) => a - b),
      };
    } else {
      n.lead.others = [...n.lead.others, i].sort((a, b) => a - b);
      n.lead.equiv += l.equiv;
    }
    if (l.kind.kind === "at_rest" && n.confidence === null && l.claim.kind === "fact") n.confidence = "certain";
  });

  // Cross-chain links: each transfer into a bridge the report says something about, drawn
  // from the bridge to who receives on the other chain. Transfers recorded for the same
  // recipient with the same outcome share a point. The link's amount is the traced part of the
  // transfer, in the asset paid in; it is not added to what left the bridge on this chain.
  leads.forEach((l, i) => {
    if (!forward || !l.address || !l.bridgeExits || l.bridgeExits.length === 0) return;
    const bridge = nodeFor(l.address, l.asset);
    l.bridgeExits.forEach((x, k) => {
      const facts = crossFacts(x);
      const id = `remote:${bridge.id}:${facts.status}:${facts.chain ?? ""}:${facts.recipient ?? ""}`;
      let n = nodes.get(id);
      if (!n) {
        n = {
          id,
          chain,
          kind: "remote",
          address: null,
          txid: null,
          label: crossLabel(facts),
          seed: false,
          hop: l.hops + 1,
          entity: null,
          category: null,
          confidence: null,
          lead: null,
          asset: x.asset,
          amountIn: 0n,
          amountOut: 0n,
          leadAmount: 0n,
          equivIn: 0n,
          equivOut: 0n,
          cross: { ...facts, links: [] },
        };
        nodes.set(id, n);
      }
      // The share of the lead this transfer stands for (sizes only).
      const crossed = bridgedAmount(x);
      const part = l.amount > 0n ? (l.equiv * crossed) / l.amount : 0n;
      const equiv = part > l.equiv ? l.equiv : part;
      n.cross!.links.push({ lead: i, exit: k });
      n.amountIn += crossed;
      n.equivIn += equiv;
      edges.push({
        id: `cross|${i}|${k}`,
        source: bridge.id,
        target: id,
        from: l.address!,
        txid: x.txid,
        hop: l.hops + 1,
        time: x.arrival?.status === "arrived" ? x.arrival.time : null,
        asset: x.asset,
        amount: crossed,
        equiv,
        certain: null,
        role: { role: "bridge", status: facts.status },
        peel: false,
        note: null,
        mixed_in: l.mixed_in,
        cross: { lead: i, exit: k },
      });
    });
  });

  // The start: the recipient (forward: it holds the traced funds; backward: the payment's end).
  if (several) {
    for (const x of starts) if (x.address) nodeFor(x.address, seedAsset).seed = true;
  } else if (recipient) nodeFor(recipient, seedAsset).seed = true;

  // Contracts only passed through in a swap are not drawn on their own.
  const used = new Set(edges.flatMap((e) => [e.source, e.target]));
  const kept = [...nodes.values()].filter((n) => used.has(n.id) || n.lead || n.seed);

  return {
    chain,
    direction: r.direction,
    seed: r.seed,
    seedAsset,
    seedAmount: big(r.seed_amount),
    starts,
    shareBase: shareBaseOf(big(r.seed_amount), leads),
    minAmount: big(r.min_amount),
    allocation: r.allocation,
    rule: r.config.rule,
    leads,
    flows: r.flows.map((f) => ({
      txid: f.tx_hash,
      hop: f.hop,
      time: f.time,
      from: f.from.value,
      to: f.to.value,
      asset: asset(f.asset),
      amount: big(f.amount),
      equiv: big(f.seed_equivalent),
      transfer: big(f.transfer_amount),
      certain: certainOf(f.certain),
      role: f.role,
      peel: false,
      note: f.note,
      mixed_in: f.mixed_in ?? null,
    })),
    labelsSeen,
    startLabels: startLabels(view.label_notes),
    listings: view.label_notes?.listings ?? [],
    labelRecords: view.label_notes?.labels ?? [],
    smallBranches: (r.small_branches ?? []).map((b) => ({
      txid: b.tx_hash,
      vout: null,
      address: b.to.value,
      asset: asset(b.asset),
      amount: big(b.amount),
      equiv: big(b.seed_equivalent),
      hop: b.hop,
      mixed_in: null,
    })),
    fees: big(r.stats.fees),
    belowThreshold: big(r.stats.below_threshold),
    overAllocated: big(r.stats.over_allocated),
    config: {
      maxHops: r.config.max_hops,
      checkAddresses: r.config.check_addresses,
      seedShare: r.config.seed_share ? big(r.config.seed_share) : null,
      mixedIn: r.config.mixed_in,
      continuedFrom: r.config.continued_from,
    },
    graph: { nodes: withListed(withStartLabels(kept, startLabels(view.label_notes)), view.label_notes), edges },
    generatedAt: view.generated_at,
    source: { kind: "account", view },
  };
}

// ---- either ----------------------------------------------------------------------------------

const cache = new WeakMap<object, Trace>();

function isTrace(v: Trace | TraceView | AccountTraceView): v is Trace {
  return "source" in v && "graph" in v && "seedAmount" in v;
}

/** The model of any trace view (cached per view object; a `Trace` is returned as it is). */
export function toTrace(v: Trace | TraceView | AccountTraceView): Trace {
  if (isTrace(v)) return v;
  let t = cache.get(v);
  if (!t) {
    // Without where its names come from (ADR-0170), however the result got here.
    const q = quiet(v);
    t = "chain" in q.report ? fromAccount(q as AccountTraceView) : fromBtc(q as TraceView);
    cache.set(v, t);
    cache.set(q, t);
  }
  return t;
}

// ---- helpers -----------------------------------------------------------------------------------

/** Rule names in plain words. */
export const RULE_NAMES: Record<AllocationRule, string> = {
  pro_rata: "Pro-rata",
  fifo: "FIFO",
  lifo: "LIFO",
  libr: "LIBR",
  poison: "Poison",
};

/** What each rule means (TRACING.md §5), for the trace form and the exports. */
export const RULE_HELP: Record<AllocationRule, string> = {
  pro_rata:
    "Each payment from an address that also holds other money carries the traced share of its balance at that moment. No single payment is overstated. The default.",
  fifo: "First in, first out: payments are taken from the oldest funds first, so traced funds leave in the order they arrived.",
  lifo: "Last in, first out: payments are taken from the newest funds first.",
  libr:
    "Lowest intermediate balance: traced funds stay in the address as long as its balance allows; a payment carries traced funds only when it takes the balance below the traced amount still held.",
  poison:
    "Upper bound: every payment made while traced funds were held counts as fully traced. Amounts can add up to more than the traced amount. Use it to find every possible destination, not to state amounts.",
};

/** Every address and transaction a trace shows (to find the notes about them). */
export function itemsOf(t: Trace): Set<string> {
  const items = new Set<string>();
  const add = (x: string | null | undefined) => x && items.add(x);
  for (const l of t.leads) {
    add(l.address);
    add(l.txid);
    l.path.forEach(add);
  }
  for (const f of t.flows) {
    add(f.from);
    add(f.to);
    add(f.txid);
  }
  for (const s of t.labelsSeen) add(s.address);
  return items;
}

/** The short tag on an amount that is an allocation, not an on-chain fact. */
export function allocationTag(t: Trace): string {
  if (t.chain === "bitcoin" || t.rule === "pro_rata") return "proportional share";
  if (t.rule === "poison") return "upper bound (Poison)";
  return `${RULE_NAMES[t.rule]} allocation`;
}

/** Where a trace met a labelled address (ADR-0080): it went on past it, it stopped there (the
 * funds were followed no further from it), or it only looked the address up (no point of the
 * graph is there: a deposit address's forwarding wallet, say). "Passed through" is said only
 * of the first. */
export type LabelPlace = "past" | "end" | "off";

export function labelPlace(t: Trace, address: string): LabelPlace {
  const nodes = t.graph.nodes.filter((n) => n.address === address);
  if (nodes.length === 0) return "off";
  // Forward the funds went on when some left it; backward, when some came into it from
  // further back (the trace went on back past it).
  const on = nodes.some((n) => (t.direction === "forward" ? n.equivOut : n.equivIn) > 0n);
  return on ? "past" : "end";
}

/** `LabelPlace` in a few words, for a list or a table. */
export const LABEL_PLACE_WORDS: Record<LabelPlace, string> = {
  past: "went on past it",
  end: "stopped here",
  off: "looked up only, not on the route",
};

/** The label data's own record of a label the trace shows (ADR-0083), by its address and the
 * pack its claim names: who stands behind it and its caution. Null for an inference, and for a
 * trace saved before the records travelled with it. */
export function labelRecord(t: Trace, address: string | null | undefined, claim: Claim): LabelView | null {
  if (!address || claim.kind !== "attribution") return null;
  return (t.labelRecords ?? []).find((l) => l.address === address && l.label.pack === claim.source)?.label ?? null;
}

/** The label the name of an end rests on: its own, or, for a name worked out from how the funds moved,
 * the one on the address that name was taken from (`from`). Null where neither is on record. */
export function nameRecord(t: Trace, l: Pick<MLead, "address" | "claim">): { label: LabelView; from: string | null } | null {
  const own = labelRecord(t, l.address, l.claim);
  if (own) return { label: own, from: null };
  if (!l.address || l.claim.kind !== "inference") return null;
  const n = (t.source.view.label_notes?.names ?? []).find((x) => x.of === l.address);
  return n ? { label: n.label, from: n.address } : null;
}

/** An inferred end's address can carry a label of its own (a trace may start there): `same`, it names the very
 * service the end is inferred to be. Null where the name is a label itself, or its key's or code's. */
export function ownLabel(t: Trace, l: Pick<MLead, "address" | "claim" | "title">): (MLabelSeen & { same: boolean }) | null {
  if (!l.address || l.claim.kind !== "inference") return null;
  const own = [...t.labelsSeen, ...t.startLabels].filter((x) => x.address === l.address && x.entity && x.claim.kind === "attribution");
  const who = nameInTitle(l.title)?.toLowerCase();
  const same = own.find((x) => x.entity.toLowerCase() === who);
  const best = same ?? own[0];
  return best ? { ...best, same: same !== undefined } : null;
}

/** The addresses the trace has a low-confidence label for, with that label's names (ADR-0083). */
export type WeakNames = ReadonlyMap<string, ReadonlySet<string>>;

export function weakLabelled(t: Trace): WeakNames {
  const out = new Map<string, Set<string>>();
  for (const l of traceLabels(t))
    if (l.claim.kind === "attribution" && l.claim.confidence === "low") out.set(l.address, (out.get(l.address) ?? new Set<string>()).add(l.entity));
  return out;
}

/** Whether the name a point is shown under is such a label's. An end the trace named itself keeps the
 * confidence of that name, whatever another label at its address says. */
export function namedByWeak(weak: WeakNames, n: Pick<MNode, "address" | "entity">): boolean {
  return n.address !== null && n.entity !== null && weak.get(n.address)?.has(n.entity) === true;
}

/** The listed persons at the trace's addresses that go by a service's label (ADR-0165), each as the label it is. */
export function listedPersons(t: Trace): MLabelSeen[] {
  return (t.labelRecords ?? []).flatMap(({ address, label: l }) =>
    l.category === "sanctioned" && listedAt(t.source.view.label_notes, address)
      ? [{ address, entity: l.entity, category: l.category, claim: { kind: "attribution" as const, source: l.pack, confidence: l.confidence, url: l.source, as_of: l.as_of } }]
      : [],
  );
}

/** Every label the trace shows, once each: the labels it passed or stopped at as its record
 * lists them, the labels of its ends (a Bitcoin record lists only those it passed), and the
 * start's (ADR-0083). */
export function traceLabels(t: Trace): MLabelSeen[] {
  const out: MLabelSeen[] = [];
  const key = (address: string, claim: Claim) => `${address} ${claim.kind === "attribution" ? claim.source : claim.kind}`;
  const seen = new Set<string>();
  const add = (l: MLabelSeen) => {
    const k = key(l.address, l.claim);
    if (seen.has(k)) return;
    seen.add(k);
    out.push(l);
  };
  for (const l of [...listedPersons(t), ...t.labelsSeen]) add(l);
  for (const lead of t.leads) {
    if (!lead.address || lead.claim.kind !== "attribution") continue;
    const record = labelRecord(t, lead.address, lead.claim);
    const node = t.graph.nodes.find((n) => n.address === lead.address && n.entity);
    const entity = record?.entity ?? node?.entity ?? "";
    const category = lead.category ?? record?.category ?? node?.category;
    if (category) add({ address: lead.address, entity, category, claim: lead.claim });
  }
  for (const l of t.startLabels) add(l);
  return out;
}

/** Whether a lead's amount is an allocation under the rule rather than an on-chain fact. An
 * amount that is all traced funds whatever the rule (`certain`, e.g. mixed only with dust; on
 * Bitcoin since ADR-0046) is a fact. */
export function isAllocated(
  t: Trace,
  l: { mixed_in: string | null; asset: MAsset; amount?: bigint; certain?: bigint | null; carried?: boolean },
): boolean {
  // A payment the trace took over only a share of is a share here too, whatever is known of the mixing.
  if (l.carried) return true;
  if (isCertain(l)) return false;
  if (t.rule === "poison" && t.chain !== "bitcoin") return true;
  return l.mixed_in !== null || assetKey(l.asset) !== assetKey(t.seedAsset);
}

/** Whether how sure we are of an end, and how it is known, is worth saying: that the trace stopped is certain and a
 * fact, and "Certain" or "On-chain fact" beside "Not followed" read as if the end were known. Nor at a swap
 * service's coin: the fact is that it is unspent, while the swap is the service's own record's statement. */
export function saysConfidence(l: Pick<MLead, "kind" | "claim" | "swapped">): boolean {
  if (l.swapped) return false;
  return l.kind.kind !== "unexplored" || l.claim.kind !== "fact";
}

/** Whether all of an amount is traced funds whatever the rule. */
export function isCertain(l: { amount?: bigint; certain?: bigint | null }): boolean {
  return l.amount !== undefined && l.amount > 0n && l.certain != null && l.certain >= l.amount;
}

/** The part of an allocated amount that is traced funds whatever the rule, when there is one
 * (null: none, or all of it). */
export function certainPart(l: { amount: bigint; certain?: bigint | null }): bigint | null {
  return l.certain != null && l.certain > 0n && l.certain < l.amount ? l.certain : null;
}

/** A trace whose ends are this much certain (in ten thousandths) says so before it speaks of shares. */
const MOSTLY_CERTAIN = 9_900n;

/** The share of what the ends got that is traced funds whatever the rule, where that is nearly all
 * of it and the rest is not: "99.99%" (before: one dust payment on the way made a trace of
 * certain money read as an estimate). Null: all of it, too little of it, or an upper bound. */
export function mostlyCertain(t: Trace): string | null {
  if (t.rule === "poison" && t.chain !== "bitcoin") return null;
  let certain = 0n;
  let ends = 0n;
  for (const l of t.leads) {
    if (isAtStart(l)) continue;
    ends += l.equiv;
    if (!isAllocated(t, l)) certain += l.equiv;
    else if (l.amount > 0n && certainPart(l) !== null) certain += (l.equiv * certainPart(l)!) / l.amount;
  }
  return certain < ends && certain * 10_000n >= ends * MOSTLY_CERTAIN ? formatShare(certain, ends) : null;
}

/** The amount text of a node, compact (graph labels): its own asset, or "X → Y" for a swap. */
export function nodeAmountText(n: MNode, amount: bigint): string {
  if (n.swap) {
    const side = (xs: { asset: MAsset; amount: bigint }[]) =>
      groupByAsset(xs)
        .map((x) => `${formatUnitsShort(x.amount, x.asset.decimals)} ${x.asset.symbol}`)
        .join(" + ");
    return `${side(n.swap.gave)} → ${side(n.swap.got)}`;
  }
  const a = n.asset ?? BTC;
  return `${formatUnitsShort(amount, a.decimals)} ${a.symbol}`;
}

/** Totals per asset, in first-seen order. */
export function groupByAsset(xs: { asset: MAsset; amount: bigint }[]): { asset: MAsset; amount: bigint }[] {
  const out: { asset: MAsset; amount: bigint }[] = [];
  for (const x of xs) {
    const row = out.find((r) => assetKey(r.asset) === assetKey(x.asset));
    if (row) row.amount += x.amount;
    else out.push({ asset: x.asset, amount: x.amount });
  }
  return out;
}

/** Assets the trace knows by symbol (to restart from a seed written with its symbol). */
export function traceTokens(t: Trace): { symbol: string; contract: string | null }[] {
  return groupByAsset([
    { asset: t.seedAsset, amount: 0n },
    ...t.flows.map((f) => ({ asset: f.asset, amount: 0n })),
    ...t.leads.map((l) => ({ asset: l.asset, amount: 0n })),
  ]).map((x) => ({ symbol: x.asset.full ?? x.asset.symbol, contract: x.asset.contract }));
}

/** When the seed transaction (or a transaction on a route) happened, if the report says. */
export function seedOutputTime(t: Trace, txid: string): { time: number | null } | null {
  if (t.source.kind === "bitcoin") {
    const o = t.source.view.report.seed_outputs.find((x) => x.txid === txid);
    return o ? { time: o.time ?? null } : null;
  }
  // The report says when the traced transfer was made (older saved reports do not).
  const r = t.source.view.report;
  if (r.seed_tx === txid && r.seed_time != null) return { time: r.seed_time };
  const e = t.graph.edges.find((x) => x.txid === txid && x.role.role === "seed");
  if (e) return { time: e.time };
  const l = t.leads.find((x) => x.hops === 0 && x.path[0] === txid);
  return l ? { time: l.first_time } : null;
}

/** Link to a transaction of this trace's chain. */
export function txHref(t: Trace, txid: string): string {
  return t.chain === "bitcoin" ? href({ page: "tx", txid }) : href({ page: "atx", chain: t.chain, hash: txid });
}

/** Link to an address of this trace's chain. */
export function addressHref(t: Trace, address: string): string {
  return t.chain === "bitcoin" ? href({ page: "address", address }) : href({ page: "aaddress", chain: t.chain, address });
}

/** A Bitcoin service found forward by the transaction that moved funds on from its address (a
 * sweep of deposits, a payout): that transaction is the lead's last hop, its `txid` and its
 * `first_time`, but not a transfer of the route; the funds reached the address before it. Then
 * when they arrived (the earliest traced transfer into the address). Null for any other lead.
 * Display only: without it, "reached it after 2 hops, 1 transfer on the way" and "First seen
 * 12:03" for a deposit made at 02:25 read as contradictions. */
export function foundBySpend(t: Trace, l: MLead): { txid: string; time: number | null; arrived: number | null } | null {
  if (t.chain !== "bitcoin" || t.direction !== "forward" || l.kind.kind !== "endpoint" || !l.txid || !l.address) return null;
  const into = t.flows.filter((f) => f.to === l.address);
  if (into.length === 0 || into.some((f) => f.txid === l.txid)) return null;
  const times = into.flatMap((f) => (f.time !== null ? [f.time] : []));
  return { txid: l.txid, time: l.first_time, arrived: times.length > 0 ? Math.min(...times) : null };
}

/** The number of a transfer's step, the same on every page and in every report: 1 for the first the
 * trace followed. Traced back, that is the payment asked about itself, which the engine counts as
 * 0, and the numbers count back from it. */
export function stepOf(t: Pick<Trace, "direction">, hop: number): number {
  return t.direction === "backward" ? hop + 1 : hop;
}

/** Said once beside numbered steps of a trace that went back. */
export const COUNTS_BACK = "The steps count back from the payment asked about, which is step 1.";

/** How far a trace went, counted as a lead's hops are: the most of any lead or transfer. A distance,
 * which a limit is held against, not the number of a step (`stepOf`). */
export function traceHops(t: Trace): number {
  return Math.max(0, ...t.flows.map((f) => f.hop), ...t.leads.map((l) => l.hops));
}
