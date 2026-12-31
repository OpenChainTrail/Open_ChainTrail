// "How accurate is it?" (ADR-0040): the measured error rates and the facts checks, in plain
// words, for the Accuracy page, the "Why am I seeing this?" box and reports.
//
// Every number comes from two generated files, never from this one:
// - errorRates.json: the rows of docs/tracing/ERROR_RATES.md, written by the test
//   that measures them (crates/ct-verify/tests/error_rates.rs), which fails when it is stale;
// - factChecks.json: the size of the short-trace set, from its manifests
//   (crates/ct-verify/tests/short_traces.rs, which fails when it is stale).
// This file only words them. A test fails when a measured row has no wording here, or names a
// rule the engine does not have. The wording never turns counts into a percentage: a rate is
// shown only where the measurement printed one (ADR-0035 B.3).

import rates from "./errorRates.json";
import checks from "./factChecks.json";
import { ruleById } from "./rules";

export interface MeasuredRow {
  id: string;
  title: string;
  errors: number;
  n: number;
  /** Printed only when the cases were enough (ADR-0035 B.3); otherwise null. */
  rate: { errors_pct: string; low_pct: string; high_pct: string } | null;
  /** Which conditions of the printing rule withheld the rate. */
  withheld: { few_cases: boolean; few_entities: boolean; one_entity_share: boolean };
  /** Independent owners of the cases: counting as one what may be one (low), or apart (high). */
  entities: { low: number; high: number };
  decision: string;
  level: string;
  question: string;
  cases: string;
  truth: string;
  result: string;
  rate_text: string;
  not_covered: string;
}

export interface NotMeasured {
  decision: string;
  why: string;
}

export interface FactCheckSet {
  set: string;
  chain: string;
  /** False for a set whose seeds were chosen for a pattern (a scenario set). */
  sampled: boolean;
  traces: number;
  forward: number;
  backward: number;
  candidates: number;
  /** "At 95% confidence, fewer than this % of such traces read a wrong fact", once none does. */
  wrong_fact_bound_pct: string | null;
}

export const MEASURED: readonly MeasuredRow[] = rates.rows as MeasuredRow[];
/** How far labels agree, without naming the lists compared (ADR-0170). */
const LABELS_NOT_MEASURED =
  "Only the owner knows who controls an address, so there is no error rate for labels as a whole. Where two independent labels name the same address they nearly always agree. That is an upper limit: such addresses are well-known wallets, and one label may copy another.";
export const NOT_MEASURED: readonly NotMeasured[] = (rates.not_measured as NotMeasured[]).map((m) => (m.decision.startsWith("Label accuracy") ? { ...m, why: LABELS_NOT_MEASURED } : m));
export const MIN_CASES: number = rates.min_cases;
export const MIN_ENTITIES: number = rates.min_entities;
export const FACT_CHECKS: readonly FactCheckSet[] = checks.sets as FactCheckSet[];

/** A measured row in plain words. The counts are filled in from the row. */
export interface PlainRow {
  /** What was tested, as the question a user would ask. */
  ask: string;
  /** The rules (rules.json ids) whose verdicts the row measures. */
  rules: string[];
  /** The cases. */
  cases: string;
  /** What came out: `right` cases decided as is known, of `n`. */
  outcome: (right: number, n: number) => string;
  /** What a wrong answer would mean for a trace. */
  ifWrong: string;
  /** The main thing it does not show. */
  caveat: string;
}

const COURT = "two US government forfeiture complaints from 2020";

