// The UI contract. Mirrors crates/ct-service/src/views.rs and the serde shapes of
// ct-core / ct-trace types exactly. Bitcoin amounts are base units (sats) as numbers;
// Ethereum and Tron amounts are base units as decimal strings (`Units`). Times are Unix
// seconds. Change this file only together with the Rust side.

export type Chain = "bitcoin" | "ethereum" | "tron" | "arbitrum" | "optimism" | "base";
export type Confidence = "low" | "medium" | "high" | "certain";
export type Direction = "forward" | "backward";
export type EntityCategory =
  | "exchange"
  /** A token's issuer (e.g. the USDT contract owner, where redeemed tokens end). */
  | "token_issuer"
  | "mixer"
  | "bridge"
  | "dex"
  | "defi"
  | "swap_service"
  | "payment_processor"
  | "wallet_service"
  | "mining_pool"
  | "gambling"
  | "darknet"
  | "scam"
  | "ransomware"
  | "hack"
  | "terrorist_financing"
  | "sanctioned"
  | "individual"
  | "forfeiture"
  | "unknown_service";

/** A validated address as serialised by ct-core. */
export interface Address {
  chain: Chain;
  value: string;
}

/** How we know something (ADR-0005). Never show an inference or attribution as a fact. */
export type Claim =
  | { kind: "fact" }
  | { kind: "inference"; heuristic: string; confidence: Confidence; evidence: string[] }
  | {
      kind: "attribution";
      source: string;
      confidence: Confidence;
      as_of: string | null;
      url?: string;
    };

export interface BlockRef {
  height: number;
  hash: string;
  time: number;
}

/** Errors come back with a kind (for styling) and a plain-language message. */
export interface ServiceError {
  /** `conflict`: changed in another window since it was opened; nothing was written.
   * `key_required`: the chain's source needs an API key not saved yet (Ethereum: a free
   * Alchemy key, in Settings). */
  kind: "invalid_input" | "not_found" | "unavailable" | "cancelled" | "conflict" | "key_required" | "internal";
  message: string;
}

// ---- status / resolve -----------------------------------------------------------------

export interface SourceView {
  chain: Chain;
  name: string;
}

export interface StatusView {
  version: string;
  /** The commit this build was compiled from, short (missing: its build did not know it). */
  build?: string | null;
  /** The Bitcoin data source. */
  provider: string;
  /** The data source of each account chain served (Ethereum, Tron). */
  account_sources?: SourceView[];
  /** Folders and files are shown with the person's home folder shortened (`~/…`): their account's name is in it. */
  cache: string | null;
  labelled_addresses: number;
  packs: number;
  user_labels_dir: string | null;
  /** Problems found at startup that the app worked around (damaged cache or label file). */
  warnings?: string[];
}

export type ResolveView =
  | { kind: "address"; chain: Chain; address: string; supported: boolean }
  | { kind: "transaction"; txid: string; chain: Chain };

// ---- labels ---------------------------------------------------------------------------

export interface LabelView {
  entity: string;
  category: EntityCategory;
  /** Human-readable category, e.g. "swap service". */
  category_name: string;
  confidence: Confidence;
  pack: string;
  /** Where the label can be checked (URL or reference). */
  source: string;
  as_of: string | null;
  note: string | null;
  /** Who stands behind the label (ADR-0044); null where the pack does not say. */
  basis: LabelBasis | null;
  /** What the source calls the address, e.g. "reserve wallet". */
  role: string | null;
  /** First and last date the source listed the address; with `listed_to` it lists it no more. */
  listed_from: string | null;
  listed_to: string | null;
  /** What the label does not establish, in the source's terms; shown as a warning beside it. */
  caution?: string | null;
  /** Said where the name is a group's: addresses put into one wallet, the group named; absent for every other label. */
  named_by?: string | null;
  /** Companies that have to do with the one named (ADR-0151); absent for most. */
  links?: CompanyLinkView[];
}

/** One connection between companies, as said at a label's name. */
export interface CompanyLinkView {
  kind: CompanyLinkKind;
  text: string;
  /** Who is to be asked where that is not the named company alone; empty otherwise. */
  ask: string[];
  sources: string[];
  /** The day the sources were read. */
  checked: string;
}

export type CompanyLinkKind = "trades_through" | "shares_wallet" | "one_company" | "renamed" | "taken_over" | "holds_for" | "separate";

export type LabelBasis = "entity_published" | "official_act" | "ledger" | "research" | "third_party" | "user" | "derived";

export interface PackView {
  id: string;
  title: string;
  source: string;
  licence: string;
  as_of: string | null;
  labels: number;
  /** Contract codes the pack lists (ADR-0127), each naming every contract that holds it. */
  codes?: number;
  /** Company keys the pack lists (ADR-0132), each naming every address that holds it. */
  keys?: number;
  /** Wallets the pack lists as paying a company's deposit addresses' fees (ADR-0150). */
  lenders?: number;
  /** Addresses the pack says a wallet's change comes back to (ADR-0149); it names none of them. */
  changes?: number;
  origin: string;
  category: EntityCategory;
  confidence: Confidence;
  /** SHA3-256 of the pack file (absent from older services). */
  digest?: string;
}

export interface AddLabelRequest {
  address: string;
  /** The chain the label is for; a `0x` address is Ethereum's without it. */
  chain?: Chain | null;
  entity: string;
  category: EntityCategory;
  confidence: Exclude<Confidence, "certain">;
  note?: string | null;
  source?: string | null;
}

/** One of the user's own labels to remove (their pack only; built-in labels never change). */
export interface RemoveLabelRequest {
  address: string;
  chain?: Chain | null;
  /** The name the label gives the address. */
  entity: string;
}

/** "My own exchange withdrawal" (ADR-0050): with `save`, the wallets found become the user's labels. */
export interface WithdrawalSeedRequest {
  chain: Chain;
  hash: string;
  /** The user's own address the withdrawal arrived at. */
  to: string;
  exchange: string;
  save?: boolean;
}

export interface WithdrawalSeedView {
  chain: Chain;
  hash: string;
  /** Day of the transaction (UTC), when confirmed. */
  day: string | null;
  exchange: string;
  to: string;
  wallets: SeedWalletView[];
  /** How many labels this call wrote (0 without `save`). */
  saved: number;
}

export interface SeedWalletView {
  address: string;
  /** `new`: no label yet; `known`: already labelled as this exchange; `conflict`: a label names someone else. */
  status: "new" | "known" | "conflict";
  labels: LabelView[];
  /** The note the new label carries. */
  note: string;
}

/** "Is there a newer version?", asked only when the user presses the button (`update.rs`). */
export interface UpdateView {
  current: string;
  /** The latest published version; null when none is published. */
  latest: string | null;
  /** `YYYY-MM-DD`, when known. */
  published: string | null;
  /** The releases page marks it a pre-release (every release so far, ADR-0034). */
  prerelease: boolean;
  newer: boolean;
  /** The releases page. */
  page: string;
}

export interface OfacUpdateView {
  as_of: string | null;
  addresses: number;
  entries: number;
  unsupported: Record<string, number>;
  reassigned: string[];
  invalid: string[];
  path: string;
}

// ---- address --------------------------------------------------------------------------

export interface AddressSummary {
  address: Address;
  tx_count: number;
  received_outputs: number;
  received: number;
  spent_outputs: number;
  spent: number;
  unconfirmed_tx_count: number;
  unconfirmed_delta: number;
}

export interface TxBrief {
  txid: string;
  height: number | null;
  time: number | null;
  /** Net change for the address, sats (negative = sent). */
  net: number;
  fee: number;
  inputs: number;
  outputs: number;
  /** Of a payment out: which outputs went to another address (its change may be among them). */
  paid_to?: number[];
}

export interface AddressView {
  address: string;
  chain: Chain;
  summary: AddressSummary;
  balance: number;
  labels: LabelView[];
  /** The name its keys give it (ADR-0132), read from a payment out of it among `transactions`. */
  by_key?: KeyNameView | null;
  /** The other addresses its key runs, once a payment out of it shows the key (ADR-0133). */
  same_key?: SameKeyView[];
  /** A swap network's vault by the notes in its own payments, where no label names the address (ADR-0148). */
  swap_vault?: SwapVaultView | null;
  transactions: TxBrief[];
  more: boolean;
}

/** A swap network's Bitcoin vault told by its own payments (views.rs `SwapVaultView`, ADR-0148): an inference. */
export interface SwapVaultView {
  address: string;
  title: string;
  /** The network, where its payments say which. */
  network: string | null;
  claim: Claim;
  /** The trace's leads at it; missing on an address page. */
  leads?: number[];
}

/** A name worked out from an address's keys (ADR-0132): an inference. */
export interface KeyNameView {
  entity: string;
  category: EntityCategory;
  confidence: Confidence;
  /** The rule that gave it. */
  rule: string;
  evidence: string[];
}

/** Another address of the same private key (ADR-0133). */
export interface SameKeyView {
  chain: Chain;
  address: string;
}

// ---- transaction ----------------------------------------------------------------------

export interface ShapeView {
  kind: "simple" | "coinbase" | "coinjoin" | "whirlpool_tx0" | "consolidation" | "batch_payout";
  description: string;
  service_confidence: Confidence | null;
  coinjoin_confidence: Confidence | null;
  evidence: string[];
}

export interface ChangeView {
  output: number;
  confidence: Confidence;
  evidence: string[];
}

export interface InputView {
  address: string | null;
  value: number;
  script_type: string | null;
  prev_txid: string | null;
  prev_vout: number;
  coinbase: boolean;
  label: LabelView | null;
}

export interface OutputView {
  index: number;
  address: string | null;
  value: number;
  script_type: string;
  label: LabelView | null;
  spendable: boolean;
  spent: boolean;
  spent_by: string | null;
  spent_height: number | null;
}

export interface TxView {
  txid: string;
  block: BlockRef | null;
  fee: number;
  vsize: number;
  total_in: number;
  total_out: number;
  shape: ShapeView;
  change: ChangeView | null;
  peel: boolean;
  inputs: InputView[];
  outputs: OutputView[];
}

// ---- trace ----------------------------------------------------------------------------

export interface TraceRequest {
  txid: string;
  vout?: number | null;
  to?: string | null;
  /** More starts of the same trace (ADR-0095): with any, every start names one output or one
   * recipient, forward only. Left out when there are none. */
  more?: TraceStart[];
  direction: Direction;
  max_hops?: number | null;
  max_txs?: number | null;
  min_sats?: number | null;
  check_addresses?: boolean | null;
  /** Continue an earlier trace: follow only this many sats of the seed (its share). */
  share_sats?: number | null;
  /** Continue an earlier trace whose funds were mixed in this transaction. */
  mixed_in?: string | null;
  /** Continue an earlier trace: that trace's seed, recorded in the settings. */
  continued_from?: string | null;
  /** Trace as the chain stood at this block (a saved trace re-run at its recorded tip). */
  as_of_height?: number | null;
  /** Go on past a service whose labels end the trace at its start (ADR-0162). */
  past_start?: boolean;
}

/** One more start of a Bitcoin trace from several: an output, or the payment to an address. */
export interface TraceStart {
  txid: string;
  vout?: number | null;
  to?: string | null;
}

export type StopReason =
  | { reason: "hop_limit" }
  | { reason: "budget" }
  | { reason: "error"; detail: string }
  | { reason: "stopped" }
  /** Ether moved that the data source does not list (Arbitrum One, OP Mainnet; ADR-0026). */
  | { reason: "unlisted"; detail: string }
  /** A trace from several starts (ADR-0095): this money reached a payment that is itself a
   * start of the trace. It is counted at that start and followed from there, never twice. */
  | { reason: "at_start" };

export type LeadKind =
  | { kind: "endpoint" }
  | { kind: "at_rest" }
  | { kind: "mined" }
  /** Account chains, forward: sent to the zero address (destroyed). */
  | { kind: "burned" }
  | { kind: "unexplored"; stop: StopReason };

