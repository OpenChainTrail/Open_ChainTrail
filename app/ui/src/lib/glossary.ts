// The glossary (ADR-0036 stage 4): the words the app uses, in plain language. Each entry has a
// short text (the tooltip) and a longer one (the glossary page); terms the engine decides by a
// rule name that rule, and the page prints it from the engine's own list (lib/rules.ts), so a
// threshold is never written here. A test fails when an entry states a number of its own.

import { CONFIDENCE_MEANING, CONFIDENCE_NAMES } from "./meaning";
import { RULE_HELP, RULE_NAMES } from "./model";
import { type Rule, RULES, ruleById } from "./rules";

export type GlossaryGroup = "basis" | "trace" | "bitcoin" | "account" | "labels" | "cases";

export const GROUP_NAMES: Record<GlossaryGroup, string> = {
  basis: "How something is known",
  trace: "A trace and its results",
  bitcoin: "Bitcoin",
  account: "Ethereum, Tron and the rollups",
  labels: "Labels",
  cases: "Cases and records",
};

export const GROUP_ORDER: readonly GlossaryGroup[] = ["basis", "trace", "bitcoin", "account", "labels", "cases"];

export interface GlossaryEntry {
  /** In links: #/glossary/<id>. */
  id: string;
  term: string;
  group: GlossaryGroup;
  /** One or two sentences: the tooltip, and the entry's first paragraph. */
  short: string;
  /** More, on the glossary page. */
  long?: string[];
  /** The engine's rules behind it (ids of lib/rules.json), printed under the entry. */
  rules?: string[];
  /** Related entries. */
  see?: string[];
  /** How the term is written in running text, lower case, when it is not the term itself. */
  words?: string[];
}

/** The allocation rules as the trace form explains them (one wording for both). */
const ALLOCATION_RULES = (["pro_rata", "fifo", "lifo", "libr", "poison"] as const).map((r) => `${RULE_NAMES[r]}. ${RULE_HELP[r]}`);

const CONFIDENCE_LEVELS = (["certain", "high", "medium", "low"] as const).map((c) => `${CONFIDENCE_NAMES[c]}: ${CONFIDENCE_MEANING[c]}.`);