export const PLAIN: Record<string, PlainRow> = {
  "coinjoin-wasabi-1x": {
    ask: "Does it recognise a CoinJoin mix?",
    rules: ["coinjoin"],
    cases: "Mixing rounds of the Wasabi wallet (its first version), found through the mixer's own fee address.",
    outcome: (right, n) => `${right} of ${n} rounds were recognised as mixes.`,
    ifWrong: "A missed mix would be followed as if one person had paid everyone in it.",
    caveat:
      "Every round comes from one mixing service, the one the rule was tuned on. Other mixers, and ordinary payments mistaken for a mix, were not measured.",
  },
  "service-stop-court-accounts": {
    ask: "Does a Bitcoin trace stop where coins reach an exchange?",
    rules: ["service.busy_address", "service.tx_shape"],
    cases: `Exchange deposit addresses named in ${COURT}.`,
    outcome: (right, n) =>
      `The trace stopped at the exchange at ${right} of ${n} addresses. At the other ${n - right} it went on, into the exchange's own wallets.`,
    ifWrong:
      "The trace keeps going past the exchange, so later leads can be the exchange's own wallets rather than the sender's. A lead the trace went on from can already be inside an exchange.",
    caveat:
      "The addresses belong to a few exchanges that one laundering group used in 2018 and 2019, and labels were switched off: the test measures the app's own pattern rules alone.",
  },
  "service-stop-court-own": {
    ask: "Does a trace keep going through someone's own wallets?",
    rules: ["service.busy_address", "service.tx_shape", "coinjoin"],
    cases: `Addresses that the same ${COURT} describe as the launderers' own.`,
    outcome: (right, n) => `The trace went on, as it should, at ${right} of ${n} addresses, and stopped wrongly at ${n - right}.`,
    ifWrong: "A wrong stop would end the trace early, calling a person's own wallet a service.",
    caveat:
      "None of these wallets came close to looking like a service, so the test could not have caught a wrong stop. It says little about busy personal wallets.",
  },
  "deposit-court-accounts-eth": {
    ask: "Does an Ethereum trace stop at an exchange deposit address?",
    rules: ["account.deposit_address", "service.busy_wallet", "account.contract"],
    cases: "Ethereum exchange accounts named in US government forfeiture complaints (2020 and 2025).",
    outcome: (right, n) => `The trace stopped there at ${right} of ${n} addresses. At the other ${n - right} it went on past the exchange.`,
    ifWrong: "The trace keeps going through the exchange's wallets as if the account holder still had the funds.",
    caveat: "Most addresses belong to one exchange, and they are laundering accounts, not typical deposits. Tron was not measured.",
  },
  "busy-bitfinex-hot": {
    ask: "Does it recognise an exchange's everyday (hot) Bitcoin wallet?",
    rules: ["service.busy_address"],
    cases: "Hot wallets known to be the exchange Bitfinex's.",
    outcome: (right, n) => `${right} of ${n} were recognised as a service.`,
    ifWrong: "An exchange wallet that is not recognised is followed as if it were the sender's.",
    caveat: "One exchange and only a handful of wallets.",
  },
  "busy-bitfinex-cold": {
    ask: "Does it recognise an exchange's storage (cold) Bitcoin wallet?",
    rules: ["service.busy_address"],
    cases: "Cold wallets known to be the exchange Bitfinex's.",
    outcome: (right, n) => `${right} of ${n} were recognised as a service.`,
    ifWrong: "An exchange wallet that is not recognised is followed as if it were the sender's.",
    caveat: "Cold wallets move rarely by design, so a rule that looks at how busy a wallet is cannot be expected to catch most of them.",
  },
  "busy-bitfinex-accounts-hot": {
    ask: "Does it recognise an exchange's everyday (hot) wallet on Ethereum and Tron?",
    rules: ["service.busy_wallet"],
    cases: "Ethereum and Tron hot wallets known to be the exchange Bitfinex's.",
    outcome: (right, n) => `${right} of ${n} were recognised as a service.`,
    ifWrong: "An exchange wallet that is not recognised is followed as if it were the sender's.",
    caveat:
      "One exchange and only a handful of wallets. The Tron wallets' activity counts were checked against TronGrid's lists only; which service gave them was not recorded.",
  },
  "busy-bitfinex-accounts-cold": {
    ask: "Does it recognise an exchange's storage (cold) wallet on Ethereum and Tron?",
    rules: ["service.busy_wallet"],
    cases: "Ethereum and Tron cold wallets known to be the exchange Bitfinex's.",
    outcome: (right, n) => `${right} of ${n} were recognised as a service.`,
    ifWrong: "An exchange wallet that is not recognised is followed as if it were the sender's.",
    caveat:
      "One exchange and only a handful of wallets; cold wallets move rarely by design. The Tron wallets' activity counts were checked against TronGrid's lists only; which service gave them was not recorded.",
  },
  "change-wbtc-mints": {
    ask: "When it marks an output as change, is that right? (payments into WBTC)",
    rules: ["change"],
    cases:
      "Bitcoin payments to the WBTC custodian. The WBTC contract on Ethereum records which output was the payment, so the other one is what the sender kept.",
    outcome: (right, n) => `${right} of ${n} outputs it marked as change were the one the sender kept.`,
    ifWrong: "The payment is drawn as the sender's own change, and a trace along a peel chain can follow the person who was paid instead of the sender.",
    caveat:
      "Only payments with exactly two outputs, made by institutions. It counts the outputs the app marked; where it marked none, nothing wrong was stated. Ordinary wallets were not measured.",
  },
  "change-wbtc-burns": {
    ask: "When it marks an output as change, is that right? (payments out of WBTC)",
    rules: ["change"],
    cases:
      "Bitcoin payments by the WBTC custodian to its merchants. The WBTC contract on Ethereum records which output was the payment, so the other one is what the custodian kept.",
    outcome: (right, n) => `${right} of ${n} outputs it marked as change were the one the sender kept.`,
    ifWrong: "The payment is drawn as the sender's own change, and a trace along a peel chain can follow the person who was paid instead of the sender.",
    caveat:
      "Every payment comes from one custodian's wallets, and only those with exactly two outputs count. Where the app marked no output, nothing wrong was stated. Ordinary wallets were not measured.",
  },
  "deposit-okx-tron": {
    ask: "Does it recognise an exchange deposit address on Tron?",
    rules: ["account.deposit_address"],
    cases: "Tron addresses known to be the exchange OKX's, customers' deposit addresses as a rule.",
    outcome: (right, n) => `${right} of ${n} were recognised as a deposit address. The other ${n - right} were not.`,
    ifWrong: "The trace keeps going into the exchange's collecting wallets as if the customer still had the funds.",
    caveat:
      "One exchange, one token (USDT), and labels were switched off: with labels on, the app also knows OKX's wallets by name. Addresses that never paid out could not be judged.",
  },
};