export interface Lead {
  kind: LeadKind;
  title: string;
  category: EntityCategory | null;
  address: Address | null;
  /** Traced address next to the lead on the path. */
  via: Address | null;
  txid: string | null;
  /** Output of `txid` holding the funds when the lead is one coin (at rest, not followed). */
  vout?: number | null;
  /** Transaction where the traced funds on the way here were first mixed with other funds:
   * from there on amounts are a pro-rata share (an allocation, not an on-chain fact). */
  mixed_in?: string | null;
  amount: number;
  /** Sats of `amount` that are traced funds whatever the allocation rule (the lower bound,
   * TRACING.md §5): `amount` when never mixed; after a channel close or an inferred CoinJoin
   * change 0. Missing (0) in reports from before it existed. */
  certain?: number;
  first_time: number | null;
  hops: number;
  confidence: Confidence;
  claim: Claim;
  /** Txids from the seed to the lead. */
  path: string[];
}

export type FlowRole =
  /** `evidence`: what picked this output as change (the signals, or a CoinJoin change match);
   * absent in traces saved before it was recorded. */
  | { role: "change"; confidence: Confidence; evidence?: string[] }
  | { role: "payment" }
  | { role: "source" };

export interface Flow {
  txid: string;
  hop: number;
  time: number | null;
  from: Address | null;
  to: Address | null;
  /** Coins (txid:vout) the funds moved from and to; links outputs without an address. A bare
   * txid stands for a whole transaction (e.g. funds entering a CoinJoin). */
  from_coin: string | null;
  to_coin: string | null;
  amount: number;
  role: FlowRole;
  peel: boolean;
  note: string | null;
  /** Transaction where the traced funds on this transfer were first mixed with others. */
  mixed_in?: string | null;
}

export interface LabelSeen {
  address: Address;
  entity: string;
  category: EntityCategory;
  claim: Claim;
}

export interface TraceStats {
  txs_examined: number;
  addresses_checked: number;
  fees: number;
  below_threshold: number;
  peel_steps: number;
  /** Peel-chain steps fetched outside the transaction budget (in txs_examined). */
  chain_txs?: number;
  budget_exhausted: boolean;
  /** Address checks that failed (those branches are "not followed: data error"). */
  address_checks_failed?: number;
  /** Address checks skipped because their budget was used up. */
  address_checks_skipped?: number;
  /** Start transactions whose inputs could not all be read to check them (followed anyway; the edge's note says what). */
  start_input_checks_failed?: number;
}

export interface TraceConfig {
  direction: Direction;
  max_hops: number;
  max_txs: number;
  min_amount: number | null;
  check_addresses: boolean;
  stop_confidence: Confidence;
  /** Continuing an earlier trace: only this many sats of the seed are followed. */
  seed_share?: number | null;
  /** Continuing an earlier trace whose funds were mixed in this transaction. */
  mixed_in?: string | null;
  /** Continuing an earlier trace: that trace's seed (for the record only). */
  continued_from?: string | null;
  /** Traced as the chain stood at this block: later spends were ignored. */
  as_of_height?: number | null;
  /** Peel-chain steps followed outside the transaction budget at most (default 250). */
  max_chain_steps?: number | null;
  /** Change named with the score card beside the rule on the payment alone (ADR-0123). */
  change_card?: boolean;
  /** Receivers counted over a run of a wallet's payments (ADR-0156). */
  batch_runs?: boolean;
  /** A wallet named by the company its change goes home to (ADR-0181). */
  change_home?: boolean;
  /** Asked to go on past an end at the start itself (ADR-0162). */
  past_start?: boolean;
}

/** One output of the seed transaction included in the trace. */
export interface SeedOutput {
  txid: string;
  vout: number;
  address: Address | null;
  /** On-chain value (sats). */
  amount: number;
  time: number | null;
  /** The traced part of it (less when continuing with a share; 0 in old recordings). */
  traced?: number;
}

export interface TraceReport {
  direction: Direction;
  seed: string;
  seed_amount: number;
  /** The outputs the trace started from (forward) or whose funding it traced (backward). */
  seed_outputs: SeedOutput[];
  allocation: string;
  min_amount: number;
  config: TraceConfig;
  /** Largest first. leads + stats.fees + stats.below_threshold = seed_amount. */
  leads: Lead[];
  flows: Flow[];
  labels_seen: LabelSeen[];
  stats: TraceStats;
  /** The largest branches under the minimum, with their coins (at most 50). */
  small_branches?: SmallBranch[];
}

/** A branch under the minimum, not followed. Forward: the coin txid:vout. Backward: the
 * output of txid whose funding was not followed further back. */
export interface SmallBranch {
  txid: string;
  vout: number | null;
  address: Address | null;
  amount: number;
  hop: number;
  mixed_in: string | null;
}

export type NodeKind = "address" | "transaction" | "no_address";

export interface NodeLead {
  /** Index into TraceReport.leads (the main lead here: an endpoint, else the largest). */
  index: number;
  kind: LeadKind;
  title: string;
  /** Total of every lead at this node. */
  amount: number;
  confidence: Confidence;
  /** Other leads that end at the same node (the same address reached more than once). */
  others: number[];
}

export interface GraphNode {
  id: string;
  kind: NodeKind;
  address: string | null;
  txid: string | null;
  label: string;
  seed: boolean;
  hop: number;
  entity: string | null;
  category: EntityCategory | null;
  confidence: Confidence | null;
  lead: NodeLead | null;
  amount_in: number;
  amount_out: number;
}

export interface GraphEdge {
  id: string;
  source: string;
  target: string;
  txid: string;
  hop: number;
  time: number | null;
  amount: number;
  role: FlowRole;
  peel: boolean;
  note: string | null;
}

