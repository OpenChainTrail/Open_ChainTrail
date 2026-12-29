# Tracing methodology

> **New here? Read [TRACING_SUMMARY.md](TRACING_SUMMARY.md) first:** two pages in plain words on what a
> trace states as fact, what it infers, and how sure it is. This document is the full reference: look up
> the section you need.

What the engine does, how it decides, and how it reports uncertainty.

| Part | What it holds |
|---|---|
| This page | Every rule and why it is so, the confidence levels, golden cases and known limits |
| [Every threshold in one table](#every-threshold-in-one-table) | Each number the engine decides by, with its constant and file; checked against the code |
| [tracing/EXACT_RULES_BITCOIN.md](tracing/EXACT_RULES_BITCOIN.md) | A Bitcoin trace step by step, exact enough to recompute a report |
| [tracing/EXACT_RULES_ACCOUNTS.md](tracing/EXACT_RULES_ACCOUNTS.md) | §4.5: the same for Ethereum, its rollups and Tron |
| [tracing/ERROR_RATES.md](tracing/ERROR_RATES.md) | How often each measured decision was wrong; written by a test |
| [tracing/NAMES.md](tracing/NAMES.md) | Names given over whole traces against what court papers say; written by a test |

This document is the reference; code comments link back to the section that justifies them.
The app's "Why am I seeing this?" shows the same rules from `ct_trace::rules`, which names the
section of this document for each and prints the thresholds from the code's constants: a rule
changed here is changed there too (tests check the ids and the sections, not the wording).

## In short

This page is a map of the rest of the document. It adds no rule: every sentence below points to the section
that holds the exact wording, and where the two differ, the section is right. For a two-page version in plain
words, read [TRACING_SUMMARY.md](TRACING_SUMMARY.md).

**What a trace is.** A trace starts from a seed (an address, a transaction, or one output or transfer) and goes
forward (where did the funds go?) or backward (where did they come from?). It produces leads, funds at rest, dead
ends with their reasons, the graph, and a record of what it was made with ([§1](#1-what-a-trace-produces)). It
stops at the kinds of place listed in [§2](#2-endpoints-where-tracing-stops).

**The rules, one line each.**
- Bitcoin, common-input ownership: inputs spent together are usually one wallet, except in CoinJoins
  ([§3.1](#31-common-input-ownership-clustering)).
- Bitcoin, change detection: signals vote for the output that returns to the sender, and conflicting votes end
  as Low ([§3.2](#32-change-detection)).
- Bitcoin, CoinJoin detection: the shapes of Whirlpool-style, WabiSabi and other rounds ([§3.3](#33-coinjoin-detection)).
- Bitcoin, service detection by behaviour: consolidation and hot-wallet spending patterns
  ([§3.3a](#33a-service-detection-by-behaviour)).
- Bitcoin, the wallet that spent the coin: a coin spent together with a service's or a busy wallet's own address
  ends there, not at whoever that wallet paid ([§3.3b](#33b-the-wallet-that-spent-the-coin)).
- Bitcoin, peel chains: a repeated small payment and large change, followed along the change
  ([§3.4](#34-peel-chains)).
- Bitcoin, possibly a service's payout chain: a run of quick single-coin payments at one fee rate, said as a
  possibility beside the result and never a stop ([§3.4a](#34a-possibly-a-services-payout-chain-a-note-never-a-stop)).
- Bitcoin, a wallet that pays many people in batches: small payments out of each other's change, added up; the trace
  stops there and names nobody ([§3.4b](#34b-a-wallet-that-pays-many-people-in-batches)).
- Bitcoin, are these wallets connected: which signs join a handful of addresses into one group, and which only look
  like a link ([§3.5](#35-are-these-wallets-connected)).
- Bitcoin, named by a company's key: a shared-signature address whose script holds the key a company puts into all
  the addresses of this kind it gives out ([§3.6](#36-named-by-a-companys-key)).
- Bitcoin, a swap network's vault: an address whose own payments carry the notes THORChain writes into every payment
  it makes ([§3.8](#38-a-swap-networks-vault-by-the-notes-in-its-own-payments)).
- Ethereum and Tron, the general rules: [§4](#4-ethereum-and-tron-account-heuristics); the exact rules that
  reproduce an account trace are in [§4.5](#45-exact-rules-for-reproducing-an-account-trace).
- Deposit addresses: an address that receives and forwards its balance to one busy wallet
  ([§4.1](#41-deposit-address-detection)); on Ethereum also a contract made with the code of a service's other
  deposit contracts ([§4.1a](#41a-deposit-contracts-known-by-their-code)).
- Swaps and bridges: the trace continues in the output token, and bridge deposits and withdrawals are matched to
  the bridge's own records ([§4.3](#43-value-through-defi), [§4.4](#44-bridge-deposits-and-withdrawals)).
- Look-alike addresses (address poisoning): stated as a fact about shared characters, never as a finding about
  anyone ([§4.6](#46-look-alike-addresses-address-poisoning)).
- Tron, Ethereum and Bitcoin, possibly an address at a named exchange: a busy wallet no label names whose own payments went to
  wallets one exchange lists as its own, said as a possibility beside the result and never a stop
  ([§4.7](#47-possibly-an-address-at-a-named-exchange-a-note-never-a-stop)).
- Mixed wallets: how the traced part of a mixed balance is shared out, with the rule the trace used
  ([§5](#5-allocation-in-mixed-wallets), exact rules in [§5.1](#51-exact-rules-on-account-chains)).
- The exact rules of a Bitcoin trace are under [Exact rules for a Bitcoin trace](#exact-rules-for-a-bitcoin-trace).

**What the confidence levels mean.** Certain is an on-chain fact. High is a deterministic protocol match or
several strong signals that agree. Medium is one strong signal, or several weak ones that agree. Low is weak, shown
but never followed automatically. A path is as sure as its least sure hop. An amount after mixing is an allocation,
not a fact ([§6](#6-confidence)).

**Where the checks and limits are.** Documented fund flows replayed on every test run are in
[§7](#7-golden-cases). What the method cannot do (Monero, instant swappers, and so on) is in
[§8](#8-known-limits). How often a decision was wrong on cases with independent ground truth is in
[Measured error rates](#measured-error-rates), with the decisions nobody could measure listed under "Not measured".
These rates are not the chance that a lead in your trace is right.

## Every threshold in one table

The numbers a trace is decided by. The link in the last column leads to the section that has the rule. A test
writes this table from the code and fails when a constant has no row here.

<!-- thresholds: written by a test (CT_UPDATE_THRESHOLDS=1 cargo test -p ct-trace thresholds); do not edit by hand -->
| Threshold | Value | Constant | File | Rule |
|---|---|---|---|---|
| **Confidence** | | | | |
| Lowest score that is High | 0.85 | `HIGH_SCORE` | [ct-core/claim.rs](../crates/ct-core/src/claim.rs) | [§3.2](#32-change-detection) |
| Lowest score that is Medium | 0.60 | `MEDIUM_SCORE` | [ct-core/claim.rs](../crates/ct-core/src/claim.rs) | [§3.2](#32-change-detection) |
| **Bitcoin: limits of a trace** | | | | |
| Steps from the start, unless set | 8 | `TraceConfig::max_hops` | [ct-trace/report.rs](../crates/ct-trace/src/report.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Transactions read, unless set | 100 | `TraceConfig::max_txs` | [ct-trace/report.rs](../crates/ct-trace/src/report.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Smallest branch followed, unless set | 0.1% of the traced amount, at least 1,000 sats (under 100,000 sats: 1%) | `btc::default_min_amount` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Peel-chain steps followed outside the budget | 250 | `MAX_CHAIN_TXS` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Address look-ups per transaction of the budget | 3 | `ADDRESS_CHECKS_PER_TX` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Branches cut by the budget listed one per coin | 200 | `MAX_BUDGET_LEADS` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Small branches a report lists (accounts too) | 200 | `SMALL_BRANCHES_LISTED` | [ct-trace/report.rs](../crates/ct-trace/src/report.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Starts one trace takes (accounts too) | 200 | `MAX_STARTS` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| **Bitcoin: change detection** | | | | |
| Weight: address reuse | 0.95 | `W_ADDRESS_REUSE` | [ct-heuristics/btc/change.rs](../crates/ct-heuristics/src/btc/change.rs) | [§3.2](#32-change-detection) |
| Weight: script type | 0.70 | `W_SCRIPT_TYPE` | [ct-heuristics/btc/change.rs](../crates/ct-heuristics/src/btc/change.rs) | [§3.2](#32-change-detection) |
| Weight: round payment | 0.65 | `W_ROUND_PAYMENT` | [ct-heuristics/btc/change.rs](../crates/ct-heuristics/src/btc/change.rs) | [§3.2](#32-change-detection) |
| Weight: optimal change | 0.55 | `W_OPTIMAL_CHANGE` | [ct-heuristics/btc/change.rs](../crates/ct-heuristics/src/btc/change.rs) | [§3.2](#32-change-detection) |
| Trailing zeros (in sats) that make an amount round, at least | 4 | `ROUND_MIN_ZEROS` | [ct-heuristics/btc/change.rs](../crates/ct-heuristics/src/btc/change.rs) | [§3.2](#32-change-detection) |
| Trailing zeros of an amount that is not round, at most | 2 | `NOT_ROUND_MAX_ZEROS` | [ct-heuristics/btc/change.rs](../crates/ct-heuristics/src/btc/change.rs) | [§3.2](#32-change-detection) |
| **Bitcoin: CoinJoins** | | | | |
| Whirlpool-style: inputs, at least | 5 | `WHIRLPOOL_MIN_INPUTS` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Whirlpool-style: inputs, at most | 8 | `WHIRLPOOL_MAX_INPUTS` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Whirlpool pool amounts | 100,000; 1,000,000; 5,000,000; 50,000,000 sats | `WHIRLPOOL_POOLS` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| WabiSabi: inputs and outputs, each at least | 50 | `WABISABI_MIN_IO` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| WabiSabi: outputs of standard amounts, at least | 50% | `WABISABI_MIN_STD_SHARE` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Smallest standard amount | 5,000 sats | `STANDARD_MIN_SATS` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Generic: equal outputs, at least (Medium) | 3 | `GENERIC_MIN_EQUAL` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Generic: equal outputs for High | 5 | `GENERIC_HIGH_EQUAL` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Generic: inputs per equal output, at most | 6 | `GENERIC_MAX_INPUTS_PER_EQUAL` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Chip split: equal chips, at least | 5 | `CHIP_MIN_COUNT` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Equal outputs at separate addresses, at least | 90% | `SEPARATE_OWNERS_PCT` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Change matched by amount: tolerance, share of the equal amount | 1% | `CHANGE_MATCH_TOLERANCE_PCT` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Change matched by amount: tolerance if that is more | 10,000 sats | `CHANGE_MATCH_MIN_SATS` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Whirlpool Tx0: premix over the pool amount, at most | 5% | `TX0_MAX_PREMIX_OVER_POOL_PCT` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Whirlpool Tx0: other outputs, at most | 3 | `TX0_MAX_OTHER_OUTPUTS` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Whirlpool Tx0: coordinator's fee, full or with a discount code | 5% or 2.5% | `TX0_FEE_DIVISORS` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| Whirlpool Tx0: High only before | 2024-04-24 | `TX0_COORDINATOR_END` | [ct-heuristics/btc/coinjoin.rs](../crates/ct-heuristics/src/btc/coinjoin.rs) | [§3.3](#33-coinjoin-detection) |
| **Bitcoin: services by behaviour** | | | | |
| Busy address, Medium: transactions, at least | 1,000 | `SERVICE_MEDIUM_TXS` | [ct-heuristics/btc/service.rs](../crates/ct-heuristics/src/btc/service.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Busy address, Medium: spent outputs, at least | 100 | `SERVICE_MEDIUM_SPENDS` | [ct-heuristics/btc/service.rs](../crates/ct-heuristics/src/btc/service.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Busy address, High: transactions, at least | 10,000 | `SERVICE_HIGH_TXS` | [ct-heuristics/btc/service.rs](../crates/ct-heuristics/src/btc/service.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Busy address, High: spent outputs, at least | 1,000 | `SERVICE_HIGH_SPENDS` | [ct-heuristics/btc/service.rs](../crates/ct-heuristics/src/btc/service.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Consolidation, Low: input addresses, at least | 20 | `CONSOLIDATION_MIN_INPUTS` | [ct-heuristics/btc/shape.rs](../crates/ct-heuristics/src/btc/shape.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Consolidation, Medium: input addresses, at least | 50 | `CONSOLIDATION_SERVICE_INPUTS` | [ct-heuristics/btc/shape.rs](../crates/ct-heuristics/src/btc/shape.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Input addresses per recipient, with more than two recipients | 5 | `SPEND_INPUTS_PER_RECIPIENT` | [ct-heuristics/btc/shape.rs](../crates/ct-heuristics/src/btc/shape.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Batch payout, Low: output addresses, at least | 20 | `BATCH_MIN_OUTPUTS` | [ct-heuristics/btc/shape.rs](../crates/ct-heuristics/src/btc/shape.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Batch payout, Medium: output addresses, at least | 50 | `BATCH_SERVICE_OUTPUTS` | [ct-heuristics/btc/shape.rs](../crates/ct-heuristics/src/btc/shape.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Batch payout, High: output addresses, at least | 100 | `BATCH_HIGH_OUTPUTS` | [ct-heuristics/btc/shape.rs](../crates/ct-heuristics/src/btc/shape.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Start address in a named service's sweep: other swept addresses with its label, at least | 3 | `START_WALLET_LABELLED_MIN` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Deposit address named by what is spent with it: other addresses with the service's label, at least | 3 | `DEPOSIT_NAMED_BY_ADDRESSES` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Named from an address spent with it: outputs of one value, fewer than | 5 | `SAME_WALLET_EQUAL_OUTPUTS` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Inputs of a transaction sampled, the largest | 5 | `SAMPLE_INPUTS` | [ct-heuristics/btc/dormancy.rs](../crates/ct-heuristics/src/btc/dormancy.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Old coins: unspent for more than | 90 days | `DORMANT_AFTER_DAYS` | [ct-heuristics/btc/dormancy.rs](../crates/ct-heuristics/src/btc/dormancy.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Merged mixed coins: inputs, at least | 5 | `POSTMIX_MIN_INPUTS` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Merged mixed coins: inputs of standard amounts, at least | 80% | `POSTMIX_STANDARD_PCT` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Merged mixed coins: sampled inputs made by CoinJoins, at least | 60% | `POSTMIX_FROM_COINJOIN_PCT` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| A chosen amount is a multiple of | 1,000,000 sats | `CHOSEN_AMOUNT_UNIT` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Regathered coins: sampled inputs funded by one address, at least | 3 | `REGATHER_MIN_FUNDED` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Regathered coins: the same as a share of the sample, at least | 60% | `REGATHER_FUNDED_PCT` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Newly mined coins: transactions sampled, at least | 2 | `MINED_MIN_SAMPLED` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3](#33-coinjoin-detection) |
| Newly mined coins, High: share of the input value sampled, at least | 50% | `MINED_HIGH_COVERAGE_PCT` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3](#33-coinjoin-detection) |
| **Bitcoin: deposit addresses** | | | | |
| Transactions before its history is read, at least | 6 | `DEPOSIT_MIN_TXS` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Transactions that make a history page full | 25 | `DEPOSIT_PAGE_FULL` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Payments in, at least | 3 | `DEPOSIT_MIN_RECEIPTS` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Different sets of senders, at least | 3 | `DEPOSIT_MIN_SENDER_SETS` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Spends for payments in, at least | 3 for 4 | `DEPOSIT_SPENDS_PER_RECEIPTS` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Its coins in one spend, at most | 3 | `DEPOSIT_MAX_COINS_PER_SPEND` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Other addresses in a shared spend, at least | 2 | `DEPOSIT_OTHER_INPUTS` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Shared spends among its spends, at least | 80% | `DEPOSIT_CO_SPENT_PERCENT` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Swept soon means within | 14 days | `DEPOSIT_SWEPT_WITHIN_DAYS` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Payments swept soon, at least | 80% | `DEPOSIT_SWEPT_PERCENT` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Wallet that pays in batches: coins one payment spends, at most | 3 | `BATCH_RUN_MAX_INPUTS` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: addresses one payment pays, change included, at least | 5 | `BATCH_RUN_MIN_OUTPUTS` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: the next payment follows within | 24 hours | `BATCH_RUN_WITHIN` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: payments read past the first, at most | 8 | `BATCH_RUN_STEPS` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: says nothing where this share of the amounts is equal, at least | 50% | `BATCH_RUN_EQUAL_PCT` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: says nothing where this share of the addresses is of one type, at least | 98% | `BATCH_RUN_ONE_TYPE_PCT` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches, named by the payment that ends the run: share the change before it held, at least | 90% | `BATCH_END_CHANGE_PCT` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches, named by that payment: it follows within | 72 hours | `BATCH_END_WITHIN` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches, not named by that payment: equal outputs in it, at least | 5 | `BATCH_END_EQUAL_OUTPUTS` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Swap network's vault: noted payments out, at least | 10 | `VAULT_MIN_NOTED` | [ct-heuristics/btc/swap_vault.rs](../crates/ct-heuristics/src/btc/swap_vault.rs) | [§3.8](#38-a-swap-networks-vault-by-the-notes-in-its-own-payments) |
| Swap network's vault: orders that name one network, at least | 3 | `VAULT_MIN_ORDERS` | [ct-heuristics/btc/swap_vault.rs](../crates/ct-heuristics/src/btc/swap_vault.rs) | [§3.8](#38-a-swap-networks-vault-by-the-notes-in-its-own-payments) |
| Swap network's vault: Maya's among the orders that name either network, at least | 5% | `VAULT_MAYA_ORDERS_PERCENT` | [ct-heuristics/btc/swap_vault.rs](../crates/ct-heuristics/src/btc/swap_vault.rs) | [§3.8](#38-a-swap-networks-vault-by-the-notes-in-its-own-payments) |
| Swap network's vault: a stated block number and the network's own, apart at most | 150,000 blocks | `VAULT_CLOCK_WITHIN` | [ct-heuristics/btc/swap_vault.rs](../crates/ct-heuristics/src/btc/swap_vault.rs) | [§3.8](#38-a-swap-networks-vault-by-the-notes-in-its-own-payments) |
| **Bitcoin: round shares, peel and payout chains** | | | | |
| Round share of the coins spent: the output is within | 1 millionth of them | `SPLIT_TOLERANCE_MILLIONTHS` | [ct-heuristics/btc/split.rs](../crates/ct-heuristics/src/btc/split.rs) | [§3.2](#32-change-detection) |
| Round share: a multiple of | 5% | `SPLIT_STEP_PERCENT` | [ct-heuristics/btc/split.rs](../crates/ct-heuristics/src/btc/split.rs) | [§3.2](#32-change-detection) |
| Round share: not said where an output is a multiple of | 0.001 BTC | `SPLIT_ROUND_SATS` | [ct-heuristics/btc/split.rs](../crates/ct-heuristics/src/btc/split.rs) | [§3.2](#32-change-detection) |
| Peel step: inputs, at most | 2 | `PEEL_MAX_INPUTS` | [ct-heuristics/btc/shape.rs](../crates/ct-heuristics/src/btc/shape.rs) | [§3.4](#34-peel-chains) |
| Peel step: change is at least this many times the payment | 5 | `PEEL_CHANGE_MULTIPLE` | [ct-heuristics/btc/shape.rs](../crates/ct-heuristics/src/btc/shape.rs) | [§3.4](#34-peel-chains) |
| Payout chain: transactions in a row, at least | 4 | `PAYOUT_CHAIN_MIN_STEPS` | [ct-heuristics/btc/payout_chain.rs](../crates/ct-heuristics/src/btc/payout_chain.rs) | [§3.4a](#34a-possibly-a-services-payout-chain-a-note-never-a-stop) |
| Payout chain: time between two of them, at most | 60 minutes | `PAYOUT_CHAIN_MAX_GAP_SECS` | [ct-heuristics/btc/payout_chain.rs](../crates/ct-heuristics/src/btc/payout_chain.rs) | [§3.4a](#34a-possibly-a-services-payout-chain-a-note-never-a-stop) |
| Payout chain: fee rates count as one within | 2% | `PAYOUT_CHAIN_FEE_RATE_PERCENT` | [ct-heuristics/btc/payout_chain.rs](../crates/ct-heuristics/src/btc/payout_chain.rs) | [§3.4a](#34a-possibly-a-services-payout-chain-a-note-never-a-stop) |
| Payout chain: addresses a payment before the run gathers coins of, at least | 3 | `PAYOUT_CHAIN_JOINED_ADDRESSES` | [ct-heuristics/btc/payout_chain.rs](../crates/ct-heuristics/src/btc/payout_chain.rs) | [§3.4a](#34a-possibly-a-services-payout-chain-a-note-never-a-stop) |
| Payout chain: share of the traced amount to be said, at least | 5% | `PAYOUT_CHAIN_MIN_SHARE_PERCENT` | [ct-trace/rules.rs](../crates/ct-trace/src/rules.rs) | [§3.4a](#34a-possibly-a-services-payout-chain-a-note-never-a-stop) |
| **Ethereum, its rollups and Tron: limits of a trace** | | | | |
| Steps from the start, unless set | 8 | `AccountTraceConfig::max_hops` | [ct-trace/account/report.rs](../crates/ct-trace/src/account/report.rs) | [§4](#4-ethereum-and-tron-account-heuristics) |
| Address histories read, unless set | 60 | `AccountTraceConfig::max_addresses` | [ct-trace/account/report.rs](../crates/ct-trace/src/account/report.rs) | [§4](#4-ethereum-and-tron-account-heuristics) |
| Movements read of one address, unless set | 2,000 | `AccountTraceConfig::max_history` | [ct-trace/account/report.rs](../crates/ct-trace/src/account/report.rs) | [§4](#4-ethereum-and-tron-account-heuristics) |
| Transfers past that number a source lists where the history is not read | 100 | `SELF_TRANSFER_ROOM` | [ct-trace/account/engine/mod.rs](../crates/ct-trace/src/account/engine/mod.rs) | [§4](#4-ethereum-and-tron-account-heuristics) |
| Times that limit an address paid may count for its first movements to be read | 5 | `IN_PART_LIMITS` | [ct-trace/account/engine/mod.rs](../crates/ct-trace/src/account/engine/mod.rs) | [§4](#4-ethereum-and-tron-account-heuristics) |
| Smallest branch followed, unless set | 0.1% of the traced amount | `account::engine::default_min_amount` | [ct-trace/account/engine/mod.rs](../crates/ct-trace/src/account/engine/mod.rs) | [§4](#4-ethereum-and-tron-account-heuristics) |
| Address look-ups per address of the budget | 4 | `ACCOUNT_CHECKS_PER_ADDRESS` | [ct-trace/account/engine/mod.rs](../crates/ct-trace/src/account/engine/mod.rs) | [§4.5](tracing/EXACT_RULES_ACCOUNTS.md) |
| Replays per address of the budget | 8 | `REPLAYS_PER_ADDRESS` | [ct-trace/account/engine/mod.rs](../crates/ct-trace/src/account/engine/mod.rs) | [§4.5](tracing/EXACT_RULES_ACCOUNTS.md) |
| Balance reads to place one address's unlisted ether, at most | 200 | `MAX_BALANCE_READS` | [ct-trace/account/unlisted.rs](../crates/ct-trace/src/account/unlisted.rs) | [§4.5](tracing/EXACT_RULES_ACCOUNTS.md) |
| Swap of several assets: a speck, left out, is less of a whole unit than one part in | 1,000,000 | `SWAP_DUST_PER_WHOLE` | [ct-trace/account/swap_split.rs](../crates/ct-trace/src/account/swap_split.rs) | [§4.3](#43-value-through-defi) |
| **Ethereum, its rollups and Tron: services** | | | | |
| Busy wallet, Medium: transactions or token transfers, at least | 1,000 | `ACCOUNT_SERVICE_MEDIUM` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4](#4-ethereum-and-tron-account-heuristics) |
| Busy wallet, High: transactions or token transfers, at least | 10,000 | `ACCOUNT_SERVICE_HIGH` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4](#4-ethereum-and-tron-account-heuristics) |
| Deposit address: left behind by a sweep, at most | 1% | `SWEEP_LEFTOVER_PER_MILLE` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4.1](#41-deposit-address-detection) |
| Deposit address: ether a sweep may leave for later fees, a whole multiple of | 0.0001 ETH | `SWEEP_RESERVE_STEP` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4.1](#41-deposit-address-detection) |
| Deposit address: ether left for later fees, at most | 0.05 ETH | `SWEEP_RESERVE_MOST` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4.1](#41-deposit-address-detection) |
| Deposit address, High: sweeps, at least | 3 | `DEPOSIT_HIGH_SWEEPS` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4.1](#41-deposit-address-detection) |
| Deposit address, High: senders, at least | 2 | `DEPOSIT_HIGH_SENDERS` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4.1](#41-deposit-address-detection) |
| Deposit address: collecting wallets without a label, at most | 1 | `DEPOSIT_MAX_UNLABELLED_COLLECTORS` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4.1](#41-deposit-address-detection) |
| Deposit contract by its code: contracts seen paying, at least | 5 | `DEPOSIT_CODE_MIN_PAYING` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4.1a](#41a-deposit-contracts-known-by-their-code) |
| Deposit contract by its code: of those, paying one service, at least | 95% | `DEPOSIT_CODE_SAME_SERVICE_PERCENT` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4.1a](#41a-deposit-contracts-known-by-their-code) |
| Deposit contract by its code, Medium: contracts seen paying, at least | 20 | `DEPOSIT_CODE_MEDIUM_PAYING` | [ct-heuristics/account.rs](../crates/ct-heuristics/src/account.rs) | [§4.1a](#41a-deposit-contracts-known-by-their-code) |
| Possibly at an exchange: payments to its listed wallets, at least | 3 | `PAYS_INTO_MIN_PAYMENTS` | [ct-heuristics/pays_into.rs](../crates/ct-heuristics/src/pays_into.rs) | [§4.7](#47-possibly-an-address-at-a-named-exchange-a-note-never-a-stop) |
| Possibly at an exchange: paid to anyone else, at most | one part in 10 | `PAYS_INTO_ELSEWHERE_DIVISOR` | [ct-heuristics/pays_into.rs](../crates/ct-heuristics/src/pays_into.rs) | [§4.7](#47-possibly-an-address-at-a-named-exchange-a-note-never-a-stop) |
| Possibly at an exchange: share of the traced amount, at least | 5% | `PAYS_INTO_MIN_SHARE_PERCENT` | [ct-trace/rules.rs](../crates/ct-trace/src/rules.rs) | [§4.7](#47-possibly-an-address-at-a-named-exchange-a-note-never-a-stop) |
| Possibly at an exchange: busy ends looked at, at most | 3 | `PAYS_INTO_MAX_READS` | [ct-trace/rules.rs](../crates/ct-trace/src/rules.rs) | [§4.7](#47-possibly-an-address-at-a-named-exchange-a-note-never-a-stop) |
| Fees paid by a company's wallet: days a loan may lie outside its sightings, at most | 180 | `FEE_LENDER_GRACE_DAYS` | [ct-heuristics/fee_payer.rs](../crates/ct-heuristics/src/fee_payer.rs) | [§4.13](#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop) |
| Fees paid by a company's wallet: addresses the end paid, at most | 10 | `FEE_PAYER_MAX_PAYEES` | [ct-heuristics/fee_payer.rs](../crates/ct-heuristics/src/fee_payer.rs) | [§4.13](#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop) |
| Fees paid by a company's wallet, High: periods it was seen in, at least | 2 | `FEE_LENDER_HIGH_PERIODS` | [ct-heuristics/fee_payer.rs](../crates/ct-heuristics/src/fee_payer.rs) | [§4.13](#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop) |
| Fees paid by a company's wallet: share of the traced amount, at least | 5% | `FEE_PAYER_MIN_SHARE_PERCENT` | [ct-trace/rules.rs](../crates/ct-trace/src/rules.rs) | [§4.13](#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop) |
| Fees paid by a company's wallet: ends looked at, at most | 3 | `FEE_PAYER_MAX_READS` | [ct-trace/rules.rs](../crates/ct-trace/src/rules.rs) | [§4.13](#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop) |
| Swap service's payout: named at a chance of, at least | 95% | `PAYOUT_MATCH_CHANCE` | [ct-heuristics/payout_match.rs](../crates/ct-heuristics/src/payout_match.rs) | [§4.10](#410-a-payment-into-fixedfloat-or-sideshift-the-payment-out-possibly-made-for-it-a-note-never-a-step) |
| Swap service's payout: deposit worth, at least | $100 | `PAYOUT_MATCH_MIN_DOLLARS` | [ct-heuristics/payout_match.rs](../crates/ct-heuristics/src/payout_match.rs) | [§4.10](#410-a-payment-into-fixedfloat-or-sideshift-the-payment-out-possibly-made-for-it-a-note-never-a-step) |
| Swap service's payout: before the deposit, at most | 60 seconds | `PAYOUT_MATCH_BEFORE` | [ct-heuristics/payout_match.rs](../crates/ct-heuristics/src/payout_match.rs) | [§4.10](#410-a-payment-into-fixedfloat-or-sideshift-the-payment-out-possibly-made-for-it-a-note-never-a-step) |
| Swap service's payout: after the deposit, within | 20 minutes | `PAYOUT_MATCH_AFTER` | [ct-heuristics/payout_match.rs](../crates/ct-heuristics/src/payout_match.rs) | [§4.10](#410-a-payment-into-fixedfloat-or-sideshift-the-payment-out-possibly-made-for-it-a-note-never-a-step) |
| Swap service's payout: after the deposit, within, in bitcoin | 60 minutes | `PAYOUT_MATCH_AFTER_BITCOIN` | [ct-heuristics/payout_match.rs](../crates/ct-heuristics/src/payout_match.rs) | [§4.10](#410-a-payment-into-fixedfloat-or-sideshift-the-payment-out-possibly-made-for-it-a-note-never-a-step) |
| Swap service's payout: payments of its size counted, before and after | 6 hours | `PAYOUT_MATCH_AROUND` | [ct-heuristics/payout_match.rs](../crates/ct-heuristics/src/payout_match.rs) | [§4.10](#410-a-payment-into-fixedfloat-or-sideshift-the-payment-out-possibly-made-for-it-a-note-never-a-step) |
| Swap service's payout: looked for from | 65 minutes after the deposit | `PAYOUT_MATCH_WAIT_SECS` | [ct-trace/rules.rs](../crates/ct-trace/src/rules.rs) | [§4.10](#410-a-payment-into-fixedfloat-or-sideshift-the-payment-out-possibly-made-for-it-a-note-never-a-step) |
| Swap service's payout: deposits looked at, at most | 3 | `PAYOUT_MATCH_MAX_READS` | [ct-trace/rules.rs](../crates/ct-trace/src/rules.rs) | [§4.10](#410-a-payment-into-fixedfloat-or-sideshift-the-payment-out-possibly-made-for-it-a-note-never-a-step) |
| SideShift's list: swap ordered before the payment, at most | 2 hours | `PAYOUT_LISTED_BEFORE` | [ct-heuristics/listed_swap.rs](../crates/ct-heuristics/src/listed_swap.rs) | [§4.11](#411-a-payment-into-sideshift-in-the-services-own-list-of-swaps-a-note-never-a-step) |
| SideShift's list: swap ordered after the payment, at most | 15 minutes | `PAYOUT_LISTED_AFTER` | [ct-heuristics/listed_swap.rs](../crates/ct-heuristics/src/listed_swap.rs) | [§4.11](#411-a-payment-into-sideshift-in-the-services-own-list-of-swaps-a-note-never-a-step) |
| SideShift's list: held without a hole after the payment, for | 60 minutes | `PAYOUT_LISTED_DONE` | [ct-heuristics/listed_swap.rs](../crates/ct-heuristics/src/listed_swap.rs) | [§4.11](#411-a-payment-into-sideshift-in-the-services-own-list-of-swaps-a-note-never-a-step) |
| SideShift's list: payment out looked for, within | 2 hours | `PAYOUT_LISTED_PAID_WITHIN` | [ct-heuristics/listed_swap.rs](../crates/ct-heuristics/src/listed_swap.rs) | [§4.11](#411-a-payment-into-sideshift-in-the-services-own-list-of-swaps-a-note-never-a-step) |
| SideShift's list: payment out before the payment in, at most | 60 seconds | `PAYOUT_LISTED_CLOCKS` | [ct-heuristics/listed_swap.rs](../crates/ct-heuristics/src/listed_swap.rs) | [§4.11](#411-a-payment-into-sideshift-in-the-services-own-list-of-swaps-a-note-never-a-step) |
| SideShift's list: a Tron amount above the payment, at most | 2 base units | `PAYOUT_LISTED_TRON_OVER` | [ct-heuristics/listed_swap.rs](../crates/ct-heuristics/src/listed_swap.rs) | [§4.11](#411-a-payment-into-sideshift-in-the-services-own-list-of-swaps-a-note-never-a-step) |
| Bridgers: payment out before the payment's block, at most | 1 hour | `BRIDGERS_BEFORE` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers: payment out after it, at most | 3 hours | `BRIDGERS_AFTER` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers: payment out worth less than the bitcoin, at most | 10% | `BRIDGERS_LESS_PER_MILLE` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers: payment out worth more than the bitcoin, at most | 2.5% | `BRIDGERS_MORE_PER_MILLE` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers, backward: payment in before the payout's block, at most | 6 hours | `BRIDGERS_BACK_BEFORE` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers, backward: payment in after it, at most | 10 minutes | `BRIDGERS_BACK_AFTER` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers, backward: the stated amount, to one part in | 10,000 | `BRIDGERS_BACK_PART` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| **Are these wallets connected?** | | | | |
| Emptied together: into one address within, at most | 60 minutes | `CONNECT_WINDOW_SECS` | [ct-heuristics/btc/connect.rs](../crates/ct-heuristics/src/btc/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| Emptied together: the share of all payments into that address, at least | 50% | `CONNECT_WAVE_MIN_SHARE_PCT` | [ct-heuristics/btc/connect.rs](../crates/ct-heuristics/src/btc/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| Emptied together: possibly a service's, from this many wallets in one go | 20 | `CONNECT_MANY_EMPTIED` | [ct-heuristics/btc/connect.rs](../crates/ct-heuristics/src/btc/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| First ether: the giver's transactions or token transfers, at most | 1,000 | `CONNECT_GIVER_MAX_TXS` | [ct-heuristics/account/connect.rs](../crates/ct-heuristics/src/account/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| First ether: the giver's transfers a day on its active days, at most | 8 | `CONNECT_GIVER_MAX_PER_DAY` | [ct-heuristics/account/connect.rs](../crates/ct-heuristics/src/account/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| Quiet address in between: transactions ever, at most | 200 | `CONNECT_QUIET_MAX_TXS` | [ct-heuristics/btc/connect.rs](../crates/ct-heuristics/src/btc/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| Purchase: a coin handed on at its own value, at most | 10,000 sats | `CONNECT_CARRIED_MAX_SATS` | [ct-heuristics/btc/connect.rs](../crates/ct-heuristics/src/btc/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| Purchase: a larger coin counts too with this many outputs, at least | 3 | `CONNECT_SALE_MIN_OUTPUTS` | [ct-heuristics/btc/connect.rs](../crates/ct-heuristics/src/btc/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| Purchase: that sign counts from block | 767,430 | `CONNECT_CARRIED_FROM_HEIGHT` | [ct-heuristics/btc/connect.rs](../crates/ct-heuristics/src/btc/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| CoinJoin of two: looked for among input addresses, at most | 12 | `CONNECT_ROUND_MAX_ADDRESSES` | [ct-heuristics/btc/connect.rs](../crates/ct-heuristics/src/btc/connect.rs) | [§3.5](#35-are-these-wallets-connected) |
| Looking further out: addresses in one step, at most | 50 | `CONNECT_OUT_MAX_MEMBERS` | [ct-heuristics/btc/connect/web.rs](../crates/ct-heuristics/src/btc/connect/web.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: of the inputs' type | +6 | `CARD_SAME_TYPE` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: the amount ends in exactly three zeros | -34 | `CARD_THREE_ZEROS` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: in four zeros or more | -46 | `CARD_FOUR_ZEROS` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: smaller than every one of several inputs | +33 | `CARD_BELOW_SMALLEST` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: the last output | +8 | `CARD_LAST` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: its address never used before | +18 | `CARD_NEW` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: spent with another version | -33 | `CARD_OTHER_VERSION` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: with another lock-time habit | -36 | `CARD_OTHER_LOCK_TIME` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: with another sequence habit | -21 | `CARD_OTHER_SEQUENCE` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change, points: with another signature habit | -28 | `CARD_OTHER_SIGNATURES` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change: the lead needed, in points | 46 | `CARD_MIN_LEAD` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.5](#35-are-these-wallets-connected) |
| Change: in a trace, the lead that keeps a guess of the signals, in points | 25 | `CARD_LEAN` | [ct-heuristics/btc/change_card.rs](../crates/ct-heuristics/src/btc/change_card.rs) | [§3.2](#32-change-detection) |
| Change: an address with this many transactions counts as used, at least | 25 | `CHANGE_PAGE` | [ct-trace/btc/change.rs](../crates/ct-trace/src/btc/change.rs) | [§3.2](#32-change-detection) |
| Change: the largest group a change link makes | 200 | `CONNECT_CHANGE_MAX_GROUP` | [ct-heuristics/btc/connect/web.rs](../crates/ct-heuristics/src/btc/connect/web.rs) | [§3.5](#35-are-these-wallets-connected) |
| Several steps in a row: chance together, at least | 0.95 | `CONNECT_WAY_MAX_COST` | [ct-heuristics/btc/connect/web.rs](../crates/ct-heuristics/src/btc/connect/web.rs) | [§3.5](#35-are-these-wallets-connected) |
| **Look-alike addresses** | | | | |
| Characters shared at the end, at least | 4 | `LOOKALIKE_MIN_END` | [ct-heuristics/lookalike.rs](../crates/ct-heuristics/src/lookalike.rs) | [§4.6](#46-look-alike-addresses-address-poisoning) |
| Characters shared in all, Ethereum and rollups, at least | 7 | `LOOKALIKE_MIN_SHARED_EVM` | [ct-heuristics/lookalike.rs](../crates/ct-heuristics/src/lookalike.rs) | [§4.6](#46-look-alike-addresses-address-poisoning) |
| Characters shared in all, Tron, at least | 4 | `LOOKALIKE_MIN_SHARED_TRON` | [ct-heuristics/lookalike.rs](../crates/ct-heuristics/src/lookalike.rs) | [§4.6](#46-look-alike-addresses-address-poisoning) |
| Pages of the payer's activity read at a trace's start, at most | 2 | `SEED_LOOKALIKE_PAGES` | [ct-trace/rules.rs](../crates/ct-trace/src/rules.rs) | [§4.6](#46-look-alike-addresses-address-poisoning) |
<!-- /thresholds -->

## 1. What a trace produces

A trace starts from a **seed** (an address, a transaction, or a specific output/transfer)
and a **direction**:

- **Forward:** where did these funds go?
- **Backward:** where did these funds come from?

It produces:

1. **Leads:** endpoints the funds reached, each with entity, category, amount, share of
   the traced funds, time, the path taken, and a confidence.
2. **Funds at rest:** amounts still sitting in unidentified wallets (possible freeze or
   watch targets).
3. **Dead ends with reasons:** e.g. "entered Monero via swap service", "hop limit reached",
   "below value threshold". On Bitcoin, an amount below the threshold that reaches an address
   already known as an endpoint in the same trace (a label, or an address check already made)
   still counts toward that endpoint, e.g. a small test payment before the main deposit. No
   extra lookups are made for small amounts. On Ethereum and Tron every branch below the
   threshold is a small branch (§4.5).
4. **The graph:** every hop, for visual review.
5. **A record of what it was made with** (`data`): the app version, the data source, whether
   the local cache was used, the chain tip when the trace finished (nothing it read is in a
   later block; cached spend status can be up to the cache's lifetime older) and the label
   data: the SHA3-256 of every label pack file and one digest over all of them. Saved traces
   (ADR-0013) and every export carry it, so a trace says exactly which chain data and label
   data it reflects.

**How far what it read is complete (ADR-0088).** The tip read as the trace finishes is later
than what it read, often by minutes: it is never the height a history is complete to.
- An account history read to its end is complete up to the height its source had listed when
  the trace read it: each history page says so (`complete_to`), from a height its reader read
  before the request, less about a minute of blocks for an index that trails the chain (Alchemy:
  the block its query ended at; TronGrid: the solidified block, its lists holding solidified
  blocks only), and a cache that serves the page later keeps it; or up to the last movement
  the history holds, if that is later. A movement a second source lists after that height
  arrived after the trace read the address: "Verify facts" says so in a note, never as a wrong
  fact. One at or below it that the history lacks is wrong (when a source confirms it in its
  transaction). A recording made before pages said how far they were read is complete only up
  to the last movement each history holds; a movement after it and before the tip it recorded
  cannot be placed before or after the read: not verified, never wrong, never passed.
- A Bitcoin trace keeps the tip read before its first request (`start_height`): every answer
  it read was given after it, except answers the app reused (up to 10 minutes old, so a spend
  or confirmation within 3 blocks before it is not verified). A spend or confirmation in a block
  after it may have happened after the trace read the output: a note, never a wrong fact.
  Recordings made before it was kept are judged against the tip they recorded as before.

**Several starts (ADR-0095).** A trace can start from several payments at once: the outputs
several Bitcoin transactions paid (forward), or what several transactions paid on an account
chain, to one address or to several, in one asset (forward or backward). It is one trace with
one accounting: the traced amount is the sum of the starts, funds of different starts that meet
are traced funds together (so a wallet that received two starts and sent all of it on is not
"mixed"), and every lead, fee and small branch is counted once. Where one start's funds reach a
payment that is itself another start (the wallet paid them on in it), that part is already
counted at the other start: it ends there in a lead of its own ("Not followed twice: this is a
start of the trace, followed from there") and is followed once. The sum of those leads is what
the starts count twice; the app says it beside the answer. Exact rules: "Exact rules for a
Bitcoin trace" (the start) and §4.5 rule 1a.

**As of a block.** A trace can be run as the chain stood at a block (`as_of_height`; a saved
trace re-run at its recorded tip): Bitcoin spends in later blocks, or not yet confirmed, are
treated as not made (the coin is "at rest as of block N", a fact as of that block); account
histories leave out every later movement. The seed must be confirmed at or below the block
(an account seed must be confirmed also without an as-of block, §4.5 rule 1).
What is not historical is said wherever the block is shown: address activity counts (the
busy-wallet check), contract checks and labels are those current when the trace runs.

## 2. Endpoints (where tracing stops)

| Category | How it's recognised |
|---|---|
| Exchange / custodial service | Label match; or behaviour (deposit sweeps, huge consolidation txs, very high counterparty count) |
| Token issuer | Label match (e.g. the owner of the USDT contract, read from the ledger): redeemed tokens end there, so the issuer can be asked for records |
| Mixer / tumbler | Label match (e.g. Tornado Cash pools); CoinJoin transaction patterns |
| Bridge | Known bridge contracts / deposit addresses; the deposit the bridge recorded is read, and its arrival on Arbitrum One, OP Mainnet or Base (USDC through Circle's CCTP: on Ethereum too), from where a new trace continues; withdrawals from those rollups are followed to their finalization on Ethereum (§4.4) |
| DeFi protocol / DEX | Known contracts; for swaps, value continues in the output asset |
| Sanctioned | OFAC SDN list match |
| Darknet market, gambling, payment processor, wallet service | Label match |
| Swap service (instant exchanger) | Label match; behaviour |
| Funds at rest | Unspent / unmoved balance |

Wallets of **perpetrators** (labels of category ransomware, hack, scam, terrorist financing),
of individuals, and addresses **named in a forfeiture case** (a court record names the address
as the property; the label states no crime and no holder) are **not** endpoints: the funds are
followed through them and the label is listed as passed through. (A ransomware label on the first hop would otherwise end the
trace before the funds reach an exchange or a seizure.)

An endpoint found by **label** has the label's confidence. An endpoint found by
**behaviour** is reported as e.g. "likely exchange (unidentified)" with medium/low
confidence and the evidence.

### How tracing proceeds (implemented for Bitcoin)

A trace takes the largest amount first, within limits on steps, transactions and branch size. The address it starts
from is never an endpoint. One exception, forward: its own sweep, or any payment of one party, together with three or more addresses one service's
labels name ends there, as "Likely" that service (ADR-0105, ADR-0162). The order of work, the limits and their defaults, and how parts that meet are joined are in
[tracing/EXACT_RULES_BITCOIN.md](tracing/EXACT_RULES_BITCOIN.md#how-tracing-proceeds-implemented-for-bitcoin).

### Labels during a trace

- A labelled address **stops** the trace if its category is an endpoint (see §2: not
  individuals, perpetrators or addresses named in a forfeiture case) and its confidence is at least the stop level (Medium by
  default).
  Weaker labels are listed as "labelled addresses passed through" and tracing continues.
- A label can carry the time its source listed the address (ADR-0044). The trace does not yet
  compare a transfer's time with it: an address its source lists no more keeps its label at
  Medium confidence, with the dates in the label's note, so it still stops a trace at the
  default stop level and the lead says for which time the listing held.
- An address on a sanctions list as an **individual** (OFAC "Individual" entries) is a
  person's wallet: it is followed through like a perpetrator's and shown as sanctions
  exposure. Sanctioned **entities** (exchanges, mixers, markets) stop the trace.
- A listed person's address that a label of at least Medium confidence calls a **deposit address at a service** goes by
  the service's label, so it stops the trace: the money paid in is the service's to move, and what is paid out of it
  goes to other customers. The label data decides this before the engine asks (`LabelIndex::lookup`), and the person's
  entry is said first: before the answer, in every report and in the words to copy. With a Low label the address is followed as before (ADR-0165).
- An address labelled as a perpetrator, an individual or named in a forfeiture case is
  **followed through** whatever its activity: the busy-wallet check is not applied to it (the 2020 Twitter-hack scam address
  collected hundreds of victim payments and later dust, so it looks "busy").
- A consolidation or payout whose **input addresses are at least half such addresses** (every kind
  that is followed through: a perpetrator's, an individual's, sanctioned or not, or one named in a
  forfeiture case; at the stop level or above) is that
  wallet's own transaction, not a service's: it is followed, and the edge says which label
  decided it (the most certain one; of equally certain ones the last in input order). Fewer are customers' deposits at a service (§3.3a, "Listed holders").
- A service detected by **transaction shape** (deposit consolidation, batch payout) is
  **named** from labels on addresses of the same wallet: any labelled input of the
  transaction (common-input ownership; the most certain one, a sanctions list's only where no
  other is there: it can be a customer's deposit address; of equally certain ones the last in input
  order), or, forward only, for consolidations without one,
  the addresses that received the swept funds: every output that can be spent, but for those to
  an input address, is at an address with a label the trace stops at, and all name one service
  (the least certain of them, capped at Medium). One named payee among several names nobody. A label without a
  name (an exchange, no more known) counts as a name of its own, one for all such labels, here and in §3.3b; a
  lead it names says the category alone. The lead's confidence is the lower of the shape's and
  the label's, and its evidence includes the label's source link.
- **A deposit the service spent in somebody else's payout** (ADR-0125). Some services never gather
  their customers' Bitcoin first: a payout spends the deposit coins of other customers as they lie,
  and returns the change to one address the service keeps for it. Such a payout is an ordinary
  small transaction, so no shape gives it away, and following a deposit into it follows a
  stranger's money. Where an output pays an address whose label says it is that service's **change
  address** (`change address` as a part of the label's note; a label the trace stops at), the
  transaction is the service's: forward the trace ends at the deposit address, "Likely ‹service›:
  deposit spent in one of its own payouts" (or "gathered into its own wallet" where it pays
  nobody else), also when that address is where the trace started; backward it ends at the
  payout, "Likely ‹service›: paid out by it". The basis is `label.change_address`, at the label's
  level where a coin of the change address was spent in the transaction too, and at most Medium
  otherwise, because anybody can pay an address. It is asked before §3.3b, which needs an input
  address that is paid back. It does not apply to a CoinJoin; to a coin that
  is itself at the change address (a trace somebody started there); where such labels name two
  services in one transaction; or, unless a coin of the change address was spent too, where at
  least half of the input addresses carry a perpetrator's or a sanctioned individual's label.
  For some labelled addresses no source says it but the **ledger was counted** (ADR-0149, the pack
  `list-013`, whose rows name nobody): what a company's payments leave over goes there again
  and again. There the rule asks more of the transaction: exactly two outputs, coins of two addresses
  or more, that address getting less than each coin spent, no sign of several parties
  (`joint_but_for_price`), and no coin spent at an address whose label, one the trace stops at, has
  another name. Medium at most, whatever the label's own level.
- An address spent together with a labelled address in a payment that is **not** a service's by shape is
  in that service's wallet (forward, ADR-0140): the trace ends there, Medium at most, also where the payment
  pays nothing back to an address it spends from. When, exactly, is in [§3.3b](#33b-the-wallet-that-spent-the-coin).
- A CoinJoin is named when a labelled mixer address (e.g. a coordinator fee address)
  appears in it.
- When several labels exist for an address, the strongest wins; at equal confidence a
  sanctions label is shown first, then the user's own labels.

### Exact rules for a Bitcoin trace

These rules are precise enough to recompute a Bitcoin report from the data the trace read: the start, the order of
work, every kind of end, and the two passes at the end. They are in
[tracing/EXACT_RULES_BITCOIN.md](tracing/EXACT_RULES_BITCOIN.md#exact-rules-for-a-bitcoin-trace).

## 3. Bitcoin (UTXO) heuristics

Each heuristic returns a score in `[0,1]` and evidence text. Scores combine into a
confidence level: Certain / High / Medium / Low.

### 3.1 Common-input ownership (clustering)
Inputs spent together in one transaction are usually controlled by one wallet.
**Disabled** for transactions that look like CoinJoins (3.3), because applying it there
merges unrelated people (the "supercluster" failure).
Reference: Meiklejohn et al., *A Fistful of Bitcoins*, IMC 2013.

### 3.2 Change detection
For a payment with two or more outputs, which output returns to the sender? Each signal
votes for one output; votes for the same output combine (noisy-OR), votes for different
outputs cancel (`best × (1 − runner-up)`), so conflicts end up Low.

| Signal | Weight | Rule |
|---|---|---|
| Address reuse | 0.95 | Exactly one output pays an address that is also an input's address |
| Script type | 0.70 | Every input's script type is known and the same, and exactly one output has it |
| Round payment | 0.65 | Exactly one output is not round (at most 2 trailing zeros in sats; 0 sats counts as not round), every other is round (more than 0 sats and at least 4 trailing zeros) |
| Optimal change | 0.55 | At least 2 inputs, and exactly one output is smaller than the smallest input |

Change is guessed only for a transaction that is not newly mined and that meets none of the
rules of the four CoinJoin kinds of §3.3. Those rules are tested on the transaction itself,
whatever kind §3.3 then gives it: a Whirlpool Tx0 can have change, but a Tx0 that also meets
a CoinJoin kind's rule gets no guess (its outputs are then all "payment" edges). The guess
looks at the outputs that are not OP_RETURN, and only when there are at least two of those.
An OP_RETURN output holds no value: it is never change, a recipient, or a part of a split.

Score → confidence: ≥ 0.85 High, ≥ 0.6 Medium, else Low (not followed as "same owner").
With these weights that comes to an exact rule. When the signals that fire point at two or
more different outputs, the guess is always Low. When they all point at one output, it is
High if address reuse is among them, or script type with round payment or with optimal
change; Medium for script type alone, round payment alone, or round payment with optimal
change; Low for optimal change alone. Only a guess of Medium or more is used: it names the
"change" edge (§2, flows) and can make a peel step (§3.4); a Low guess changes nothing.

**The score card beside these signals (ADR-0123).** A trace of the app (`TraceConfig::change_card`; off in recordings made before
it) also asks the card of [§3.5](#35-are-these-wallets-connected), "The change link", with its points and its lead of 46. It is asked only of a
confirmed payment with exactly two outputs in all (an OP_RETURN counts as one), to two different addresses, neither an input's, with every
input's address known, that no several parties built (§3.5) and that is not newly mined; any other transaction keeps the guess above.
- *What spent an output* is read as the trace reads any spend: in a trace as of a block, a later spend had not happened. An
  unconfirmed spend counts as none.
- *Its address is new* when it was paid exactly once in its whole history (that payment is this one). With 25 or more transactions
  it is not new. Otherwise its first history page decides: not new where another transaction there is in an earlier block, or in the
  same block and does not spend an output of this payment (told by what spent the two). Where the counts cannot be read, the page alone
  can still tell, a full one that there are 25 or more. One transaction that spent both outputs gives both the same points.
- A fact is read only while the guess still depends on it; the order changes nothing. Where something
  cannot be read, the card is still used if the facts that can be read settle that, whatever the others are; if they do not, it is silent and leans
  to nothing. None of it uses the transaction or address budget, and a spend the card read does not count as known to the trace (§2, "Limits limit requests too").

| The card | The guess used |
|---|---|
| names the output the signals name | that output, at the signals' level, at least Medium |
| names the other output, or the signals name none | the card's output, Medium |
| is silent, but leads by 25 or more for the output the signals name, at a new address | that output, Medium (a Low guess stays Low) |
| is silent otherwise | the signals' output, Low (not used) |

A trace follows every output of an ordinary transaction whatever the guess, so the card moves only which edge is named "change" and
which steps are peel steps (§3.4): a peel chain whose change is no longer sure uses hops again and can end sooner.

**A round share instead of change** (ADR-0144; `btc/split.rs`). Change is what is left of a payment, so
its share of the coins spent is any number. Where a label says one of the coins' addresses is a
crime's (ransomware, theft, scam, darknet market, terrorist financing), the payment has exactly two
outputs, neither is a round amount and one of them is a multiple of 5% of the coins spent to within a
millionth of them, the step that the change rule names "likely change" says both readings: the sender's
change, or shares paid to two parties. The first payment of the Colonial Pipeline ransom divided 74.99998307
BTC 85% to 15%. Nothing else moves: the output is followed, and the amounts and ends are the same. Of 481
stored payments with two outputs in the test sets, none fits the rule by chance. The reading is a note on a
rule's own guess, never a finding that two people were paid.

Fresh-address and fiat-round signals were considered and not adopted (ADR-0038: fresh address
measured on stored transactions with known change added no reliable guess; fiat-round is noise
at daily price resolution). Weights are initial values to be calibrated. How the guesses the
engine uses came out against payments the WBTC contract states is under "Measured error rates"
(ADR-0096): every wrong one rested on the script-type signal, alone or with optimal change.

Reference: Kappos et al., *How to Peel a Million*, USENIX Security 2022.

### 3.3 CoinJoin detection
| Kind | Rule | Confidence |
|---|---|---|
| Whirlpool-style | 5–8 inputs, same number of outputs, all outputs equal; inputs from 2+ addresses, every output to its own address | High |
| WabiSabi (Wasabi 2.x) | ≥ 50 inputs and outputs, ≥ 50% of outputs are standard denominations (2ⁿ, 3ⁿ, 2·3ⁿ, 10ⁿ, 2·10ⁿ, 5·10ⁿ sats ≥ 5,000); inputs from 25+ addresses; at least 90% of all outputs to distinct addresses | High |
| Chip split (ChipMixer-style) | ≥ 5 outputs of one value 2ᵏ × 0.001 BTC (0.001 to 8.192 BTC), nothing else but at most one small remainder (under a tenth of that value), inputs from 2+ addresses | Medium |
| Generic (JoinMarket, Wasabi 1.x etc.) | ≥ 3 equal outputs, at least as many inputs but at most 6 per equal output, inputs from 2+ addresses, ≤ one change per mixed output plus one coordinator fee (outputs at any repeated value count as mixed: Wasabi 1.x pays several levels v, ~2v, ~4v…) | Medium (High with ≥ 5 equal) |

**Exact rules.** Only a transaction that is not newly mined, with at least 2 inputs and at
least 2 outputs that are not OP_RETURN, can be a CoinJoin; "outputs" below are those. The
equal value *e* is the value most outputs have (of equally common values, the larger); its
count is how many outputs have it. Counting distinct input addresses here, an input without an
address counts as one of its own; counting distinct output places, an output without an
address is a place of its own. "At least 90% distinct" means distinct places × 10 ≥ outputs ×
9. The kinds are tried in the order below, and the first that matches decides:
1. Whirlpool-style: 5 to 8 inputs; as many outputs as inputs, all of value *e*; inputs from at
   least 2 distinct addresses; every output to a distinct place.
2. WabiSabi: at least 50 inputs and 50 outputs; at least half of the outputs at a standard
   denomination (a value of at least 5,000 sats that is 2ⁿ, 3ⁿ, 2·3ⁿ, 10ⁿ, 2·10ⁿ or 5·10ⁿ);
   inputs from at least 25 distinct addresses; at least 90% of all outputs to distinct places.
3. Chip split: at least 5 outputs of value *e*; *e* is 2ᵏ × 100,000 sats for k from 0 to 13;
   at most one other output, and every other output is under *e* ÷ 10 (rounded down); inputs
   from at least 2 distinct addresses; at least 90% of the outputs of *e* to distinct places.
4. Generic: at least 3 outputs of *e*, and *e* more than 0; at least as many inputs as outputs
   of *e*, and at most 6 inputs per output of *e*; inputs from at least 2 distinct addresses;
   the outputs at a repeated value (every value at least two outputs have, *e* included) count
   as mixed, and there are at most twice as many outputs as mixed ones, plus one; the outputs
   of *e* go to at least 3 distinct places, at least 90% distinct. High with at least 5
   outputs of *e*, else Medium. The one more output allows a coordinator's fee when every
   participant also takes change: a Wasabi 1.x round pays its coordinator in one output (the
   committed fixture `coinjoin_wasabi1_161out`, 253d7fce…, pays 1,769,757 sats to its fee
   address beside its 113 mixed outputs). Neither committed fixture reaches the bound: the
   Wasabi 1.x round has 161 outputs of the 227 allowed (113 mixed), the JoinMarket round 21
   of the 23 allowed (11 mixed, all of *e*); JoinMarket has no coordinator's fee.

**The kind of a transaction** is decided once, in this order: newly mined; Whirlpool Tx0 (at
either level); CoinJoin (the kinds above); consolidation or service spend (§3.3a); batch
payout (§3.3a); otherwise ordinary. A CoinJoin of any kind and level stops the branch
(whatever the stop level): forward its lead is "Likely mixed in ‹kind›", backward "Likely
came out of ‹kind›" (§2, exact rules), both an inference at the kind's level. Everything
in a trace goes by this kind, with one exception: change detection (§3.2, and through it
the change edge and the peel step of §3.4) tests the CoinJoin kinds' rules on the transaction
itself, so a Tx0 that also meets one gets no change guess.

**Lightning channels.** A transaction whose single input spends a 2-of-2 multisig (from its
witness script) and that is a commitment transaction (BOLT 3 locktime and sequence markers)
or pays at most two outputs is a likely channel close. While a channel is open, payments move
off-chain, so the balances its close pays are not the coins that went in: from the close on,
amounts are allocations (Medium) and the edge says why. Other 2-of-2 wallets exist, so this
is a likelihood, not a fact; funding outputs are only recognised when they are spent.
Exactly: the input's witness script, as the data source prints it, is seven items separated
by runs of whitespace (one or more whitespace characters in a row, as Unicode counts them:
spaces, tabs, line breaks and the like, make one separator; whitespace at the start or the end
is ignored, so no item is ever empty),
`OP_PUSHNUM_2 OP_PUSHBYTES_33 ‹key› OP_PUSHBYTES_33 ‹key› OP_PUSHNUM_2 OP_CHECKMULTISIG`:
the first, second, fourth, sixth and seventh items are exactly those words, and the two ‹key›
items (the third and the fifth) are not examined at all, whatever their length or characters.
The data source prints the 33 bytes an `OP_PUSHBYTES_33` pushes as 66 hex characters, so in
real data each ‹key› is a 33-byte key; the rule does not check that again, and an item of
another length in its place does not stop the match. It is a force close when the
transaction's locktime has 0x20 as its top byte and the input's sequence 0x80 as its top
byte, else a mutual close when it has at most two outputs that are not OP_RETURN. A channel
close followed as an ordinary transaction mixes, in both directions (§6).

**Mining pool payouts.** Traced back, a batch payout whose sampled inputs (up to five, the
largest) are all newly mined coins (coinbase outputs) is a mining pool paying its miners:
the lead is "Likely mining pool payout: newly mined coins" with the blocks as evidence, not
an unnamed service; where a label on an input would name a plain payout (§2), its title says that label in
brackets after "payout". It is High only if the sampled inputs hold at least 50% of the input
value (`MINED_HIGH_COVERAGE_PCT`); otherwise Medium, and the evidence gives the share
checked. Exactly: only a batch payout that is a service stop backward (§3.3a) is looked at.
The sampled transactions are those that created its largest inputs: inputs by value, largest
first (equal values in input order), up to five distinct transactions (the same sample as
§3.3a's). They are read in that order. If one is not newly mined, or one cannot be read
(past the samples' allowance or a data error, §2), it is not a mining payout, and the rest are
not read. Otherwise it is one when there are at least two sampled transactions, or as many as
the payout has inputs (counted one by one). A sample that cannot be read here stops nothing
and is not counted (not in `start_input_checks_failed` either). The share checked is the
value of all the payout's inputs created by the sampled transactions, as a whole percentage
of its input value, rounded down. If it is not a mining payout, the lead is the plain service
payout; nothing else changes. Forward, a payout is a service as usual.

**Change in a CoinJoin.** In rounds with a single equal amount *e* (JoinMarket style), a
participant's change is identified by arithmetic: for an input of value *v*, exactly one
output of value *v − e* give or take the fees (at most 1% of *e*, or 10,000 sats) that no
other input also matches. Forward, that part of the traced coin is followed as change and only
the rest is the mixer lead; backward, a traced change output is traced back through its own
input, whose address is checked like any other input's (an exchange paying into the round
is an endpoint). Amounts after that are inferences (Medium), since identifying the change is. Rounds
with several mixing levels (Wasabi 1.x) are not matched.
Exactly:
- Only rounds of the generic kind in which exactly one value is repeated (every other output
  value is unique) are matched. The candidates are the outputs whose value no other output
  has. The tolerance is the larger of *e* ÷ 100 (rounded down) and 10,000 sats.
- For each input of value *v* greater than *e*, the candidates within the tolerance of *v − e*
  (either side) and smaller than *v* are its matches (a participant who also takes an output
  of *e* gets back less than *v* as change, so an output at least as large as the input is not
  its change). An input with exactly one match is paired with it, unless another input also
  has that output among its matches (whether or not it was that input's only one).
- Forward, the change's part is the traced coin's amount so far × the change's value ÷ the
  input's value, rounded down, kept per input as in §5 (a later part of the coin passes on
  only what it raises that by). The matched change never counts for more than the coin it
  pairs with: the part is at most the part of the coin that arrived. The rest of the coin,
  rounding included, is the mixer lead, and nothing goes to fees. The edge to the change is
  High (the match is arithmetic and unique); the change and everything after it are mixed in
  the CoinJoin (allocations, §6), since identifying it is an inference.
- Backward, a traced change output passes its whole traced amount back to its participant's
  input (no split, nothing to fees), drawn as a "source" edge from that input, mixed in the
  CoinJoin; the input's address is checked as any input's (§2, exact rules); the CoinJoin's
  lead is the rest.

A **Whirlpool Tx0** (one wallet preparing coins: ≥ 2 equal "premix" outputs above a pool
amount — 0.001, 0.01, 0.05 or 0.5 BTC — by at most 5% for fees, never exactly the pool
amount, an OP_RETURN, and at most 3 other outputs for the coordinator fee and change) is not
a CoinJoin and not a batch payout. It is High only when an output equals the coordinator's
fee for the pool (5% of the pool, or half that with a discount code) and it was confirmed
before 24 April 2024, when the Samourai coordinator was shut down; otherwise Medium.
Forward, a High Tx0's premix outputs become one mixer lead "Likely entering Whirlpool"; its
change and fee outputs are followed as usual. A Medium one is followed like any
transaction: if its outputs do enter Whirlpool, the mix is recognised one hop later.
Backward it is an ordinary transaction (one owner).
Exactly: not newly mined, at least one input, exactly one OP_RETURN output. Among the other
outputs the premix value is the value most have (of equally common values, the larger): at
least 2 outputs have it, and at most 3 outputs have another value. The pool is the first of
100,000, 1,000,000, 5,000,000 and 50,000,000 sats that the premix value exceeds by at most 5%
of the pool (premix > pool and premix ≤ pool + pool × 5 ÷ 100). Every premix output goes to
an address of its own (an output without an address rules it out). High when some output is
worth exactly pool ÷ 20 or pool ÷ 40 and the Tx0 is confirmed in a block whose time is
before 1,713,916,800 (24 April 2024, 00:00 UTC); otherwise Medium. Forward through a High
Tx0, the premix outputs' parts (§5) are added into one lead at the Tx0 ("Likely entering
Whirlpool: ‹N› premix outputs (‹pool› BTC pool)", High, mixed as the Tx0 is, §6) with one
edge from each traced coin into the Tx0; its other outputs are followed as usual.

In every kind, the equal outputs must go to separate addresses (at least 90% distinct; all
of them in a Whirlpool-style round; for WabiSabi, 90% of all outputs):
equal outputs paid to one address are one owner splitting or consolidating funds (seen in
the WannaCry cash-out: 727 inputs into 6 × 500 BTC to one address). Exchange batch payouts
(few inputs, many outputs) and consolidations are explicitly not CoinJoins. Titles of
CoinJoin leads say "Likely mixed in …": the pattern is strong evidence, not proof. A CoinJoin is an endpoint of type *mixer* unless demixing (later phase) gives a
high-confidence link.

### 3.3a Service detection by behaviour
| Signal | Low (noted, trace continues) | Medium (stops) | High (stops) |
|---|---|---|---|
| Consolidation: ≤ 2 recipients (distinct output addresses), many distinct input addresses | ≥ 20 | ≥ 50 | — |
| Service spend: more recipients, but at least 5 distinct input addresses per recipient (a hot wallet sweeping deposits while paying out) | ≥ 20 | ≥ 50 | — |
| Batch payout: many distinct output addresses, fewer inputs | ≥ 20 | ≥ 50 | ≥ 100 |
| Busy address: transactions and spent outputs | — | ≥ 1,000 and ≥ 100 | ≥ 10,000 and ≥ 1,000 |

**Exact rules for the shapes.** Counted over the outputs that are not OP_RETURN: the
recipients are the distinct output addresses plus each output without an address; the distinct
input addresses leave out inputs without an address. A transaction with at least 20 distinct
input addresses is a consolidation when it has at most 2 recipients, or recipients × 5 ≤
distinct input addresses (a service spend; the same shape, described as "N addresses spent
together to M recipients" when M is more than 2); Medium from 50 distinct input addresses,
else Low. Otherwise it is a batch payout when it has at least 20 distinct output addresses
(outputs without an address not counted) and fewer inputs (counted one by one) than that;
High from 100, Medium from 50, else Low. A shape stops the branch as a service only when its
level is at least the stop level (Medium by default) and none of the one-owner rules below
holds, and not at the start (forward no shape is a service stop at the start; backward only a
consolidation or service spend at the start transaction is exempt, a batch payout there
stops: §2); a lower level only adds the shape to the edge's note. The busy-address rule needs
both counts: High with at least 10,000 transactions and 1,000 spent outputs, else Medium with
at least 1,000 and 100, and it stops only at or above the stop level.

**The one-owner rules** are tried for every consolidation or service spend at or above the
stop level, in this order: post-mix, dormancy, regathering. The first that holds decides that
it is followed, with its note on the edge; the rules after it are not tried, and their
samples are not read. They look at the same sample: the transactions that created its largest
inputs (inputs by value, largest first, equal values in input order; up to five distinct
transactions). Post-mix reads it only when the consolidation has at least 5 inputs, at least
80% of them (by count) at a standard denomination (§3.3); dormancy only when the
consolidation is confirmed; regathering only when it has exactly two outputs, one of them a
chosen amount. They are tried, and their samples read, at the start too (§2), where the
transaction is followed whatever they find: there only the edge's note depends on them (and,
if a sample cannot be read, the start count of §2), but the samples read there count against
the samples' allowance (§2) all the same, so they decide what later samples can still read.
A sample that cannot be read, or one past the samples' allowance, stops the branch away from
the start, even when a rule already holds; at the start it is followed and the report says
what could not be checked (§2, "Data errors are never silent").

The busy-address counts are the address's whole history to date (the free API gives no
counts as of a date); the evidence says so. An address that became busy only after the
traced transfer can therefore be over-reported: check the dates for older cases. Some sources
count only so far (Alchemy in bands: exact below 1,000, then "at least 1,000" or "at least
10,000"; TronGrid one page of rows); such a count is a lower bound and the evidence and address
view say "at least".

**Dormancy rule:** before a consolidation is treated as a service, its largest inputs (the
transactions that created them, up to five) are checked. If most had been unspent for more
than 90 days, it is an owner consolidating
old coins (for example a thief moving stolen funds years later), not a service sweeping
fresh deposits, and the trace continues through it. Measured on real transactions: exchange
and darknet-market sweeps had input ages of 0–40 days; the 2016 Bitfinex thief's 2022
consolidations about 2,009 days. The `bitfinex-2016-hack` golden case fails without this rule.
Exactly: all the samples are read (one that cannot be read is passed over here, but stops the
branch away from the start, as above); each that was read and is confirmed gives an age, the
consolidation's block time less its block time, in whole days rounded down (never below 0);
it is dormant when the age is more than 90 days (`DORMANT_AFTER_DAYS`). The rule holds when
more than half of those ages (at least one) are dormant.

**Post-mix rule:** a consolidation whose inputs are at least 80% standard CoinJoin amounts
*and* most (60%) of whose sampled inputs were created by CoinJoin transactions is one user merging
mixed coins (where the trail continues), not a service. Round amounts alone are not enough:
ordinary deposits are often round too. Exactly: at least 5 inputs, at least 80% of them by
count at a standard denomination; all the samples are read (one that cannot be read is passed
over here, but stops the branch away from the start); there must be at least two that could
be read, and at least 60% of those must be CoinJoins (of any kind) by §3.3's "kind of a
transaction": a Whirlpool Tx0 does not count, even one that also meets a CoinJoin kind's
rule, nor do newly mined coins.

**Regathering rule:** a consolidation that pays a chosen amount (one of exactly two outputs
is a multiple of 0.01 BTC, `CHOSEN_AMOUNT_UNIT`) plus change, and whose sampled inputs (the
transactions that created the largest, up to five) were mostly funded by one address (at
least 3, and 60%, of them: `REGATHER_MIN_FUNDED`), is one owner gathering coins it had
spread out, not a service: a sweep moves everything, less the fee, and deposits come from
many senders. It is followed, and the edge's note gives both readings (if it is a service
paying out, the chosen amount went to its customer). Measured on the 2018 Lazarus case
(golden `lazarus-2018-regather`): 79 addresses, each funded by one withdrawal from the same
wallet, paying exactly 3,800 BTC.
Exactly: exactly two outputs that are not OP_RETURN, and exactly one of them a positive
multiple of 1,000,000 sats. The sampled transactions are read in order; if one cannot be
read, the rule does not hold and the rest are not read (and the failed sample stops the
branch away from the start, as above). A sampled transaction's funders are its distinct input
addresses that are not input addresses of the consolidation itself. The address that funds
the most sampled transactions (only the note names it; of equal ones the first as text) must
fund at least 3 of them and at least 60% of all of them.

**Deposit forwarding (exchange deposit addresses; ADR-0045).** An exchange gives each
customer an address of their own to pay into and sweeps each payment there on, soon and
whole, together with other customers' deposits. A sweep of only a few deposits is too small
for the shape rules above, so the address itself is read. Where it applies: forward only, at
the address checked in forward step 3 (never at the start: an exempt coin is not checked),
when the busy-address rule did not stop there, the stop level is Medium or lower, the trace
is not run as of a block (the page is read today, so what the address did after that block
would decide), and the address's activity counts (the same read as the busy rule) show at
least 6 transactions (`DEPOSIT_MIN_TXS`). A labelled perpetrator's or sanctioned person's
address is followed through before this rule is reached (§2). It then reads one page of the
address's confirmed history, newest first (Esplora's `/address/‹A›/txs/chain`: 25
transactions), once per address per trace; the read counts against the address-check budget
(past it, the rule is not tried at that address for the rest of the trace, and the skip is
counted once); a failed read is a failed address check ("address history could not be read:
‹message›"). On that page, leaving out unconfirmed transactions and repeats of a transaction,
and, when the page holds 25 or more transactions (`DEPOSIT_PAGE_FULL`), those of its oldest
block (a full page can end inside a block, and sources order one block's transactions
differently):
- a *spend* is a transaction with an input from the address; a *receipt* is one that pays the
  address without spending from it;
- a receipt's *senders* are the set of its inputs' addresses (an input without an address
  counts as one "none" entry); a spend's *other inputs* are its distinct input addresses other
  than the address (inputs without one not counted); its *coins* are its inputs from the address;
- a *timed coin* is a coin of a spend whose creating transaction is a receipt on the page;
  its delay is the spend's block time less the receipt's.
The rule holds when all of these do: at least 3 receipts (`DEPOSIT_MIN_RECEIPTS`) with at least
3 distinct sets of senders (`DEPOSIT_MIN_SENDER_SETS`); no spend pays the address (change
back is an owner's wallet); at least one spend, and spends × 4 ≥ receipts × 3
(`DEPOSIT_SPENDS_PER_RECEIPTS`); no spend has more than 3 coins
(`DEPOSIT_MAX_COINS_PER_SPEND`); spends with at least 2 other inputs (`DEPOSIT_OTHER_INPUTS`)
× 100 ≥ 80 × spends (`DEPOSIT_CO_SPENT_PERCENT`); at least one timed coin, and timed coins with a
delay of at most 14 days (`DEPOSIT_SWEPT_WITHIN_DAYS`, 1,209,600 seconds) × 100 ≥ 80 × timed
coins (`DEPOSIT_SWEPT_PERCENT`). Then the coin ends at a "Likely service: deposit address" lead
(table in §2), Medium. Its evidence: "‹R› payments from ‹K› different sets of senders, each
swept on in a spend of its own (‹C› of ‹S› spends also spent 2 or more other addresses, never
with change back; ‹W› of ‹T› swept within 14 days), as an exchange sweeps customers' deposit
addresses"; "read from the address's newest ‹N› confirmed transactions to date (from
‹date of the oldest›), not only up to this transfer"; and "the other reading: one owner
forwarding each payment on its own within days, together with other addresses of theirs, as
a launderer can". With labels on, the service that sweeps the address is looked for in three places, and the
first that gives a label names the end (ADR-0159):
1. the addresses that every spend on the page paid: of those with a label the trace stops at (not a
   sanctioned person's), the most confident, then the first as text ("every spend on the page paid ‹address›,
   which a label names");
2. all addresses the spends paid: where every spend paid at least one with such a label, and all such labels
   name one service (letter case apart), the most confident, then the first as text;
3. the addresses spent with it: each spend is asked by §3.3b, "With a label, going forward", as if it spent
   the traced coin. At least half of the spends give a label there, all of one service (letter case apart), and in
   those spends together at least 3 different other addresses (`DEPOSIT_NAMED_BY_ADDRESSES`) have a label the
   trace stops at. Of the labels the spends gave, the most confident, then the first as text.

The title is then "Likely ‹label title›: deposit address", its category the label's, its confidence the lower of Medium
and the label's, with what named it and the label's evidence added. The answer is kept for the
trace, so a later coin at the address (also one under the minimum, as with a busy wallet) ends
there without reading again. The one-owner rules do not apply here: they judge a sweep's
inputs, this rule the address's own history. Tuned on the deposit addresses of forfeiture
complaint 1:20-cv-00606 (Measured error rates); checked on addresses it was not tuned on in
ADR-0045.

**Listed holders of deposits.** The labelled address of a perpetrator or an individual, or one named in a
forfeiture case,
makes a consolidation that wallet's own (followed, see §2) only when such addresses are at
least half of its input addresses. A few among many are that person's deposits at a
service: the trace stops there, and the lead says whose deposit it is ("deposit of … swept
together with …") with the label's source. A sanctioned person's address swept with 20 or
more others (Low by shape) is such a deposit too (Medium): OFAC lists persons' exchange
deposit addresses. Where such an address goes by the service's label (§2, ADR-0165), the label's note says so ("on a
sanctions list for the person paying in here") and the sweep is raised the same, however many of its inputs are such
addresses, also at the start where labels name the start's wallet. This raising is forward only: a backward trace reads such a consolidation
by its shape alone, at the shape's own level.

Small fan-outs are not treated as services because launderers also spread funds over a few
dozen mule addresses. Addresses that only receive (donation addresses, dust targets) are
not treated as services.

### 3.3b The wallet that spent the coin
A trace that reaches an address nobody names looks at how the coin there was spent. Addresses
spent together usually belong to one wallet (§3.1). So where the coin is spent together with a
wallet the trace would stop at, it was likely that wallet's before the payment was made: whoever
the payment goes to is that wallet's payee, and an exchange paid by it is the wrong place to ask
(ADR-0139). The trace ends there, at the address that held the coin: "Likely ‹service›: spent from
the same wallet" (`label.same_wallet`) or, where only its activity shows it, "Likely service: spent
from the same wallet as a busy address" (`service.same_wallet`). Backward the same holds for the
transaction the funds came out of.

**Exactly.** Forward and backward, all of these hold:
- the transaction is no CoinJoin and no Whirlpool Tx0, and its shape does not stop it (§3.3a);
- it is not at the start: no start address of the trace is among its inputs;
- its inputs have at least two distinct addresses;
- none of the signs of §3.5 shows that several parties built it, but for one that is not asked here:
  an input address that gets back more than it put in. (A transaction that is not confirmed counts as
  made after the first inscription.)

The addresses it *pays back to* are the input addresses that an output pays too, in output order, each
once. They are looked at in turn, each by its label where the trace stops at that label. One with a
perpetrator's label, or a sanctioned person's, is passed over; any other, also one a sanctions list
names as a company's, is looked at by its activity (the busy-address rule of §3.3a, not the
deposit-forwarding rule). The first that would stop the trace decides. An activity not read before in
the trace is an address check and counts as one; past the address-check budget it is counted as skipped
and the next address is looked at. One that cannot be read ends the branch as not followed, with the
reason. The level is the label's or the activity's, at most Medium; below the stop level nothing stops.
With labels, nothing stops where labels the trace stops at name two services among the inputs, or where
such labelled addresses (a perpetrator's, an individual's, one named in a forfeiture case) are at least half of the input addresses (their own wallet: followed).
A sanctions list's label counts for no service in this section: it can be the listed company's account at
another one.

**Why it must pay back, and why that is not enough.** Two parties can build a transaction together,
and then one input is not the other's. In an ordinary payment, an address that is spent from and paid
is the wallet's own change. In a sale it is not: the seller is often paid at the address the item was
at, and the buyer's change goes back to the buyer. All of 231 saved marketplace sales pay one of the
two back, and in 21 of them the seller's address is busy. So a transaction with a sign of several
parties stops nothing here.

**Measured** on stored transactions of labelled addresses, one address hidden and named by the one paid
back to, where no list names both: the same holder in all 286 cases, and in all 69 of them that remain
without the packs that rest on shared spends (copies of one list count as one). They are services' own
payments, not sales. The signs of several parties leave out 3 more, all right. The sign not asked would
have left out 155 of the 286: a wallet that gathers coins often gets more back at one address than that
address put in.

**With a label, going forward, no payment back is needed** (ADR-0140). Where neither the service shapes nor the
rule above end a coin, exempt or not (the exact rules, "Forward: one coin"), and its transaction is no CoinJoin and no Whirlpool
Tx0, one input address other than the coin's own with a label the trace stops at is enough: the coin's whole
amount ends at its address, "Likely ‹service›: spent from the same wallet" (`label.same_wallet`), named by the
most certain of those labels (of equally certain ones the last in input order), at most Medium. Not where one of these holds:
- a start address of the trace is among the inputs, unless at least three of the other input addresses have a label
  the trace stops at and every such label on those others names one service, as for the start's own sweep (ADR-0162),
  and the person has not asked to go on past that end (`past_start`, "Trace onward through this service" or "… this wallet").
  The start address's own label then neither names nor hinders: a listed person's deposit address is still the service's;
- an input address, the coin's own included, has a label at the stop level or above that is followed through (a perpetrator's,
  an individual's, sanctioned or not, one named in a forfeiture case), or a mixer's, a mining pool's or a sanctions list's: their labelled addresses can be other people's;
- the labels the trace stops at on the other addresses name two services;
- any sign of §3.5 shows that several parties built the transaction, here with the one left out above;
- five or more of its outputs, whatever they are, have one value;
- the level is below the stop level.

**What it cannot tell.** Whose account the coin was in, and whether the wallet is a service: a busy
address no label names can be a trader's. Two people can also build a transaction that shows none of the signs: a
PayJoin, whose receiver adds a coin, a trading pool that signs for everything, or a sale of a larger item
signed whole. If one of them is busy and is paid back, the other's coin is put into that wallet. Counted by
activity to date, as every busy address.

### 3.4 Peel chains
Repeated pattern: large input → one small output + one large change → repeat.
Followed automatically along the change side; each peel is a candidate lead.

A peel chain is one flow however long it is (the 2018 Lazarus chain in the golden cases runs
about 45 steps), so **steps along its change do not count toward `max-hops`** (a lead's
`hops` is still the real number of transactions) and are fetched **outside the transaction
budget**, up to `MAX_CHAIN_TXS` (250) per trace (a trace can set fewer, `max_chain_steps`;
the short traces use 12). The budget is left for the payments peeled
off, which are where the funds are cashed out. The report counts these fetches
(`chain_txs`). Only peel steps qualify (`is_peel_step`: at most two inputs, two outputs, the
change found with at least Medium confidence and at least five times the payment).
Exactly: at most two inputs; exactly two outputs that are not OP_RETURN; the change guess of
§3.2 at Medium or more names one of them; and the change's value is at least five times the
other's. Forward, the change output of a peel step is queued without a hop toward the limit
and flagged as on the chain; where it went is then fetched as a chain step while the
allowance lasts, and under the budget after that, but its hop is never counted (§2, exact
rules). Every other output of a peel step, and every output of other transactions, adds a
hop.

The same holds **backward**: going back through a peel step whose traced outputs are all its
change stays on the chain (no hop, outside the budget). This matters for a wallet that pays
from one address and sends its change back to it: traced back from its last payment, every
earlier payment is such a step, and counting them had used up all the hops without leaving
the wallet ("hop limit reached" at its own address). Going back from a payment peeled off is
a hop like any other: the payment's receiver is not the chain. Exactly: a branch goes back
along the chain when the transaction is a peel step and every traced output of the branch is
its change (a whole transaction traced back is not); then each input's branch is queued
without a hop and flagged as on the chain, and its transaction is fetched as a chain step
while the allowance lasts.

When parts that came different ways meet in one queue entry, the entry keeps the chain flag
of the part that made it (§2, exact rules): whether fetching that transaction is a chain step
is decided by the first part that reached it since it was last taken from the queue. This
decides only whether that one fetch counts against the chain allowance or needs the budget
(past the budget, whether it is made at all); the hops counted are the route's.

### 3.4a Possibly a service's payout chain (a note, never a stop)
A wallet that pays out by machine spends one coin, pays one receiver, keeps the change, and
spends that change in its next payment minutes later at the same fee rate. A swap service's
or an exchange's wallet paying its customers looks like this. So does one holder paying out
in parts by script: the 2018 Lazarus peel chain of the golden cases (§7) shows the shape many
times. The shape cannot tell the two apart, so it is **never a stop and never above Low**
(ADR-0098): the trace goes on as §3.4 says, no lead, amount or end changes, and the reading
is said beside the result as a possibility with both meanings. It is not among the measured
error rates: no source was found that states, for a set of such chains, whose they are.

What it is for: if the run is a service's, the ends after it are that service's payments to
other people, not the traced funds' ends, and the address paid just before the run is the
one whose holder's records say what happened to the money.

**Exact rule** (`ct_heuristics::btc::payout_chains`, over the transactions the trace read).
A *link* is a confirmed transaction with exactly one input and exactly two outputs that are
not OP_RETURN. A link *follows* another when its input spends an output of the other, its
block time is not earlier and at most 3,600 seconds later, and its fee rate is the other's
to within 2% (|fee₁ × vsize₂ − fee₂ × vsize₁| × 100 ≤ 2 × fee₁ × vsize₂, the earlier one
first). A *run* starts at a link that does not follow the transaction that created its input
and goes on while exactly one link follows its last transaction. It counts when it has at
least 4 transactions and the transaction that created its first input is among those read
and has another fee rate than the run's first link by the same test (a run whose paying
transaction was not read says nothing).

*Before the run.* Let P be that paying transaction. Among the transactions read, take the one
that created coins P spends, if it is exactly one transaction, G. When G spends coins of at
least 3 addresses, has the run's fee rate by the same test against the run's first link, G is at
most 3,600 seconds before P and P at most 3,600 seconds before the run, the hand that pays out
already had the coin at G. From G, go back while the one transaction read that created coins of
the current one has the run's rate too and is at most 3,600 seconds before it. The first that
fails either test is the payment in, instead of P, and the address it paid the one to ask about;
the leads "reached through the run" are then those whose route holds that payment directly
followed by the earliest transaction of the same hand. Where one of these steps finds no
transaction read, or more than one, the run stands as above, with P.

**When it is said** (`ct_service::payout_chain`): on a forward trace, for each such run, the
leads whose route holds the paying transaction directly followed by the run's first
transaction are "reached through the run"; the run is said when their amounts together are
at least 5% of the traced amount, the largest first, and a run all of whose leads are
already under a run said is left out. The note names the address paid, the run's length and
its longest gap.

**In the answer** (ADR-0099, display only): those leads are one group of their own, with the
note's share, whatever each ended at; every other group, exchanges first, counts only the leads
reached another way. The group's sentence says how much of it ended at exchanges.

### 3.4b A wallet that pays many people in batches
Some companies never gather their customers' deposits. They spend one deposit alone on a few customers, the
change of that on the next few, and so on. No single payment has the 50 receivers of a batch payout (§3.3a), so a
trace used to run on through the company and name whoever its customers paid. This rule adds such payments up
(ADR-0156). It says what the wallet does, never who it is: "Likely a wallet that pays many people in batches",
always Medium. One person dividing their own money can look the same.

**Exactly.** Forward only, with `batch_runs` on (the app and the command line; a trace recorded before the rule has it
off), where the stop level is Medium or Low. It is asked for the transaction that spends a coin which is not exempt, where nothing before
(CoinJoin, service, the wallet that spent the coin) ended the coin. "Spendable" outputs are those that are not OP_RETURN.

A *batch* is a confirmed transaction with at most 3 inputs whose spendable outputs have at least 5 different
addresses, and which is neither a CoinJoin (§3.3, a Tx0 among them) nor a consolidation or service spend (§3.3a, any level).
Its *change* is its largest spendable output, the first of equal ones. Its *receivers* are the different addresses
of its other spendable outputs, without the change's address.

1. The run begins with the transaction that spends the coin: a batch with fewer than 50 receivers.
2. If an input of the run's last transaction has a start address, or labelled addresses of a perpetrator or of any other
   holder whose own wallet is followed (§2, "Labels during a trace") are at least half of its input addresses, the rule says nothing.
3. If the receivers of all transactions of the run together are at least 50 different addresses, go to 5.
4. Otherwise the transaction that spends the last one's change joins the run, and step 2 follows. The rule says nothing if
   the change has another address type than every input of that transaction; if the run already has 9 transactions;
   if the change is not spent (at the as-of block); or if the next transaction is not a batch, pays out more than its
   inputs, comes more than 24 hours later by block time, or differs in its version, in having a lock time other
   than 0, or in the sequence number of its first input.
5. *The guard.* Over all spendable outputs of the run but each transaction's change: if at least 50% have one and the same amount,
   or at least 98% are of one address type, the rule says nothing. One holder's own division looks like that.
6. The trace ends at the coin: the whole coin is the lead, with the transaction that spends it, at hop + 1.

**The name.** Among the labels at the stop level or above on the input addresses of the run's transactions: where one is a mixer's, a mining
pool's or a sanctions list's, or two name different services, nobody is named (`service.batch_run`, category unknown
service). Where there is no such label at all, the run is carried on by step 4, for the name alone, one transaction at a time until
one brings such a label (then the same is asked of all of them together) or none joins; one that step 2 would stop at ends this too, without a name. These
transactions change neither the count of receivers nor the guard.
Where still none has a label, the transaction that ends the run is asked: the one of step 4 that spends the last change (of an input's address type,
where the run has fewer than 9 transactions, and paying out no more than its inputs) but does not join. The same is asked of the labels on its
input addresses alone, if all of this holds: that change is at least 90% of all the run's last transaction pays out; it comes within
3 days by block time; its version, use of a lock time and first sequence number are the last one's; it has at least 2 spendable
outputs and no 5 of one amount; and it is no CoinJoin, no Tx0 and shows no sign of several parties (§3.5, without "an input address that gets back more"). Where all labels name one service, the lead is "Likely ‹service›: wallet that pays many people in batches"
(`label.batch_run`), with the label's level, at most Medium: the most certain label, the first of equals.

**Reading.** A transaction of the run not read before is read as a sample (§2, "Transactions fetched only to look at"): outside
the budget, at most as many as `max_txs` in a trace. Past that allowance the rule says nothing. One that cannot be read ends
the coin as not followed, with "could not read the next payments of the wallet that spent this". The answer is kept per first transaction.

**Measured**, on days the rules were not made on:
- *One wallet?* Of the links between two batches of labelled companies on 40 days from 2017 to 2026, 25,019 joined the same
  company and 13 two different ones (64 companies). Where the change went to a new address, 4,266 and 13. The rule tested had
  a second way to link (another address type, within 3 hours at nearly the same fee rate), with 77 right and 18 wrong. It was
  left out after that test was seen, so these counts are of the part kept, not of a test of its own.
- *A company's?* On 24 days the guard kept 823 of 825 runs of 19 labelled companies, and held back 436 of 7,344 runs of
  wallets nobody names: about 6 in 100 look like one person dividing their own money.
- *Whose name?* On the days the rule was made on, a name on a later coin was right 5,167 times and wrong 25 times. That is not an
  independent test.
- *Whose name, by the payment that ends the run?* 150 right and 0 wrong, over 15 companies, on 54 unseen spans of three days, the rule written
  down before. The first 36 spans gave 79 cases where 80 were asked for, so 18 more were read, the rule unchanged. Two companies
  are half of the 150 and only 1 is Coinbase's, though it would name Coinbase most often after Kraken. Most labels on both sides
  rest on shared spends themselves; only 3 cases are free of that, all right. Any such payment, without the conditions: 581 right, 319 wrong.

**What it cannot do.** A person who pays uneven amounts to addresses of several types, all their own, passes the guard. Nobody
labels private people, so how often that happens cannot be counted. That is why the lead stays Medium, names nobody, and
can be traced past ("Trace onward through this wallet"). The seven Coinbase cases of the names test (ADR-0154) that showed the fault shaped
the rule: they are no proof of it. A payment to one or two receivers at a time is not caught.

### 3.5 Are these wallets connected?
Two to twenty Bitcoin addresses compared (ADR-0115; `ct_heuristics::btc::connect`, `ct_service::connect`). It is a
page of its own: it changes no trace, names no owner, and never says "not connected", only that no link was found
in what was read.

**What is read.** Of each address the newest 200 confirmed transactions. Then the addresses two or more of them dealt
with: one a label names is set aside; of the others the 12 used by most are looked at, one with more than 200
transactions is set aside as busy, and the histories of up to 8 quiet ones are read the same way and join the
comparison. What was not read is said.

**Transactions several parties build**, with two input addresses or more, say nothing about one owner and are left out of every sign:
- a CoinJoin ([§3.3](#33-coinjoin-detection)), or a smaller one of its shape: as many equal outputs, each to an address
  of its own, as input addresses, and beside them only each input address's own change (what it put in less the equal
  amount, less at most the fee; an address with no more than the fee left may have none), at least one of them with such change; or a CoinJoin of two people
  with several coins each: two equal outputs to separate addresses, exactly two others, and at most 12 input addresses that
  can be shared out so that each side's coins make one of each, less at most the fee;
- a purchase, told by an input with a signature that leaves the other inputs open (`SIGHASH_ANYONECANPAY`), as a
  marketplace's listing has for a stranger to complete; by an input address that gets back more than it put in (the seller's price); by a data output (`OP_RETURN`) whose data
  begins with `SHORD`, an order-book trade in tokens where the buyer spends the seller's one-time order coin; or, from block 767,430
  (the first inscription), by a coin of at most 10,000 sats from one input address handed on at exactly its own value to
  another address, or a larger one where the transaction has at least 3 outputs with a value, room for the price and
  change. The last also drops an owner's own transfer of a collectible: a link lost, never one made up;
- the deposit two traders lock up together, as on Bisq: exactly two input addresses, version 1, lock time 0 and every
  sequence number final, and the first output that can be spent a P2WSH script, or a P2SH one where an `OP_RETURN` of 32 bytes (the
  contract's hash, written until 2022) stands beside it, with at most one other such output (a trader's change).

**The signs**, for two addresses among those compared:

| Sign | Exactly | Level |
|---|---|---|
| One key runs them | a payment out of one shows its single key, and that key makes the other's address too ([§3.7](#37-named-by-the-same-key-on-another-chain)); a key everybody knows shows nothing | High |
| Spent together | both are input addresses of one transaction | Medium; High where a second transaction says it of the same two: spent together again, emptied together or handed back |
| Took the change of its payment | the score card below names an output of a payment one of them signs, at the other's address, as its change | Medium |
| Emptied together | each sent on, in a transaction of its own whose inputs are all its own and which has one output, to the same quiet address with no label; the last at most 60 minutes after the first of its wave; the amounts of the wave not all equal; and wallets emptied so are at least half of all the payments others ever made to that address | Low; Medium where a second sign says it of the same two: spent together, one paid the other, handed back, or emptied together into a second address |
| Handed back in the same block | its whole history read, one address was paid only by the other, each payment in a transaction with that one input address, and sent everything back there in one-output transactions, in the same blocks | Medium |
| One paid the other | an output of a transaction one of them signs pays the other, which does not sign it | Low |
| Paid the same address | both paid one quiet address with no label, and were not emptied into it together | Low |

**The change link.** The card (`ct_heuristics::btc::change_card`) reads a confirmed payment that no several parties built (as
above), with exactly two outputs, to two different addresses, neither an input's. Each output gets these points, in tenths of a
natural-log unit:

| Fact about the output | Points |
|---|---:|
| the same script type as every input | +6 |
| its value in sats ends in exactly three zeros / in four or more | -34 / -46 |
| two or more inputs, and its value is below the smallest | +33 |
| it is the last output | +8 |
| its address was never paid and never spent before the payment | +18 |
| spent by a transaction of another version | -33 |
| of another lock-time habit: none, the block's height or up to 101 below it, anything else | -36 |
| of another sequence habit: all ffffffff, all fffffffe, all fffffffd, all 0, all another value, mixed | -21 |
| of another signature habit: one of the two holds a DER signature with a 33-byte R, the other at least four DER signatures and none such | -28 |

An output not seen spent gets none of the last four. The output that leads by 46 points or more is the change, where its address was
never used before and is not a service's (by label, activity or the way it is emptied); an address of more than 200 transactions counts as
used, and is not read. The points were fitted on payments of April and May 2025 and tested, frozen, on five other periods
(ADR-0120): 99.81 to 99.88% right on small wallets whose later spending shows the change, an estimated 1.9 to 2.3% wrong at most
among all payments of wallets of up to 20 addresses, and up to 11% by one estimate at larger ones. A change link never makes a group of more than 200 addresses. Each step of a way has its chance, 0.98 for a change
link and 0.995 for any other; they multiply, and a group that needs a way under 0.95 is Low: two change links in a row are Medium, three are not.
The traces ask the same card, with the limits of [§3.2](#32-change-detection).

"Quiet" is at most 200 transactions in the address's whole history. That one address paid both is **not** a sign and is
only listed among the things left out. The page lists one entry a transaction (or a shared address) with every wallet it
links, not one a pair, and says in the answer itself how the signs it rests on can be wrong.

**Groups.** High and Medium signs join addresses; Low ones never do, so wallets emptied together are joined only where a
second sign agrees. A group is High when High signs alone join all of it, else Medium. Where a member is a service's by its label, its activity or the way it is emptied (§3.3a), the page
says that the one owner can be the service and its customers different people. It says "possibly a service" where a
transaction that spends members together has one output, to an address with more than 200 transactions or one labelled as
a service's (up to 4 such addresses are looked at): that is how a service gathers what its customers deposited. Every
answer that joins wallets also says that a service signs for its customers. It says "possibly a service" too where members are
joined by wallets emptied together, 20 or more in one go: a service, or a thief, empties many people's wallets so, and few
people keep that many. The 20 is chosen, not measured.

**Looking further out.** Where what the wallets did themselves does not join them all, the search goes on from each of
them through wallets nobody asked about (`connect::web`, `ct_service::connect::outward`):
- one step is one transaction that spends several addresses, a payment and its change, or one address handed back to; to find
  the change, both addresses paid are read, which counts towards the limit, eight payments of a wallet before the search moves on. Only these strong signs are
  followed, never a payment, and never wallets emptied together, which alone show nothing;
- how far it goes is the person's choice ("How far to look"): wallets up to 3 steps from one asked about and 60 in all
  unless set otherwise, at most 50 steps and 5,000 wallets; the nearest are read first and in turns, so one large wallet
  does not use up the limit of the others;
- a way counts only when every wallet on it was read or looked at. None leads through a wallet with more than 200
  transactions, one that behaves as a service's or as a deposit address, or one labelled as a service's; a step
  that holds such a labelled wallet, or more than 50 addresses, is a service at work and is not taken;
- a group joined this way is Medium at most, whatever its signs: each step adds its own chance of being wrong.
  A group that needs a wallet more than 3 steps from every one asked about is Low, and said with "possibly".

The page says how many were read, why the search ended, and, for each wallet asked about, the other wallets strong
signs lead to, also where they lead to none of the others, with the confidence (Medium; Low beyond 3 steps) and how that can
be wrong. Of wallets emptied in the same go only the number is said: nobody asked about them, and they can be strangers. Stop, or a source that no longer answers, ends the search and
keeps what the wallets did themselves.

**On Ethereum, its rollups and Tron** (`ct_heuristics::account::connect`, `ct_service::connect::accounts`) dealings are listed: one
paid the other, and both paid the same quiet address, each Low. Nothing further out is looked for, and the answer says so.
- **One key that signed for two accounts joins them, on Tron** (`connect.one_key`, High, ADR-0121). The key is recovered from the
  signature. Counted are the newest 200 transactions each account sent, where they have exactly one signature and pay, call a
  contract, or were signed with the owner's right (a right used only to lend energy or bandwidth is a rental service's). It is proof that one key
  controlled both at the time, not that they have one owner, and is said so.
- **One has full control over the other, on Tron** (ADR-0142): a fact read from the account, not a sign, so it joins nobody. Said where the key of one
  wallet asked about alone reaches the threshold of the other's owner permission, which can move everything and change who may; also whether
  the account's own key still does. Rights shared by several keys, active permissions and holders nobody asked about are not listed.
- **One gave the other its first ether, on Ethereum** (`connect.first_ether`, Low, joins nobody, no number given): the first payment of
  ether by a transaction that the wallet took part in was the other's to it. Not where the giver is a labelled service, has more than 1,000
  transactions or token transfers, or made more than 8 a day on the days it did anything.

Of each
address the newest movements are read (4 pages of the source). Counted are transfers of more than nothing in the chain's coin and in
the tokens listed as known (USDT, USDC, by contract): a made-up token can name a payer who never paid, and a transfer of
nothing can be sent in anyone's name. An address several of them dealt with is set aside where a label names it, where it is a
contract (a contract wallet is not), or where it has more than 200 transactions or token transfers.

**Measured** on 52 whole days of the Bitcoin chain from 2013 to 2026, on pairs of addresses that labels of other
sources name (labels this project derived are left out): how many pairs had one owner and how many two.

| Sign | One owner | Two owners |
|---|---|---|
| Spent together, after leaving out purchases and CoinJoins | 427 | 6 |
| Emptied together, into an address with at most 20 transactions that day | 291 | 2 |
| Emptied together, at most 100 that day | 12,339 | 6 |
| Handed back in the same block | 5 | 0 |
| Money both ways | 304 | 1 |
| One paid the other, one way | 2,103 | 977 |
| Paid the same quiet address on one day | 9,516 | 298 |
| Paid by the same quiet address on one day | 20,589 | 21,684 |

The days show an address's activity that day, not its whole history, so "quiet" was measured by the day's count. Most
labelled addresses belong to exchanges, whose wallets move in ways a person's do not, so these counts are no error rate
for two people's wallets and are not among the measured error rates. "Handed back" rests on few pairs and "money both
ways" on wallets of services: the first is kept at Medium, the second at Low. A separate check on 24 groups of addresses
with a known answer (12 mixing two owners, 12 of strangers) joined no two owners; it joined the owner's own addresses in 5.
Looking further out was tried on those sets again and on 24 new ones, each of three addresses of two owners, with labels off
(35 sets of two owners, 12 of strangers): 11 groups were found, 4 of them only by looking further out, and none joined two
owners. Of the pairs with one owner in the first sets it joined 12 of 66, against 6 before; of the new ones 5 of 142.
Among the other wallets it listed, 479 carry a label of the same owner and 3 of another. Most wallets of one
owner still show no such way.
That is the price of these rules: most real links between wallets leave no such sign.
These counts and sets were read before the rules of 2026-12-24 (deposits of two traders, one shared transaction Medium, the
half of all payments a wave must make up), which only take signs away or lower them. Why that half: of 691 quiet addresses that
labels give to scams, ransoms and one forfeiture case, 17 were paid within an hour by wallets emptied into them, 85 pairs
that would have been joined with nothing known to connect them. At 16 of the 17 those payments were less than a third of all the address got; the
last, at half, still passes. The limit was chosen on these addresses, so they do not measure its error. Since a further addendum of that day the
sign joins nobody alone, whatever that share.

### 3.6 Named by a company's key
Some services give each customer a shared-signature address, one that needs several keys to pay out, and put a key of their
own into every one of them. The first payment out of such an address shows its script, and with it all its keys. If the
service's key is among them, the address is one more of the service's (`label.company_key`, ADR-0132).

**The list.** A label pack's `[[key]]` rows (`list-017.toml`, counted by the linking study on days of 2022 to 2026): the keys
that all of a service's addresses share, how many keys an address has and how many must sign, the wallet whose label names
them, how many such addresses were seen, and how many of those had a name already. A key is listed only where all those names were one service's.
The list itself names nobody: without a label on that wallet a key says nothing.

**Exact rule** (`ct_heuristics::btc::company_key`, `ct_trace::key_label`), for an input whose keys are shown:
1. its script asks for the listed number of signatures out of the listed number of keys, and **every** key of the row is among
   them, compared by x coordinate (a key's shorter and longer form are one key);
2. the script made again from the keys shown gives this address, as P2SH, P2WSH or P2WSH in P2SH. A
   transaction's id does not cover the witness, so what a source shows there counts only when the address itself proves it;
3. the wallet the row names has a label of a service (not a sanctioned person's).

**How sure.** Medium where the other keys are too few to sign without the service: whoever pays out of the address, the
service signed. **Low** where they are enough: the service's key is public, and anybody can put it into an address of their own to look like the
service. Never surer than the label on the wallet the row names, and never High.

**In a trace** the name counts wherever a label does, once the trace has read a payment out of the address; nothing extra
is read. An address's own label comes first, unless it is a Low one of a service and the key's name is surer. At Medium the trace ends there: "Likely ‹service› (‹category›)". At
Low it goes on, as at any Low label. An address that has paid nobody yet shows no key and stays unnamed. The Bitcoin address page and the command line
say the name too, from the payments on the page.

**What it cannot tell**: whose account at the service it is, or whether the address is a customer's or the service's own.
A service can also run wallets for another company, whose addresses would then carry its key.

### 3.7 Named by the same key on another chain
One private key makes one address on Ethereum and its rollups (the same text), one on Tron and five on Bitcoin, all by fixed
recipes. Whoever can pay out of one can pay out of all of them, so a label on one names the others (`label.same_key`, ADR-0133;
`ct_heuristics::one_key`, `ct_trace::same_key`). That the addresses share a key is arithmetic; the name is only as good as the label it comes from.

**Exact rule**, for an address with no label of its own, or only a Low one of a service:
1. **a key runs it, and the same one.** On Bitcoin a payment out of the address shows a single key, and that key makes this very
   address: P2PKH from the key's shorter or longer form, P2WPKH, P2WPKH in P2SH, or taproot without a script (BIP 86). On an account chain
   the addresses compared have the same 20 bytes, and the newest transaction the account sent is signed with its own key (on Tron the key is
   recovered from the signature; on Ethereum and its rollups the sender's key always signs). A contract has no key, and without such a transaction there is no name;
2. **another of the key's addresses has a label of a service** (not a sanctioned person's). A label of a crime or of a private person names nothing here. The
   surest label counts; of two as sure, Ethereum's before Tron's, then the rollups', then Bitcoin's;
3. **the key is a secret.** One of the first 1,048,576 private keys, or one made from a famous phrase, is
   everybody's: it names nothing. Of an account, whose public key is not at hand, a shorter list of such keys is asked.

**How sure.** As the label it comes from. A label on **Tron** counts for Medium at most: a Tron account can be handed to
another key, and whether that one was is not looked at.

**In a trace** the name counts wherever a label does. On Bitcoin nothing extra is read; on an account chain one request is made,
and only where the same digits carry a service's label on another chain. At the stop level the trace ends there: "Likely ‹service› (‹category›)". The address
pages say the name, and list the key's other addresses whether or not one is labelled. "Verify facts" reads again who signed the
transaction that shows the account's key: on Tron it recovers the key itself, on the others Infura states the sender.

**What it cannot tell**: whether the label it comes from is right, who else has a copy of the key, or
what the service uses the address for. Many services use another key on each chain, and then this rule says nothing.

### 3.8 A swap network's vault, by the notes in its own payments
THORChain and the networks built like it keep their bitcoin at a few addresses, their vaults, and change them every 3 to
30 days, so a list read once a week is always behind. Every payment such a network makes says in its `OP_RETURN` output
which payment in it answers. An address whose own payments carry those notes is a vault (`service.swap_vault`, ADR-0148).

**Where it is asked.** In a forward trace, on the page the deposit rule reads (§3.3a "Deposit forwarding": the same
conditions, the same one request, the same count), after a name by a company's key (§3.6) and before the deposit rule. The coin ends
there, and the answer is kept for the trace like that rule's. At a **busy** address the trace ends as before, "Likely service (busy wallet)": the page is
then read beside the trace (§4.7), for ends that hold at least 10% of the traced amount, at most three, and a vault found there is said beside the result. It
is not in the trace's record, and "Verify facts" does not check it. The Bitcoin address page asks it of the payments it shows, where no label names the address.

**Exact rule** (`ct_heuristics::btc::swap_vault`), on a page of the address's history, leaving out what the deposit rule leaves out. A
transaction's *note* is the text of its first `OP_RETURN` output that holds one.
1. A *noted payment* spends from the address, and its note is `OUT:` or `REFUND:` (capitals) and then an id, whose first
   character is a hexadecimal digit. There are at least 10 (`VAULT_MIN_NOTED`), and every one spends from this address alone: one
   with any other input, or an input without an address, and the rule does not hold.
2. The network is told by three signs. *A listed vault*: a payment whose note begins `MIGRATE:`, from the address to
   another (outputs worth more than 0) or paying it from another, where that other address has a label with the name THORChain or
   Maya Protocol. *The number it states*: such a payment's note, `MIGRATE:` and then digits only, gives the network's own block number at
   that moment. Where it lies within 150,000 (`VAULT_CLOCK_WITHIN`) of one network's count at the payment's block time, by the table below,
   it is that network's; further from both, it says nothing. *Its orders*: of the transactions that do not spend from it, pay it in their first output that has an address, and whose
   note is an order (at least 8 characters; before the first colon, in any letter case, one of `=`, `s`, `swap`, `+`, `add`, `a`, `-`, `wd`, `withdraw`,
   `$+`, `$-`, `loan+`, `loan-`, `donate`, `d`, `bond`, `~`, `trade+`, `trade-`, `secure+`, `secure-`, `r`, `=<`, `m=<`), those that name
   an account of a network: `thor1` or `maya1`, in any letter case, right after a colon, a slash or a comma (a test network's `sthor1` is
   none). THORChain: at least 3 (`VAULT_MIN_ORDERS`) name its accounts and none Maya's. Maya: at least 3 name its accounts, and they are at
   least 5% (`VAULT_MAYA_ORDERS_PERCENT`) of the orders that name either's, for Maya's vaults take orders for THORChain accounts too.
3. Where the signs there are name one network, the end is "Likely THORChain (bridge): vault" or "Likely Maya Protocol (bridge): vault". Where there is none, or two
   disagree, it is "Likely a swap network's vault, built like THORChain". Category bridge, Medium, always.

**The networks' counts**, at noon UTC, read from their vaults' own notes. Between two days the count runs evenly (of 8,360 numbers seen
7,474 lay within 60,000 of it and the others, test networks', a million or more away); before the first day there is none; after the last it grows by the daily number for each whole day.

| THORChain | Block | Maya | Block |
|---|---|---|---|
| 2021-04-14 | 67,401 | 2023-04-15 | 528,100 |
| 2021-07-15 | 1,475,802 | 2023-10-07 | 3,183,803 |
| 2021-11-23 | 3,018,254 | 2025-03-01 | 10,069,361 |
| 2023-09-21 | 12,694,848 | 2026-11-15 | 19,283,612 |
| 2025-10-04 | 23,116,966 | | |
| 2026-12-17 | 29,129,192 | | |
| a day after that | 13,700 | a day after that | 14,800 |

**Measured** (test 34 of the linking study; the rule was fixed before December 2026 was read, and judged once on 1 to 24
December over whole days of payments, not single pages): of the 18 vaults the two networks' own nodes listed on 13 and 20
December, 14 were found and given the right network, none the wrong one; the other 4 had closed. On one page of the newest 25
transactions the ten payments stand there about four times in five, so about one vault in five stays unnamed. A line of 5 was not tested and is not used.

The number a vault states was judged in test 40, fixed first, on 984 days not read before: it agreed with the name known from other signs for 1,417 vaults and with none it
disagreed (1,411 of them THORChain's; the test had asked for 30 of Maya's and had 6). On 26 December 2026 the rule read the newest page of all
94 vaults of Maya in the study's list and of 100 drawn from THORChain's, without any label: 104 kept the ten payments, 100 were given the right network,
none the wrong one, 4 none. Of four vaults of test networks none was given a name.

**What it cannot tell**: that nobody wrote such notes on purpose. None was seen in 115 days, but anyone can. A vault opened a short time ago
has made too few payments. The table ends in December 2026: a network's pace changes, and after a year or two its numbers may lie
outside the line, which then says nothing until the table is carried on.

## 4. Ethereum and Tron (account) heuristics

Arbitrum One, OP Mainnet and Base (ADR-0026) are traced like Ethereum, with the limit in §8
on Arbitrum and OP Mainnet ether. On OP Stack chains a deposit from Ethereum credits its
sender with the ether it brings (shown as a transfer from the zero address, numbered before
the transaction's own); traced back, it ends as "Brought from Ethereum", a fact.

How account traces work is decided in ADR-0012; in short (implemented in
`crates/ct-trace/src/account`):

- **Timeline replay.** For every address and asset the trace reaches, the address's history
  of that asset is read oldest first (with the fees it paid, for the native coin) and
  replayed with the traced inflows marked. Each outgoing transfer and fee is split into a
  traced and an untraced part under the trace's allocation rule (§5). When more traced
  funds reach an address already replayed, it is replayed again and only the increase on
  each outflow is followed.
- **Facts and allocations.** An amount moved from an address that held only traced funds of
  that asset is an on-chain fact; once it also held other funds (or the history needed a
  credit it does not show, such as staking withdrawals), amounts are allocations (Medium)
  and the lead says where the mixing happened. Every lead, flow and graph edge also carries
  the part of its amount that is traced funds **whatever the rule** (`certain`, §5): when
  only dust was mixed in (address poisoning), that is the whole amount and the amount is a
  fact again. An amount is a fact only when all of it is `certain`: FIFO, say, may have paid
  fees with the other funds and so hold only traced funds when the address pays, but another
  rule would have kept other funds for that payment, so its amount is FIFO's allocation.
- **Endpoints.** Labels that stop (§2); contracts (funds sent to a contract are pooled:
  "Sent to a contract", named from labels or the verified contract name; one whose code a service
  makes its customers' deposit addresses with is that deposit address, §4.1a), except
  smart-contract wallets, which hold their owners' funds like a plain address and are
  followed through (Safe multisigs: on Ethereum by the hash of their code, identical for
  every proxy a Safe factory creates, `SAFE_PROXY_CODE_HASHES`, ADR-0024; a name alone
  from verified source is not enough, a v1.1.1 proxy's source calls it `Proxy`; on Tron by the
  explorer's contract name `GnosisSafeProxy` or `SafeProxy`, `CONTRACT_WALLET_NAMES`); busy addresses
  (1,000+ transactions or token transfers: Medium, 10,000+: High, `ACCOUNT_SERVICE_*`; or a
  history longer than the trace's history limit); deposit addresses (§4.1). Perpetrators'
  and persons' wallets are followed; one whose history is longer than the limit is "not
  followed" with that reason, like the start address, never a "likely service" (its label says
  whose it is). Backward, tokens issued by the zero address (Tron:
  its "black hole" address) end as "Newly issued", and credits the history does not show as
  "Credited without a transfer". Forward, funds sent to the zero address are "Destroyed"
  (burned; a fact). The address a trace starts at is followed whatever its label (it was
  chosen), unless it is a contract other than a contract wallet: then it ends there like any
  contract, as its label's endpoint when that label stops (a bridge: its record of the
  starting transfer is read, §4.4). The zero address is recognised before labels (a label on
  it would hide every mint and burn).
- **Same transfer, two sources.** A transfer is recognised by its transaction, block, index
  within it and the address on its other side, not by its position in the block: token
  transfer lists (TronGrid's, and Ethereum's token and WETH histories) do not say where a
  transaction sits in its block, while the transaction lookup does; and TronGrid's TRC-20 lists
  number each address's own transfers in a transaction, so two senders' payments to one address
  can both be index 0 in their senders' histories. Tron sources also number one transaction's
  transfers differently (TronGrid's lookups number event logs, its TRC-20 lists an address's own
  transfers; Tronscan uses its own order): a seed transfer (numbered by the lookup) and a
  transfer reached from a history are the same transfer also when their indexes differ, if
  their transaction, block, other side and amount agree. In a history, a transfer whose index
  differs is found by its transaction, other side and amount, and each is found once: two
  payments in one transaction are never taken for the same one (§4.5 rules 5 and 10, ADR-0175). The same transfer reached twice (by two routes, or as a seed
  transfer and again from a history) is one traced inflow forward and one traced outflow
  backward, and carries at most the transfer's amount; its seed equivalent can be more (a seed
  transaction that pays the same funds to the seed address twice counts them twice).
- **Order within a Tron block.** Tron sources do not give the order of transactions in a
  block, so within one block incoming transfers are taken to come first, then fees, then
  outgoing transfers (an address cannot spend what it has not received). Ethereum
  histories are in exact chain order: native histories carry each transaction's position in
  its block, and token and WETH histories number their rows by log index, which runs through
  the whole block (their transaction position is 0), so block and log index alone are chain
  order. Two transfers of different transactions can therefore share a position only on
  Tron, where every transaction of a block is at position 0: a transfer is always known by its
  transaction too.
- **Route order.** Traced funds reached an address after every transaction their route went
  through. Where a Tron block's order would let them pay for a transaction they already went
  through (A pays B, and B pays A back in the same block), the route's order wins: they are
  replayed after the address's own movements in that transaction (§4.5, "Route order"). On
  Ethereum the chain order already says so. Within one transaction this is not done (§8).
- **Swaps** (§4.3) continue in the asset received.
- **Accounting.** Every lead says how much of the seed amount it stands for
  (`seed_equivalent`, equal to its amount unless swapped, or the same funds reached it twice):
  leads + fees + small branches = the traced amount + `over_allocated`, exactly, except under
  Poison (its amounts are upper bounds, and its seed equivalents can add up to more than the
  traced amount too). `over_allocated` is what addresses sent on beyond what their traced
  inflows carry in the end: a replay correction that cannot be taken back (§4.5, rules 7 and
  9). It is 0 unless a later replay moved traced funds away from a payment already followed.
- **Limits.** Max hops (transfers from the seed), max addresses (histories read; also 8
  work steps per address, `REPLAYS_PER_ADDRESS`) and the history limit per address (default
  2,000 movements). A Tron token history a source shows in one request to be longer (it lists a
  transfer after the 2,100 newest) is not read: the same stop, minutes sooner, and "Verify facts"
  counts the transfers at another source (ADR-0118). At the address paid, or one followed by its label, a token history past the
  limit is followed as far as it was read where the traced funds had left again by then (ADR-0158, §4.5 rule 4c); where a source shows
  in one request that more transfers than that came before the payment, it stops at once.
- **Exact rules.** §4.5 states every rule needed to reproduce an account trace's report
  exactly (ADR-0035 A.8), with the allocation rules' arithmetic in §5.1 and the claims in §6.

### 4.1 Deposit-address detection
Exchanges give each customer a deposit address that forwards (sweeps) everything to a
hot wallet shortly after receiving it. An address that receives from outside and forwards
its full balance to the same high-volume wallet is a deposit address; the destination
is the exchange's hot wallet.
Reference: Victor, *Address Clustering Heuristics for Ethereum*, FC 2020.

Implemented (`ct_heuristics::account::deposit_pattern`): every payment the address made in
the asset went to one wallet and left at most 1% of the payment behind
(`SWEEP_LEFTOVER_PER_MILLE`); it received from at least one other address; and the common
destination is a custodial service by label (exchange, token issuer, swap service, payment
processor, wallet service, gambling, darknet market, sanctioned, unidentified service) or
busy and not a contract. A wallet that always pays the same DEX pool, bridge, DeFi protocol
or mixer is swapping or bridging, not depositing (its swaps are decoded, §4.3). Medium; High with 3+ sweeps from 2+
senders, or when a token deposit address got its first native coin (to pay the sweep's fee)
from the collecting wallet itself (gas funding, §4.2; the funder is listed as evidence
either way). The lead is at the deposit address, named from the destination's label when it
has one ("Likely Exchange X: deposit address").

**Ether left for later fees (ADR-0173).** Several exchanges do not empty a deposit address of ether: their sweep leaves a
round sum there, exact to the last wei (Binance mostly 0.002 ETH), often more than 1% of the deposit. On Ethereum, where
the wallet paid is labelled, a payment that leaves a whole number of ten-thousandths of an ether (`SWEEP_RESERVE_STEP`), at
most 0.05 (`SWEEP_RESERVE_MOST`), counts as a sweep too, if at least one payment did so with a sum that is not round itself:
a person types round sums, and does not work out the one that leaves a round rest. Medium at most, and the evidence says what
was left.

Two refinements (ADR-0053), with labels only. **Several collecting wallets:** exchanges move
to new hot wallets and collect into more than one, so a deposit address may sweep to several
wallets when every labelled one names the same service and at most
one has no label (`DEPOSIT_MAX_UNLABELLED_COLLECTORS`). That unlabelled one counts only when it
is busy, was paid wholly after (or wholly before) every labelled one, and the service paid the
token deposit address's first native coin for fees: two independent ties. Then at most Medium,
and the evidence says the unlabelled wallet is likely the service's newer (earlier) collecting
wallet. **The fee payer:** when only the address that paid the first native coin is labelled,
its label is shown in the evidence as a possibility ("possibly a deposit address of X"), never
as the lead's name, since a customer's own withdrawal from X pays a new wallet's first fee the
same way. Measured on OKX's own list of its deposit addresses (ADR-0053).

### 4.1a Deposit contracts known by their code
Many services give each customer a small contract on Ethereum as their deposit address, and make all of
them with one code: byte for byte the same, up to millions of times. Such a contract pools nobody's funds.
What it receives is one customer's, and it pays that on to a wallet of the service.

ChainTrail has a list of such codes (`data/labels/list-033.toml`, ADR-0127): for each the hash of the
code, how many contracts hold it, how many of them were seen paying, and the wallet most of them paid. A code
is on the list when at least 5 contracts with it were seen paying (`DEPOSIT_CODE_MIN_PAYING`) and at least 95% of
those paid wallets labelled as one service (`DEPOSIT_CODE_SAME_SERVICE_PERCENT`), or, where no label names it, one wallet.
Contracts a protocol makes for its own use are left out, and so is a code that several services share
(BitGo's forwarders). The list names nobody.

A trace that reaches a contract with such a code, and no label on the contract itself that stops it, looks up
the label of the wallet these contracts pay. A service that collects deposits, or a bridge, names the end:
"Likely X: deposit address", an inference (`account.deposit_code`) that states the counts and the label it rests on. It is at
most Medium, with 20 or more contracts seen paying (`DEPOSIT_CODE_MEDIUM_PAYING`; fewer are Low), and never surer than that label. Below the
trace's stop level the name is only a possibility in the evidence of "Sent to a contract". Where no label
names the wallet, the end is "Likely service: deposit address" when the wallet is busy. The contract need not have
paid anyone yet, and nothing more is read for it than the hash of its code, which a trace reads of every contract.

What it does not say: whose account it is, or that the service confirms it. Anyone can make a contract with the same
code. Of 3,743 contracts made in 2026 and seen paying, none of which the list was made from, 3,342 paid the service their code
names, none paid another labelled service, and 401 paid only wallets no label named (ADR-0127). Ethereum only: the codes
were not counted on the rollups or on Tron. The exact rule is §4.5 rule 14a.

### 4.2 Other links
- Gas funding: the address that paid a fresh wallet's first gas fee.
- Contract deployer relationships.
- Token approvals granted to the same spender.

### 4.3 Value through DeFi
Swaps on DEXs are decoded so the trace continues in the output token instead of stopping
at the router contract.

Implemented (with address checks on: a swap needs the contract's facts, §4.5 rules 13 to 18):
when traced funds leave an address to a contract that is not a smart-contract wallet (nor, with
labels on, at a stopping label other than a DEX or DeFi protocol) and the same transaction pays
that address another asset (from anyone), the trace continues at the address in each asset
received: the traced share of what was sent, applied to what came back (an allocation). Where several assets came back
(ADR-0152, §4.5 rule 16a) the money is shared out by worth as far as it is known without a price: transfers of one asset by
amount, the coin and its wrapped form as one, known dollar tokens as a dollar each, and what came back in the kind that was
given counts for what it is of it. A speck (under a millionth of one unit) gets nothing. Assets whose worth beside each other
is not known share equally, and the trace says so. The graph shows the swap through the
contract; the edge names it from labels or the verified contract name; both sides of the swap
carry the contract (`swap` on flows and graph edges). Backward, funds that such a contract paid
are traced back through what the recipient gave in another asset (to anyone) in the same
transaction; a busy wallet that is not a contract is not a swap. Swaps that pay a different
address (swap and send) end at the contract, and who got the other coin is said beside the end (ADR-0161,
`ct_service::swap_payees`; a note: no lead, amount or end changes): of the addresses that send nothing in the
transaction (a pool gives and takes), leaving out the contract, the sender, burn addresses and the token contracts themselves,
the one that got at least 90% of what they were paid, when that is one single other asset. At most 8 such addresses
are said for a trace, the ones most of the traced money stands behind. Wrapping ether into WETH and unwrapping it are swaps at the WETH
contract: its `Deposit` and `Withdrawal` events are read as WETH from and to the contract
(ADR-0021), never as a mint or a burn.

### 4.4 Bridge deposits and withdrawals
A canonical bridge records each deposit in an event of its own contract on the chain the funds
leave (ADR-0025). Forward, each transfer into a labelled bridge that carried traced funds is
matched to such a record in its transaction: OP Stack (standard bridge `ETHDepositInitiated`,
`ERC20DepositInitiated`, a direct portal deposit), Arbitrum (gateway `DepositInitiated`, an ether
deposit at the delayed inbox, a retryable ticket carrying ether without a call), Polygon PoS
(`LockedEther`, `LockedERC20`), and (ADR-0028) Scroll (`DepositETH`, `DepositERC20`), Linea
(`MessageSent` carrying ether without a call, `BridgingInitiated`/`BridgingInitiatedV2`), StarkGate
(`Deposit`) and Ronin (`DepositRequested`), and (ADR-0030) ZKsync (the asset router's or shared
bridge's base-token record of ether paired one to one with the chain's `NewPriorityRequest`, the
token vault's `BridgeBurn`, the shared bridge's `BridgehubDepositInitiated`, the legacy bridge's
`DepositInitiated`, and Era's request alone before the shared bridge), and (ADR-0031) Hop's
L1 bridges (`TransferSentToL2`) and its CCTP bridge for USDC (`CCTPTransferSent`, read only with
Circle's `DepositForBurn` of the same nonce burning the rest for the recipient, in the same
receipt), and (ADR-0032) Synapse's bridge (`TokenDeposit`, `TokenDepositAndSwap`, read only where
its proxy ran an implementation whose source was checked, both before the block and after it),
and (ADR-0033) Wormhole's token bridge (its `Transfer` and `TransferWithPayload` messages, the
core contract's `LogMessagePublished` naming the token bridge, read only where both proxies ran
checked implementations before and after the block; amounts in Wormhole's units, times
10^(decimals − 8) where the token's decimals, read the same before and after the block, exceed 8;
a wrapped token named by the bridge's `wrappedAsset` and burned), and (ADR-0117) Circle's CCTP
(`DepositForBurn`, on all four EVM chains).

- A record counts only when a contract of the **same bridge** (labelled `bridge`, same entity)
  made it, in the **same asset and amount** as the transfer, for the **same depositor** (or its
  Arbitrum/OP alias, the address plus `0x1111…1111`). An unlabelled contract emitting the same
  event is not the bridge. One record is one deposit: where the depositor made more transfers of
  the amount into the bridge in the transaction than its records name, none is chosen and the
  reason is said (ADR-0175).
- **No depositor named** (ADR-0031): Hop's record does not say who paid it; the bridge takes the
  record's amount (with its stated fee) from its caller in one transfer, in the call that
  records it. Such records are paired with transfers **by amount, within the transaction**: a
  transfer of amount k is paid for one of the bridge's records of k only when the
  transaction's transfers of k of the asset into the bridge's contracts from outside them
  (from anyone; between the bridge's own contracts not counted) are as many as the bridge's
  records covering k (none naming a depositor, each stating its fee), and this transfer is one
  of them; for ether, only where the source lists ether moved by contracts. Otherwise no record
  is chosen and both counts are said. The lead says the record was matched this way.
- **Through the bridge's other contracts** (ADR-0032): a zap or router of the bridge often takes
  the user's funds and passes them on. Pairing by amount also needs, for the asset (transfers
  from an address to itself left out): each contract that made records of it received exactly
  their amounts with their fees; each other contract of the bridge passed on, in the order of
  the transaction, what it received (every transfer out matches an earlier transfer in of the
  same amount, nothing left at the end), so none paid from a balance it held; and no recording
  contract sent any of it to the bridge's contracts. Otherwise no record is chosen and the
  reason is said.
- **Ether paid for a record of WETH** (ADR-0032): where the bridge's contracts wrapped the
  ether first (WETH9's `Deposit` crediting them), ether into the bridge is paired with its
  records of WETH only when the ether transfers of k into the bridge from outside are as many as
  the wraps of k crediting its contracts, each credited contract paid WETH9 for its wraps and
  made no record of ether, and the checks above hold for ether and for WETH. The lead says the
  record is of WETH and which wrap (one of several, when several are of k). Records all of
  another asset (funds swapped first) are not paired with the transfer, and the reason says so.
- **Wormhole** (ADR-0033): a `TransferWithPayload` names the token bridge's caller; such records
  are a transfer's only when every record of the amount names its caller, the sender's
  transfers of the amount into Wormhole from outside it are as many as the records naming it,
  all such transfers are as many as the records, and exact intake holds (never by alias). A
  `Transfer` names none and is paired by amount as above. Ether: the token bridge takes the
  core's message fee f (read from the core at the block), sends the part of the rest below
  10^10 wei back to its caller and wraps the rest w; ether is paired with its records of w of
  WETH only when this transfer is one of the transaction's transfers of ether into the token
  bridge, every move of ether into and out of the token bridge in the transaction is such a
  split (or f alone, passed on to the core), WETH9 credited it exactly those wraps, and the
  records of w are paired as above. The order the source lists internal transfers in is not
  used. Ether of f alone is the message fee, passed on to the core as with any message the
  token bridge publishes (what that message was is not said), not a deposit. Records that differ
  only in their sequence are identical.
- **Fees** (ADR-0028): where the bridge takes a fee out of the same transfer, the record's
  stated fee must explain the difference exactly (transfer = amount + fee: Linea's message fee,
  StarkGate's ether fee, a retryable ticket's submission cost and gas, Hop's relayer fee, paid
  in the deposited asset to the relayer on the other chain; Hop's CCTP fee, paid on Ethereum
  to Hop's fee collector). Scroll's ether gateways
  keep a fee their event does not state: such a record matches a transfer of at least its
  amount only when the depositor made exactly one transfer of the asset into the bridge in the
  transaction and exactly one such record matches; otherwise no record is chosen and the reason
  is said.
- One recipient: "recorded for 0x… through <bridge>". The recipient and amount are an on-chain
  fact; the destination is the recording contract's label (an attribution).
- **Chain by id** (ADR-0030): ZKsync's contracts serve every chain Ethereum's Bridgehub registers,
  so the label says only "ZKsync"; the record's chain id is the fact ("into chain 2741"), and the
  chain's name is ZKsync's own list (an attribution). Where the recipient is named by the chain's
  own contract (ether), that contract counts only if the Bridgehub names it for that chain id at
  the deposit's block; otherwise the record is not read. Hop's records name the chain the same
  way (names from Hop's SDK); Hop gives the recipient its own token there, swapped in its pool
  for the chain's token when the deposit asks, so what arrives can differ. Synapse's records
  name the chain by id too (names from Synapse's deployment directories); by Synapse's design
  (its contracts' notes) its nodes, run off-chain, are to pay the recipient there in Synapse's
  token for the asset, less a fee they choose, and to try the swap the record asks for: what
  arrives can differ, and nothing on Ethereum makes them pay. The swap a record asks for (its
  minimum and deadline; Synapse's pool indexes) is shown as what the record states. Wormhole's
  records name the chain by Wormhole's own ids, not EIP-155's (names from Wormhole's SDK, an
  attribution), and the recipient as a 32-byte word; by Wormhole's design (its whitepaper) its
  guardians, run off-chain, are to sign the message and someone must redeem it there: nothing
  on Ethereum makes them.
- Several matching records that differ (recipient, chain, token, amount, fee or the swap they
  ask for there, ADR-0032): ambiguous,
  their recipients listed, none chosen. Several that say the same are identical deposits:
  recorded, with how many; the record shown is one of them, and no arrival is read (each has
  its own transaction there, and which is this transfer's is not known). No record: said,
  with the reason. Nothing is matched across transactions by amount and time.
- **Arrival** (ADR-0026): for OP Mainnet, Base and Arbitrum One ether, the transaction the
  deposit creates on the rollup is derived from the deposit's own records (its hash computed,
  never searched for by amount or time) and read there: "arrived" when that transaction pays
  the recipient the amount, itself or through the OP Stack L2 bridge's delivery event (an
  on-chain fact of the rollup); "not delivered" when it is there but did not pay (a failed
  relay or call, where the funds are instead said); "not known" otherwise, with the reason
  (not there yet, Arbitrum token deposits and ether by retryable ticket, Polygon PoS, and the
  chains the app does not read: Scroll, Linea, Starknet, Ronin, the ZKsync chains; Hop, whose
  message is not followed; Synapse, whose nodes' transaction there is known by an id the app
  does not derive; Wormhole, whose redemption there is not searched for).
- The lead stays an endpoint of this trace. Following the funds there is a new forward trace
  on the rollup from the arrival transaction to the recipient ("Continue on …"), following the
  traced part of the deposit.
- **Withdrawals** (ADR-0027): on Arbitrum One, OP Mainnet and Base, a transfer into the
  rollup's labelled bridge (the L2 standard bridge, the message passer, ArbSys) is matched the
  same way to the rollup's withdrawal record (ether only): "withdrawal to Ethereum recorded for
  0x… through <bridge>". The record names what Ethereum's portal or outbox knows it by (the OP
  Stack withdrawal hash, recomputed from the event; Arbitrum's outbox position). Its arrival is
  the Ethereum transaction in which that contract finalizes it, found by the contract's own
  flag (the first block where it is set) and that block's event naming it, never by amount or
  time: "arrived" when that transaction pays the recipient the amount (Ethereum's standard
  bridge after its messenger relays the withdrawal's message, the portal's successful call, or
  Arbitrum's bridge call); "not delivered" when the relay or call failed (where the ether is
  instead said); "not known" when it is not finalized yet (many never are). "Continue on
  Ethereum" starts a forward trace there.
- **Circle's CCTP** (ADR-0117): USDC burned by Circle's TokenMessenger (versions 1 and 2) on
  Ethereum, Arbitrum One, OP Mainnet or Base names its recipient and, by Circle's own number,
  the chain it is for. "Arrived" when that chain shows a mint whose message says what the burn's
  record says: chain, token, depositor, recipient, amount, largest fee and bytes carried.
  Version 1 also by the message's number. Version 2 has none on the burn's chain, so it counts
  only when no other burn there, from a day before it to the mint, says the same; otherwise "not
  known". The fee kept is the mint's own statement.
- **Passed on into CCTP** (ADR-0117): where a trace of USDC ends at a contract that burned it in
  the paying transaction, the burn is noted with the lead when that transaction has exactly one
  CCTP burn, of the token and no larger than the payment, the payer made one transfer of the
  token (this one) and received none, and no other address gave up more of it than it received.
  The traced part of the burn is the payment's, scaled down where less was burned. At most 20
  payments per trace, read after it; no lead, amount or stop changes.
- **Exact rules:** §4.5 rules 23 and 24 (which transfers get exits, how a record is matched, every
  reason); rule 25 (arrivals are read after the trace).

### 4.5 Exact rules for reproducing an account trace

These rules give the report of an Ethereum, rollup or Tron trace exactly, without the engine's code. Rules cited as
"§4.5 rule *N*" are the numbered rules of
[tracing/EXACT_RULES_ACCOUNTS.md](tracing/EXACT_RULES_ACCOUNTS.md#45-exact-rules-for-reproducing-an-account-trace).

### 4.6 Look-alike addresses (address poisoning)

Address poisoning puts a copy of an address a wallet uses into that wallet's history: an address
made to begin and end with the same characters sends it a tiny amount or a worthless token, and
the owner, copying "the address I paid last time" from the history, picks the copy. The check
(`ct_heuristics::lookalike`, ADR-0059) names such pairs. It changes no trace: no amount, lead or
stop depends on it.

- **What is compared.** Addresses of one form, after the part every address starts with: the 40
  hex digits of an Ethereum or rollup address after `0x`, without regard to capitals (they are
  only a checksum); a Tron address after its `T`, exactly. Bitcoin addresses are not compared.
- **Look-alikes.** Two different addresses that share at least their last `LOOKALIKE_MIN_END`
  (4) characters and, start and end together, at least `LOOKALIKE_MIN_SHARED_EVM` (7) on
  Ethereum and the rollups or `LOOKALIKE_MIN_SHARED_TRON` (4) on Tron. The numbers of shared
  characters are reported as counted. This is a **fact**: anyone can read the two addresses.
  Hex digits are cheap to match and four of them agree by chance about once in 65,000 pairs, so
  Ethereum asks for seven; a Tron address has 58 values a character and ends in a checksum, so
  copies there match the end and little else.
- **The page the Tron numbers were set on.** The address a 2025 seizure affidavit calls Target
  Property 36 (golden case, §7; the UI's recorded page) paid two addresses in USDT and within
  minutes received a few sun or a worthless token from eleven others. Three are named: the two
  that sent a worthless "USDT" of the payment's own digits share the first character and the
  last six with the address just paid, one more the last four. Six share only the last three
  and two fewer: they are not named, since three characters agree by chance about once in
  195,000 pairs and a busy wallet's page holds tens of thousands of pairs.
- **Among one wallet's movements.** The transfers read for a wallet are put in chain order
  (block, position of the transaction, position of the transfer) and each counterparty takes the
  place of its first movement. A counterparty that looks like the wallet itself is reported
  against the wallet; otherwise one that looks like a counterparty with an earlier place is
  reported against the earliest such one. Each later address is reported once. With it come, as
  facts read from the chain: the first movement of each of the two (transaction, time,
  direction, asset, amount) and how many transfers the history shows from the wallet to the later
  address, with the first.
- **The reading.** "Possibly address poisoning: the later address may be a copy made to be
  mistaken for the earlier one, so a payment to it may have been meant for the earlier one" is an
  **inference** (`address.lookalike`) and always Low, the level the app words as "possibly". Its
  evidence is the shared characters and the two dates. No confidence is added for dust amounts,
  for unofficial tokens or for the direction of the first movement: a token contract can write a
  transfer "from" a wallet that never signed it, so direction does not tell bait from payment.
- **Where it is shown.** On an address's page, for the movements listed on that page only. On an
  account trace that does not continue an earlier one, for the address the trace starts at: when
  one address paid it in the starting transaction, up to `SEED_LOOKALIKE_PAGES` (2) pages of that
  payer's most recent activity are read (not past the block the trace is taken as of) and the
  start is reported if it is the later address of a pair. The transactions the report names are
  read through the trace's recorder, so they are kept with the facts the trace read and checked
  by "Verify facts" like every other transaction. If any of these reads fails nothing is shown.
- **What it does not establish.** Which of the two is the copy (the order is the order among the
  movements read: with only the later part of a history read, the copy can come first), who made
  it, or that a payment was a mistake; one owner can hold two similar addresses. Nothing shown
  never means no look-alike exists: a busy payer's two pages may not reach back far enough, and
  transfers that move nothing (a common bait on Ethereum) are not listed by the reader at all.

### 4.7 Possibly an address at a named exchange (a note, never a stop)
A trace that ends at a busy wallet (§4.5 rules 2 and 14; the engine's title "Likely service (busy
wallet)", shown as "Busy wallet, owner unknown", ADR-0138) says that many use it and not whose it is. Where an exchange publishes its wallets, one kind of busy wallet shows
where it belongs by its own payments: a deposit address the exchange gave a customer forwards
what it receives to the exchange's collecting wallets (§4.1; a much-used one passes the
busy-wallet level before the deposit check of rule 15 is reached), and a wallet of the
exchange's own that only moves funds among its wallets pays them too. A person who forwards
everything to their own account at the exchange gives the same picture, and the ledger does
not say whose account an address is. So the reading is **never a stop, never above Low and
never the end's name** (ADR-0100): the end stays a busy wallet, owner unknown, no lead,
amount or count changes, and the note is said beside the result with what was seen and the
other reading. What every reading has in common is what to do: the money went to that
exchange next, and its records say for whom.

**Only payments out are read.** Payments a wallet *received* from an exchange's wallets are
what every customer who withdraws from it shows; a rule that counted them named other
parties' wallets as the exchange (ADR-0100 has the numbers).

**Exact rule** (`ct_heuristics::pays_into`). Of one page of the wallet's history of one asset,
the *payments out* are the transfers from the wallet to another address of more than 0, in a
block at or before the as-of block. An address is **a listed wallet of exchange *E*** when,
of its labels of category exchange at Medium or above, there is at least one, all name the
same entity *E*, and none has a role that
contains "deposit address" in any letter case. An entity's name is compared without the
wallet number some sources put after it (`without_wallet_number`: white space around the
name left out, then every closing group of white space followed by digits, as long as
something is left; "Binance 14" and "Binance" are *Binance*, "Bit2C" and "365" stay as they
are), and it must not be empty; labels of other categories and Low labels are
not looked at. The wallet **pays into *E*** when at least `PAYS_INTO_MIN_PAYMENTS` (3)
payments out went to listed wallets of *E*, and the amount paid out less the amount paid to
them is at most the amount paid out ÷ `PAYS_INTO_ELSEWHERE_DIVISOR` (10), rounded down (so
payments to another exchange's wallets count as paid elsewhere, and at most one exchange can
be found). Amounts whose sum does not fit 128 bits name nothing.

**When it is said** (`ct_service::pays_into`): on a forward Tron or Ethereum trace (the
chains it was measured on; Bitcoin: below; no other chain is read), for the leads whose claim is `service.busy_wallet`,
taken together per address: the addresses whose leads hold at least
`PAYS_INTO_MIN_SHARE_PERCENT` (5%) of the traced amount (seed equivalents), the largest
first, at most `PAYS_INTO_MAX_READS` (3). For each, the first page of its history of the
asset of its largest lead is read through the trace's reader, as rule 2 reads a history's
first page (the oldest movements). On Ethereum the page is read only where that asset is a
token other than WETH: a page of a busy wallet's ether history asks the node about every
transaction on it (§8), minutes of requests, and a note that decides nothing does not hold
up a result for them. The page is not kept in the trace's record and "Verify
facts" does not check it; a page that cannot be read gives no note. The claim is an
inference (`service.pays_into`, Low) whose evidence gives the counts, both readings and that
nothing in the result was changed.

**Measured** (ADR-0100; `crates/ct-verify/tests/named_service.rs` recomputes it offline from
`tests/named_service/tron.json.gz`: Tron, USDT, read 2026-12-21 and 2026-12-22 through the
app's reader, labels as built in then, the wallet's own label never looked at). The rule
was fixed before the first two rows were read:

| Wallets | Source of the truth | Read | Named as the source says | Named otherwise | Not named |
|---|---|---|---|---|---|
| Deposit addresses at Binance, OKX, KuCoin or Kraken | court orders and filings (`list-025`, `list-023`) | 27 | 26 | 0 | 1 (two payments out) |
| A party's own wallets | court records of defendant property; public theft notes | 40 (12 with three payments out or more) | n/a | 0 | 40 |
| Busy wallets exchanges list as their own | the exchanges' own lists | 69 | 5 | 0 | 64 |
| Busy wallets a sanctions list, a court record or a bridge names as another party's | those sources | 67 | n/a | 7, not decided (below) | 60 |

What the table does not show: 23 of the 27 deposit addresses carry a label that was admitted
by a ledger test of the same kind (ADR-0044, addendum of 2026-12-14: every payment on the
newest page goes to the exchange's published wallets), so for them the row shows that the
oldest page agrees with the newest, not an independent confirmation; the 4 others were not
admitted so (3 named, 1 not). The 7 busy wallets named in the last row are addresses a
sanctions list gives for a person, each with all of its 22 to 95 payments on the page (one
with 81 of 84) going to one exchange's listed wallets (Binance 4, OKX, Bybit and KuCoin 1 each): the list
says whose funds they are and not where the address is held, so they are neither right nor
wrong here, and the note's words fit both. The third row says how seldom the note speaks at
an exchange's own busy wallets: most pay their customers, whom no label names. One entity's
practice dominates each row, so no rate is printed (ADR-0035 B.3), and the rows are not among
the measured error rates below.

**Measured on Ethereum** (ADR-0100, addendum of 2026-12-22; the same test recomputes it from
`tests/named_service/ethereum.json.gz`: the first page of the ether history and of the USDT
history of each address, read 2026-12-22 through the app's reader, labels as built in that
day, the address's own label never looked at; the addresses were drawn by a hash before any
was read, and the rule's numbers were fixed on Tron before):

| Wallets | Source of the truth | Read | With three payments out or more | Named as the source says | Named otherwise |
|---|---|---|---|---|---|
| Addresses whose tag has the word "deposit" (Binance 40, Bitget 40, seven more services 9), ether | the label (`list-037`) | 89 | 52 | 20 | 0 |
| The same addresses, USDT | the same | 89 | 10 | 10 | 0 |
| Other parties' wallets, ether and USDT | sanctions lists, court records, notices, public theft notes | 151 pages of 78 addresses | 54 | n/a | 7, not decided (below) |

The 30 named are Bitget's (22) and Binance's (8): two exchanges' practice, so no rate is
printed. The 32 ether pages with three payments out that are not named are 8 paying wallets
of exchanges that carry a deposit tag (they pay customers no label names) and 24 Bitget
deposit addresses with fewer than three payments to Bitget's labelled wallet (nearly all
of the amount went there; their other payments, of small amounts, went to addresses no
label names). Compared
letter for letter, as the rule was first built, the 8 Binance addresses were not named: a
third party's tags call Binance's wallets "Binance 14", the exchange's own list "Binance".
The 7 named among other parties are four addresses a sanctions list gives (three of them on
both assets), each with all of its 17 to 467 payments on the page going to Binance's listed
wallets: neither right nor wrong, as on Tron. Of the two busy addresses among the sampled
payments' recipients that no label names, one is named (154 of 154 ether payments and 904
of 904 USDT payments to Binance's listed wallets); nothing states its holder. Busy deposit
addresses whose holder a source states independently are not in the sample (the eight busy
tagged ones are paying wallets), so on Ethereum, as on Tron, what is measured is the rule on
deposit addresses of every size, and the note is said at the busy ones.

**On Bitcoin** (ADR-0100, addendum of 2026-12-22) the note is said by the payments *out* only, with two
differences. The page is the newest one of the address's history, the page the sources give first. A payment
out is an output of a confirmed transaction that spends from the address (in a block at or before the as-of
block), to an address that transaction does not spend from: what returns to the transaction's own inputs is
change. And an address paid is a listed wallet of exchange *E* only by labels of packs whose basis is
`entity_published`, the exchange's own list: the third-party wallet sets hold customers' deposit addresses
without calling them so, and counted, they gave two addresses another exchange's name. It is looked for at the
leads whose claim is `service.busy_address`, chosen as above by their amounts.

Measured on 849 addresses whose holder a built-in label states, drawn per pack in the order of SHA-256 of the
address, each with its newest page read once from mempool.space on 2026-12-22, no pack that names the address
counted among the labels of what it pays (`tests/named_service/bitcoin-pays-into.json.gz`, recomputed by
`tests/named_service.rs`):

| Addresses | Read | Named as the source says | Named otherwise | Not named |
|---|---|---|---|---|
| An exchange's or a service's, by 9 packs | 568 | 70 | 0 | 498 |
| Other parties' (sanctions lists, ransomware and scam sets, court records of a party's property, mining pools, theft notes) | 281 | n/a | 4, not decided (below) | 277 |

What the table does not show: of the 70, 39 are court-named deposit addresses admitted to their pack by a
ledger test of this kind and 24 were found by being spent together with a published wallet, so 63 show that
the lists agree with themselves; 7 come from sources that rest on neither (4 of `list-023`, 3
of the deposit addresses that were *not* admitted). The 4 named in the second row are three addresses a
sanctions list gives for a person and one from a forfeiture record, each paying its page into one exchange's
published wallets (Binance 3, KuCoin 1): the list says whose funds they were and not where the address is
held, so they are neither right nor wrong, and the note's words fit both. With every exchange label at Medium
or above counted, as on Tron, 82 were named and 2 of them otherwise, which is why only published wallets
count. No rate is printed, and the rows are not among the measured error rates below.

Payments *into* a Bitcoin address name nothing (ADR-0100, "Bitcoin: measured, not built"): who pays an address
named 2 of 9 wrongly, after the exchange its holder withdrew from; sweeps into it named 19 rightly and none
wrongly, 18 of them by the same list that states their holder, which measures the list and not the rule.

### 4.8 A payment into THORChain: the network's record, and what the other chain shows (a note, never a step)

Bitcoin, Ethereum, Base and Tron, forward traces (ADR-0104). The trace ends at the network as
before. After it, for at most 4 payments of the trace into an address at which one of its leads
ends, largest traced part first, where the label data names the address as THORChain's or (on
Bitcoin) the paying transaction's `OP_RETURN` holds a swap instruction:

1. The network's own record of the payment is read from one of its nodes by the payment's
   transaction id. It is kept only if it is of that id, of the trace's coin, of the whole
   payment's amount (the network counts every coin in hundred-millionths) and, on Bitcoin, of
   the address paid. Found by its memo alone and unknown to the network: nothing is said.
2. Each payment out the record names on a chain this app reads is read from that chain: the
   transaction must have succeeded and pay the recorded address the recorded amount of the
   recorded coin. Then "the chain shows that payment" is a fact of that chain; on Bitcoin,
   whether its memo names the payment in is said too. Otherwise the note says the record alone,
   and why the chain was not read or how it differs.
3. What the record states is always worded as the network's statement. A payment out is what
   the network paid for the payment in, from pooled funds and in another coin: never the same
   coins, and no amount is added across chains.
4. "Continue on <chain>" starts a new forward trace at a payment out the chain shows, with the
   traced part of the payment in as the same part of the payment out, rounded down. A trace that
   has just finished starts up to two such traces by itself (and those of delivered bridge
   deposits, §4.4), largest lead first, each a trace of its own with its own accounting and facts
   check; a trace started this way starts none by itself.

The note is not in the trace's record and is not checked by "Verify facts".

### 4.9 A payment into NEAR Intents: the ledger it settles on, and what the other chain shows (a note, never a step)

Bitcoin, Ethereum, the rollups and Tron, forward traces (ADR-0125). As in §4.8 the trace is not changed; the rule for
Bitcoin payouts that spend other customers' deposits is the engine's own (`label.change_address`, §2). For at most 4
payments of the trace, largest traced part first:

1. **Which payments.** One to an address whose coin went on into the service's wallet, or at which the trace names the
   service as the end. On Bitcoin also a coin at rest: at most 14 days old, at a `bc1q` address of 42 characters, and
   listed by the bridge's contract as held at an address made for a payment (up to 20 coins asked about, in one request).
2. **The credit.** NEAR's ledger is searched for credits of exactly that amount and coin to the service, from a minute
   before the payment (Bitcoin: ten minutes, and if nothing is found two hours, since a block may state a time ahead of
   the clock) to 24 hours after it. The credit whose own record names the payment's transaction, on Bitcoin its output,
   is the payment's. None: "does not show this payment credited". Two credits of one amount from one transaction, or more
   credits than are looked through: not known.
3. **What left for it.** The movements of the account credited are followed from the credit, over the coins it was given
   for, to the withdrawals. They are this payment's only while the account holds nothing but this payment in each of
   those coins, up to a thousandth of it. Otherwise "mixed with other money": no payout is named. A part given to another
   account inside the service for nothing is said, unless it is at most 5% and the rest left, which is a fee.
4. **The payment on the other chain.**
   - Bitcoin: the ledger names the transaction, which is read; what it pays the stated address is a fact of Bitcoin.
   - Ethereum, the rollups, Tron: the payments from the service's published wallet to the stated address, in the stated
     coin, in the 2 hours after the withdrawal. One fits if it is not above the stated amount and short of it by at most a
     tenth. The first that fits is taken, as an **inference** ("shows a payment that fits"), and only if the list is whole
     and no other fitting payment is as large or came within 10 minutes of it. Otherwise it is not known which.
   - An older Bitcoin bridge has no named transaction: the same search on the address's newest page, within 6 hours, if
     that page reaches back to the withdrawal.
5. **Words.** What the ledger states is "NEAR's public ledger says", the inference is never worded as "that payment", and a
   coin at rest that the service holds is said to be the service's, never as money that could be frozen there.
6. "Continue on <chain>" and carrying on by itself: as in §4.8, for a payment out that was read or that fits.

The note is not in the trace's record and is not checked by "Verify facts".

### 4.10 A payment into FixedFloat or SideShift: the payment out possibly made for it (a note, never a step)

Bitcoin, Ethereum and Tron, forward traces (ADR-0134). These two services take one coin and pay out another,
often on another chain, and no ledger joins the two payments. The trace ends at the service as before. After
it, for at most `PAYOUT_MATCH_MAX_READS` (3) payments of the trace into the service, largest traced part first,
the service's own payments out are read and one is named where arithmetic singles it out. What is said is an
inference (`service.payout_match`, never above Medium), always "possibly" and with its chance; no lead, amount
or end changes, and the trace goes on there only when the person asks for it.

**The payment into the service** is the trace's start or a transfer it followed, in one of six coins (USDT on
Tron and Ethereum, USDC, ether, bitcoin, TRX), to an address *A* that then paid the same coin on to a wallet of
the service (seen in what the trace read), or that a label names as a deposit address of it, or whose
contract has the code of the service's deposit contracts (`account.deposit_code`, §4.1a; the note then says "likely
went into", because that end is itself an inference). A wallet of the service is the one it pays its customers from (`SwapService::pays_from`, a constant and not a label) or one a
label names. Its time is the block's; its amount the whole transfer's, not the traced part's.

**What is read**, by this app's readers of the three chains, at a time and never a history: the prices of the
deposit's minute from the ledgers themselves (ether and bitcoin from two Uniswap V3 pools against USDT, TRX from
SunSwap's; a dollar token is 1 dollar), then the service's payments out from `PAYOUT_MATCH_BEFORE` (60 seconds)
before the deposit to `PAYOUT_MATCH_AFTER` (20 minutes) after it, in bitcoin `PAYOUT_MATCH_AFTER_BITCOIN` (60
minutes); and only for the coins whose count can still decide something (`coins_to_count`) those of
`PAYOUT_MATCH_AROUND` (6 hours) before and after. Nothing is said before `PAYOUT_MATCH_WAIT_SECS` (65 minutes)
have passed, for a deposit worth less than `PAYOUT_MATCH_MIN_DOLLARS` (100), or from before the service's rates
are known (FixedFloat 1 August 2025, SideShift 1 January 2026).

**The chance** (`ct_heuristics::payout_match`). For each payment out in the time looked at, not in the deposit's
own coin, *r* is its worth with the network's fee added, as a part of the deposit's. Its score is

  score = likely(coin) × fit(*r*) × time(minutes) ÷ by chance

- *likely(coin)*: 0.6 times the coin's part of the service's payments out in six days of December 2026.
- *fit(r)*: 97% normal curves around the service's rates, 3% even between 0.96 and 1.01; 0 outside 0.90 to 1.08.
  FixedFloat: 85% around 0.9945 (0.0011 wide) and 15% around 0.9893 (0.0014), between two dollar tokens 0.9950
  and 0.9900 (0.00018); SideShift 0.9785 (0.0022), between dollar tokens 0.9808 (0.0006).
- *time*: how many of the service's payments come in that minute after a deposit; in bitcoin a wait of 14
  minutes on average.
- *by chance*: how many payments per minute and per unit of *r* the service makes in that coin within 0.02 of
  *r* = 0.9925 (0.004 between dollar tokens) at the other times read, plus 0.3 in all.

The chance of one is its score ÷ (0.4 + *likely* of every coin not read + the sum of all scores). The payment is
named where that is `PAYOUT_MATCH_CHANCE` (95%) or more, and the chance is shown rounded down, never above 99%.
A payment to one of the service's own addresses is never named.

**Measured** (ADR-0134; `crates/ct-verify/tests/payout_match.rs` recomputes it offline from
`tests/payout_match/`). The rule and its numbers were fixed before these days (10 to 12 December 2026) were
read. "Wrong by chance, at most" is how often one is named for the same deposits moved to other
times of the day, when the true payment cannot be there. The last three columns are the deposits whose sender was
also paid by the service at that same address, so that the right one is known:

| Service | Deposits of $100 or more | Named | Wrong by chance, at most | Known: right | Known: wrong | Known: not named |
|---|---|---|---|---|---|---|
| FixedFloat, at 95% | 7,260 | 2,728 | 3.4% | 172 | 2 | 86 |
| FixedFloat, at 99% | 7,260 | 1,728 | 1.3% | 119 | 0 | 141 |
| SideShift, at 95% | 314 | 63 | 1.4% | 5 | 0 | 4 |
| SideShift, at 99% | 314 | 55 | 0.4% | 4 | 0 | 5 |

What the table does not show: people who swap back to their own address are not all customers, and the rates may
change. Where they do, payments stop fitting and fewer are named; the rule does not follow by itself. The rows
are not among the measured error rates below. The note is not in the trace's record and is not checked by
"Verify facts"; a trace started at the payment out is checked like any other.

### 4.11 A payment into SideShift in the service's own list of swaps (a note, never a step)

Bitcoin, Ethereum, its three rollups and Tron, forward traces (ADR-0143). SideShift publishes every swap it finishes with
both exact amounts and the time it was ordered, without an address or a transaction, for an hour or two. This project has
saved that list several times an hour since 2026-12-24 (ADR-0128). For a payment into SideShift (found as in §4.10; here
also in DAI on Ethereum and in ether and USDC on Arbitrum One, OP Mainnet and Base) the list is asked before the arithmetic
of §4.10:

1. **Only where nothing is missing.** The list must have been held without a hole from the payment's block to
   `PAYOUT_LISTED_DONE` (60 minutes) after it. Where it is not, or could not be read within ten seconds, §4.10 goes on;
   where it is still being saved and nothing is named, the note says when to look again.
2. **One swap of exactly the amount.** Of the swaps ordered from `PAYOUT_LISTED_BEFORE` (2 hours) before the block to
   `PAYOUT_LISTED_AFTER` (15 minutes) after it, those with the same coin on the same chain and the same amount to the last
   digit. On Tron a row may lie up to `PAYOUT_LISTED_TRON_OVER` (2 base units, 0.000002) above the payment: there the list
   counts what the address holds, SideShift leaves one unit behind whenever it empties one, and strangers send others. The
   note says the difference. Every row within it counts, the exact one too. Exactly one is taken. With two or more, or none, §4.10 goes on, and the note says which of these reasons kept
   the list from telling (also for a coin §4.10 does not know, where nothing else can be said).
3. **What came out** is what that row says: coin, network and amount. Where SideShift's wallet on that chain is known
   (Ethereum, the rollups, Tron), its payments of that coin are read from `PAYOUT_LISTED_CLOCKS` (60 seconds) before the
   deposit to `PAYOUT_LISTED_PAID_WITHIN` (2 hours) after it or after the order, and the payment is named where exactly one
   has exactly the listed amount. Otherwise the note says how many there were, or that it was not looked for.
4. **The list also corrects §4.10.** A payment out that arithmetic singles out is not named where the list gives it another
   payment in.

The row is SideShift's statement and the payment out a fact of its chain; that they belong to this payment is an inference
(`service.payout_listed`, Medium, "possibly"), never a lead, an amount or an end, and followed only when the person asks.

### 4.12 A payment into Bridgers, or out of it: the payment's own note, and what the other chain shows (a note, never a step)

Bitcoin traces, forward and backward (ADR-0147). Bridgers, a swap service, takes bitcoin at two addresses and pays it from
a third (`ct_core::bridgers`). Each payment in says in its `OP_RETURN` output `‹id›:to:‹coin›:‹address›`, what to pay and to whom; each payment
out says `from:‹amount›‹coin›:‹address›`, what was paid in for it and by whom. The id comes again and again and is never used.

1. **Which payments.** Forward, the trace's start or a transfer it followed, to one of the two addresses; backward, a payment out of the
   third, not its change. Only with a note of that direction whose address can be one on its chain, at most four, the largest first. Without such a note nothing is said.
2. **Which coins.** USDT on Tron and USDT, USDC and ether on Ethereum: only those were tested. For any other the note is
   shown with the reason why nothing was looked for.
3. **Forward.** The payments of that coin from Bridgers' wallet on that chain to the note's address, from `BRIDGERS_BEFORE` (1 hour) before the time of
   the Bitcoin payment's block to `BRIDGERS_AFTER` (3 hours) after it, are read. One fits where it is worth at most 10% less
   (`BRIDGERS_LESS_PER_MILLE`) and 2.5% more (`BRIDGERS_MORE_PER_MILLE`) than the bitcoin was in that block's minute. The
   price is the one of §4.10; USDT and USDC count as one dollar. Until the three hours are over, a single one from before the block is not taken: it may be an earlier swap's.
4. **Backward.** The payments of that coin **from** the note's address, from `BRIDGERS_BACK_BEFORE` (6 hours) before that time to `BRIDGERS_BACK_AFTER` (10 minutes) after
   it. One fits where it is the note's amount to one part in `BRIDGERS_BACK_PART` (10,000).
5. **Exactly one that fits is named**, and its transaction read to confirm it. With none, several, or a list that could not be read whole, the note says so and names none.

That the payment carries the note is a fact of the Bitcoin ledger, what the note says its writer's word, the payment on the other chain a
fact there. That it is the one meant is an inference and said as one. No lead, amount or end changes. A forward trace that has
just finished goes on there by itself (ADR-0104); the way back starts only when it is pressed.

**Measured** (linking study, both rules fixed before the days were read). Backward, the rule above: 113 of 115 payments out right. Forward, with the
service's own median price of the day in place of the market's: the payment found for 279 of 289. The market's price is what this app can read, and its line, 10% below to
2.5% above, was set afterwards on those same days and then tested on others: on 17 and 18 December exactly one payment fitted for 255 of 263, on 19 and
20 December for 215 of 223. Payments that fit by chance were 0.3% on the second pair; the first pair missed its own line for chance, which was set wrongly (ADR-0147).
**Since the evening of 24 December 2026** all three addresses are silent, and for the eleven payments tried from 15:43 UTC that day on, no payout by the known wallets exists.

### 4.13 Possibly a deposit address, by who pays its fees (a note, never a stop)

A new account on Tron holds no TRX and cannot pay for a transaction. A company that gives its
customers deposit addresses therefore lends them energy, from a wallet of its own. Where that
wallet lends to one company's addresses and to nobody else's, an address it lent to is possibly
that company's too, **even before the money on it is moved on** (ADR-0150). Until then rule 15
sees nothing: it needs the sweep.

**The list** (`data/labels/list-035.toml`). A lender is
on it when, over all periods of blocks read together (39 periods, June 2023 to December 2026),
at least 95% of the addresses it lent to that pay USDT paid that company's wallets and nobody
else's. A row holds the wallet, its first and last day, the periods and the addresses, and **no
name**: the company is the one the lender's own labels name, all of them at Medium or above
naming one company (a wallet number after the name left out, §4.7). A lender without such a
label says nothing, so a name taken back by a later label takes the note along. Wallets that
send TRX for the fee instead are not on the list: an exchange's paying wallet sends TRX to
strangers too, and that looks the same on one page.

**Exact rule** (`ct_heuristics::fee_payer`). Of the newest page of the address's transactions
(at most 200, blocks after the as-of block left out), the *loans* are the
`DelegateResourceContract` transactions that succeeded, name the address as receiver and come
from a listed lender, not more than `FEE_LENDER_GRACE_DAYS` (180) days before its first or after
its last day. The *payees* are the addresses it paid USDT by a plain transfer of more than 0
that succeeded. The note is given when there is a loan, and

- all loans are by lenders of one company;
- no payee has a label that names another company;
- there are at most `FEE_PAYER_MAX_PAYEES` (10) payees: more is a paying wallet.

The confidence is High where the lender was seen in at least `FEE_LENDER_HIGH_PERIODS` (2)
periods, else Medium, and never above the lender's own label; of several loans the surest
counts. A loan by a wallet that is not on the list (a market) neither helps nor harms.

**When it is said** (`ct_service::fee_payer`): on a forward Tron trace, for the leads at an
address without any label whose category is none or "unknown service", that are not burned and
not at another start, taken together per address: those that hold at least
`FEE_PAYER_MIN_SHARE_PERCENT` (5%) of the traced amount, the largest first, at most
`FEE_PAYER_MAX_READS` (3), one request each. Where rule 15 or a label names the end, that name
stands and nothing is read. Where §4.7 names another exchange for the same address, this note is
dropped; where it names the same one, this note stands alone. A page that cannot be read gives
no note, and **silence is no finding**: the lender may only be missing from the list.

The claim is an inference (`service.fee_payer`), worded "possibly a deposit address of …". Where
the lender's label is a payment processor's or a wallet service's, it is "possibly a payment
address run with …": the shop behind it is not known. No lead, amount or end changes. The loan is
kept with the trace's facts (`AccountRecording::fee_loans`), and "Verify facts" reads the
transaction again: the lender, the receiver (both against the raw bytes) and that it took effect.
"Same lender" is no sign that two addresses have one owner, and "Are these wallets connected?"
does not use it.

**Measured** by the linking study on days it had not opened before (10 to 12 December 2026, the
lenders and the gas payers together): 299,472 addresses named as the company they then paid, 38
otherwise. The corrected rule for the list (95% over all periods together) was tested on 18
further periods: 26 lenders right, none wrong. The 180 days, the 10 payees and the 2 periods are
choices that only make the rule quieter; they were not measured.

## 5. Allocation in mixed wallets

When traced funds land in a wallet that also holds other money, which outgoing payments
carry the traced funds? Selectable rules:

| Rule | Meaning |
|---|---|
| **FIFO** | First in, first out |
| **LIFO** | Last in, first out |
| **Pro-rata (haircut)** | Each outgoing payment carries a proportional share |
| **Poison** | Every outgoing payment counts as fully tainted (upper bound) |
| **LIBR** | Lowest intermediate balance rule |

The default for automatic tracing is **pro-rata** (no single payment is overstated). On
Bitcoin every rule but pro-rata is planned; on Ethereum and Tron all five are implemented
(`ct_trace::account::allocate`, exact `u128` arithmetic with 256-bit intermediate products;
exact rules in §5.1).
On Bitcoin a transaction's traced amount is shared pro rata over its outputs (forward) or
its inputs (backward): each part is the amount traced into the transaction so far, times the
part's value, divided by the transaction's total, rounded down to the satoshi; a coin traced
in later adds only what it raises each part by. So no part is credited with more than its
coin's value, a transaction whose inputs are all traced passes on exactly its outputs'
values, and the order in which coins reach a transaction does not change what each part gets.
What rounding loses is counted as fees, so amounts can be a few satoshis below a coin's value
when only some of a transaction's inputs are traced.

Exactly, on Bitcoin, for each transaction the trace keeps *T*, the traced amount that has
entered it so far, over all parts and all traced coins (backward: over all its traced outputs
and branches). Let *W* be its total input value (at least 1). Forward the parts are its outputs
that are not OP_RETURN, backward its inputs, each with its value *w*; a part is owed
floor(min(*T*, *W*) × *w* ÷ *W*). When more traced funds enter, *T* grows and each part
receives what it is owed now less what it already received (never less than 0). Only a part
that receives more than 0 is passed on (forward an output's coin and edge; backward an
input's edge and share). The transaction's loss is *T* less everything owed: forward the
fee's share, any OP_RETURN value and rounding, backward only rounding. The report's fee
total is the sum of the losses as they stand: when *T* grows, the fee total takes the change
in the loss, which can also be a decrease. Backward, the traced outputs of a branch enter one
after another in the order they joined it, and an input's share for the branch is the sum of
what they raised it by. Three amounts are not shared this way and give nothing to fees: a
forward CoinJoin's matched change, kept per participant's input with *W* the input's value
and the change as the only part (§3.3); what enters a CoinJoin or a service (the whole rest of
the coin or branch is the lead); and a backward CoinJoin change, passed whole to its input. A
High Tx0's premix outputs are owed their parts as above, and the parts are added into one
lead. A continuation's share is spread over several seed outputs rounded down, with what that
leaves added to the first (§2, exact rules).

**The lower bound on Bitcoin** (`certain`, forward; ADR-0046). However the traced funds are
allocated, the other funds in a transaction (its inputs that are not sure traced funds) can make
up at most their own value of any one output, so at least *the output's value less the other
funds* of it is traced funds whatever the rule. A coin carries its `certain` part: a seed coin
all of its traced amount (none for a continuation, which carries no bound from the earlier
trace); every part it passes on gets its bound as below; merged parts of one coin add their
`certain` parts (at most the coin's amount). Exactly, per transaction, beside *T* the trace
keeps *S*, the `certain` parts of the coins that entered it so far (each coin's at most its
amount). With *W* and the parts as above, *O* = *W* − min(*S*, *W*). A part of value *w* is
bounded by min(*w* − *O* (at least 0), what the part has received so far); when more traced
funds enter, its coin gets the bound now less what the part's coins got as bound before (never
less than 0). Since every part's pro-rata share is at least its bound, the bound never exceeds
the amount. Other amounts take a part of a coin: a part of *a* sats of a coin with amount *A* and
`certain` *C* gets *a* − (*A* − *C*), at least 0. That is the rest that enters a forward
CoinJoin when no change of the coin is matched, a service's or endpoint's lead at the coin, funds
at rest, and branches not followed. Two places pass no bound (`certain` 0), because what follows
rests on more than the chain: a forward CoinJoin's matched change and, when a change is matched,
the rest that enters the mix (matching the change is an inference); and every output of a
Lightning channel close (§6; its balances can include payments made off-chain). A High Tx0's premix lead gets the sum of its premix outputs'
bounds. A lead's `certain` is the sum of its parts', at most its amount. Backward there is no
bound yet: a lead's `certain` is its amount when it is not mixed, else 0. At the end, a lead of
funds at rest or a branch not followed whose claim is the allocation inference
(`allocation.pro_rata`) and whose `certain` equals its amount (above 0) is a fact (Certain),
before the pass for unconfirmed transactions; other leads keep their claim and show
"at least `certain` whatever the rule". This is the usual case after **dust**: a 1,693-sat
input spent with a 74.99998307 BTC ransom leaves every output at least its value less 1,693
sats of ransom, whatever the rule.

The rule used is recorded with every trace. Under Poison, once other funds have been
counted as traced (they arrived while traced funds were held, or were held when traced
funds arrived), every later amount from that address is an upper bound, never a fact.

**Rule-independent lower bound (account chains).** However the rules disagree, a payment
can carry other funds only up to what the address could hold of them when it paid: that is
most if every earlier payment took the traced funds first. So at least *payment − the most
other funds it could have held* of each payment is traced funds under **every** rule
(`ct_trace::account::lower_bounds`; tested against all five rules). The bound is carried
from address to address on the certain parts only (the uncertain part of a traced inflow
counts as other funds), so it holds for the whole path. Backward, the least each source
must have paid into an outflow is found the same way, per source. A swap's output has no
bound (amounts after a swap are allocations, ADR-0012). Leads report it as `certain`:
- `certain` = amount: the amount is an on-chain fact whatever the rule. This is the usual
  case after **dust** from look-alike addresses (address poisoning): the few units cannot
  have replaced the traced funds. Funds at rest and branches not followed are then facts
  (Certain); identifications keep their own claim.
- 0 < `certain` < amount: the amount is an allocation; "at least `certain` of it whatever
  the rule" is shown next to it.
- `certain` = 0: nothing is certain (the other funds could have covered the whole payment).

### 5.1 Exact rules on account chains

All amounts are whole base units; every product is exact (256 bits wide) before it is divided,
and every division rounds down. Sums that would pass 2¹²⁸ − 1 (spam tokens) stop at 2¹²⁸ − 1.
These are all the sums of a trace: here, every rule's balance, holdings and other funds (Poison's
absorbed funds included), lots taken, held totals, shortfalls and end holdings, the lower bound's
*S* and *O*, and the weights' total *W* of Split and Apportion; in §4.5, a joined traced inflow's
or outflow's amount, seed equivalent and `certain` ("Reaching a key again"), an outflow's traced
amount *A* and equivalent *E* (rule 7), what a replay leaves held, its seed equivalent and a
key's part of `over_allocated` (rules 7 and 8), the sums of a hop-limit lead (rules 6 and 10)
and of an ending lead with what was sent on, traced back and held there (rule 9), what the
sources funded of an outflow (rule 10), a swap's sent and received sums (rules 16 and 17), a
bridge exit's traced part (rule 23), the missing amounts placing compares (rules 27 and 28) and a
merged unlisted-source lead's sums (rule 29), the fee and small-branch totals, the
total a report accounts for, and the graph's node and edge totals; and rule 15's balance, which instead makes the key
no deposit address. Placing's signed balance arithmetic (rule 28) stops at ±(2¹²⁷ − 1). Where *W* stopped there, Split's and Apportion's rounded parts are cut, first
to last, so that together they are at most *A* (each part at most what is left of *A* after the
parts before it), and only what is then left is handed out as the remainder. Below 2¹²⁸ nothing
changes.

**Two integer splits.**
- **Split** (dividing an outflow among what is held; backward, also the amount traced back of
  an outflow over what each source put into it): amount *A* over weights *w₁…wₙ* with total
  *W* (*A* ≤ *W*). Each part is *A* × *wᵢ* ÷ *W*, rounded down. The remainder goes to the
  parts in order of weight, largest first (of equal weights the first), each taking as much as
  it can without passing its own weight, until none is left. No part exceeds its weight.
- **Apportion** (sharing an amount over parts that need not add up to it: the seed's shares,
  seed equivalents): each part is *A* × *wᵢ* ÷ *W*, rounded down, and the
  whole remainder goes to the largest weight (of equal weights the first). If every weight is
  0, all of *A* goes to the first part.

**The replay.** A history replay is a list of events in order: inflows, each a traced inflow
(forward: one per matched or added traced inflow, §4.5 rule 5; backward: every incoming
transfer, each its own source) or other funds, and outflows (transfers and fees). Traced
inflows are numbered in key order forward and in history order backward; "first" and "latest"
below refer to that numbering. For each outflow the rule gives its part of each traced inflow
(only parts above 0 count), whether it is **mixed** (it left while the address also held other
funds, so its traced part is the rule's choice), and any **credit** it needed: an outflow
larger than everything held needs the difference as a credit the history lacks, added as
other funds just before it (one shortfall per step forward, §4.5 rule 11). At the end the rule
gives what each traced inflow still holds and whether that is mixed. Backward, a traced
outflow whose route order moves incoming transfers (§4.5, Terms) gets its parts, its mixing and
its bounds from a replay of its own with those transfers moved; every other outflow uses the
shared replay.

- **Pro rata.** Each traced inflow has a holding, the other funds one more. An inflow adds to
  its own. An outflow is mixed if some traced holding and the other funds are both above 0
  (after any credit); it is split (above) over the traced holdings in order, then the other
  funds, and each holding gives its part. The end is mixed if something traced and other funds
  are both held.
- **Poison.** Pro rata, except that other funds become traced on contact: a traced inflow takes
  every other fund held when it arrives into its holding; other funds arriving while any traced
  holding is above 0 join the largest traced holding (of equal ones the latest). Credits stay
  other funds. Once either has happened in a replay, every later outflow made while traced
  funds are held is mixed, and so is the end if traced funds are held. The amounts are upper
  bounds: they can add up to more than the traced funds.
- **FIFO / LIFO.** Every inflow above 0 is a lot, in arrival order: a traced inflow's lot or a
  lot of other funds. A credit is a lot of other funds added as the oldest. An outflow is mixed
  if lots of both kinds are held (after any credit); it takes from the oldest lot (FIFO) or the
  newest (LIFO), lot by lot, each traced lot giving its part. The end is mixed if lots of both
  kinds are left.
- **LIBR.** The balance and each traced inflow's holding. An inflow adds to the balance and to
  its holding. A credit raises the balance to the outflow. An outflow is mixed if the balance
  before it (after any credit) is above everything traced held and that is above 0. The balance
  then falls by the outflow; if what is traced held is now above the balance, the excess
  leaves, split (above) over the traced holdings. The end is mixed if something traced is held
  and the balance is above it.

**The lower bound** (`certain`; ADR-0012). The same events, each inflow counted as **sure** funds
and **other** funds: forward, a traced inflow's sure part is the lower of its `certain` and the
amount replayed for it, the rest of it is other funds, and other inflows are other funds;
backward, for one source, that source's inflow is sure and every other inflow other. Sure
funds *S* and other funds *O* start at 0. An inflow adds to both (bound 0). An outflow of *A*:
if *A* > *S* + *O*, *O* grows by the difference (a credit is other funds); the outflow's bound
is *A* − *O*, at least 0; then it is paid from sure funds first (the lower of *S* and *A*) and
the rest from other funds. The end's bound is the *S* left. So each bound is what must be
traced funds whatever the rule, and every rule's traced part is at least its bound.

## 6. Confidence

| Level | Meaning |
|---|---|
| Certain | On-chain fact |
| High | Deterministic protocol match or multiple strong signals agree |
| Medium | One strong signal, or several weak ones agree |
| Low | Weak or single weak signal; shown but never followed automatically |

A path's confidence is the **lowest** confidence of any hop on it.

**The stop level** (the trace's stop confidence: a label, shape or busy wallet ends a branch
only at or above it) is Medium wherever this text says "Medium by default". The app and the
command line always trace with Medium: neither offers a way to set another level. The field
exists in the trace settings (`stop_confidence`) so that the blind reference tests (ADR-0035
A.8) can try the rules at other levels; the rules for other levels are written down for them.

**Amounts after mixing are allocations, not facts.** On Bitcoin (account chains below), a
lead's amount is an on-chain fact only if the traced funds were never mixed with other funds on
the way (forward: every input of each transaction was a coin wholly made of traced funds that
were never mixed — a coin only partly traced, or a share after mixing, counts as other funds;
backward: every output with value was traced; fees are not other funds). A trace continued with
only part of an output starts as an allocation. After mixing, amounts are pro-rata shares: the
lead records the transaction where the funds were first mixed (`mixed_in`), shows "pro-rata
share", and a lead that would be a fact (funds at rest, not followed) becomes an inference
about the amount (Medium) whose evidence names that transaction. Forward, each lead also states
its `certain` part, the amount that is traced funds whatever the allocation (§5, "The lower
bound on Bitcoin"): shown as "at least …", a fact; when it is the whole amount, funds at rest
and branches not followed are facts again. Identifications (labels,
service and CoinJoin detection) keep their own confidence; the amount basis is shown next to
them.

**Account chains** (§4, exact rules §4.5). Every flow, small branch and lead records a mixing
point (`mixed_in`), the transaction the trace names for where its funds were mixed with other
funds, or nothing. An amount is an allocation under the rule (§5) when it has a mixing point
and not all of it is traced funds whatever the rule (`certain` below the amount); otherwise it
is a fact. An amount above its `certain` part always has a mixing point (the rules below make
sure of it), so above 0 an amount is a fact exactly when all of it is `certain`, mixed or not
(mixed only with dust, §5: the mixing point is still shown). An amount of 0 (seed equivalent
only) is a fact when it has no mixing point. The mixing point:
- **A payment** (forward): the mixing point of the first traced inflow in it (key order) that
  has one; else, if the payment is mixed under the rule (§5.1) or its sure part is below its
  traced amount (§4.5 rule 7), the payment's own transaction: the funds it carries were mixed
  by then, at the address that made it.
- **A source part** (backward): the traced outflow's mixing point; else, if that outflow is
  mixed under the rule, was paid from more than one source, or this part's `certain` is below
  its amount, the outflow's own transaction: mixed by then, at the address that made it.
- **A swap** (§4.5 rules 16 and 17): forward, the payment into the swap, the transfers it paid
  back and the traced inflows they become take the payment's mixing point (above) or, if it has
  none, the swap's transaction, so they always have one; backward, the transfers given for the
  swap and the traced outflows they become take the swapped traced outflow's mixing point or, if
  it has none, the swap's transaction. Their `certain` is 0 (a swap's output has no bound, §5),
  except the forward payment's own (§4.5 rule 7's *dC*): its amount stays a fact when all of it
  is `certain`, with the swap's mixing point shown.
- **Funds at rest:** the mixing point of the first held traced inflow (key order) that has one;
  else, if any outflow of the replay or the end is mixed under the rule, or the `certain` held is
  below the amount held, the transaction of the held traced inflow with the fewest hops at that
  step (of equal ones the first in key order; the first traced inflow below the hop limit, in
  key order, if none is held), which on the step that made the lead is the one whose route it
  took (§4.5 rule 8). The funds were mixed **in or after** that transaction (the replay does
  not name the moment).
- **Hop-limit and ending leads:** the first mixing point among their traced inflows (backward:
  traced outflows).
- A traced inflow or outflow keeps the first mixing point it gets, and so does a lead: a lead
  updated later that had none takes the new one, and if it was a fact (funds at rest, not
  followed) it becomes an allocation.

Claims: funds at rest and leads not followed (hop limit, budget, data error) are facts
(Certain) without a mixing point, else inferences about the amount (`allocation.<rule>`,
Medium); at the end, those whose amount is above 0 and all `certain` are facts again
(Certain), the mixing point still shown. The evidence of such an inference names the mixing point
without saying when the mixing happened (that depends on the kind of mixing point, above):
funds at rest, whether the step that made the lead or a later step gave it its mixing point,
"the traced funds were mixed with other funds (mixing point: transaction *m*); the amount
still held is their share under the *rule* rule", every other lead "the traced
funds were mixed with other funds (mixing point: transaction *m*); amounts are their share
under the *rule* rule" (*rule* as in `allocation.<rule>`). "Likely service (busy
wallet)" is an inference (Medium, `service.busy_wallet`) whatever the mixing. "Destroyed" and
"Newly issued" are facts about the burn or the issue; their amount is still an allocation by
the rule above, and the mixing point is shown next to them. "Credited without a transfer" is
an inference (Medium, `account.unexplained_credit`) with `certain` 0. Flows and small branches
carry no claim of their own: their amount is a fact or an allocation by the rule above.

**Exactly, on Bitcoin.** Every hop of a Bitcoin route is an on-chain fact under pro rata (each
output gets its share whatever change detection says; the change guess only names an edge
and decides peel steps), so a lead's confidence is its own claim's, lowered only by mixing
and by an unconfirmed route (§2, exact rules).
- Forward, a coin counts as wholly traced funds never mixed when it is a seed output of a
  trace that does not start mixed, or any output of a transaction that a part went through as
  an ordinary transaction (§2, exact rules, step 11) without mixing. This is decided as the
  trace goes, from what it has followed so far: an input whose own transaction no part has
  gone through yet counts as other funds at that moment, so the order of work matters. A part
  going through an ordinary transaction is mixed there unless it came unmixed and every input
  of the transaction is such a coin; a channel close (§3.3) always mixes. A part keeps the
  first mixing on its way (`mixed_in`: where it happened).
- Backward, a branch going back through an ordinary transaction is mixed there unless it came
  unmixed and every output of the transaction that is not an OP_RETURN and holds more than
  0 sats is among the branch's traced outputs as it is taken from the queue (a whole
  transaction traced back counts as all traced); a channel close always mixes.
- Neither a CoinJoin nor a service mixes what reaches it: their leads take the coin's or the
  branch's mixing. A CoinJoin's matched change is mixed in the CoinJoin, in both directions,
  since identifying it is an inference. A High Tx0's lead is mixed as an ordinary transaction
  would be there.
- A lead is mixed if its first part was, or becomes mixed when a later part is (§2, one lead
  per kind and place). When mixed, a fact (funds at rest, not followed, newly mined) becomes
  an inference about the amount ("allocation.pro_rata"), Medium, whose evidence names the
  transaction; an inference keeps its level and adds that evidence; a label's claim is
  unchanged. Edges and small branches carry their own mixing.
- The levels, then: funds at rest, not followed and newly mined are facts (Certain) unless
  mixed (Medium); funds at rest in an unconfirmed coin are Medium; a busy wallet is Medium or
  High (§3.3a); a service by shape has its shape's level; a mining pool payout High or Medium
  (§3.3); a CoinJoin its kind's level; a High Tx0 High. A lead reached through an unconfirmed
  transaction is at most Medium.

**Continuing a trace.** A continuation follows only the share the earlier trace carried
(`seed_share`), keeps its earlier mixing (`mixed_in`) and records the earlier trace's seed
(`continued_from`) so exports can be followed back to it; the record does not change what
is traced. Continuing from an address on the way uses the largest transfer into it
(forward) or out of it (backward); the UI says when other transfers would be separate traces.

## 7. Golden cases

`crates/ct-trace/tests/golden/` holds fund flows documented by US government sources,
replayed offline from recorded chain data on every test run:

| Case | Document | What the trace must reproduce | Verified against the document |
|---|---|---|---|
| Colonial Pipeline (2021) | Seizure affidavit 3:21-mj-70945-LB, ¶¶ 28–33 | every hop of the affidavit's trail to the FBI's "Subject Address", amounts to within fees | Yes: each address ends with the suffix the (redacted) affidavit prints |
| Silk Road "Individual X" (2020) | Forfeiture complaint 3:20-cv-07811-VC, ¶¶ 15–17 | 69,370 BTC → the two 2012 recipient addresses (47,458 / 22,013 BTC) | Yes: full addresses and amounts verbatim |
| Bitfinex hack (2016/2022) | Statement of facts 1:22-mj-00022-RMM, ¶¶ 4–6 | stolen coins → the 2022 seizure wallet, through the thief's own consolidations | Partly: hack and seizure confirmed, addresses not named (regression test for the dormancy rule) |
| Lazarus exchange hack (2018): peel chain | Forfeiture complaint 1:20-cv-00606, ¶¶ 44–45, Attachment A | Address B's 3,800 BTC peel chain → the VCE5 and VCE6 accounts (Defendant Properties 68, 59) and Address F (1,800 BTC) | Partly: the two accounts are the complaint's addresses; B and F are matched on chain by amount and time |
| Lazarus exchange hack (2018): regathering | Same, ¶ 44 | a funding coin of the 80-address transfer reaches Address B (regathering rule, not a service sweep) | Partly: the transaction matches ¶44's description (80 addresses, 3,800 BTC, 11 July 2018) |

Account chains (`tests/golden/account/`, recorded with `chaintrail eth|tron trace …
--no-labels --record`; the runner counts the seed amount at the seed address forward):

| Case | Document | What the trace must reproduce | Verified against the document |
|---|---|---|---|
| Exchange 10 hack (2019), Ethereum USDT | Forfeiture complaint 1:20-cv-02396 (D.D.C.), ¶¶ 50, 59, Attachment A | 194,591.33 USDT → Defendant Property 170 → DP171 (194,491.33; 100 went elsewhere), then a busy wallet | Yes: full addresses in Attachment A |
| Exchange 3 hack (2019), Ethereum YEE token | Same complaint, ¶ 35 | 4,342,294.43 YEE → DP5 → DP6 (a busy exchange wallet) | Yes: full addresses in Attachment A |
| SDNY Tether seizure (2025), Tron USDT, backward | Verified complaint, US v. All USD Tether held in ten TRON addresses, ¶ 51c | 12.5M USDT into TVmYF… traced back: 9M of it from the TWzSi… "Entity A" address through a pass-through | Partly: the complaint prints address prefixes; the full address is matched on chain |
| Hamas donations (2025), Tron USDT | Seizure affidavit, ¶ 76 | TP36's 43,700.50 USDT → about 23,600 to Binance user 419517072 (TP37) and about 20,000 to Binance user 128863638, both found as deposit addresses of one busy wallet, gas-funded by one wallet; after the look-alike dust, at least 23,605.965029 USDT to TP37 whatever the rule | Partly: TP35–37 are the affidavit's addresses; the second deposit address is matched by amount and time |

The first real Ethereum run found that a seed transfer was counted twice (token lists give
no position in the block); the first real Tron runs found that one rate-limited reply could
lose every branch. Both are fixed and covered by tests.

Each case file quotes the document and states exactly what is and is not verified.

## 8. Known limits

- **Monero, shielded Zcash:** not traceable. The trace records the entry point.
- **Off-chain exchanges / instant swappers:** the link between deposit and withdrawal is
  inside the service. Matching by amount and time is reported as *probable* at best.
- **Tron token histories cost extra requests on the free APIs:** TronGrid's TRC-20 lists
  give no block numbers, so the heights of incoming transfers come from Tronscan's transfer
  list (50 a request, about 1 a second) and, where Tronscan does not list them, one lookup
  each (about 2 a second). A first trace through busy Tron addresses can still take a
  minute or more; the local cache makes repeats instant.
- **Ether moved by contracts on Arbitrum One and OP Mainnet** (ADR-0026): the free source
  does not list internal transfers there. Each native history page is checked against the
  address's balance. Forward, an ordinary wallet's unlisted ether is placed by its balance at
  blocks (ADR-0026 point 9): split at the blocks of its own outflows and fees and of traced
  arrivals until each piece is a traced arrival or lies between them, where it counts as
  other funds. The branch stops ("Not followed", with how much and in which block or
  blocks) where unlisted ether shares a block with the wallet's own movement or a traced
  arrival, at contracts holding unlisted ether, and past 200 balance reads for one
  address (`MAX_BALANCE_READS`). Backward (ADR-0026 point 10), each placed piece is a source
  of its own (split also at the wallet's listed inflows, except under pro rata and poison):
  what a traced payment took from it is "Not followed" at the wallet, since who paid it is not
  listed; the listed sources are followed as usual. Tokens and Base are unaffected. Exact
  rules: §4.5 rules 27 to 29.
- **TRX through Tron's Bancor exchanges** (ADR-0039; 2018 to about 2020): TRX paid into or
  taken out of an exchange's pool (a creation, an injection, a withdrawal, or a sale of TRX or
  for TRX) has no address on its other side. The history states each one (amount, direction,
  exchange, transaction), read from the node; the branch stops at the address ("Not followed",
  with all of that said), forward and backward, whenever its native history up to the as-of
  block holds one, since what it held afterwards cannot be replayed from transfers. TRX paid for
  a TRC-10 token at its sale (`ParticipateAssetIssueContract`) is an ordinary transfer to the
  token's issuer, which the chain requires it to be. The TRC-10 tokens themselves are not traced.
- **Wallets that delegate their code (EIP-7702, Ethereum since May 2025) can stop a trace
  with a data error.** An address's ether history is checked complete by its nonce: the
  nonce rise over the window must equal the transactions it sent (ADR-0023). A wallet that
  has signed EIP-7702 authorizations has a nonce that also rose for each of them, and an
  authorization is not a transaction it sent (a sponsor's transaction can carry it), so the
  count cannot close. The reader then refuses the history ("… its history would be short"),
  and the branch ends there with that error: nothing wrong is reported, but such a wallet's
  ether cannot be traced through. "Verify facts" counts the nonce the same way and reports a
  gap. A rule that counts the authorizations is planned (ROADMAP); until then this is a gap,
  as the rollups' unlisted ether is (above). Token histories are unaffected.
- **Two internal ether transfers between the same two addresses in one Ethereum
  transaction** can be counted twice. The reader numbers a transaction's internal transfers
  in the order of the list it read them from: the transaction's own list for a lookup, the
  address's history for a history page, so one transfer can carry different numbers in the
  sender's and the recipient's history (§4 "Same transfer, two sources" says so for Tron; on
  Ethereum it happens only here). The replay's first pass pairs an inflow with the event of
  the same number; when the numbers differ, one inflow can take the other's event and the
  second is then added at its own position for its whole amount (§4.5, "Matching traced
  inflows to the history"), so the replay holds more at that address than arrived and, under
  pro rata, part of the traced ether is reported held at an address that sent it all on. It
  needs two internal transfers between the same pair in one transaction and another internal
  transfer in it that does not touch the address read. Numbering histories by the transaction's own order is planned (ROADMAP).
- **Account-chain balances the history does not show** (staking, rewards, Tether's
  destruction of frozen funds, which emits no transfer) appear as "Credited without a
  transfer" backward, or as a shortfall in the replay.
- **Traced funds going round inside one Tron transaction:** a transaction's incoming
  transfers are taken before its outgoing ones, and route order (§4) does not reorder within
  one transaction. Funds that leave an address and come back to it in the same transaction
  are therefore traced round again through the transfer that brought them. A transfer
  carries at most its own amount (§4.5), so the later rounds carry seed equivalent only (flows
  of amount 0, each with a mixing point): the leads still account for the whole seed
  equivalent, but their amounts can add up to less than the traced amount, and under some
  rules (LIFO) the rounds go on until the budget is used up ("Not followed: budget used up").
- **What the release gate's live checks leave out** (ADR-0035): the short-trace set runs with
  labels off and, on Ethereum and Tron, address checks off; the golden cases also run without
  labels. Neither covers the label rules, bridge deposits and arrivals, swaps, the rollups,
  Ethereum transactions before Byzantium, Tron transfers recorded without a result as starting
  points (they are still read and checked inside traces), or Bitcoin address counts below what
  the verifier can bound (it checks only that a recorded count is not above both hosts'). The
  account golden cases keep the address checks live.
- **On-demand analysis:** which addresses are one wallet's is judged from the payments that were
  read, not from the whole chain, so a wallet can look smaller than it is. This under-merges
  (safe) rather than over-merges (dangerous).

## Measured error rates

How each measured decision came out on cases whose truth a named source states, and which decisions nobody could
measure. A test recomputes every row from committed data. The rows are in
[tracing/ERROR_RATES.md](tracing/ERROR_RATES.md#measured-error-rates).