/** A measured row with its wording. */
export interface AccuracyItem {
  row: MeasuredRow;
  plain: PlainRow;
  right: number;
  outcome: string;
}

/** Every measured row that has its wording, in the measurement's order. */
export function accuracyItems(rows: readonly MeasuredRow[] = MEASURED): AccuracyItem[] {
  const out: AccuracyItem[] = [];
  for (const row of rows) {
    const plain = PLAIN[row.id];
    if (!plain) continue;
    const right = row.n - row.errors;
    out.push({ row, plain, right, outcome: plain.outcome(right, row.n) });
  }
  return out;
}

/** The measured rows behind one rule's verdicts. */
export function itemsForRule(ruleId: string): AccuracyItem[] {
  return accuracyItems().filter((x) => x.plain.rules.includes(ruleId));
}

/** The measured rows behind any of these rules. */
export function itemsForRules(ruleIds: Iterable<string>): AccuracyItem[] {
  const ids = new Set(ruleIds);
  return accuracyItems().filter((x) => x.plain.rules.some((r) => ids.has(r)));
}

/** Rules tried once and written up in a decision record, with no row in the measured table: what the
 * test was, what came out and what it leaves open. Never a rate: the cases are ones already labelled. */
export const TRIED: Record<string, string> = {
  "label.same_wallet":
    "On Bitcoin addresses whose own label was hidden, spent in payments that also pay back to a labelled address, the rule named the right service in 286 of 286 cases (docs/decisions/0139). Somebody had already labelled every one of them, so this is no rate for other addresses, and the rule's other forms were not part of it.",
  "label.change_home":
    "On 72 days of Bitcoin chosen at random, the rule named 7,989 wallets of labelled companies rightly and 7 wrongly (docs/decisions/0180). Most of them were Coinbase's. Private people's wallets have no label to compare with; of 4,874 known by another sign it named none, but it was hardly ever asked there, so this is no rate for them.",
};

/** The measured rate in words, or why there is none, in plain language. */
export function rateText(row: MeasuredRow): string {
  if (row.rate)
    return `Wrong in ${row.rate.errors_pct}% of cases (with 95% confidence, between ${row.rate.low_pct}% and ${row.rate.high_pct}%).`;
  const why: string[] = [];
  if (row.withheld.few_cases) why.push(`there are only ${row.n} cases (it needs at least ${MIN_CASES})`);
  if (row.withheld.few_entities)
    why.push(
      row.entities.low === 1
        ? `they all come from one owner (it needs at least ${MIN_ENTITIES} independent ones)`
        : `they come from only ${row.entities.low} independent owners (it needs at least ${MIN_ENTITIES})`,
    );
  if (row.withheld.one_entity_share) why.push("more than a quarter of them come from one owner");
  if (why.length === 0) return "No percentage yet.";
  const tail =
    row.withheld.few_cases || row.withheld.few_entities
      ? "A percentage from so few would look more certain than it is."
      : "A percentage would mostly describe that one owner's wallets.";
  return `No percentage yet: ${joinAnd(why)}. ${tail}`;
}