export interface GraphView {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface TraceView {
  report: TraceReport;
  graph: GraphView;
  /** When the trace was run (unix seconds; absent in old recordings). */
  generated_at?: number;
  /** What the trace was made with (absent in old recordings and saved traces). */
  data?: TraceData | null;
  /** What the label data says of the start and of sanctions labels' dates, beside the report
   * (views.rs `LabelNotesView`). Missing: nothing to say, or a trace made before. */
  label_notes?: LabelNotesView | null;
  /** Where a forward trace went on through what is possibly a service's automated payout
   * chain (views.rs `PayoutChainView`, ADR-0098): beside the report. Missing: none. */
  payout_chains?: PayoutChainView[];
  /** Payments whose likely change may be one of two shares instead (views.rs `SplitView`, ADR-0144). Missing: none. */
  splits?: SplitView[];
  /** Busy ends of a forward trace that are likely a swap network's vault (ADR-0148): beside the report. Missing: none. */
  swap_vaults?: SwapVaultView[];
  /** As `AccountTraceView.pays_into`, on a forward Bitcoin trace (ADR-0100 addendum). */
  pays_into?: PaysIntoView[];
  /** Payments of a forward trace into THORChain and what the network paid out for each
   * (views.rs `SwapView`, ADR-0104): beside the report. Missing: none. */
  swaps?: SwapView[];
  /** Payments of a forward trace into FixedFloat or SideShift, and the payment out possibly made
   * for each (views.rs `PayoutMatchView`, ADR-0134): beside the report. Missing: none. */
  payout_matches?: PayoutMatchView[];
  /** Who paid the transactions the trace starts at, one entry a transaction. Missing: a trace
   * made before this was kept. */
  start_payers?: StartPayersView[];
  /** For each of the report's flows (same order) the whole value of the output it paid, as an
   * explorer shows it (sats); the flow's own amount is the traced part of it. Null: the flow
   * names no single output. Missing: a trace made before this was kept. */
  output_values?: (number | null)[];
}

/** The addresses that paid one transaction a trace starts at, as the chain has them (views.rs).
 * A Bitcoin transaction has as many as it has inputs and does not say which paid which output:
 * never "the" sender. */
export interface StartPayersView {
  tx: string;
  /** Each address once, the first 20. */
  addresses: string[];
  /** How many different addresses there were. */
  count: number;
  /** Bitcoin: inputs that spent an output with no address form. */
  unnamed_inputs: number;
  /** Bitcoin: a block reward, paid by no address. */
  newly_mined: boolean;
}

/** A run of quick single-coin payments at one fee rate, entered by a payment made at another
 * (TRACING.md §3.4a). The transactions and counts are facts; `claim` is the reading "possibly
 * a service paying its customers", never above Low. */
export interface SplitView {
  txid: string;
  /** The two shares, the larger first. */
  percent: [number, number];
}

export interface PayoutChainView {
  address: string;
  paid_in: string;
  first: string;
  /** Before the run the coin was gathered with coins of this many addresses at its fee rate; absent: not seen. */
  joined?: number;
  steps: number;
  longest_gap: number;
  /** Indexes into the report's leads. */
  leads: number[];
  /** Sats. */
  amount: number;
  claim: Claim;
}

/** What the label data a trace used says about its points beyond its record.
 * Display only: the report is unchanged. */
export interface LabelNotesView {
  /** The label of an address the trace starts at, where the record has none: a label, never a
   * finding. */
  start: LabelSeen[];
  /** For each sanctions label the trace shows, the dates its source lists the address. */
  listings: ListingView[];
  /** Each label the trace shows, as the label data records it (ADR-0083): who stands behind
   * it and its caution. Absent in traces saved before it. */
  labels?: TraceLabelView[];
  /** The labels of the addresses that sent a forward trace's payment, where the label data
   * names them (the engine never looks the payer up); traced back, those of them the report itself does not name. Absent: none, or a trace made before. */
  senders?: LabelSeen[];
  /** For each end a name was worked out for, the label (at another address) that name rests on. Absent:
   * none, or a trace made before. */
  names?: NameFromView[];
}

/** The label another address carries that an end's inferred name was taken from. */
export interface NameFromView {
  /** The end that was named. */
  of: string;
  /** The address that carries the label. */
  address: string;
  label: LabelView;
}

/** A label a trace shows, with the label data's whole record of it (ADR-0083). */
export interface TraceLabelView {
  address: string;
  label: LabelView;
}

/** The dates a label's source lists an address (a sanctions designation date, as its pack records it). */
export interface ListingView {
  address: string;
  entity: string;
  pack: string;
  listed_from: string | null;
  listed_to: string | null;
}

/** What a trace was made with, so it can be checked and repeated (views.rs `TraceData`). */
export interface TraceData {
  app_version: string;
  /** The commit that build was compiled from, short (missing: not known, or an older trace). */
  build?: string | null;
  chain: Chain;
  /** The traced chain's data source (with its fallbacks). */
  source: string;
  /** The chain tip when the trace finished: nothing it read is in a later block. */
  tip_height: number | null;
  /** Data came through the local cache (spend status can be up to its lifetime older). */
  cached: boolean;
  labels: LabelData;
  /** Run as the chain stood at this block: later transactions were ignored (address activity
   * counts and contract checks are still today's). */
  as_of_height?: number | null;
  /** The facts this trace read are kept under this id for "Check secondary source" (ADR-0016). */
  evidence?: string | null;
  /** Every request this trace sent while it ran (ADR-0060). Data answered from the local
   * cache sent none and is not listed. Absent on traces made before the list was kept. */
  requests?: RequestList | null;
}

/** What a trace's coin was worth when the traced payment was made (ADR-0164). */
export interface WorthRequest {
  chain: Chain;
  /** The token's contract; null: the chain's own coin. */
  contract?: string | null;
  /** The payment's time, unix seconds. */
  time: number;
  /** The hosts the trace was read from: no other one is asked for a bitcoin's price. */
  hosts: string[];
}

/** An estimate to read amounts by; never part of a trace's amounts or facts. */
export interface WorthView {
  /** Millionths of a dollar for one whole coin. */
  usd_micros: number;
  how: WorthHow;
  /** Who the price is from; empty where it is an assumption. */
  source: string;
}

/** How a price is known. */
export type WorthHow =
  | { kind: "assumed" }
  | { kind: "hour"; time: number }
  | { kind: "between"; from: number; to: number }
  | { kind: "pool"; time: number };

/** One request the app sent: never its address (a key can sit in one). */
export interface RequestRecord {
  /** When the answer or the failure came, Unix milliseconds by this computer's clock. */
  at_ms: number;
  host: string;
  method: string;
  /** The HTTP status; 0 when no answer came. */
  status: number;
  /** Bytes of the answer as read; 0 when it was not read whole. */
  bytes: number;
  /** SHA-256 of those bytes, lowercase hex; null when the answer was not read whole. */
  sha256: string | null;
}

export interface RequestList {
  requests: RequestRecord[];
  /** Requests sent after the list was full: not listed. Absent when there are none. */
  not_listed?: number;
}

/** The facts kept for a trace, as the text of its evidence file; null when none are kept. */
export interface EvidenceTextView {
  text: string | null;
}

/** Ask for the answers as received that name these transactions (ADR-0072). */
export interface TraceAnswersRequest {
  evidence: string;
  txs: string[];
}

/** The answers held for a trace that name the transactions asked for (ADR-0072). `held`
 * false: a trace of an earlier run, from a case file, or older than the newest four. */
export interface TraceAnswersView {
  held: boolean;
  answers: AnswerView[];
  /** Read but not kept: too large, or past the limit in all. */
  not_kept: number;
  /** Not kept because they held a key, or answered a key's token request. */
  withheld: number;
}

/** One answer as received: its SHA-256 is the hash the request list holds for it. */
export interface AnswerView {
  sha256: string;
  host: string;
  /** The bytes, base64. */
  base64: string;
  /** The transactions asked for that it names (lowercase hex, no 0x). */
  names: string[];
}

/** One SHA-256 digest (64 hex digits) for the OpenTimestamps calendars (ADR-0072). */
export interface TimestampRequest {
  digest: string;
}

export interface TimestampView {
  calendars: CalendarAnswerView[];
}

/** A calendar's answer (base64) or why there is none; `at` in Unix seconds. */
export interface CalendarAnswerView {
  calendar: string;
  answer?: string;
  error?: string;
  at: number;
}

// ---- verification (crates/ct-verify, ADR-0015/0016) ------------------------------------

/** Wrong: the data the trace used is not what the chain says. Not verified: no source could
 * check it, or the sources disagree. Note: not a fault (changed since, as the chain allows, or checked another way). */
export type Severity = "mismatch" | "unverified" | "note";

export interface Finding {
  severity: Severity;
  /** A transaction, `txid:output`, or an address. */
  subject: string;
  detail: string;
}

export interface Tally {
  checked: number;
  /** Proved from the chain's own data (hashes, Merkle proofs, proof of work). */
  proved: number;
  /** Confirmed by independent sources agreeing. */
  agreed: number;
  mismatched: number;
  unverified: number;
}

export interface Verification {
  chain: Chain;
  sources: string[];
  verified_at: number;
  trace_tip: number | null;
  transactions: Tally;
  spends: Tally;
  addresses: Tally;
  /** Address histories the trace read, each checked whole against a second source's list. */
  histories?: Tally;
  findings: Finding[];
  /** Kinds of fact not checked yet: while any is listed, the verification does not pass. */
  gaps: string[];
  /** About this check rather than the facts (the case's activity log could not record it):
   * shown beside the result, never changes it. Absent when there are none. */
  notes?: string[];
  /** Every request this check sent (ADR-0060). Absent where the list was not kept. */
  requests?: RequestList | null;
  /** A saved trace's result made again from these facts by this version (ADR-0088 part B).
   * Absent where it was not tried: a trace of this app run, or a check made before. */
  remade?: Remade | null;
  /** Which facts were checked (ADR-0093): absent, every fact the trace read; `answer`, the quick
   * check of the facts its answer rests on only, and `payment`, of the payment and the address
   * paid alone: neither ever passes as a full check. */
  scope?: CheckScope;
}

/** Which facts a check covers (`ct_verify::CheckScope`, ADR-0093). */
export type CheckScope = "all" | "answer" | "payment";

/** A saved trace's result made again from the facts kept with it (ADR-0088 part B). */
export type Remade =
  | { outcome: "same" }
  /** Another result: `at` says in words where the two first differ. */
  | { outcome: "differs"; at: string }
  /** Not made again, and why: the result shown is the file's. */
  | { outcome: "not_remade"; why: string };

/** A trace of this app run (`evidence`), or one saved in a case (`case` + `trace`). */
export interface VerifyRequest {
  evidence?: string | null;
  case?: string | null;
  trace?: string | null;
  /** `answer`: only the facts the answer rests on; `payment`: only the payment and the address
   * paid. On every chain. Absent: every fact (ADR-0093). */
  scope?: CheckScope;
}

/** How long a check of a trace's facts takes, from the work its facts need; no request is sent
 * to say it (ADR-0093). `ct_service::views::CheckPlanView`. */
export interface CheckPlanView {
  /** Every fact the trace read. */
  all: CheckBand;
  /** Only the facts behind its answer; null where that is not much less work. */
  answer: CheckBand | null;
  /** Only the payment and the address paid; null where one of the two above is short anyway. */
  payment: CheckBand | null;
  /** Every fact with the chain's free keys set (Tron's two); null where they are set or would
   * not halve a long check. */
  with_keys: CheckBand | null;
}

/** A time in seconds, from a quick to a slow run. */
export interface CheckBand {
  low: number;
  high: number;
}

/** The settings as the app shows them: never the key itself. */
export interface SettingsView {
  /** Alchemy key: where Ethereum is read from (ADR-0023). */
  alchemy_key_set: boolean;
  /** Its last two characters. */
  alchemy_key_end: string | null;
  /** After a change: what Alchemy said when the key was tried. */
  alchemy_check?: string;
  /** Infura key: the second source of Ethereum and the rollups in "Check secondary source" (ADR-0023, ADR-0026). */
  infura_key_set: boolean;
  /** Its last two characters. */
  infura_key_end: string | null;
  /** After a change: what Infura said when the key was tried. */
  infura_check?: string;
  /** Optional TronGrid key (ADR-0020): faster Tron traces and checks. */
  trongrid_key_set: boolean;
  trongrid_key_end: string | null;
  trongrid_check?: string;
  /** Optional FastNEAR key (ADR-0125): more lookups of NEAR's ledger. */
  fastnear_key_set: boolean;
  fastnear_key_end: string | null;
  fastnear_check?: string;
  /** Optional Blockscout key (ADR-0193): Ethereum while Alchemy does not answer. */
  blockscout_key_set: boolean;
  blockscout_key_end: string | null;
  blockscout_check?: string;
  /** The proxy saved in Settings, its password hidden (applies when ChainTrail starts). */
  proxy?: string | null;
  /** The proxy this run uses, its password hidden (null: direct connections, unless proxy_unusable). */
  proxy_in_use?: string | null;
  /** The saved proxy could not be read or used at start: this run sends nothing. */
  proxy_unusable?: boolean;
  /** A proxy was set or changed since the start: nothing is sent until ChainTrail starts again. */
  proxy_pending?: boolean;
  /** The settings file cannot be read: the folder it is in. Nothing can be saved until it is set aside. */
  damaged_in?: string;
  /** What this system calls its keychain (ADR-0172), as it reads inside a sentence. */
  keychain_name: string;
  /** The saved keys are in the keychain, or go there when saved; false: in the settings file, as plain text. */
  keys_in_keychain: boolean;
  /** Keys are in the keychain and cannot be read now: why. */
  keychain_problem?: string;
  /** After setting such a file aside: the name it has now, in the same folder. */
  set_aside?: string;
}

/** What "Forget my data" removed. */
export interface ForgetView {
  /** Cached rows deleted (null: this run has no cache). */
  cache_rows: number | null;
  /** Whether the log file was emptied (false: this run writes no log file). */
  log_cleared: boolean;
  /** Case files are kept: how many there are, and the folder they are in (home shortened to `~`). */
  cases_kept: number;
  cases_folder: string | null;
}

export interface LabelData {
  /** SHA3-256 over every pack's id and digest: one value for all the label data. */
  digest: string;
  labelled_addresses: number;
  packs: PackRef[];
  /** The fetched label file the packs of origin "label file" come from (ADR-0130); absent: the
   * labels built into the version that made the trace. */
  label_file?: LabelFileRef | null;
}

/** Which fetched label file a trace used: enough to find each pack's text again. */
export interface LabelFileRef {
  /** When its labels are of, in Unix seconds. */
  labels_of: number;
  /** The commit of the project whose `data/labels` holds its packs. */
  commit: string;
  /** The packs corrected since, and the commit that holds those. */
  corrected?: CorrectedPacks | null;
}

/** Packs of a label file taken from a later commit than the others, because a label in them was
 * found wrong. */
export interface CorrectedPacks {
  commit: string;
  /** The packs' ids. */
  packs: string[];
}

/** One label pack as a trace used it. */
export interface PackRef {
  id: string;
  title: string;
  as_of: string | null;
  labels: number;
  /** "label file": from the label file fetched since (ADR-0130). */
  origin: "built-in" | "label file" | "user" | "extra";
  /** File name only (never its folder); a built-in pack's file in data/labels. */
  file: string | null;
  /** SHA3-256 of the pack file. */
  digest: string;
}

/** New labels between versions (ADR-0130): what is in use, and when the app looks for more. */
export interface LabelUpdateView {
  /** This build can check a label file; false: it asks for none, and there is nothing to set. */
  available: boolean;
  /** The switch in Settings: look once a week without being asked. */
  automatic: boolean;
  /** Whether this program looks by itself while the switch is on: the desktop app does,
   * `chaintrail serve` never. */
  by_itself: boolean;
  /** When the labels in use are of, in Unix seconds; null: this build does not know its own. */
  labels_of: number | null;
  /** The label file in use; null: the labels built into this version. */
  in_use: LabelFileView | null;
  looking: boolean;
  last_look: LabelLookView | null;
  /** When it looks next by itself, in Unix seconds (now or earlier: at the next chance). */
  next_look: number | null;
  /** Nothing was fetched yet and the person has not decided anything: the start page says what the
   * app is going to do by itself. */
  to_say: boolean;
  newer_version: NewerVersionView | null;
}

/** The fetched label file in use. */
export interface LabelFileView {
  /** When it was made, in Unix seconds. */
  edition: number;
  labels_of: number;
  commit: string;
  packs: number;
  /** Packs of it that differ from the ones built into this version. */
  changed: number;
  /** Packs of it this version could not use as they stand: the built-in ones stay in use. */
  kept_built_in: number;
}

/** `new`: fetched and in use; `no_newer`; `failed`: `detail` says why, the labels in use stay;
 * `needs_newer_version`: newer labels are written in a way only a newer version reads. */
export type LabelLookOutcome = "new" | "no_newer" | "failed" | "needs_newer_version";

export interface LabelLookView {
  /** When, in Unix seconds. */
  at: number;
  outcome: LabelLookOutcome;
  detail: string | null;
}

/** The newest published version of ChainTrail, as the label file names it. */
export interface NewerVersionView {
  version: string;
  published: string | null;
  /** The releases page. */
  page: string;
}

/** Progress of a running trace (desktop "trace_progress" events; `trace_progress` command
 * in the browser). `ct_service::views::TraceProgress`. */
export interface TraceProgress {
  /** Desktop events: the trace they belong to. */
  id?: string | null;
  /** Bitcoin: transactions examined; account chains: address histories read (the one being
   * read counts); a facts check: facts checked. */
  txs_examined: number;
  pending: number;
  leads: number;
  /** "Check secondary source" only: the kind of fact being checked now (`ct_trace::CheckStep`). */
  checking?: CheckStep | null;
  /** Account traces: what is being read now (`ct_trace::Reading`), told as each request
   * starts. */
  reading?: Reading | null;
  /** "Check secondary source" only: the time left in seconds, from the work done and the work left
   * (ADR-0093); the last such time while the check waits for a source. */
  seconds_left?: number | null;
  /** "Check secondary source" only: how much of the work is done, 0 to 99. */
  percent?: number | null;
  /** The source a trace or a check waits for, when it has not answered for a while. */
  waiting?: Waiting | null;
  /** Bitcoin traces only: the most transactions still to read. */
  to_read?: StillToRead | null;
  /** Account traces only: how many of the wallets reached so far are done. */
  wallets?: WalletsDone | null;
}

/** The wallets a running account trace has reached, and how many it is done with (`ct_trace::WalletsDone`). */
export interface WalletsDone {
  checked: number;
  known: number;
}

/** What a running Bitcoin trace may still read, at most (`ct_trace::StillToRead`). */
export interface StillToRead {
  /** Under the "Max transactions to fetch" limit. */
  budget: number;
  /** Along long chains of payments, outside that limit. */
  chain: number;
  /** Whether such a chain is being followed now. */
  on_chain: boolean;
}

/** A source asked and not answering yet, and for how long (`ct_trace::Waiting`). */
export interface Waiting {
  source: string;
  seconds: number;
}

/** What a running account trace is reading now: the request that has started and not yet
 * answered. A history's pages count from 1. */
export type Reading =
  | { kind: "history"; address: string; asset: string; page: number; /** Movements read on the pages before, and the most read at one address. */ movements: number; most: number }
  | { kind: "transaction"; hash: string }
  | { kind: "address"; address: string }
  | { kind: "balances"; address: string }
  | { kind: "finishing" };

/** The kind of fact "Check secondary source" is checking; `second_try`: the facts a source did not answer
 * for the first time, asked once more. */
export type CheckStep = "transactions" | "spends" | "addresses" | "balances" | "histories" | "second_try";

// ---- commands -------------------------------------------------------------------------

/** Every command: name → [request, response]. Same names over Tauri and HTTP. */
export interface Commands {
  status: [Record<string, never>, StatusView];
  resolve: [{ query: string }, ResolveView];
  btc_address: [{ address: string; pages?: number; after?: string }, AddressView];
  btc_connect: [ConnectRequest, ConnectView];
  account_connect: [AccountConnectRequest, ConnectView];
  btc_tx: [{ txid: string }, TxView];
  btc_trace: [TraceRequest, TraceView];
  btc_trace_recall: [TraceRequest, TraceView | null];
  label_lookup: [{ address: string; chain?: Chain }, LabelView[]];
  label_packs: [Record<string, never>, PackView[]];
  label_add: [AddLabelRequest, LabelView[]];
  label_remove: [RemoveLabelRequest, LabelView[]];
  label_from_withdrawal: [WithdrawalSeedRequest, WithdrawalSeedView];
  update_ofac: [Record<string, never>, OfacUpdateView];
  update_check: [Record<string, never>, UpdateView];
  label_update_status: [Record<string, never>, LabelUpdateView];
  label_update_now: [Record<string, never>, LabelUpdateView];
  settings_label_updates: [{ automatic: boolean }, LabelUpdateView];
  account_tx: [AccountTxRequest, AccountTxView];
  account_trace: [AccountTraceRequest, AccountTraceView];
  account_trace_recall: [AccountTraceRequest, AccountTraceView | null];
  account_address: [AccountAddressRequest, AccountAddressView];
  account_facts: [AccountPlaceRequest, AccountSummaryView];
  account_whose: [AccountPlaceRequest, WhoseView | null];
  account_holdings: [AccountPlaceRequest, AccountHoldingsView];
  coin_worth: [WorthRequest, WorthView | null];
  watch_list: [Record<string, never>, WatchView];
  watch_add: [{ chain: Chain; address: string }, WatchView];
  watch_remove: [{ chain: Chain; address: string }, WatchView];
  watch_seen: [Record<string, never>, WatchView];
  watch_check: [{ now: boolean }, WatchView];
  case_list: [Record<string, never>, CaseListView];
  case_create: [{ title: string; notes?: string | null }, CaseFile];
  case_get: [{ id: string }, CaseFile];
  case_update: [CaseUpdateRequest, CaseFile];
  case_delete: [{ id: string }, null];
  case_add_trace: [CaseAddTraceRequest, CaseFile];
  case_trace: [{ id: string; trace: string }, CaseTraceView];
  case_update_trace: [CaseUpdateTraceRequest, CaseFile];
  case_remove_trace: [{ id: string; trace: string }, CaseFile];
  case_workspace: [{ id: string }, CaseWorkspace];
  case_save_finding: [CaseFindingRequest, CaseFile];
  case_remove_finding: [{ id: string; finding: string }, CaseFile];
  case_add_bookmark: [{ id: string; name: string; target: RecordRef; note?: string }, CaseFile];
  case_remove_bookmark: [{ id: string; bookmark: string }, CaseFile];
  case_picture_add: [CasePictureAddRequest, CaseFile];
  case_picture_update: [CasePictureUpdateRequest, CaseFile];
  case_pictures_order: [CasePicturesOrderRequest, CaseFile];
  case_picture_remove: [CasePictureIdRequest, CaseFile];
  case_picture_image: [CasePictureIdRequest, PictureImageView];
  case_activity: [{ id: string; subject?: string | null; limit?: number | null; skip?: number | null; kind?: ActivityKind | null }, CaseActivityView];
  case_log: [{ id: string; kind: "report_made"; text: string }, null];
  case_search: [{ query: string; case?: string | null; limit?: number | null }, CaseSearchView];
  case_set_workspace: [CaseWorkspaceRequest, CaseWorkspace];
  case_annotate: [CaseAnnotateRequest, CaseFile];
  /** `without_about`: without the name, reference, addresses and account given for reports. */
  case_export: [{ id: string; without_about?: boolean }, CaseExport];
  /** `bundle`: the case file's text (what the app sends), or its JSON (`cases.rs` `ImportText`). */
  case_import: [{ bundle: unknown }, CaseFile];
  verify_trace: [VerifyRequest, Verification];
  verify_plan: [VerifyRequest, CheckPlanView];
  trace_evidence: [VerifyRequest, EvidenceTextView];
  verify_recall: [VerifyRequest, Verification | null];
  trace_answers: [TraceAnswersRequest, TraceAnswersView];
  timestamp_digest: [TimestampRequest, TimestampView];
  settings_get: [Record<string, never>, SettingsView];
  settings_set_alchemy_key: [{ key: string }, SettingsView];
  settings_set_infura_key: [{ key: string }, SettingsView];
  settings_set_trongrid_key: [{ key: string }, SettingsView];
  settings_set_fastnear_key: [{ key: string }, SettingsView];
  settings_set_blockscout_key: [{ key: string }, SettingsView];
  settings_set_proxy: [{ proxy: string }, SettingsView];
  settings_set_aside: [Record<string, never>, SettingsView];
  settings_open_keychain: [Record<string, never>, SettingsView];
  data_forget: [Record<string, never>, ForgetView];
}

// ---- "Are these wallets connected?" (crates/ct-service/src/connect.rs, ADR-0115) --------

export interface ConnectRequest {
  addresses: string[];
  /** Wallets nobody asked about that may be read, and steps out that may be gone; none for the usual. */
  max_wallets?: number | null;
  max_steps?: number | null;
}

/** The same on an account chain, where only dealings are listed so far. */
export interface AccountConnectRequest {
  chain: AccountChain;
  addresses: string[];
}

/** `all`: one group holds all of them; `some`; `weak`: only weak links; `none_found`. */
export type ConnectAnswer = "all" | "some" | "weak" | "none_found";

/** What links two addresses (`ct_heuristics::btc::connect::LinkKind`), strongest first. */
export type LinkKind = "one_key" | "spent_together" | "change" | "emptied_together" | "pass_through" | "first_ether" | "paid" | "shared_receiver";

export interface ConnectView {
  chain: Chain;
  answer: ConnectAnswer;
  /** Those asked about, in the order given, then the quiet ones read between them. */
  addresses: ConnectAddressView[];
  groups: ConnectGroupView[];
  /** Which of them has full control over which (Tron): a fact that joins nobody, so `answer` does not count it. */
  controls: ConnectControlView[];
  links: ConnectLinkView[];
  waves: ConnectWaveView[];
  /** What looks like a link and was not counted. */
  set_aside: ConnectSetAsideView[];
  not_looked_at: number;
  /** The search further out, where what the wallets did themselves did not join them all. */
  search: ConnectSearchView | null;
  source: string;
}

/** The key of `holder` alone has the owner's right over `over`: it can move all of it and change who may. */
export interface ConnectControlView {
  holder: string;
  over: string;
  /** The account's own key can still do so alone too. */
  own_key: boolean;
}

/** `joined`: all were joined; `limit`: as many wallets read as were allowed; `step_limit`: every wallet
 * within the steps allowed was read and strong signs lead further; `nothing_left`; `stopped`
 * by the person; `refused`: the data source stopped answering. */
export type ConnectSearchEnd = "joined" | "limit" | "step_limit" | "nothing_left" | "stopped" | "refused";

export interface ConnectSearchView {
  /** Wallets nobody asked about that were read or looked at. */
  read: number;
  /** The limits it ran with. */
  max_wallets: number;
  max_steps: number;
  end: ConnectSearchEnd;
  /** The other wallets strong signs lead to, for each set of wallets asked about that are joined. */
  others: ConnectOthersView[];
}

/** Wallets that probably have the same owner as those of `of`. */
export interface ConnectOthersView {
  of: string[];
  count: number;
  /** The nearest of them, the first 50. */
  others: string[];
  /** The signs they were reached by. */
  kinds: LinkKind[];
  /** That they have one owner with those of `of`. */
  claim: Claim;
}

export interface ConnectAddressView {
  address: string;
  asked: boolean;
  labels: LabelView[];
  tx_count: number;
  /** The source counted only that far. */
  at_least: boolean;
  /** Transactions read, the newest (on an account chain: movements). */
  read: number;
  whole: boolean;
  busy: boolean;
  /** Emptied as an exchange empties the address it gave a customer. */
  deposit: boolean;
}

export interface ConnectGroupView {
  members: string[];
  between: string[];
  claim: Claim;
  /** The one hand can be a service's: then its customers are different people. */
  maybe_service: boolean;
  /** The busy address their coins were sent on to whole when spent together, as a service gathers deposits. */
  swept_into: ConnectSweptView | null;
  /** How many wallets were emptied in the largest go that joins members, where those are many. */
  emptied_among: number | null;
}

export interface ConnectSweptView {
  address: string;
  tx_count: number;
}

/** One sign with every wallet it links: a transaction that spends coins of ten is one sign. */
export interface ConnectLinkView {
  kind: LinkKind;
  wallets: string[];
  /** The address both used. */
  via: string | null;
  /** For the change of a payment: the one of `wallets` that took it. */
  change: string | null;
  txids: string[];
  tx_count: number;
  time: number;
  both_ways: boolean;
  /** For a payment or a first ether that went one way: the one of `wallets` it came from. */
  payer: string | null;
  claim: Claim;
}

/** Addresses emptied into one place in one go. */
export interface ConnectWaveView {
  to: string;
  from_time: number;
  to_time: number;
  count: number;
  /** Those asked about; the others are counted and not named, they can be strangers. */
  asked: string[];
}

export type ConnectSetAsideView =
  | { why: "named"; address: string; entity: string; used_by: string[] }
  | { why: "busy"; address: string; tx_count: number; at_least?: boolean; used_by: string[] }
  | { why: "contract"; address: string; used_by: string[] }
  | { why: "payer"; address: string; used_by: string[] }
  /** Transactions they signed together that several parties built: the first of them, and how many. */
  | { why: "coin_join"; txids: string[]; tx_count: number; used_by: string[] }
  | { why: "trade"; txids: string[]; tx_count: number; used_by: string[] }
  | { why: "deposit"; txids: string[]; tx_count: number; used_by: string[] };

// ---- case files (crates/ct-service/src/cases.rs, ADR-0013) ----------------------------

/** Which trace engine made a saved trace. */
export type TraceKind = "bitcoin" | "account";

/** A case without its traces' contents (`case.json`). */
export interface CaseFile {
  format: string;
  version: number;
  id: string;
  title: string;
  notes: string;
  created_at: number;
  updated_at: number;
  next_trace: number;
  traces: CaseTraceEntry[];
  annotations: Annotation[];
  /** Number of the next finding (`f<n>`); never reused. */
  next_finding: number;
  /** Structured findings, in the order they were added (ADR-0036). */
  findings: CaseFinding[];
  next_bookmark: number;
  bookmarks: Bookmark[];
  /** The details for a report's first page (ADR-0068); absent when none was given. */
  about?: CaseAbout;
  /** Number of the next picture (`p<n>`); never reused. */
  next_picture?: number;
  /** Snips of the saved traces' views and pictures the investigator supplied (ADR-0075);
   * absent when there are none. */
  pictures?: CasePicture[];
}

// ---- pictures (crates/ct-service/src/cases/pictures.rs, ADR-0075) ---------------------

export type PictureKind = "view" | "supplied";
export type PictureFormat = "png" | "jpeg";

/** The part of a picture shown and printed, in its own pixels. */
export interface PictureCrop {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** A picture as the case lists it. */
export interface CasePicture {
  /** `p1`, `p2`, …: never reused in a case. */
  id: string;
  kind: PictureKind;
  /** The saved trace a snip is of. */
  trace?: string;
  /** The tab it was taken of (a `BoardView`). */
  view?: string;
  /** The lead chosen when it was taken: its index in the trace's leads (or the followed
   * trace's, with `follow`). */
  lead?: number;
  /** The lead is one of a trace followed on from a point (ADR-0074): its number. */
  follow?: number;
  /** The points in view, by their ids on the board's graph. */
  points?: string[];
  /** The app's caption, written from the record when it was taken ("" for a supplied one). */
  shows: string;
  /** The investigator's own words. */
  words: string;
  taken_at: number;
  format: PictureFormat;
  width: number;
  height: number;
  bytes: number;
  /** SHA-256 of the file, lowercase hex. */
  sha256: string;
  left_out?: boolean;
  crop?: PictureCrop;
  /** Moved by the investigator to "Your pictures". */
  own?: boolean;
  /** The investigator's place for it in its part (1 first). */
  place?: number;
  /** The details a camera or phone hid in the file as added (ADR-0090); absent: it held none. */
  hidden?: HiddenDetails;
}

/** What a picture's file held besides the picture (`cases/pictures/clean.rs`). */
export type HiddenKind = "location" | "camera" | "author" | "other";

export interface HiddenDetails {
  found: HiddenKind[];
  /** Kept in the file by the choice of the person who added it; else they were taken out. */
  kept?: boolean;
  /** SHA-256 of the file as added, before they were taken out (`sha256` is of the file as kept). */
  added_sha256?: string;
}

export interface CasePictureAddRequest {
  id: string;
  kind: PictureKind;
  trace?: string | null;
  view?: string | null;
  lead?: number | null;
  follow?: number | null;
  points?: string[];
  shows?: string;
  words?: string;
  taken_at?: number | null;
  /** The file, base64. */
  data: string;
  /** Keep the file as it is, with the details a camera or phone hides in it (only when the
   * person ticks it; ADR-0090). */
  keep_details?: boolean;
}

export interface CasePictureUpdateRequest {
  id: string;
  picture: string;
  words?: string | null;
  previous_words?: string | null;
  left_out?: boolean | null;
  crop?: PictureCrop | null;
  /** Shows the whole picture again. */
  whole?: boolean;
  own?: boolean | null;
}

export interface CasePicturesOrderRequest {
  id: string;
  pictures: string[];
}

export interface CasePictureIdRequest {
  id: string;
  picture: string;
}

/** A picture's file, handed out only while its bytes give its fingerprint. */
export interface PictureImageView {
  picture: string;
  format: PictureFormat;
  sha256: string;
  /** Base64; null when it could not be read or no longer gives its fingerprint. */
  data: string | null;
  /** Why it is null, in words. */
  problem: string | null;
}

/** What the person making a report says about it, for its first page (mirrors
 * `cases::CaseAbout`): as they give it, kept in the case file only; ChainTrail checks none of it. */
export interface CaseAbout {
  name: string;
  reference: string;
  own_address: string;
  what_happened: string;
}

/** The part of those details that is about one payment (mirrors `cases::TraceAbout`): kept with
 * the saved trace it belongs to. */
export interface TraceAbout {
  own_address: string;
  what_happened: string;
}

/** What a finding or bookmark points to (mirrors `cases::RecordRef`). */
export type RecordRef =
  | { kind: "address"; chain: Chain; address: string }
  | { kind: "transaction"; chain: Chain; txid: string }
  | { kind: "trace"; trace: string }
  /** `lead` is the index in the saved trace's leads (shown from 1). */
  | { kind: "lead"; trace: string; lead: number }
  | { kind: "finding"; finding: string };

/** The investigator's own confidence in an assessment; never computed by ChainTrail. */
export type FindingConfidence = "low" | "moderate" | "high";

/** A structured finding: the observation (with the records it rests on) kept apart from the
 * investigator's assessment. Every text field is the investigator's own words. */
export interface CaseFinding {
  id: string;
  title: string;
  observation: string;
  records: RecordRef[];
  assessment: string;
  confidence: FindingConfidence | null;
  limitations: string;
  questions: string;
  created_at: number;
  updated_at: number;
}

export interface Bookmark {
  id: string;
  name: string;
  target: RecordRef;
  note: string;
  created_at: number;
}

/** Add a finding (`finding` absent) or replace one's fields. */
export interface CaseFindingRequest {
  id: string;
  finding?: string | null;
  /** The finding's `updated_at` the editor started from (conflict if it changed). */
  previous_updated_at?: number | null;
  title: string;
  observation: string;
  records: RecordRef[];
  assessment: string;
  confidence: FindingConfidence | null;
  limitations: string;
  questions: string;
}

export type ActivityKind =
  | "case_created"
  | "case_imported"
  | "case_renamed"
  | "case_notes_changed"
  | "case_exported"
  | "trace_saved"
  | "trace_renamed"
  | "trace_note_changed"
  | "trace_removed"
  | "note_written"
  | "note_changed"
  | "note_removed"
  | "finding_added"
  | "finding_changed"
  | "finding_removed"
  | "bookmark_added"
  | "bookmark_removed"
  | "facts_verified"
  | "report_made"
  | "report_details_changed"
  | "picture_added"
  | "picture_changed"
  | "picture_removed"
  | "other";

/** One entry of a case's activity log. */
export interface ActivityView {
  at: number;
  kind: ActivityKind;
  /** `case`, `notes`, `trace:t1`, `note:<chain>:<address|transaction>:<item>`, `finding:f1`, `bookmark:b1`. */
  subject: string;
  text: string;
  /** What was there before (sent only when one subject's entries are asked for). */
  previous: unknown;
  /** Whether it keeps what was there before. */
  restorable: boolean;
  data: unknown;
}

/** Which text of a case a search matched (mirrors `cases::SearchField`). */
export type SearchField =
  | "case_title"
  | "case_notes"
  | "trace_title"
  | "trace_note"
  | "trace_seed"
  | "trace_data"
  | "note_item"
  | "note"
  | "finding_title"
  | "finding_observation"
  | "finding_assessment"
  | "finding_limitations"
  | "finding_questions"
  | "finding_record"
  | "bookmark_name"
  | "bookmark_note"
  | "bookmark_target";

/** One match of a search across cases: where it is, never a claim about the chain. */
export interface SearchHit {
  case_id: string;
  case_title: string;
  field: SearchField;
  /** What holds the match, in words. */
  place: string;
  /** What it is about in the case, if one thing. */
  target: RecordRef | null;
  chain: Chain | null;
  before: string;
  matched: string;
  after: string;
}

export interface CaseSearchView {
  hits: SearchHit[];
  cases: number;
  truncated: boolean;
  /** The query looked like an id, so saved traces' data was searched too. */
  searched_trace_data: boolean;
  problems: string[];
}

export interface CaseActivityView {
  /** Newest first. */
  entries: ActivityView[];
  total: number;
  /** Lines of the log that could not be read. */
  damaged: number;
}

/** A saved trace as the case lists it. */
export interface CaseTraceEntry {
  id: string;
  kind: TraceKind;
  title: string;
  note: string;
  /** When it was saved into the case; the trace ran at `generated_at`. */
  saved_at: number;
  chain: Chain;
  direction: Direction;
  seed: string;
  /** Base units of `symbol` (decimal string). */
  seed_amount: Units;
  symbol: string;
  decimals: number;
  leads: number;
  endpoints: number;
  /** Stopped early, or branches lost to data errors. */
  partial: boolean;
  generated_at: number;
  tip_height: number | null;
  label_digest: string | null;
  app_version: string | null;
  continued_from: string | null;
  /** The request that made it, to run it again. */
  request: TraceRequest | AccountTraceRequest;
  /** Came in with an imported case file and has not passed Check secondary source on this computer since. */
  imported?: boolean;
  /** Came in with an imported case file and has passed Check secondary source here since: its facts were checked here, its
   * result is the file's. */
  imported_checked?: boolean;
  /** What the person making a report said about this payment, for its first page. */
  about?: TraceAbout;
}

export type AnnotationTarget = "address" | "transaction";

/** The investigator's own note on an address or transaction: never a label. */
export interface Annotation {
  chain: Chain;
  target: AnnotationTarget;
  /** As trace reports write it. */
  item: string;
  note: string;
  updated_at: number;
}

export interface CaseSummary {
  id: string;
  title: string;
  created_at: number;
  updated_at: number;
  traces: number;
  annotations: number;
  findings: number;
}

export interface CaseListView {
  /** Most recently changed first. */
  cases: CaseSummary[];
  /** Case folders that could not be read. */
  problems: string[];
  /** Where the cases are kept, the home folder shortened to `~`. */
  folder: string;
}

export interface CaseUpdateRequest {
  id: string;
  title?: string | null;
  notes?: string | null;
  /** The notes the editor started from: refused (`conflict`) if the stored notes differ. */
  previous_notes?: string | null;
  /** The details for a report's first page, all of them (empty fields clear them). */
  about?: CaseAbout | null;
}

export interface CaseAddTraceRequest {
  id: string;
  kind: TraceKind;
  request: TraceRequest | AccountTraceRequest;
  view: TraceView | AccountTraceView;
  view_state?: unknown;
  title?: string | null;
  note?: string | null;
}

export interface CaseUpdateTraceRequest {
  id: string;
  trace: string;
  title?: string | null;
  note?: string | null;
  previous_note?: string | null;
  view_state?: unknown;
  /** The first page's details: name and reference go to the case, the rest to this trace. */
  about?: CaseAbout | null;
}

export interface CaseAnnotateRequest {
  id: string;
  chain: Chain;
  target: AnnotationTarget;
  item: string;
  /** Empty removes the note. */
  note: string;
  /** The note the editor started from ("" for a new one). */
  previous?: string | null;
}

/** Where the investigator was in a case (`workspace.json`, ADR-0036): UI state only. */
export interface CaseWorkspace {
  format: string;
  version: number;
  /** When it was last written (0: never). */
  updated_at: number;
  /** The saved trace last opened, if it is still in the case. */
  last_trace: string | null;
  /** What was on screen in that trace. */
  view_state: unknown;
}

export interface CaseWorkspaceRequest {
  id: string;
  last_trace: string;
  view_state?: unknown;
}

/** A saved trace with the case's entry for it. */
export interface CaseTraceView {
  case_id: string;
  case_title: string;
  entry: CaseTraceEntry;
  request: TraceRequest | AccountTraceRequest;
  view: TraceView | AccountTraceView;
  view_state: unknown;
}

/** One case in a single file. */
export interface CaseExport {
  format: string;
  version: number;
  exported_at: number;
  app_version: string;
  case: CaseFile;
  traces: unknown[];
  /** The facts each saved trace read (evidence files' text, by trace id). */
  evidence?: Record<string, string>;
  /** Each picture's file, base64, by picture id (ADR-0075). */
  pictures?: Record<string, string>;
}

// ---- Ethereum and Tron (account chains, ADR-0012) -------------------------------------
//
// Every amount is a whole number of base units of its asset (wei, sun, token units) written
// as a decimal string: wei do not fit a JavaScript number. Format with the BigInt helpers in
// lib/format.ts (`formatUnits`), never with Number arithmetic.

/** Base units of an asset as a decimal string, e.g. "1500000000000000000" (1.5 ETH). */
export type Units = string;

export type AccountChain = Exclude<Chain, "bitcoin">;

/** How the traced part of each payment from a mixed address is chosen (TRACING.md §5). */
export type AllocationRule = "pro_rata" | "fifo" | "lifo" | "libr" | "poison";

export type TransferKind = "native" | "internal" | "token";

/** An asset as the UI shows it (views.rs `AssetView`). */
export interface AssetView {
  symbol: string;
  decimals: number;
  /** Token contract; null for the native coin. */
  contract: string | null;
}

/** An asset as serialised by ct-core (`Asset`): inside trace reports and graphs. */
export interface Asset {
  chain: Chain;
  symbol: string;
  decimals: number;
  contract: Address | null;
}

export interface AccountTxRequest {
  chain: AccountChain;
  hash: string;
}

export interface TransferView {
  /** Position in the transaction. */
  index: number;
  kind: TransferKind;
  from: string;
  to: string;
  from_label: LabelView | null;
  to_label: LabelView | null;
  asset: AssetView;
  amount: Units;
}

export interface AccountTxView {
  chain: AccountChain;
  hash: string;
  block: BlockRef | null;
  success: boolean;
  from: string;
  /** null for a contract creation. */
  to: string | null;
  from_label: LabelView | null;
  to_label: LabelView | null;
  /** Fee in the native coin's base units. */
  fee: Units;
  fee_asset: AssetView;
  /** The selector or the name the source gave. */
  method: string | null;
  /** The method decoded (Ethereum, ADR-0024): a fact only when `basis.kind` is `verified_abi`. */
  method_name?: MethodNameView | null;
  transfers: TransferView[];
  /** The source lists no ether moved by contracts on this chain (Arbitrum One, OP Mainnet; ADR-0026). */
  internal_unlisted?: boolean;
}

export type MethodBasis =
  | { kind: "verified_abi" }
  | { kind: "proxy_implementation"; implementation: string }
  | { kind: "signature_database"; others: number };

export interface MethodNameView {
  selector: string;
  /** The function's name, e.g. `transfer`. */
  name: string;
  /** Its full signature, e.g. `transfer(address,uint256)`. */
  signature: string;
  basis: MethodBasis;
}

export interface AccountTraceRequest {
  chain: AccountChain;
  hash: string;
  /** The recipient whose funds are followed (forward) or traced back (backward). */
  to: string;
  /** Token contract; null or empty for the native coin. */
  token?: string | null;
  /** More starts of the same trace, in the same asset (ADR-0095). Left out when there are none. */
  more?: AccountTraceStart[];
  direction: Direction;
  max_hops?: number | null;
  /** Most addresses whose history is read. */
  max_addresses?: number | null;
  /** Most movements read of one address's history. */
  max_history?: number | null;
  /** Minimum branch in base units of the seed asset. */
  min_units?: Units | null;
  rule?: AllocationRule | null;
  check_addresses?: boolean | null;
  /** Continue an earlier trace: follow only this much (base units). */
  share_units?: Units | null;
  mixed_in?: string | null;
  continued_from?: string | null;
  /** Trace as the chain stood at this block (a saved trace re-run at its recorded tip). */
  as_of_height?: number | null;
}

/** One more start of an account trace from several: what a transaction paid an address. */
export interface AccountTraceStart {
  hash: string;
  to: string;
  /** Continue an earlier trace from this start: follow only this much (base units); the
   * first start's is the request's `share_units`. */
  share_units?: Units | null;
  /** The earlier trace's funds at this start were mixed in this transaction. */
  mixed_in?: string | null;
}

export interface AccountTraceConfig {
  direction: Direction;
  max_hops: number;
  max_addresses: number;
  max_history: number;
  min_amount: Units | null;
  rule: AllocationRule;
  check_addresses: boolean;
  stop_confidence: Confidence;
  seed_share: Units | null;
  mixed_in: string | null;
  continued_from: string | null;
  /** Traced as the chain stood at this block: later movements were ignored. */
  as_of_height?: number | null;
}

export interface AccountLead {
  kind: LeadKind;
  title: string;
  category: EntityCategory | null;
  address: Address | null;
  /** The traced address next to this lead on the path. */
  via: Address | null;
  /** The transfer's transaction that reached the lead (on its first route). */
  tx_hash: string | null;
  asset: Asset;
  /** Traced amount in base units of `asset`. */
  amount: Units;
  /** How much of the seed amount this lead stands for (seed-asset units); equal to
   * `amount` unless the funds were swapped on the way. */
  seed_equivalent: Units;
  /** How much of `amount` is traced funds whatever the allocation rule (the rule-independent
   * lower bound, TRACING.md §5): equal to `amount` when the funds were never mixed or mixed
   * only with funds too small to replace them (dust); "0" after a swap. Missing in reports
   * from before it existed. */
  certain?: Units;
  first_time: number | null;
  hops: number;
  confidence: Confidence;
  claim: Claim;
  path: string[];
  /** Transaction where the traced funds were first mixed with other funds (or swapped):
   * from there on amounts are allocations under the trace's rule. */
  mixed_in: string | null;
  /** Forward, at a labelled bridge: each transfer into it on the way and the deposit the
   * bridge recorded for it (ADR-0025). Absent elsewhere and in older reports. */
  bridge_exits?: BridgeExit[];
}

export type BridgeProtocol =
  | "op_stack"
  | "arbitrum"
  | "polygon_pos"
  | "scroll"
  | "linea"
  | "starknet"
  | "ronin"
  | "zksync"
  | "hop"
  | "hop_cctp"
  | "synapse"
  | "synapse_and_swap"
  | "wormhole"
  | "wormhole_with_payload"
  | "cctp";

/** A deposit as the bridge contract's event records it on the chain the funds leave: an
 * on-chain fact about what the contract recorded (mirrors `ct_core::BridgeDeposit`). */
export interface BridgeDeposit {
  /** Log index of the event. */
  index: number;
  protocol: BridgeProtocol;
  /** The contract that recorded it. */
  contract: Address;
  /** A second contract whose event the record rests on (Arbitrum ether deposits). */
  relay?: Address | null;
  /** As the event names it (Arbitrum names a contract by its alias); absent where the record
   * names none (Hop, ADR-0031): it is then the transfer's by the rule for such records. */
  depositor?: Address | null;
  /** Who receives on the other chain (an address there). */
  recipient: string;
  token?: Address | null;
  /** The token on the other chain, when the event names it. */
  remote_token?: string | null;
  amount: Units;
  /** The fee the deposit paid with it, as its record says (ADR-0028); absent when none. */
  fee?: DepositFee;
  /** The transaction the deposit creates on the chain it goes to, derived from this
   * receipt's records (ADR-0026); absent where the app cannot derive it. */
  arrival?: ArrivalRef | null;
  /** A withdrawal from a rollup: what Ethereum's portal or outbox knows it by (ADR-0027). */
  withdrawal?: WithdrawalRef | null;
  /** The chain the record names by id, where one bridge serves several (ZKsync, ADR-0030;
   * Hop, ADR-0031). */
  to_chain?: ToChain | null;
  /** The swap the record asks for on the chain it goes to (Synapse's `TokenDepositAndSwap`,
   * Hop's minimum and deadline; ADR-0032): what the record states, not what happens there. */
  swap?: SwapAsk | null;
  /** What a Wormhole record states in Wormhole's own terms (ADR-0033). */
  wormhole?: WormholeMessage | null;
  /** What a burn by Circle's CCTP states in Circle's own terms (ADR-0117). */
  cctp?: CctpMessage | null;
}

/** Mirrors `ct_core::CctpMessage` (ADR-0117). */
export interface CctpMessage {
  /** CCTP's version: 1 or 2. */
  version: number;
  /** Version 1: the message's number on this chain. Version 2's record has none. */
  nonce?: number | null;
  /** Circle's number of the chain the USDC was burned on. */
  from_domain: number;
  /** Version 2: the most that may be kept as a fee when it is minted (decimal base units). */
  max_fee: string;
  /** Version 2: the finality asked for; 0 in version 1. */
  min_finality: number;
  /** The bytes the message carries for the recipient's contract. */
  hook?: { len: number; keccak: string } | null;
  /** The burn's block time. */
  time: number;
}

/** Mirrors `ct_core::CctpMint` (ADR-0117): the message a mint names. */
export interface CctpMint {
  /** Circle's number of the chain the USDC was burned on. */
  from_domain: number;
  /** Version 1 a decimal number, version 2 a 32-byte word. */
  nonce: string;
  /** What was kept of the burned amount as a fee, in base units. */
  fee: string;
}

/** Mirrors `ct_core::WormholeMessage` (ADR-0033). */
export interface WormholeMessage {
  /** The core contract's count of the token bridge's messages. */
  sequence: number;
  /** The record's amount and fee in Wormhole's units (the token's base units cut to at most 8
   * decimals). */
  amount: Units;
  fee: Units;
  /** The token's `decimals()` at the block, which scaled them to base units. */
  decimals: number;
  /** A Wormhole-wrapped token's home: Wormhole's chain id and the token's 32-byte word there. */
  origin?: { chain: number; address: string } | null;
  /** The bytes a transfer-with-payload carries for its recipient contract. */
  payload?: { len: number; keccak: string } | null;
  /** The core contract's message fee at the block, in wei (read before and after it). */
  message_fee?: Units | null;
}

/** Mirrors `ct_core::SwapAsk`: decimal strings of the record's 256-bit words. */
export interface SwapAsk {
  /** Synapse: the indexes, in its pool there, of the token swapped from and to. */
  indexes?: [number, number] | null;
  /** The least the swap is to give, in base units of the token there. */
  min_out: string;
  /** Until when the swap may be made, as recorded (a unix time). */
  deadline: string;
}

/** Mirrors `ct_core::ToChain`. */
export interface ToChain {
  /** The chain id the record names (on-chain fact). */
  id: number;
  /** Whose numbering `id` is in: EIP-155's (absent) Wormhole's own (ADR-0033) or
   * Circle's domains (ADR-0117). */
  numbering?: "eip155" | "wormhole" | "circle";
  /** The chain's contract whose request names the recipient: the one Ethereum's Bridgehub
   * names for `id` at the deposit's block. */
  contract?: Address | null;
}

/** Mirrors `ct_core::DepositFee`: what a deposit paid besides its amount, in the deposited
 * asset (ADR-0028; Hop's relayer fee, ADR-0031). */
export interface DepositFee {
  /** Stated by the record: the transfer into the bridge is the amount plus this. */
  stated?: Units;
  /** The bridge kept a fee its record does not state: the transfer is at least the amount. */
  unstated?: boolean;
  /** Where the bridge refunds the part of the fee it does not use. */
  refund_to?: string;
}

/** Mirrors `ct_core::WithdrawalRef`: computed from the rollup's records, never searched for. */
export interface WithdrawalRef {
  /** Where it is finalized (Ethereum). */
  chain: Chain;
  /** The rollup's portal (OP Stack) or outbox (Arbitrum) there. */
  contract: string;
  /** The OP Stack withdrawal hash, or Arbitrum's outbox position (32-byte hex). */
  id: string;
  /** OP Stack withdrawals through the messenger: the hash Ethereum's messenger relays it under. */
  message?: string | null;
}

/** Mirrors `ct_core::ArrivalRef`: computed from the deposit's records, never searched for. */
export interface ArrivalRef {
  chain: Chain;
  tx_hash: string;
}

/** Funds a deposit brought to its recipient on the other chain (mirrors `ct_core::BridgeArrival`):
 * a fact of that chain. */
export interface BridgeArrival {
  chain: Chain;
  tx_hash: string;
  block_height: number;
  time: number;
  recipient: Address;
  asset: Asset;
  amount: Units;
  /** The event that records the delivery (log index), when a contract passed the funds on (the OP
   * Stack standard bridges, the portal, Arbitrum's bridge); absent when the transaction itself
   * carried them. */
  event_index?: number | null;
  /** For a withdrawal: the one this Ethereum transaction finalizes (ADR-0027). */
  withdrawal?: WithdrawalRef | null;
  /** For USDC minted by Circle's CCTP: the message the mint names (ADR-0117). */
  cctp?: CctpMint | null;
}

/** What the chain a deposit went to shows for it (mirrors `ct_core::ArrivalOutcome`). */
export type ArrivalOutcome =
  | ({ status: "arrived" } & BridgeArrival)
  | { status: "not_delivered"; chain: Chain; tx_hash: string; reason: string }
  | { status: "unknown"; reason: string };

/** Ether a bridge's contract wrapped as WETH before its record of WETH (mirrors
 * `ct_trace::account::Wrap`): WETH9's `Deposit` log, an on-chain fact. */
export interface Wrap {
  /** The WETH contract. */
  weth: Address;
  /** The `Deposit` log's index in the receipt. */
  index: number;
  /** The bridge's contract it credited. */
  credited: Address;
  /** Other wraps of the same amount crediting the bridge: which is this ether's is not known. */
  others: number;
  /** Wormhole: the part below its units (10^10 wei) its token bridge sent back to the sender. */
  returned?: Units | null;
  /** Wormhole: the core's message fee at the block, passed on to the core out of the ether. */
  message_fee?: Units | null;
}

/** Mirrors `ct_trace::account::PassedOn` (ADR-0117). */
export interface PassedOn {
  /** The contract that burned it, as the burn's record names it. */
  by: Address;
  /** The traced part of what was burned. */
  amount: Units;
}

export type BridgeOutcome =
  | {
      status: "recorded";
      /** The recording contract's label: which chain the bridge leads to is an attribution. */
      destination: string;
      destination_claim: Claim;
      deposit: BridgeDeposit;
      /** Other matching records that say the same (recipient, chain, token, amount, fee). */
      identical: number;
      /** The transfer was ether and the record is of WETH: the bridge's contract wrapped it
       * first (ADR-0032). Absent otherwise. */
      wrap?: Wrap | null;
      /** The transfer reached another contract, which passed it on into the bridge in the same
       * transaction (ADR-0117). */
      passed_on?: PassedOn | null;
    }
  /** Several matching records that differ: which is this transfer's is not known. */
  | { status: "ambiguous"; recipients: string[] }
  | { status: "not_recorded"; reason: string };

/** A transfer into a bridge that carried traced funds, and what the bridge recorded for it. */
export interface BridgeExit {
  tx_hash: string;
  from: Address;
  bridge: Address;
  asset: Asset;
  /** Traced part of the transfer. */
  amount: Units;
  /** The whole transfer. */
  transfer_amount: Units;
  outcome: BridgeOutcome;
  /** What the chain the recorded deposit went to shows for it (ADR-0026), when it was looked up. */
  arrival?: ArrivalOutcome | null;
}

export type AccountFlowRole = { role: "payment" } | { role: "swap" } | { role: "source" };

export interface AccountFlow {
  tx_hash: string;
  hop: number;
  time: number | null;
  from: Address;
  to: Address;
  asset: Asset;
  /** Traced part of the transfer (base units of `asset`). */
  amount: Units;
  /** The whole transfer as on chain. */
  transfer_amount: Units;
  seed_equivalent: Units;
  /** Part of `amount` that is traced funds whatever the rule (see `AccountLead.certain`). */
  certain?: Units;
  role: AccountFlowRole;
  note: string | null;
  mixed_in: string | null;
  /** Both sides of a swap: the contract that swapped. */
  swap?: SwapVia | null;
}

export interface SwapVia {
  contract: Address;
  /** Its label, or its verified contract name, when known. */
  name: string | null;
  /** This transfer stands for an equal share between so many assets, whose worth beside each other is not known (ADR-0152). */
  equal?: number | null;
}

export interface AccountTraceStats {
  /** Address histories read. */
  histories: number;
  /** History pages and transactions fetched. */
  requests: number;
  addresses_checked: number;
  /** Traced value paid as transaction fees (seed-asset units). */
  fees: Units;
  /** Traced value in branches below the minimum (seed-asset units). */
  below_threshold: Units;
  /** Credits the outflows needed that the histories did not show (counted as untraced). */
  shortfalls: number;
  /** Replay corrections that could not be taken back (seed-asset units). */
  over_allocated: Units;
  budget_exhausted: boolean;
  swaps: number;
  /** Addresses whose ether the source does not list (paid by contracts) was placed by their
   * balance at blocks (ADR-0026); absent in traces made before. */
  unlisted_placed?: number;
}

export interface AccountSmallBranch {
  tx_hash: string;
  /** Sender and recipient of the transfer in both directions (backward, `from` is the
   * source the branch would continue to). */
  from: Address;
  to: Address;
  asset: Asset;
  /** Traced share, in `asset`. */
  amount: Units;
  /** The same share in the seed asset. */
  seed_equivalent: Units;
  hop: number;
  /** Set when the share is an allocation. */
  mixed_in: string | null;
}

/** One more start as a recording's seed keeps it (`AccountSeed::more`). */
export interface AccountStart {
  tx_hash: string;
  to: Address;
  share?: Units | null;
  mixed_in?: string | null;
}

/** One start of a trace from several, as on chain. */
export interface AccountStartTransfer {
  tx: string;
  from: Address;
  to: Address;
  time: number | null;
  amount: Units;
  /** The part of it that is traced (less than `amount` when continuing with a share). */
  traced: Units;
}

export interface AccountTraceReport {
  chain: AccountChain;
  direction: Direction;
  /** "txhash → address (asset)". */
  seed: string;
  seed_asset: Asset;
  seed_amount: Units;
  /** The seed transfer as on chain (the traced seed_amount is less when continuing a share). */
  seed_tx: string;
  seed_from: Address;
  seed_to: Address;
  seed_time: number | null;
  /** With several starts: the sum of every start's transfer. */
  seed_transfer_amount: Units;
  /** Every start of a trace from several (ADR-0095), the first one first; absent or empty
   * for a trace from one start, whose seed fields above say it all. */
  starts?: AccountStartTransfer[];
  min_amount: Units;
  config: AccountTraceConfig;
  /** The rule's short name: "pro-rata", "fifo", "lifo", "libr", "poison". */
  allocation: string;
  /** Largest first (by seed equivalent). */
  leads: AccountLead[];
  flows: AccountFlow[];
  labels_seen: LabelSeen[];
  stats: AccountTraceStats;
  small_branches?: AccountSmallBranch[];
  /** Addresses with more movements than the trace reads, followed because the traced funds had left within the
   * first of them (TRACING.md §4.5 rule 4c); absent where there is none. */
  read_in_part?: ReadInPart[];
}

/** One history read in part and replayed. */
export interface ReadInPart {
  address: Address;
  asset: Asset;
  /** The movements replayed, oldest first, and the time of the last of them. */
  movements: number;
  last_time: number;
  /** The seed equivalent still there after them, counted with the small branches. */
  left: Units;
}

export interface AccountNodeLead {
  index: number;
  kind: LeadKind;
  title: string;
  confidence: Confidence;
  seed_equivalent: Units;
  others: number[];
}

export interface AccountGraphNode {
  id: string;
  address: string;
  label: string;
  seed: boolean;
  hop: number;
  entity: string | null;
  category: EntityCategory | null;
  confidence: Confidence | null;
  lead: AccountNodeLead | null;
  /** Traced value in and out, as seed-asset equivalents. */
  equiv_in: Units;
  equiv_out: Units;
}

export interface AccountGraphEdge {
  id: string;
  source: string;
  target: string;
  tx_hash: string;
  hop: number;
  time: number | null;
  asset: Asset;
  amount: Units;
  seed_equivalent: Units;
  /** Part of `amount` that is traced funds whatever the rule. */
  certain?: Units;
  role: AccountFlowRole;
  note: string | null;
  mixed_in: string | null;
  swap?: SwapVia | null;
}

export interface AccountGraphView {
  nodes: AccountGraphNode[];
  edges: AccountGraphEdge[];
}

export interface AccountTraceView {
  report: AccountTraceReport;
  graph: AccountGraphView;
  generated_at?: number;
  data?: TraceData | null;
  /** The address the trace starts at looks like another address its payer dealt with earlier
   * (ADR-0059). Missing: no such pair among the movements read, or they could not be read;
   * never "shown not to be a copy". */
  lookalike?: LookalikeView | null;
  /** The address a forward trace starts at has a busy wallet's activity (ADR-0066): said
   * beside the trace, it changes no lead. Missing: not busy by the trace's rule, a contract,
   * a backward trace, or the address was not checked. */
  busy_start?: BusyStartView | null;
  /** As `TraceView.label_notes`. */
  label_notes?: LabelNotesView | null;
  /** Busy ends no label names whose own first payments went to wallets one exchange lists as
   * its own (views.rs `PaysIntoView`, ADR-0100): beside the report. Missing: none. */
  pays_into?: PaysIntoView[];
  /** Ends no label names whose fees are paid by a wallet that serves one company's addresses
   * only (views.rs `FeePayerView`, ADR-0150): beside the report. Missing: none. */
  fee_payer?: FeePayerView[];
  /** Who got the other coin of the swaps the trace ends at (views.rs `SwapPayeeView`): beside the report. Missing: none. */
  swap_payees?: SwapPayeeView[];
  /** As `TraceView.swaps`. */
  swaps?: SwapView[];
  /** As `TraceView.payout_matches`. */
  payout_matches?: PayoutMatchView[];
  /** As `TraceView.start_payers`, only for a start several addresses paid: otherwise the
   * report's own sender is the one. */
  start_payers?: StartPayersView[];
}

/** A payment of a forward trace into a service that swaps coins across chains, THORChain
 * (ADR-0104) or NEAR Intents (ADR-0125), and what it paid out for it. Kinds of knowledge kept
 * apart: the service's own record (`record`), what this app's reader of the chain paid out on
 * shows (`shown`, a fact of that chain), and how the two belong together: the record names the
 * paying transaction, or `matched` says how it was found. It changes no lead and no amount. */
export interface SwapView {
  /** "THORChain", "NEAR Intents", "Bridgers" or "Relay". */
  service: string;
  /** A backward trace came to a payment the service made (Bridgers): `address` is the wallet it was
   * paid from, `deposit_tx` that payment, and the record's one entry is the payment into the service
   * on the other chain it was made for (`recipient`: the address that paid in). Missing: false. */
  back?: boolean;
  /** Indexes into the report's leads: those at the address paid. */
  leads: number[];
  /** The address paid on the trace's chain (a vault of the network, or its router). */
  address: string;
  deposit_tx: string;
  /** What was paid in: the whole payment and the traced part of it, base units of `asset`. */
  asset: AssetView;
  amount: string;
  traced: string;
  /** The coin paid in lies unspent at the address: the service has not used it yet, whatever it
   * paid out for it (Bitcoin into NEAR Intents). Missing: false. */
  unspent?: boolean;
  record: SwapStatus;
}

export type SwapStatus =
  /** `memo`: the instruction the payment carried, as the network read it (THORChain). `inside`:
   * accounts within the service its money was moved to and not followed from. `tx`: the record's
   * own transaction that credited the payment (NEAR). */
  | { status: "recorded"; memo: string; pending: boolean; outs: SwapOutView[]; inside?: string[]; tx?: string | null }
  /** Credited to an account that held other money of the same coin: which of its payments out
   * belongs to this one cannot be told. */
  | { status: "mixed"; account: string; tx: string }
  /** The address is labelled as the network's, and the network has no record of this payment. */
  | { status: "no_record" }
  /** No record at all: what the payer's own address got on another chain, which is likely this payment's money
   * (`claim`, an inference; ADR-0184). `percent`: its chance, rounded down. */
  | { status: "own_address"; percent: number; out: SwapOutView; claim: Claim }
  | { status: "not_read"; reason: string };

/** How a payment out was found that the record does not name: the service's published wallet
 * `payer` paid that address that coin, `seconds` after the record's withdrawal. */
export interface SwapMatch {
  payer: string;
  seconds: number;
  /** The payment there came before the Bitcoin payment's block (Bridgers). */
  before?: boolean;
  /** Backward: the address of the service that was paid. */
  payee?: string;
}

/** One payment out as the network's record states it, and what the chain it names shows. */
export interface SwapOutView {
  /** The chain paid out on, where this app reads it. */
  chain: Chain | null;
  chain_name: string;
  recipient: string;
  /** The paying transaction there; null for a payment on the network's own ledger. */
  tx: string | null;
  /** The network gave the payment back instead of swapping it. */
  refund: boolean;
  /** The coin and the amount as the record states them, in units of `decimals` (missing: 8, the
   * hundred-millionths of THORChain; null: the record does not say). */
  symbol: string;
  /** Empty where the record states no amount (a payment into Bridgers). */
  recorded: string;
  decimals?: number | null;
  /** The record's own transaction for this payment out (NEAR). */
  record_tx?: string | null;
  shown: SwapSeen;
}

export type SwapSeen =
  /** The transaction the record names pays the recipient the recorded amount (a fact of that
   * chain). `amount`, `traced`: that chain's base units of `asset`; `traced` stands for the traced
   * part of the payment in. `names_deposit`: the paying transaction's own memo names the payment
   * it answers (null: not read on this chain). `matched`: the record does not name the paying
   * transaction; it was found as the service's one payment that fits (an inference). */
  | {
      seen: "paid";
      asset: AssetView;
      amount: string;
      traced: string;
      time: number | null;
      confirmed: boolean;
      names_deposit: boolean | null;
      matched?: SwapMatch | null;
    }
  | { seen: "not_read"; reason: string }
  /** The chain was read, and no one payment there could be told to be this one. */
  | { seen: "unclear"; reason: string }
  | { seen: "differs"; reason: string };

/** A payment of a forward trace into a swap service that joins no two payments on any ledger
 * (FixedFloat, SideShift), and which of its payments out was possibly made for it (ADR-0134). It
 * changes no lead, no amount and no end. */
export interface PayoutMatchView {
  service: string;
  /** Indexes into the report's leads: those the payment into the service ends at. */
  leads: number[];
  /** The address the service gave its customer, the payment into it and its time (Unix seconds). */
  address: string;
  deposit_tx: string;
  time: number;
  /** What was paid in: the whole payment and the traced part of it, base units of `asset`. */
  asset: AssetView;
  amount: string;
  traced: string;
  found: PayoutFound;
  /** Why the service's own list of swaps did not say what was paid out, where it was asked
   * (ADR-0143): `found` then rests on amount and time alone. Missing: it said so, or was not asked. */
  list_silent?: ListSilent;
}

/** Why SideShift's saved list does not tell: several swaps of exactly that amount, none though the
 * list is whole for that time, a gap in the saved list, or it could not be read. */
export type ListSilent = "several" | "absent" | "hole" | "not_read";

export type PayoutFound =
  /** One stands out. That it was made is a fact of its chain; that it was made for this payment is
   * `claim`, an inference. `traced`: the part that stands for the traced part of the payment in.
   * `after`: seconds after the payment in (a few below 0 where two chains' clocks disagree).
   * `percent`: the chance, rounded down. */
  | {
      status: "named";
      chain: Chain;
      tx: string;
      recipient: string;
      asset: AssetView;
      amount: string;
      traced: string;
      time: number;
      after: number;
      percent: number;
      claim: Claim;
    }
  /** The service's own public list of swaps has one of exactly this amount at that time
   * (ADR-0143): `coin`, `network` and `amount` (whole coins) are what it says was paid out, in its
   * words. That the row is this payment's is `claim`, an inference. `created`: when it was ordered. `over`: base
   * units the listed amount paid in lies above the payment, a unit or two on Tron that lay at the address
   * before; missing: exactly the payment. */
  | { status: "listed"; coin: string; network: string; amount: string; created: number; over?: string; paid: ListedPaid; claim: Claim }
  /** None fits well enough to be named, or the payment was too small to look. */
  | { status: "nothing" }
  /** A coin only the service's list could tell about, and the list does not (`list_silent`). */
  | { status: "not_listed" }
  /** Made too short a time ago: the service may still pay. `from`: when to look. */
  | { status: "too_soon"; from: number }
  /** None was named, and a chain it may have been paid on could not be read. */
  | { status: "not_read"; reason: string };

/** The payment out that a row of the service's list speaks of. */
export type ListedPaid =
  /** The one payment of exactly that amount from the service's wallet: a fact of its chain. */
  | {
      seen: "found";
      chain: Chain;
      tx: string;
      recipient: string;
      asset: AssetView;
      amount: string;
      traced: string;
      time: number;
      after: number;
    }
  /** This many payments of exactly that amount (0: none). */
  | { seen: "unclear"; chain: Chain; payments: number }
  /** A chain or coin this app does not read, or one the service pays from no wallet known here. */
  | { seen: "not_looked_for" }
  | { seen: "not_read"; reason: string };

/** A busy wallet a forward trace ended at whose first payments out went to wallets one exchange
 * lists as its own (TRACING.md §4.7). The payments and counts are facts; `claim` is the reading
 * "possibly an address at that exchange", never above Low. */
export interface PaysIntoView {
  address: string;
  entity: string;
  asset: AssetView;
  payments: number;
  payments_to: number;
  wallets: number;
  /** Base units, decimal strings. */
  amount: string;
  amount_to: string;
  first_time: number | null;
  last_time: number | null;
  /** The page read was the newest of the wallet's history (Bitcoin), not the first. Missing: the first. */
  newest?: boolean;
  more: boolean;
  /** Indexes into the report's leads. */
  leads: number[];
  claim: Claim;
}

/** An end of a forward Tron trace that a wallet lent energy to which lends to the deposit addresses
 * of one company only (TRACING.md §4.13). The loan and the counts are facts; `claim` is the reading
 * "possibly a deposit address of that company", never surer than the lender's own label. */
export interface SwapPayeeView {
  /** The contract the traced coins went into. */
  contract: string;
  /** Who got the other coin, and the name the label data gives it. */
  address: string;
  name: string | null;
  asset: AssetView;
  /** All of it, whole transfers (base units of `asset`). */
  amount: string;
  paid: SwapPaidView[];
  /** The part of the traced money these swaps took in (absent in a trace saved before it was counted). */
  stands_for?: string;
  /** Indexes into the report's leads. */
  leads: number[];
}

export interface SwapPaidView {
  tx_hash: string;
  time: number | null;
  amount: string;
  /** The part of `amount` that stands for the traced share of what was swapped. */
  share: string;
}

export interface FeePayerView {
  address: string;
  /** The company the lender's label names, and what kind it is. */
  entity: string;
  category: EntityCategory;
  lender: string;
  /** The loan shown, which "Check secondary source" reads again. */
  loan_tx: string;
  loan_time: number;
  /** Loans by that company's lenders, and addresses paid USDT, on the page read. */
  loans: number;
  payees: number;
  /** What the list says of the lender. */
  periods: number;
  served: number;
  first_time: number;
  last_time: number;
  list: string;
  /** Indexes into the report's leads. */
  leads: number[];
  claim: Claim;
}

/** The start of a forward account trace whose activity counts meet the trace's busy-wallet
 * rule (ADR-0066). The counts are the source's; `claim` is the reading, an inference. */
export interface BusyStartView {
  address: string;
  tx_count: number;
  token_transfer_count: number;
  /** The source counted only this far: there are at least so many. */
  tx_count_at_least?: boolean;
  token_transfer_count_at_least?: boolean;
  claim: Claim;
}

/** Two addresses among one wallet's counterparties that begin and end alike (ADR-0059). The
 * shared characters and the movements are facts; `claim` is the reading "possibly address
 * poisoning", an inference that is never above low. */
export interface LookalikeView {
  /** The wallet whose movements were compared. */
  wallet: string;
  /** The address that appears later among the movements read. */
  address: string;
  /** The address it looks like: the wallet itself or an earlier counterparty. */
  like: string;
  like_is_wallet: boolean;
  /** Shared characters after `0x` or `T`. */
  shared_start: number;
  shared_end: number;
  first_seen: LookalikeSeenView;
  like_first_seen: LookalikeSeenView | null;
  /** Transfers from the wallet to `address` among the movements read, and the first. */
  paid: number;
  first_paid: LookalikeSeenView | null;
  claim: Claim;
}

export interface LookalikeSeenView {
  tx_hash: string;
  time: number;
  /** The wallet received it (else its history shows it leaving the wallet). */
  incoming: boolean;
  asset: AssetView;
  /** Base units (decimal string). */
  amount: string;
}

export interface AccountAddressRequest {
  chain: AccountChain;
  address: string;
  /** Continue from an earlier page (`next` of the previous view). */
  cursor?: string | null;
}

/** An address on an account chain. */
export interface AccountPlaceRequest {
  chain: AccountChain;
  address: string;
}

export interface AccountSummaryView {
  is_contract: boolean;
  /** Name in the verified source code: a fact about the code, not who runs it. */
  contract_name: string | null;
  /** Where the name comes from (`sourcify.dev`); absent or null: the data source gave it. */
  contract_name_source?: string | null;
  tx_count: number;
  token_transfer_count: number;
  /** The counts are lower bounds: the source counted only this far. */
  tx_count_at_least?: boolean;
  token_transfer_count_at_least?: boolean;
  /** Native balance in base units. */
  balance: Units;
  first_seen: number | null;
  last_seen: number | null;
  /** A contract made with the code of a service's deposit contracts (ADR-0127). */
  deposit_code?: DepositCodeView | null;
  /** The name a label on another chain's address of the same key gives it (ADR-0133). */
  by_key?: KeyNameView | null;
  /** The address the same key has on Tron or Ethereum; empty for a contract. */
  same_key?: SameKeyView[];
}

/** Whose an account without a name likely is, by its own payments (ADR-0190, ADR-0197). */
export interface WhoseView {
  entity: string;
  /** A customer's deposit address, the company's own wallet, or one of the two and not known which. */
  kind: "deposit" | "wallet" | "address";
  category: EntityCategory;
  /** Low is said as "possibly". */
  confidence: Confidence;
}

/** Whose deposit address a contract likely is, by its code (ADR-0127): an inference from what
 * contracts with the same code were counted doing. */
export interface DepositCodeView {
  /** The label of the wallet these contracts pay, which names the service; null: none does. */
  label: LabelView | null;
  /** How sure the name is: the lower of what was counted and that label. */
  confidence: Confidence;
  /** The wallet most of them paid. */
  pays: string;
  /** Contracts with this code when they were counted, and how many were seen paying. */
  contracts: number;
  paying: number;
  /** The day they were counted. */
  as_of: string | null;
}

/** A payment a watched wallet made after it was put on the list (ADR-0199). */
export interface WatchedMove {
  tx_hash: string;
  time: number;
  /** null where a Bitcoin payment has several receivers. */
  to: string | null;
  to_label: LabelView | null;
  receivers: number;
  asset: AssetView;
  amount: Units;
}

export interface WatchedView {
  chain: Chain;
  address: string;
  label: LabelView | null;
  /** The coins whose payments are read. */
  coins: string[];
  since: number;
  /** The last check that got an answer. */
  checked: number | null;
  /** Why the last check got none. */
  problem: string | null;
  /** It pays out more often than one check reads: payments are missing. */
  busy: boolean;
  /** Payments out since it was put on the list, and how many of them are not seen yet. */
  moved: number;
  new: number;
  /** The newest of them, newest first. */
  moves: WatchedMove[];
}

export interface WatchView {
  wallets: WatchedView[];
  /** Payments this check found that no check had found before. */
  new: number;
  /** Wallets there can be at most. */
  most: number;
}

/** One movement of the address, as its activity list shows it. */
export interface AddressTransferView {
  tx_hash: string;
  block_height: number;
  time: number;
  /** For this address; "self" when it paid itself. */
  direction: "in" | "out" | "self";
  counterparty: string;
  counterparty_label: LabelView | null;
  kind: TransferKind;
  asset: AssetView;
  amount: Units;
}

export interface AccountAddressView {
  chain: AccountChain;
  address: string;
  native: AssetView;
  labels: LabelView[];
  /** Most recent movements of every asset, newest first. */
  transfers: AddressTransferView[];
  /** Cursor for older movements; null when there are no more. */
  next: string | null;
  /** Counterparties on this page that begin and end like the address itself or like an earlier
   * counterparty on the page (ADR-0059). Only this page is compared. */
  lookalikes?: LookalikeView[];
}

/** What an address holds now, asked for on its own after the page shows (ADR-0124). */
export interface AccountHoldingsView {
  /** Current token balances. Spam tokens are included: flag look-alikes. */
  tokens?: TokenBalanceView[] | null;
  /** It holds more tokens than `tokens` lists, none of them an official one. */
  tokens_more?: boolean;
  /** Why the token balances could not be listed. */
  tokens_error?: string | null;
  /** The official tokens' freeze lists, read now (ADR-0051). Absent or null:
   * the chain keeps none, or they were not read. */
  freezes?: FreezeView[] | null;
  /** Why the freeze lists could not be read. */
  freezes_error?: string | null;
}

/** One issuer's freeze list in an official token contract, read now (ADR-0051). A fact about the
 * contract: it says nothing about who holds the address. */
export interface FreezeView {
  asset: AssetView;
  /** "Tether", "Circle". */
  issuer: string;
  listed: boolean;
  /** The block the answer is for; null: the node's latest state (Tron). */
  block: number | null;
  /** Unix time it was read. */
  read_at: number;
  /** Who answered (the chain's reader). */
  source: string;
  /** Where it was put on the list (Ethereum and the rollups): a listing, not necessarily the latest. */
  listing: FreezeListingView | null;
  /** "agrees", "disagrees" (no answer then), "not_checked". */
  check: "agrees" | "disagrees" | "not_checked";
  checked_by: string | null;
  /** Why it was not checked. */
  check_note: string | null;
  /** Whether the second source confirmed the listing (null: not asked or not possible). */
  listing_checked: boolean | null;
}

export interface FreezeListingView {
  block: number;
  /** Unix time of the block. */
  time: number | null;
  tx_hash: string | null;
}

export interface TokenBalanceView {
  asset: AssetView;
  /** Base units (decimal string). */
  amount: Units;
}