export const GLOSSARY: readonly GlossaryEntry[] = [
  // ---- how something is known -----------------------------------------------------------
  {
    id: "fact",
    term: "On-chain fact",
    group: "basis",
    short: "Read directly from the blockchain: a transaction, an amount, an address, a time. It says what the chain recorded, not who was behind it.",
    long: [
      "Facts are marked “On-chain fact” and have the confidence Certain. “Check secondary source” asks another source for them again.",
      "Who controls an address is never an on-chain fact: that comes from a label or from an inference, and is marked as such.",
    ],
    rules: ["fact"],
    see: ["inference", "label", "verification"],
    words: ["on-chain fact", "on-chain facts"],
  },
  {
    id: "inference",
    term: "Inferred",
    group: "basis",
    short: "Worked out by one of the app's rules from what the chain shows, with a confidence. A lead to check, not proof.",
    long: [
      "Every inference names the rule that made it and lists what the rule found. At Advanced, “Why am I seeing this?” under it shows how that rule decides and what it does not establish.",
      "An identification made by inference is worded as “likely” and drawn with a dashed outline, so it is not mistaken for a fact.",
    ],
    see: ["rule", "confidence", "fact"],
    words: ["inferred", "inference"],
  },
  {
    id: "label",
    term: "Label",
    group: "basis",
    short: "A name an address is known by, with how sure it is. A lead, not proof of who controls the address.",
    long: [
      "Labels are built into OpenChainTrail, and you can add your own. Each has a category and a confidence.",
      "A label can be out of date or wrong, and an address can change hands. Ask the company named before relying on it.",
    ],
    rules: ["label", "label.same_wallet", "label.change_address", "label.company_key"],
    see: ["category", "stop-level", "passed-through"],
    words: ["label", "labels"],
  },
  {
    id: "confidence",
    term: "Confidence",
    group: "basis",
    short: "How strong the basis of a statement is: Certain, High, Medium or Low. It is not a probability and not a risk score.",
    long: [
      ...CONFIDENCE_LEVELS,
      "A route's confidence is the lowest confidence of any step on it.",
      "Confidence is about the reasoning behind a statement. Whether the chain data itself is right is a separate question: see “Check secondary source”.",
    ],
    see: ["verification", "fact", "inference"],
  },
  {
    id: "verification",
    term: "Check secondary source",
    group: "basis",
    short: "The on-chain facts a trace read, asked again of another source. It says nothing about inferences or labels.",
    long: [
      "Proved: the chain's own data shows it. The same: independent sources say the same and none disagrees. Differs: the sources contradict the data the trace used. Not confirmed: no source could answer, or they disagree with each other. Note: not a fault; changed since the trace ran (for example, spent since), or two sources that count different things.",
      "Inferences and labels keep the confidence they had: a second source does not make a “likely exchange” certain.",
    ],
    see: ["confidence", "fact", "data-record"],
    words: ["check secondary source", "second source"],
  },
  {
    id: "rule",
    term: "Rule (method)",
    group: "basis",
    short: "One of the engine's fixed tests that turn what the chain shows into a verdict. At Advanced, “Why am I seeing this?” shows the rule behind a verdict with its thresholds.",
    long: [
      "The rules are listed in this glossary under the terms they decide, printed from the engine's own list: the numbers shown are the ones the code applies. The method document (TRACING.md) explains the reasons for each.",
      "Advanced view also shows each rule's id, as it is written in the JSON export.",
    ],
    see: ["inference", "level"],
  },
  {
    id: "level",
    term: "Standard and Advanced view",
    group: "basis",
    short: "Advanced adds technical detail to the same results, such as rule ids and raw fields. It changes only what is shown, never a trace or what is saved.",
    see: ["rule", "data-record"],
    words: ["advanced view"],
  },

  // ---- a trace and its results -----------------------------------------------------------
  {
    id: "trace",
    term: "Trace",
    group: "trace",
    short: "Following funds from a starting payment through later transactions (forward) or earlier ones (backward), until they reach an endpoint, come to rest or a limit stops the trace.",
    see: ["seed", "direction", "lead", "limits"],
  },
  {
    id: "seed",
    term: "Start of the trace (seed)",
    group: "trace",
    short: "The payment a trace starts from: a Bitcoin transaction or one of its outputs, or one transfer on an account chain.",
    long: [
      "The start address is followed even when it is labelled or busy, because you chose to trace from it. The exception is a start address that is a contract (other than a contract wallet) on an account chain: funds sent to a contract are pooled, so the trace ends there.",
    ],
    see: ["traced-amount", "continuation"],
    words: ["start of the trace", "seed"],
  },
  {
    id: "direction",
    term: "Forward and backward",
    group: "trace",
    short: "Forward asks where the funds went. Backward asks where they came from.",
    see: ["trace", "origin"],
    words: ["traced forward", "traced back", "backward", "forward"],
  },
  {
    id: "traced-amount",
    term: "Traced amount",
    group: "trace",
    short: "The amount the trace starts with. The percentages on leads and flows are shares of it.",
    see: ["accounting", "seed-equivalent", "several-starts"],
  },
  {
    id: "several-starts",
    term: "Several starts (counted at another start)",
    group: "trace",
    short:
      "A trace that starts from several payments at once, with one accounting. Money that one start paid into a payment that is itself another start is counted at that start and followed from there, never twice.",
    long: [
      "The traced amount is the starts added up. Where one start's money went into another start, adding them up counts that money twice: the trace says how much, and the percentages are then shares of the traced amount less that part, so the ends add up to the whole.",
      "Tracing several payments one by one and adding the results up would count such money twice without saying so. Traced together, each end holds its money once, whichever of the payments it came from.",
      "On Bitcoin several payments can be traced together forward only.",
    ],
    see: ["traced-amount", "accounting", "continuation"],
    words: ["counted at another start"],
  },
  {
    id: "hop",
    term: "Hop",
    group: "trace",
    short: "One step away from the start: a transaction on Bitcoin, a transfer on an account chain.",
    long: [
      "The hop limit is the most steps a trace goes from its start. On Bitcoin, steps along the change side of a peel chain do not count towards the limit, so a long chain is followed as one flow; a lead still shows the real number of transactions.",
    ],
    see: ["limits", "peel-chain", "route"],
    words: ["hops", "hop"],
  },
  {
    id: "route",
    term: "Route (path)",
    group: "trace",
    short: "The transactions by which the traced funds reached a lead from the start.",
    long: [
      "Funds can reach one address by several routes. One is highlighted on the graph, and the details say how much of the lead's amount it carried.",
      "The Route view lists a lead's route as a table: every transfer in the order the funds moved, with its time, its amount and whether that amount is an on-chain fact or an allocation. Where the funds were first mixed with others, a line across the table says so. Choosing a row selects the same transfer on the graph.",
    ],
    see: ["hop", "lead"],
    words: ["route", "routes"],
  },
  {
    id: "lead",
    term: "Lead",
    group: "trace",
    short: "A place the traced funds reached or, traced back, came from, with what is known about it. Something to follow up, not a finding of fact.",
    long: [
      "A lead is an endpoint, funds at rest, an origin, destroyed funds or a branch not followed. Each has an amount, its share of the traced amount, the route the funds took, a basis (fact, inferred or label) and a confidence.",
    ],
    see: ["endpoint", "at-rest", "not-followed", "origin", "confidence"],
    words: ["leads", "lead"],
  },
  {
    id: "transaction-id",
    term: "Transaction id (hash)",
    group: "trace",
    short: "The one name every payment on a blockchain has: a long row of digits and the letters a to f. Your wallet or exchange shows it beside the payment, as “transaction id”, “hash” or “TXID”.",
    long: ["It names the payment, not a person, and anyone can look it up."],
    see: ["address"],
    words: ["transaction hash", "txid"],
  },
  {
    id: "address",
    term: "Address",
    group: "trace",
    short: "Where money on a blockchain is paid to and from, like an account number without a name. One person or company can have thousands.",
    see: ["transaction-id"],
    words: ["wallet address"],
  },
  {
    id: "endpoint",
    term: "Endpoint",
    group: "trace",
    short: "Where the trace stops because the funds reached something that can be named or asked: an exchange or other service, a mixer, a bridge, a contract, a sanctioned entity.",
    long: [
      "An endpoint found by a label has the label's confidence. An endpoint found by behaviour (a busy address, a deposit address, a transaction's shape) is an inference and is worded as “likely”.",
      "A service such as an exchange keeps records of its customers and can be asked for them. A mixer usually has no operator to ask.",
      "Wallets labelled as a perpetrator's or an individual's are not endpoints: the trace goes on through them.",
    ],
    see: ["lead", "unidentified-service", "passed-through", "perpetrator"],
    words: ["endpoint", "endpoints"],
  },
  {
    id: "at-rest",
    term: "Funds at rest",
    group: "trace",
    short: "Traced funds that had not moved on when the trace ran: an unspent Bitcoin output, or what an address on an account chain still holds of them under the allocation rule.",
    long: [
      "They are possible freeze or watch targets. Run the trace again to see whether they have moved since.",
      "The amount is a fact when the funds were never mixed with others on the way; after mixing it is an allocation. On Bitcoin, funds at rest in an unconfirmed transaction are an inference.",
    ],
    rules: ["unconfirmed"],
    see: ["allocation", "mixed", "as-of"],
    words: ["funds at rest", "at rest"],
  },
  {
    id: "freeze-list",
    term: "Issuer freeze list",
    group: "trace",
    short: "The list of addresses a stablecoin's issuer has frozen in its token contract (Tether for USDT, Circle for USDC). A listed address cannot send that token from the official contract.",
    long: [
      "OpenChainTrail asks the official contract itself when the address page or a freeze request is opened, names the block it read, and has a second source ask again. Where the chain keeps its history it also finds the transaction that put the address on the list.",
      "A freeze is a fact about the contract, not a label: issuers freeze victims', exchanges' and thieves' addresses alike, and a listed address can be taken off again. It never stops a trace.",
    ],
    see: ["at-rest", "fact", "label"],
    words: ["freeze list", "frozen by the issuer"],
  },
  {
    id: "not-followed",
    term: "Not followed",
    group: "trace",
    short: "A branch the trace stopped following: a limit was reached, the data source gave an error, or you stopped the trace. It is a limit of the trace, not an endpoint.",
    long: ["Each one says why it stopped. Raise the limits and run the trace again, or continue a trace from that branch."],
    see: ["limits", "continuation", "small-branches", "unlisted-ether"],
    words: ["not followed"],
  },
  {
    id: "origin",
    term: "Origin (newly mined, newly issued, credited)",
    group: "trace",
    short: "Traced back, the place where funds were created or credited rather than received in a transfer: newly mined bitcoin, newly issued tokens, or a credit an address's history does not show as a transfer.",
    rules: ["account.unexplained_credit"],
    see: ["direction", "unexplained-credit", "mining", "token-issuer"],
    words: ["newly mined", "newly issued", "origin"],
  },
  {
    id: "burned",
    term: "Destroyed (burned)",
    group: "trace",
    short: "Sent to the zero address, which nobody controls. Tokens are burned when they are redeemed or bridged, so the issuer or the bridge may hold records of who burned them.",
    see: ["token-issuer", "bridge-deposit"],
    words: ["destroyed", "burned"],
  },
  {
    id: "mixed",
    term: "Mixed with other funds",
    group: "trace",
    short: "Traced funds were spent together with, or held alongside, funds that are not part of the trace. From there on amounts are worked out by an allocation rule and are no longer facts.",
    long: [
      "The lead records the transaction where this first happened. Mixing here means only that funds were combined: it is not the same as a mixer or a CoinJoin, which are services and transactions built to hide the link.",
    ],
    rules: ["allocation"],
    see: ["allocation", "lower-bound", "coinjoin"],
    words: ["mixed with other funds", "first mixed", "mixed in", "mixed"],
  },
  {
    id: "allocation",
    term: "Allocation",
    group: "trace",
    short: "An amount worked out by a rule after traced funds were mixed with other funds: a share of a payment, not the same coins and not an on-chain fact.",
    long: [
      ...ALLOCATION_RULES,
      "Bitcoin traces use pro-rata. On Ethereum, Tron and the rollups you choose the rule when starting the trace, and it is recorded with the trace.",
    ],
    rules: ["allocation"],
    see: ["mixed", "lower-bound", "accounting"],
    words: ["allocation", "allocations", "pro-rata share", "proportional share", "upper bound"],
  },
  {
    id: "lower-bound",
    term: "At least (whatever the rule)",
    group: "trace",
    short: "The part of an allocated amount that is traced funds under every allocation rule, because the other funds the address held, or the other inputs of a Bitcoin transaction, could not have covered more of the payment.",
    long: [
      "When that part is the whole amount, the amount is a fact again. This is the usual case after dust from look-alike addresses.",
    ],
    see: ["allocation", "dust"],
    words: ["whatever the rule", "at least"],
  },
  {
    id: "seed-equivalent",
    term: "Share of the traced amount",
    group: "trace",
    short: "How much of the traced amount a lead stands for. It equals the lead's own amount unless the funds were swapped into another asset on the way.",
    see: ["swap", "accounting", "traced-amount"],
    words: ["of the traced amount"],
  },
  {
    id: "small-branches",
    term: "Small branches",
    group: "trace",
    short: "Branches smaller than the trace's minimum amount. They are counted, and the largest are listed, but they are not followed.",
    long: ["Lower the minimum under “Limits and options” and run the trace again to follow them."],
    see: ["limits", "accounting"],
    words: ["small branches"],
  },
  {
    id: "accounting",
    term: "Accounting",
    group: "trace",
    short: "The check that a trace adds up: leads, fees and small branches together equal the traced amount.",
    long: [
      "On Bitcoin, shares of mixed funds are rounded down, and the few satoshis rounding leaves are counted with fees.",
      "Under the Poison rule the lead amounts are upper bounds and can add up to more than the traced amount; the accounting then counts the share of the traced amount each lead stands for.",
    ],
    see: ["traced-amount", "small-branches", "allocation"],
  },
  {
    id: "limits",
    term: "Limits",
    group: "trace",
    short: "How far a trace goes: the most steps from the start, the most transactions (Bitcoin) or address histories (account chains) it reads, and the smallest branch it follows.",
    long: [
      "On account chains there is also a limit on how much of one address's history is read.",
      "A trace that reaches a limit says so: the branches it left are listed as “Not followed” or “Small branches”, never silently dropped. The trace form shows the limits and lets you change them.",
    ],
    see: ["hop", "not-followed", "small-branches"],
    words: ["limits"],
  },
  {
    id: "continuation",
    term: "Continuing a trace",
    group: "trace",
    short: "A new trace that starts where an earlier one stopped and follows only the share the earlier trace carried there.",
    long: ["It keeps the record of where the funds were first mixed and of the earlier trace's start, so a report can be followed back."],
    see: ["not-followed", "at-rest"],
    words: ["continued from an earlier trace", "continue"],
  },
  {
    id: "as-of",
    term: "As of a block",
    group: "trace",
    short: "A trace run as the chain stood at a chosen block: later transactions are ignored.",
    long: [
      "Not everything is historical: how busy an address is, whether it is a contract, and the labels are those current when the trace runs.",
    ],
    see: ["chain-tip", "saved-trace"],
    words: ["as the chain stood at block"],
  },
  {
    id: "busy",
    term: "Busy address, busy wallet",
    group: "trace",
    short: "An address with so much activity that a service may run it, such as an exchange. The trace stops there, since money of many people may be mixed in it; who runs it is not known.",
    rules: ["service.busy_address", "service.busy_wallet", "service.same_wallet"],
    see: ["unidentified-service", "endpoint"],
    words: ["busy address", "busy wallet", "busy"],
  },

  {
    id: "batch-wallet",
    term: "Wallet that pays many people in batches",
    group: "trace",
    short: "A wallet that spends one coin on a few people, the change of that on the next few, and so on. The trace stops there: what it pays belongs to the people it pays. Who runs it is not known.",
    long: [
      "Some exchanges use each customer's deposit this way instead of gathering deposits first. One person dividing their own money can look alike. Where the amounts are equal or the addresses are all of one type, the trace says nothing and goes on. A person who avoids both signs would still be taken for such a wallet.",
    ],
    rules: ["service.batch_run", "label.batch_run"],
    see: ["busy", "change", "endpoint"],
    words: ["pays many people in batches"],
  },
  {
    id: "change-home",
    term: "Named by where the change went",
    group: "trace",
    short: "The payment's change joined an exchange's own coins. Likely, not certain.",
    long: [
      "Some exchanges spend a customer's deposit on other customers at once. The change of that payment then joins the exchange's other coins, and that is how the deposit is named.",
    ],
    rules: ["label.change_home"],
    see: ["batch-wallet", "change", "endpoint"],
    words: ["the change went to its wallet"],
  },

  // ---- Bitcoin --------------------------------------------------------------------------
  {
    id: "utxo",
    term: "Coin (unspent output, UTXO)",
    group: "bitcoin",
    short: "Bitcoin has no balances. Each transaction spends earlier outputs whole and creates new ones; an output not yet spent is a coin.",
    long: [
      "An address's balance is the sum of its unspent outputs. Funds at rest and branches not followed are listed coin by coin, so each can be continued or frozen exactly.",
    ],
    see: ["change", "at-rest"],
    words: ["unspent output", "utxo"],
  },
  {
    id: "change",
    term: "Change",
    group: "bitcoin",
    short: "The output of a Bitcoin payment that returns the rest to the sender. The chain does not say which output it is: the app infers it from signals.",
    rules: ["change"],
    see: ["utxo", "peel-chain", "inference"],
    words: ["likely change", "change"],
  },
  {
    id: "peel-chain",
    term: "Peel chain",
    group: "bitcoin",
    short: "A large amount that repeatedly pays out a small part and moves the rest on as change. The trace follows the change side as one flow.",
    rules: ["peel"],
    see: ["change", "hop"],
    words: ["peel chain"],
  },
  {
    id: "payout-chain",
    term: "Payout chain",
    group: "bitcoin",
    short: "A run of quick payments, each from one coin, at one fee rate. A service paying its customers looks like this, and so does one holder paying out in parts, so it is only ever a possibility.",
    rules: ["service.payout_chain"],
    see: ["peel-chain", "inference", "unidentified-service"],
    words: ["payout chain"],
  },
  {
    id: "coinjoin",
    term: "CoinJoin",
    group: "bitcoin",
    short: "A transaction in which several people combine their coins so that inputs cannot be matched to outputs. The trace stops there: following further would be unreliable.",
    long: [
      "CoinJoins are found by their shape, so this is an inference. A known coordinator's address in the transaction names the service.",
    ],
    rules: ["coinjoin", "coinjoin.whirlpool_tx0"],
    see: ["mixed", "common-input"],
    words: ["coinjoin"],
  },
  {
    id: "common-input",
    term: "Common-input ownership",
    group: "bitcoin",
    short: "The assumption that inputs spent together in one transaction belong to one wallet. It is not applied to CoinJoins, where it would merge unrelated people.",
    long: ["The app uses it to name a service, or an address in its wallet, from a label on another address of the same wallet, and to end a trace where a coin was spent by a wallet that is already a service's or a busy one."],
    rules: ["label.same_wallet", "service.same_wallet"],
    see: ["coinjoin", "label"],
    words: ["same wallet"],
  },
  {
    id: "shared-signature",
    term: "Shared-signature address",
    group: "bitcoin",
    short: "An address that needs the signatures of several keys to pay out (multisig). Its first payment out shows all of its keys.",
    long: [
      "Some services give each customer such an address and put a key of their own into every one. An address with that key is then likely one of the service's, which the app says as inferred.",
      "A key is public once shown, so anybody can put it into an address of their own. Where the other keys are enough to pay out without the service's, the name is only a possibility.",
    ],
    rules: ["label.company_key"],
    see: ["label", "inference"],
    words: ["shared-signature address", "shared-signature addresses"],
  },
  {
    id: "same-key",
    term: "Same key, several chains",
    group: "basis",
    short: "One private key runs an address on Ethereum and its rollups, one on Tron and several on Bitcoin. Whoever can pay out of one can pay out of the others.",
    long: [
      "So a label on one of these addresses also names the others. The app says it as inferred, with the address and the label the name comes from.",
      "It shows who controls the address, not that the label is right. A contract has no key, so nothing of this holds for one.",
    ],
    rules: ["label.same_key"],
    see: ["label", "inference"],
    words: ["same key"],
  },
  {
    id: "connected-wallets",
    term: "Connected wallets",
    group: "bitcoin",
    short: "Addresses that one person or service probably holds, told from what they did together on the chain. It is OpenChainTrail's own conclusion, never a fact, and it names nobody.",
    long: [
      "The page “Are these wallets connected?” compares addresses you paste. Addresses spent together, or handed back to each other in one block, are joined into a group, and so is a wallet with the address that took the change of its payment. On Tron, accounts are joined where one key signed for them, which is proof of control and not of one person; where one account has full control over another, the page states it as a fact. A payment between two wallets, the first ether of a wallet, wallets emptied into one address in one go, or an address both paid, is a weak sign and joins nobody alone.",
      "No link found does not mean the wallets are unconnected: one person can keep wallets apart so that no payment shows it.",
    ],
    rules: ["connect.one_key", "connect.spent_together", "connect.change", "connect.emptied_together", "connect.pass_through", "connect.first_ether", "connect.paid", "connect.shared_receiver"],
    see: ["common-input", "inference", "coinjoin"],
    words: ["connected wallets"],
  },
  {
    id: "tx-shape",
    term: "Consolidation and batch payout",
    group: "bitcoin",
    short: "Transaction shapes typical of services: many deposits swept into one output, or one wallet paying many recipients at once.",
    rules: ["service.tx_shape"],
    see: ["unidentified-service", "busy"],
    words: ["consolidation", "batch payout"],
  },
  {
    id: "unconfirmed",
    term: "Unconfirmed transaction",
    group: "bitcoin",
    short: "A transaction not yet in a block. It can still be replaced or dropped, so nothing that rests on it is treated as a fact.",
    rules: ["unconfirmed"],
    see: ["fact", "at-rest"],
    words: ["unconfirmed"],
  },
  {
    id: "mining",
    term: "Newly mined and mining payouts",
    group: "bitcoin",
    short: "Bitcoin is created in the first transaction of each block (the coinbase). Mining pools then pay their miners in large payout transactions.",
    long: [
      "Traced back, funds that came out of a coinbase end as “Newly mined”, a fact. A batch payout funded by newly mined coins ends as a mining pool's payout, an inference.",
    ],
    rules: ["service.mining_payout"],
    see: ["origin"],
    words: ["coinbase", "mining"],
  },

  // ---- account chains -------------------------------------------------------------------
  {
    id: "gas",
    term: "Gas (network fee)",
    group: "account",
    short: "What a payment costs on Ethereum and networks like it, paid in ether to the network, not to whoever receives the money. On Tron it is energy and bandwidth, or TRX.",
    long: ["It says nothing about where the money went. A wallet that holds only tokens needs a little ether or TRX from somebody before it can pay them on."],
    words: ["gas", "network fee"],
  },
  {
    id: "account-chain",
    term: "Account chains",
    group: "account",
    short: "Ethereum, Tron, Arbitrum One, OP Mainnet and Base. Addresses hold balances instead of coins, so the trace replays each address's history to see which payments carried the traced funds.",
    see: ["allocation", "utxo"],
    words: ["account chain", "account chains"],
  },
  {
    id: "deposit-address",
    term: "Deposit address",
    group: "account",
    short: "An address a service gives to one customer, which forwards everything it receives to the service's own wallet. The service can be asked whose it is.",
    long: [
      "On Ethereum many services make each customer's deposit address as a small contract, all with one code. A contract with that code is taken as one more of them, also before it has paid anyone.",
    ],
    rules: ["account.deposit_address", "account.deposit_code", "service.deposit_address", "service.whose_deposit_address", "service.whose_own_wallet"],
    see: ["endpoint", "busy"],
    words: ["deposit address"],
  },
  {
    id: "pays-into",
    term: "Possibly an address at an exchange",
    group: "account",
    short: "A busy wallet no label names whose own payments went to wallets one exchange lists as its own.",
    long: [
      "A deposit address that exchange gave a customer does this, and so does a person forwarding everything to their account there. So it is only ever a possibility, said beside the end and never as its name: ask that exchange first.",
    ],
    rules: ["service.pays_into"],
    see: ["deposit-address", "busy", "inference", "unidentified-service"],
    words: ["possibly an address at"],
  },
  {
    id: "energy-lender",
    term: "Energy lender",
    group: "account",
    short: "A wallet that pays the fees of other addresses on Tron, by lending them energy.",
    long: [
      "A new address on Tron cannot pay a fee by itself. Companies lend energy to the addresses they give to customers. A wallet seen lending to one company's addresses and to nobody else's shows that an address it lends to is possibly that company's too, even before the money there is moved on.",
      "Two addresses with the same lender are not one person's: both may be customers of the same company.",
    ],
    rules: ["service.fee_payer"],
    see: ["deposit-address", "pays-into", "inference"],
    words: ["energy lender", "lent this address energy or bandwidth"],
  },
  {
    id: "payout-match",
    term: "Possibly paid out as",
    group: "trace",
    short: "The payment a swap service made that fits what went into it by amount and time.",
    long: [
      "FixedFloat and SideShift take one coin and pay out another, often on another chain, and no ledger joins the two payments. Where one payment out fits far better than chance allows, it is named with how likely it is. It can still be another customer's: only the service's records can confirm it.",
      "SideShift also publishes its finished swaps with their exact amounts, but no addresses. Where one has the amount that went in, what came out is read from that list.",
    ],
    rules: ["service.payout_match", "service.payout_listed"],
    see: ["swap", "inference", "unidentified-service"],
    words: ["possibly paid out"],
  },
  {
    id: "swap-vault",
    term: "Swap network's vault",
    group: "bitcoin",
    short: "An address a swap network such as THORChain keeps its bitcoin at. It pools what everybody pays in and pays out on other chains.",
    long: [
      "Such a network writes into every payment it makes which payment in it answers. An address whose own payments carry those notes is likely one of its vaults, which the app says as inferred.",
      "The networks change their vaults every few days, so a list of them is always behind. One opened a short time ago has made too few payments to be told.",
    ],
    rules: ["service.swap_vault"],
    see: ["swap", "endpoint", "inference"],
    words: ["vault", "vaults"],
  },
  {
    id: "contract",
    term: "Contract",
    group: "account",
    short: "A program at an address. Funds sent to one are pooled with other users', so which later payment carried them cannot be told and the trace stops there.",
    long: [
      "Exceptions: contract wallets, which are followed through, and swaps and bridge deposits the app can decode.",
      "A verified contract name is a fact about the code, not about who runs it.",
    ],
    rules: ["account.contract"],
    see: ["contract-wallet", "swap", "bridge-deposit"],
    words: ["sent to a contract", "contract"],
  },
  {
    id: "contract-wallet",
    term: "Contract wallet",
    group: "account",
    short: "A contract that holds its owners' funds like an ordinary address, such as a Safe multisig. The trace follows through it.",
    see: ["contract"],
    words: ["contract wallet", "contract wallets"],
  },
  {
    id: "swap",
    term: "Swap",
    group: "account",
    short: "Traced funds exchanged for another asset in one transaction, at a decentralised exchange or by wrapping ether. The trace continues in the asset received, as an allocation.",
    rules: ["swap"],
    see: ["seed-equivalent", "allocation", "contract"],
    words: ["swap", "swapped"],
  },
  {
    id: "bridge-deposit",
    term: "Bridge deposit",
    group: "account",
    short: "Funds paid into a bridge to move them to another chain. The app reads the bridge's own record of the deposit: the recipient and amount it names.",
    long: [
      "The recipient and amount in the bridge's record are on-chain facts. Which bridge the contract belongs to comes from its label. Where no matching record is read, or several differ, the lead says so instead of guessing.",
      "Where the app cannot read a bridge's records, it looks at what the payer's own address got on the other chains: most people move money to themselves, and one key holds the same address on Ethereum and its rollups. Nearly the same worth at about the same time is said as “likely” or “possibly” the same money, with its chance. No ledger joins the two payments, and money sent to somebody else's address is not found this way.",
    ],
    rules: ["service.own_address"],
    see: ["bridge-arrival", "bridge-withdrawal", "label", "inference"],
    words: ["bridge deposit", "payer's own address"],
  },
  {
    id: "bridge-arrival",
    term: "Arrival on the other chain",
    group: "account",
    short: "For a recorded bridge deposit, what the chain it went to shows: arrived (with the transaction, a fact of that chain), not delivered, or not known.",
    long: [
      "From an arrival a new trace can be started on that chain. Arrivals are looked up on Arbitrum One, OP Mainnet and Base, and on Ethereum for withdrawals from them and for USDC sent through Circle's bridge (CCTP).",
    ],
    see: ["bridge-deposit", "continuation"],
    words: ["arrived on", "arrival"],
  },
  {
    id: "bridge-withdrawal",
    term: "Bridge withdrawal",
    group: "account",
    short: "Funds leaving a rollup (Arbitrum One, OP Mainnet or Base) for Ethereum through its bridge. The app reads the withdrawal's record and looks for the transaction that finalizes it on Ethereum.",
    see: ["bridge-deposit", "bridge-arrival"],
    words: ["bridge withdrawal"],
  },
  {
    id: "cross-chain-link",
    term: "Cross-chain link",
    group: "account",
    short: "A line from a bridge to who receives on the other chain, as the bridge's record names them. Its marker and its words say how far that is known: arrived, recorded, not delivered or not known.",
    long: [
      "Arrived: the bridge's record names the recipient and the other chain shows the funds delivered there. Both are on-chain facts, each of its own chain.",
      "Recorded: the bridge's record names the recipient, and the other chain was not read or what it shows is not known. This is where the funds were sent, not where they were seen to arrive.",
      "Not delivered: the transaction the record leads to on the other chain is there, but it did not deliver the funds to the recipient.",
      "Not known: no single record could be tied to the transfer, so no recipient is named. Nothing is guessed.",
      "The line is drawn dash-dot, and the point it leads to is filled only when the funds were seen to arrive. That point is an address on the other chain: an address written the same way on this chain is not shown to have the same owner.",
    ],
    see: ["bridge-deposit", "bridge-arrival", "bridge-withdrawal", "continuation"],
    words: ["cross-chain link", "cross-chain links"],
  },
  {
    id: "unexplained-credit",
    term: "Credited without a transfer",
    group: "account",
    short: "An address paid out more than its history shows it received. The rest came from credits that are not transfers, such as rewards or staking withdrawals, and cannot be traced further back.",
    rules: ["account.unexplained_credit"],
    see: ["origin"],
    words: ["credited without a transfer", "credits that are not transfers"],
  },
  {
    id: "token-issuer",
    term: "Token issuer",
    group: "account",
    short: "The organisation that issues and redeems a token, such as a stablecoin. Tokens it issues are paid out from its wallet and redeemed tokens return to it, so it keeps records of who received or redeemed them.",
    see: ["origin", "burned"],
    words: ["token's issuer", "issuer"],
  },
  {
    id: "dust",
    term: "Dust and address poisoning",
    group: "account",
    short: "Tiny amounts sent to a wallet from look-alike addresses, to trick its owner into copying the wrong address later. They mix other funds in, but usually far too little to replace any of the traced funds, so the amounts stay facts.",
    see: ["lower-bound", "mixed"],
    words: ["address poisoning", "dust"],
  },
  {
    id: "lookalike",
    term: "Look-alike address",
    group: "account",
    short: "An address that begins and ends with the same characters as another address a wallet deals with. That the characters match is a fact; that it is a copy made to be picked by mistake (address poisoning) is possible, never certain.",
    long: [
      "Wallets and explorers often show only the start and the end of an address, so a copy that matches both passes for the real one in a list of past payments.",
      "The app names such pairs on an address’s page and at the start of an Ethereum or Tron trace. It does not say which of the two is the copy or that a payment was a mistake, and showing nothing does not mean there is no look-alike.",
    ],
    rules: ["address.lookalike"],
    see: ["dust", "inference"],
    words: ["look-alike address", "look-alike addresses"],
  },
  {
    id: "unlisted-ether",
    term: "Ether the data source does not list",
    group: "account",
    short: "On Arbitrum One and OP Mainnet the free data source does not list ether moved by contracts. The app places it by the address's balance at blocks, and stops the branch where that cannot be done.",
    see: ["not-followed", "data-record"],
    words: ["does not list"],
  },

  // ---- labels -----------------------------------------------------------------------------
  {
    id: "category",
    term: "Category",
    group: "labels",
    short: "The kind of entity a label names: exchange, mixer, bridge, sanctioned, scam and so on. The category decides whether a trace stops at the address or goes on through it.",
    see: ["label", "endpoint", "perpetrator"],
    words: ["category"],
  },
  {
    id: "stop-level",
    term: "Stop level",
    group: "labels",
    short: "The confidence a label needs to end a trace at its address. Weaker labels are listed as passed through and the trace continues.",
    rules: ["label"],
    see: ["passed-through", "confidence"],
    words: ["stop level"],
  },
  {
    id: "passed-through",
    term: "Labelled addresses passed through",
    group: "labels",
    short: "Labelled addresses the trace went on past: wallets of perpetrators and individuals, and labels too weak to stop it.",
    see: ["perpetrator", "stop-level"],
    words: ["passed through"],
  },
  {
    id: "perpetrator",
    term: "Perpetrator's wallet",
    group: "labels",
    short: "An address labelled as a scam, ransomware, hack or terrorist-financing wallet. The trace follows through it to where the funds went next, and lists the label.",
    see: ["passed-through", "endpoint"],
    words: ["perpetrators", "perpetrator"],
  },
  {
    id: "sanctioned",
    term: "Sanctioned",
    group: "labels",
    short: "On a sanctions list (the OFAC SDN list). A sanctioned entity ends the trace; a sanctioned individual's wallet is followed through and shown as exposure.",
    long: ["Where that wallet is labelled as the person's deposit address at a service, the trace ends there too: the service moves the money from then on. " +
      "The label says the address is on the list as of the list's date. It is a label, not an on-chain fact."],
    see: ["label", "perpetrator"],
    words: ["sanctions list", "sanctioned"],
  },
  {
    id: "unidentified-service",
    term: "Unidentified service",
    group: "labels",
    short: "A service detected by its behaviour, with no label saying who runs it. Always an inference, worded as “likely”.",
    rules: ["service.tx_shape", "service.deposit_address"],
    see: ["busy", "tx-shape", "endpoint"],
    words: ["unidentified service", "likely service"],
  },

  // ---- cases and records ------------------------------------------------------------------
  {
    id: "case",
    term: "Case",
    group: "cases",
    short: "An investigation kept as a folder on this computer: its saved traces, notes, findings, bookmarks and activity log.",
    see: ["saved-trace", "finding", "bookmark", "activity-log"],
    words: ["case"],
  },
  {
    id: "saved-trace",
    term: "Saved trace",
    group: "cases",
    short: "A trace kept in a case exactly as it was found. It never changes; run it again to see the chain as it is now.",
    see: ["data-record", "as-of", "case"],
    words: ["saved trace", "saved traces"],
  },
  {
    id: "finding",
    term: "Finding",
    group: "cases",
    short: "A statement you record in a case, linked to the records it rests on. The observation says what the records show; the assessment is your conclusion from them.",
    long: [
      "OpenChainTrail never writes an assessment for you and never presents one as a fact. A finding also has room for its limitations and for open questions.",
    ],
    see: ["case", "bookmark"],
    words: ["finding", "findings"],
  },
  {
    id: "bookmark",
    term: "Bookmark",
    group: "cases",
    short: "A named pin in a case on an address, a transaction, a saved trace, a lead or a finding, to come back to.",
    see: ["case", "finding"],
    words: ["bookmark", "bookmarks"],
  },
  {
    id: "activity-log",
    term: "Activity log",
    group: "cases",
    short: "The case's list of what was done and when: traces saved, findings and bookmarks added or changed. Entries are only ever added.",
    see: ["case"],
    words: ["activity log", "activity"],
  },
  {
    id: "data-record",
    term: "Data record",
    group: "cases",
    short: "What a trace was made with: the app version, the data source, whether the local cache was used, the chain tip when it finished and the label data. Kept with every saved trace and written into every export.",
    long: ["Advanced view shows it on a trace as soon as it has run."],
    see: ["chain-tip", "verification", "level"],
    words: ["data record"],
  },
  {
    id: "chain-tip",
    term: "Chain tip",
    group: "cases",
    short: "The newest block when a trace finished. Nothing later is in the trace.",
    see: ["data-record", "as-of"],
    words: ["chain tip"],
  },
];