function joinAnd(parts: string[]): string {
  if (parts.length <= 1) return parts.join("");
  return `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}`;
}

export const CHAIN_LABEL: Record<string, string> = {
  bitcoin: "Bitcoin",
  ethereum: "Ethereum",
  tron: "Tron",
  arbitrum: "Arbitrum",
  optimism: "OP Mainnet",
  base: "Base",
};

/** What a chain's chosen (scenario) traces cover, in plain words. */
const SCENARIOS: Record<string, string> = {
  bitcoin: "mixes, Lightning channels, mining payouts",
  ethereum: "bridges, swaps, exchange deposits",
  tron: "busy wallets, exchange labels",
  arbitrum: "withdrawals to Ethereum",
  optimism: "deposits from Ethereum, withdrawals, ether its history leaves out",
  base: "deposits from Ethereum and withdrawals",
};

/** One line per set of checked traces. */
export function factCheckLine(s: FactCheckSet): string {
  const chain = CHAIN_LABEL[s.chain] ?? s.chain;
  return s.sampled
    ? `${chain}: ${s.traces} traces from transactions picked at random from the chain (${s.forward} forward, ${s.backward} backward; ${s.candidates} considered).`
    : `${chain}: ${s.traces} ${s.traces === 1 ? "trace" : "traces"} chosen to cover special cases${SCENARIOS[s.chain] ? ` (${SCENARIOS[s.chain]})` : ""}.`;
}

/** How a sampled trace got into the set (ADR-0035 A.5), short and in full. A wrong fact never left
 * a trace out quietly: the bound below would then say nothing. */
export const ADMISSION_SHORT =
  "A wrong fact found while the set was made stopped the sampling until its cause was fixed: no trace was skipped for one.";
export const ADMISSION_MORE =
  "Each sampled trace was recorded, replayed and checked live once before it went in. A wrong fact found that way stopped the sampler: its cause (in the tracer, a data reader or the checker) was found and fixed before sampling went on. The others considered were left out, each listed with its reason in the set: traces whose facts could not all be checked (no second source could answer, or checking them would take longer than its time budget) and, on Ethereum and Tron, starts at an address with more than 20 movements, where a trace this short follows nothing.";

/** What the 95% bounds cover: short traces like the sampled ones, as they were sampled. */
export function boundScope(sampledTraces: number): string {
  return `This covers short traces like the ${sampledTraces} sampled ones: labels off and, on Ethereum and Tron, a start address with at most 20 movements. Longer traces, busier starts and the label rules are outside it.`;
}

/** What the facts checks show, once a release passed them: at 95% confidence, a bound per chain. */
export function factBoundLine(s: FactCheckSet): string | null {
  if (!s.sampled || s.wrong_fact_bound_pct === null) return null;
  return `${CHAIN_LABEL[s.chain] ?? s.chain}: fewer than ${s.wrong_fact_bound_pct}% of such traces read a wrong fact`;
}

/** Plain words for how facts, inferences and labels are marked (the badges of `Basis`). */
export const KINDS = [
  {
    kind: "fact" as const,
    badge: "On-chain fact",
    text: "Read straight from the blockchain: who paid whom, how much, when. Anyone can check it, and the app can check it for you with \"Verify facts\".",
  },
  {
    kind: "inference" as const,
    badge: "Inferred",
    text: "The app's reasoning from a pattern, such as \"this looks like change\" or \"this looks like an exchange\". It always names the rule and its confidence. It is a lead, not proof.",
  },
  {
    kind: "attribution" as const,
    badge: "Label",
    text: "A name an address is known by, always with how sure it is. A label is a lead, not proof of who owns the address.",
  },
];

/** What every number on the page is not. */
export const NOT_A_PROMISE =
  "These numbers say how one decision of the app came out on cases where who owns the addresses is known. They are not the chance that a lead in your trace is right: the wallets tested (exchanges, wallets in court cases, a mixer's rounds) do not behave like most wallets, and confidence levels (Low, Medium, High) are an order, not probabilities.";

/** Rules the measured rows name that the engine does not have (a test asserts none). */
export function unknownRules(): string[] {
  return Object.values(PLAIN)
    .flatMap((p) => p.rules)
    .filter((r) => !ruleById(r));
}