const BY_ID = new Map(GLOSSARY.map((e) => [e.id, e]));

export function entry(id: string): GlossaryEntry | undefined {
  return BY_ID.get(id);
}

/** An entry's rules, as the engine lists them. */
export function entryRules(e: GlossaryEntry): Rule[] {
  return (e.rules ?? []).map(ruleById).filter((r): r is Rule => r !== undefined);
}

/** The entry that explains a rule: the first that names it. */
export function entryForRule(ruleId: string): GlossaryEntry | undefined {
  return GLOSSARY.find((e) => e.rules?.includes(ruleId));
}

/** Rules no entry names (none: a test checks it). */
export function rulesWithoutEntry(): Rule[] {
  return RULES.filter((r) => !entryForRule(r.id));
}

/** Entries matching what was typed: every word must be in the term, its texts or its rules' names. */
export function searchGlossary(query: string): GlossaryEntry[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [...GLOSSARY];
  return GLOSSARY.filter((e) => {
    const text = [e.term, e.short, ...(e.long ?? []), ...(e.words ?? []), ...entryRules(e).map((r) => `${r.name} ${r.id}`)].join(" ").toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

/** A piece of running text: plain, or a term of the glossary. */
export interface Glossed {
  text: string;
  /** The glossary entry this piece names. */
  id?: string;
}

function isWordChar(c: string | undefined): boolean {
  return c !== undefined && /[\p{L}\p{N}]/u.test(c);
}

/** Where `phrase` stands as whole words in `lower` (already lower case), from `from` on. */
function findPhrase(lower: string, phrase: string, from: number): number {
  for (let at = lower.indexOf(phrase, from); at !== -1; at = lower.indexOf(phrase, at + 1)) {
    if (!isWordChar(lower[at - 1]) && !isWordChar(lower[at + phrase.length])) return at;
  }
  return -1;
}

/**
 * Running text with the first mention of each of these terms marked, so it can be shown with
 * its tooltip. A term is found by its entry's `words` (longest first), else its name, as whole
 * words in any case; mentions never overlap, and the text itself is unchanged.
 */
export function glossText(text: string, ids: readonly string[]): Glossed[] {
  // Lower case character by character, keeping each one's length, so that offsets found in
  // `lower` mark the same characters in `text` ("İ" lower-cases to two code units).
  const lower = [...text].map((ch) => {
    const l = ch.toLowerCase();
    return l.length === ch.length ? l : ch;
  }).join("");
  const marks: { at: number; end: number; id: string }[] = [];
  for (const id of ids) {
    const e = entry(id);
    if (!e) continue;
    const phrases = [...(e.words ?? [e.term.toLowerCase()])].sort((a, b) => b.length - a.length);
    let best: { at: number; end: number } | null = null;
    for (const p of phrases) {
      for (let at = findPhrase(lower, p, 0); at !== -1; at = findPhrase(lower, p, at + 1)) {
        const end = at + p.length;
        if (marks.some((m) => at < m.end && end > m.at)) continue;
        // The earliest mention; of two phrases starting at one place, the longer (tried first).
        if (!best || at < best.at) best = { at, end };
        break;
      }
    }
    if (best) marks.push({ ...best, id });
  }
  marks.sort((a, b) => a.at - b.at);
  const out: Glossed[] = [];
  let pos = 0;
  for (const m of marks) {
    if (m.at > pos) out.push({ text: text.slice(pos, m.at) });
    out.push({ text: text.slice(m.at, m.end), id: m.id });
    pos = m.end;
  }
  if (pos < text.length) out.push({ text: text.slice(pos) });
  return out;
}
