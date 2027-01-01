# Tracing methodology

> **New here? Read [TRACING_SUMMARY.md](TRACING_SUMMARY.md) first:** two pages in plain words on what a
> trace states as fact, what it infers, and how sure it is.

What the engine does, how it decides, and how it reports uncertainty. This page has every rule in short, every
threshold, the confidence levels, the golden cases and the known limits. The exact wording of a rule is on the page
its section links to; where the two differ, the exact page is right.

| Page | What it holds |
|---|---|
| [tracing/EXACT_RULES_BITCOIN.md](tracing/EXACT_RULES_BITCOIN.md) | A Bitcoin trace step by step, exact enough to recompute a report |
| [tracing/EXACT_RULES_ACCOUNTS.md](tracing/EXACT_RULES_ACCOUNTS.md) | §4.5: the same for Ethereum, its rollups and Tron |
| [tracing/HEURISTICS_BITCOIN.md](tracing/HEURISTICS_BITCOIN.md) | §3 and labels in a trace: each Bitcoin rule exactly |
| [tracing/HEURISTICS_ACCOUNTS.md](tracing/HEURISTICS_ACCOUNTS.md) | §4 to §4.4: deposit addresses, swaps and bridges exactly |
| [tracing/NOTES_BESIDE_A_RESULT.md](tracing/NOTES_BESIDE_A_RESULT.md) | §4.6 to §4.13: what is said beside a result and never changes it |
| [tracing/AMOUNTS_AND_CONFIDENCE.md](tracing/AMOUNTS_AND_CONFIDENCE.md) | §5 to §6: how mixed money is shared out, and when an amount is a fact |
| [tracing/MEASURED.md](tracing/MEASURED.md) | What single rules did on days and addresses they were tried on |
| [tracing/ERROR_RATES.md](tracing/ERROR_RATES.md) | How often each measured decision was wrong; written by a test |
| [tracing/NAMES.md](tracing/NAMES.md) | Names given over whole traces against what court papers say; written by a test |

Code comments and decision records cite these pages as "TRACING.md" with a section number (§): start from the section
here. The app's glossary shows the same rules from `ct_trace::rules`, with the thresholds printed from
the code's constants (tests check the ids and the sections, not the wording).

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
| Steps from the start, unless set | 12 | `MAX_HOPS_FORWARD` | [ct-trace/report.rs](../crates/ct-trace/src/report.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Steps from the start of a trace back, unless set | 8 | `MAX_HOPS_BACKWARD` | [ct-trace/report.rs](../crates/ct-trace/src/report.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Transactions read, unless set | 150 | `MAX_TXS_FORWARD` | [ct-trace/report.rs](../crates/ct-trace/src/report.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Transactions read by a trace back, unless set | 100 | `MAX_TXS_BACKWARD` | [ct-trace/report.rs](../crates/ct-trace/src/report.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
| Transactions more for each payment after the first, traced together | 50 | `TXS_PER_FURTHER_START` | [ct-trace/report.rs](../crates/ct-trace/src/report.rs) | [Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md) |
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
| Deposit address named by a wallet with a High label: payments out that paid it, at least | 2 | `DEPOSIT_NAMED_BY_SPENDS` | [ct-trace/btc.rs](../crates/ct-trace/src/btc.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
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
| Busy address that hands everything on: spent outputs of its transactions, at least | 45% | `HANDED_ON_SPENT_FROM` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| The same, at most | 55% | `HANDED_ON_SPENT_TO` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| The same: payments out on its newest page, at least | 3 | `HANDED_ON_MIN_SPENDS` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| The same: of them to the company's account at another exchange, at least | 2 | `HANDED_ON_TO_ACCOUNT` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Busy address swept with others: payments out on its newest page, at least | 3 | `BUSY_SWEPT_MIN_SPENDS` | [ct-heuristics/btc/deposit.rs](../crates/ct-heuristics/src/btc/deposit.rs) | [§3.3a](#33a-service-detection-by-behaviour) |
| Wallet that pays in batches: coins one payment spends, at most | 3 | `BATCH_RUN_MAX_INPUTS` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: addresses one payment pays, change included, at least | 5 | `BATCH_RUN_MIN_OUTPUTS` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: the next payment follows within | 24 hours | `BATCH_RUN_WITHIN` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: payments read past the first, at most | 8 | `BATCH_RUN_STEPS` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: says nothing where this share of the amounts is equal, at least | 50% | `BATCH_RUN_EQUAL_PCT` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches: says nothing where this share of the addresses is of one type, at least | 98% | `BATCH_RUN_ONE_TYPE_PCT` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches, named by the payment that ends the run: share the change before it held, at least | 90% | `BATCH_END_CHANGE_PCT` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches, named by that payment: it follows within | 72 hours | `BATCH_END_WITHIN` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Wallet that pays in batches, not named by that payment: equal outputs in it, at least | 5 | `BATCH_END_EQUAL_OUTPUTS` | [ct-heuristics/btc/batch_chain.rs](../crates/ct-heuristics/src/btc/batch_chain.rs) | [§3.4b](#34b-a-wallet-that-pays-many-people-in-batches) |
| Change that comes home: coins the first payment spends, unless all are of one address, at most | 3 | `HOME_MAX_INPUTS` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: addresses the first payment pays, at least | 5 | `HOME_MIN_PAID` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: or it pays one address a whole number of | 100000 satoshis | `HOME_ROUND_UNIT` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: and its change then is no whole number of | 100 satoshis | `HOME_ODD_UNIT` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: such payments in a row, at most | 6 | `HOME_ROUND_RUN` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home, told by the fee rate: the next payment's differs by at most | 1% | `HOME_RATE_PERCENT` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| The same: the payment's fee rate, at least | 2 sat/vB | `HOME_RATE_LEAST` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| The same: coins in the payment that gathers it, at most | 100 | `HOME_RATE_GATHERS` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: the change is spent within | 48 hours | `HOME_SPENT_WITHIN` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: payments out of the change alone that are followed, at most | 12 | `HOME_RUN_STEPS` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: payments read that made the other coins, at most | 8 | `HOME_COINS_READ` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: one of them was made within | 72 hours | `HOME_COINS_WITHIN` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: answers read for one payment, at most | 120 | `HOME_READS` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
| Change that comes home: payments read in one trace, at most so many times its budget | 3 | `HOME_BUDGETS` | [ct-heuristics/btc/change_home.rs](../crates/ct-heuristics/src/btc/change_home.rs) | [§3.4c](#34c-the-change-comes-home) |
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
| Address histories more for each address paid after the first, traced together | 15 | `ADDRESSES_PER_FURTHER_START` | [ct-trace/account/report.rs](../crates/ct-trace/src/account/report.rs) | [§4](#4-ethereum-and-tron-account-heuristics) |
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
| Fees paid by a company's wallet: days a loan may lie outside its sightings, at most | 180 | `FEE_LENDER_GRACE_DAYS` | [ct-heuristics/fee_payer.rs](../crates/ct-heuristics/src/fee_payer.rs) | [§4.13](#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop) |
| Fees paid by a company's wallet: addresses the end paid, at most | 10 | `FEE_PAYER_MAX_PAYEES` | [ct-heuristics/fee_payer.rs](../crates/ct-heuristics/src/fee_payer.rs) | [§4.13](#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop) |
| Fees paid by a company's wallet, High: periods it was seen in, at least | 2 | `FEE_LENDER_HIGH_PERIODS` | [ct-heuristics/fee_payer.rs](../crates/ct-heuristics/src/fee_payer.rs) | [§4.13](#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop) |
| Fees paid by a company's wallet: share of the traced amount, at least | 5% | `FEE_PAYER_MIN_SHARE_PERCENT` | [ct-trace/rules.rs](../crates/ct-trace/src/rules.rs) | [§4.13](#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop) |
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
| Bridgers, an order on Tron: payment out after it, at most | 3 hours | `BRIDGERS_ORDER_AFTER` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers, an order on Tron: payment out under the least it states, at most | 10% | `BRIDGERS_ORDER_UNDER_PER_MILLE` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers, an order on Tron: payment out over it, at most | 3% | `BRIDGERS_ORDER_OVER_PER_MILLE` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers, backward: payment in before the payout's block, at most | 6 hours | `BRIDGERS_BACK_BEFORE` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers, backward: payment in after it, at most | 10 minutes | `BRIDGERS_BACK_AFTER` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Bridgers, backward: the stated amount, to one part in | 10,000 | `BRIDGERS_BACK_PART` | [ct-heuristics/bridgers.rs](../crates/ct-heuristics/src/bridgers.rs) | [§4.12](#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step) |
| Relay: every transaction looked through before the payment's block, paid on Ethereum | 10 seconds | `RELAY_BEFORE_ETHEREUM` | [ct-heuristics/relay.rs](../crates/ct-heuristics/src/relay.rs) | [§4.14](#414-a-payment-into-relay-the-number-both-chains-carry-a-note-never-a-step) |
| Relay: the same, paid on a rollup | 2 seconds | `RELAY_BEFORE_ROLLUP` | [ct-heuristics/relay.rs](../crates/ct-heuristics/src/relay.rs) | [§4.14](#414-a-payment-into-relay-the-number-both-chains-carry-a-note-never-a-step) |
| Relay: after it, where Ethereum is on either side | 36 seconds | `RELAY_AFTER_ETHEREUM` | [ct-heuristics/relay.rs](../crates/ct-heuristics/src/relay.rs) | [§4.14](#414-a-payment-into-relay-the-number-both-chains-carry-a-note-never-a-step) |
| Relay: after it, from a rollup to a rollup | 6 seconds | `RELAY_AFTER_ROLLUP` | [ct-heuristics/relay.rs](../crates/ct-heuristics/src/relay.rs) | [§4.14](#414-a-payment-into-relay-the-number-both-chains-carry-a-note-never-a-step) |
| Relay: what reached the payer's own address, read from before the payment's block | 60 seconds | `RELAY_OWN_BEFORE` | [ct-heuristics/relay.rs](../crates/ct-heuristics/src/relay.rs) | [§4.14](#414-a-payment-into-relay-the-number-both-chains-carry-a-note-never-a-step) |
| Relay: the same, until after it | 600 seconds | `RELAY_OWN_AFTER` | [ct-heuristics/relay.rs](../crates/ct-heuristics/src/relay.rs) | [§4.14](#414-a-payment-into-relay-the-number-both-chains-carry-a-note-never-a-step) |
| The payer's own address on another chain: before the payment, at most | 30 seconds | `OWN_ADDRESS_BEFORE` | [ct-heuristics/own_address.rs](../crates/ct-heuristics/src/own_address.rs) | [§4.15](#415-likely-moved-on-to-the-payers-own-address-on-another-chain-a-note-never-a-step) |
| The same: after it, at most | 3600 seconds | `OWN_ADDRESS_AFTER` | [ct-heuristics/own_address.rs](../crates/ct-heuristics/src/own_address.rs) | [§4.15](#415-likely-moved-on-to-the-payers-own-address-on-another-chain-a-note-never-a-step) |
| The same: like receipts counted, either side | 3660 seconds | `OWN_ADDRESS_AROUND` | [ct-heuristics/own_address.rs](../crates/ct-heuristics/src/own_address.rs) | [§4.15](#415-likely-moved-on-to-the-payers-own-address-on-another-chain-a-note-never-a-step) |
| The same: what arrived, as a part of what was paid, at least | 80% | `OWN_ADDRESS_LEAST` | [ct-heuristics/own_address.rs](../crates/ct-heuristics/src/own_address.rs) | [§4.15](#415-likely-moved-on-to-the-payers-own-address-on-another-chain-a-note-never-a-step) |
| The same: at most | 110% | `OWN_ADDRESS_MOST` | [ct-heuristics/own_address.rs](../crates/ct-heuristics/src/own_address.rs) | [§4.15](#415-likely-moved-on-to-the-payers-own-address-on-another-chain-a-note-never-a-step) |
| The same: payments worth at least | $50 | `OWN_ADDRESS_MIN_DOLLARS` | [ct-heuristics/own_address.rs](../crates/ct-heuristics/src/own_address.rs) | [§4.15](#415-likely-moved-on-to-the-payers-own-address-on-another-chain-a-note-never-a-step) |
| The same: "likely" from a chance of | 95% | `OWN_ADDRESS_LIKELY` | [ct-heuristics/own_address.rs](../crates/ct-heuristics/src/own_address.rs) | [§4.15](#415-likely-moved-on-to-the-payers-own-address-on-another-chain-a-note-never-a-step) |
| The same: "possibly" from a chance of | 80% | `OWN_ADDRESS_POSSIBLY` | [ct-heuristics/own_address.rs](../crates/ct-heuristics/src/own_address.rs) | [§4.15](#415-likely-moved-on-to-the-payers-own-address-on-another-chain-a-note-never-a-step) |
| An account without a name: payments read each way, at most | 1000 | `WHOSE_PAYMENTS_READ` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same on Tron, in USDT | 200 | `WHOSE_PAYMENTS_READ_TRON` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: of a coin paid out, to the one service, at least | 99% | `WHOSE_TO_SERVICE_PERCENT` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: of what came in, paid on, at least | 90% | `WHOSE_PASSED_ON_PERCENT` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: a dollar token never paid on, at most | $100 | `WHOSE_LEFT_DOLLARS` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: "likely" from payments on of | 2 | `WHOSE_LIKELY_PAYMENTS` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: a coin may have stayed from payments on | 3 | `WHOSE_PAYMENTS_DESPITE_STUCK` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: payments of other tokens, at least | 2 | `WHOSE_TOKEN_PAYMENTS` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: or, where no other named service is paid, at least | 10 | `WHOSE_TOKEN_PAYMENTS_MANY` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: and of all payments of other tokens then, at least | 40% | `WHOSE_TOKEN_MANY_PERCENT` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: contracts it called, asked as tokens, at most | 50 | `WHOSE_TOKENS_ASKED` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: wallets a customer's deposit address pays, at most | 7 | `WHOSE_WALLETS_PAID_MOST` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same: what came in from the service itself, at most | 10% | `WHOSE_FROM_SERVICE_PERCENT` | [ct-heuristics/whose.rs](../crates/ct-heuristics/src/whose.rs) | [§4.16](#416-whose-customers-deposit-address-an-account-likely-is-on-its-page) |
| The same, a company's own wallet: newest payments read, each way | 1000 | `OWN_PAYMENTS_READ` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: addresses that paid it, at least | 10 | `OWN_PAYERS_LEAST` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: of them asked what else they paid, at most | 16 | `OWN_PAYERS_ASKED` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: newest payments read of each | 100 | `OWN_PAYER_PAYMENTS` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: a payer's payment, at least | $10 | `OWN_LEAST_DOLLARS` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: or in ether, at least | 0.003 ETH | `OWN_LEAST_WEI` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: a deposit address pays, at most | 3 addresses | `OWN_PAYER_PAYS_MOST` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: such payers that also paid the company, at least | 2 | `OWN_PAYERS_AGREE` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: of all that point to a company, the one, at least | 90% | `OWN_ONE_COMPANY_PERCENT` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: money one way only, recipients, at least | 20 | `OWN_RECIPIENTS_LEAST` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: of the worth it paid, to the one exchange, at least | 5% | `OWN_TO_EXCHANGE_PERCENT` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: and in dollars, at least | $1000 | `OWN_TO_EXCHANGE_DOLLARS` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
| The same: ether weighed beside dollars at | $3000 | `OWN_ETHER_DOLLARS` | [ct-heuristics/own_wallet.rs](../crates/ct-heuristics/src/own_wallet.rs) | [§4.17](#417-whose-own-wallet-an-account-likely-is-on-its-page) |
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
  arrived after the trace read the address: "Check secondary source" says so in a note, never as a wrong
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

- A labelled address **stops** the trace if its category is an endpoint (above) and its confidence is at least the stop
  level (Medium). A weaker label is listed as passed through.
- The address of a perpetrator, an individual (sanctioned or not) or one named in a forfeiture case is **followed
  through**, however busy it is. A sanctioned company stops the trace. A listed person's deposit address at a service goes by the
  service's label and stops it (ADR-0165).
- A gathering or payout by shape is **named** from labels on addresses of the same wallet; where at least half of the
  input addresses are ones followed through, it is that person's own and is followed.
- A deposit the service spent in somebody else's payout ends at the deposit address, told by the service's change
  address (ADR-0125, ADR-0149).
- Of several labels the strongest wins; at equal confidence a sanctions list's comes first, then the user's own.

Exactly: [Labels during a trace](tracing/HEURISTICS_BITCOIN.md#labels-during-a-trace).

### Exact rules for a Bitcoin trace

These rules are precise enough to recompute a Bitcoin report from the data the trace read: the start, the order of
work, every kind of end, and the two passes at the end. They are in
[tracing/EXACT_RULES_BITCOIN.md](tracing/EXACT_RULES_BITCOIN.md#exact-rules-for-a-bitcoin-trace).

## 3. Bitcoin (UTXO) heuristics

Each heuristic gives a level (Certain, High, Medium or Low) and its evidence in words. All of them exactly:
[tracing/HEURISTICS_BITCOIN.md](tracing/HEURISTICS_BITCOIN.md).

### 3.1 Common-input ownership (clustering)
Coins spent together in one transaction are usually one wallet's. Not used for transactions that look like CoinJoins.
[Exactly](tracing/HEURISTICS_BITCOIN.md#31-common-input-ownership-clustering).

### 3.2 Change detection
Which output of a payment returns to the sender? Four signals vote: an address used again (0.95), the same script type as every input (0.70),
the only amount that is not round (0.65), the only amount below the smallest input (0.55). Votes for different outputs
always end as Low. A score card fitted on real payments (ADR-0123) can confirm, replace or silence that guess. A guess
only names the "change" edge and decides peel steps (§3.4): every output of an ordinary transaction is followed whatever it says.
[Exactly](tracing/HEURISTICS_BITCOIN.md#32-change-detection).

### 3.3 CoinJoin detection
Four shapes of a payment several people mixed together stop the branch: Whirlpool-style (High), WabiSabi (High), chip
split (Medium), and generic equal outputs as JoinMarket and Wasabi 1.x make (Medium, High with 5 or more equal). The lead says "Likely mixed in …". The
same section has Whirlpool's preparing transaction (Tx0), change matched inside a CoinJoin by arithmetic, likely
Lightning channel closes (amounts after one are allocations) and mining pool payouts.
[Exactly](tracing/HEURISTICS_BITCOIN.md#33-coinjoin-detection).

### 3.3a Service detection by behaviour
A service nobody named is told by what it does. The trace stops at a gathering of 50 or more input addresses into few recipients, a payout to
50 or more addresses (100: High), or an address with 1,000 transactions and 100 spent outputs (10,000 and 1,000: High). Three rules say a
gathering is one owner's instead, so it is followed: coins that lay still for more than 90 days, coins that came out of CoinJoins, and coins one
address had funded. A deposit address is told from one page of its own history: many payers, each payment swept on
within 14 days together with other addresses, never with change back. A busy address that hands every payment on, whole and alone, to a
company's own account at another exchange is that company's deposit address too (ADR-0195), and so is one whose payments out are sweeps with other
addresses of one company (ADR-0201). Coins spent together with such an account are the other
exchange's, which holds its keys.
[Exactly](tracing/HEURISTICS_BITCOIN.md#33a-service-detection-by-behaviour).

### 3.3b The wallet that spent the coin
Where a coin nobody names is spent together with an address of a service or a busy wallet, and that address is paid back, the coin was already
in that wallet: the trace ends there and not at whoever the wallet paid (ADR-0139). Forward, a label on another input
address is enough without a payment back (ADR-0140). Medium at most, and never where a sign shows that several parties built the transaction.
[Exactly](tracing/HEURISTICS_BITCOIN.md#33b-the-wallet-that-spent-the-coin).

### 3.4 Peel chains
A large coin pays one small amount and keeps the change, again and again. The trace follows the change without counting
hops, up to 250 steps outside the budget; every payment peeled off is followed as a branch. A peel step has at most two inputs, two outputs, and
a change of at least five times the payment. [Exactly](tracing/HEURISTICS_BITCOIN.md#34-peel-chains).

### 3.4a Possibly a service's payout chain (a note, never a stop)
A run of at least 4 one-coin payments within an hour of each other at one fee rate can be a service paying its customers, or one holder
paying by script. It is said beside the result with both readings, always Low, where at least 5% of the traced amount went through it.
[Exactly](tracing/HEURISTICS_BITCOIN.md#34a-possibly-a-services-payout-chain-a-note-never-a-stop).

### 3.4b A wallet that pays many people in batches
Some companies pay a few customers at a time, each payment out of the last one's change. Such payments are added up: at 50 or more
different receivers, each within 24 hours of the last, the trace ends there, Medium, forward only (ADR-0156). A guard keeps
out what looks like one person dividing their own money.
[Exactly](tracing/HEURISTICS_BITCOIN.md#34b-a-wallet-that-pays-many-people-in-batches).

### 3.4c The change comes home
Some exchanges spend a customer's deposit alone on other customers, so nothing beside it names them. The change of that payment goes to a new
address, and the wallet's next payment gathers it with the company's other coins. From there the trace names the wallet and ends: "Likely ‹service›:
the change went to its wallet", at most Medium, forward only (ADR-0181). It also holds where the deposit is first moved whole into a new address, or spent beside
the change of such a payment (ADR-0195), or alone on one customer who is paid a round amount: the uneven rest is the change then, or the one
amount that the wallet spends next at the same fee rate (ADR-0198).
[Exactly](tracing/HEURISTICS_BITCOIN.md#34c-the-change-comes-home).

### 3.5 Are these wallets connected?
A page of its own that compares 2 to 20 addresses and changes no trace. One key behind both is High; spent together, the change of one's payment, and
handed back in the same block are Medium; emptied together, one paid the other, and both paid one address are Low and join nobody alone. Links
can be looked for through other wallets, up to 3 steps and 60 wallets unless set otherwise. On Ethereum and Tron only dealings
are listed, except one Tron key that signed for two accounts (High). It never says "not connected".
[Exactly](tracing/HEURISTICS_BITCOIN.md#35-are-these-wallets-connected).

### 3.6 Named by a company's key
Some services put one key of their own into every shared-signature address they give out. The first payment out shows
the keys, and a listed one names the address (ADR-0132): Medium where nobody can pay out without the service, else Low.
[Exactly](tracing/HEURISTICS_BITCOIN.md#36-named-by-a-companys-key).

### 3.7 Named by the same key on another chain
One private key makes one address on Ethereum, one on Tron and five on Bitcoin. A service's label on one of them names the others
(ADR-0133), as sure as that label; one from Tron counts for Medium at most.
[Exactly](tracing/HEURISTICS_BITCOIN.md#37-named-by-the-same-key-on-another-chain).

### 3.8 A swap network's vault, by the notes in its own payments
THORChain and networks built like it write into every payment which payment it answers. An address with at least 10 such payments on
the page read is a vault (ADR-0148): the trace ends there, a bridge, always Medium.
[Exactly](tracing/HEURISTICS_BITCOIN.md#38-a-swap-networks-vault-by-the-notes-in-its-own-payments).

## 4. Ethereum and Tron (account) heuristics

For every address and asset reached, the address's history is read oldest first and replayed with the traced money marked in it. Each
payment and fee is split into a traced and an untraced part by the trace's allocation rule (§5). An amount is a fact
where only traced money can have paid it. The trace ends at labels that stop, at contracts (their money is pooled; a
Safe wallet is followed), at busy addresses (1,000 transactions or transfers: Medium; 10,000: High), at deposit
addresses, and where tokens are issued or destroyed. Arbitrum One, OP Mainnet and Base are traced like Ethereum, with the limits in
§8. [Exactly](tracing/HEURISTICS_ACCOUNTS.md#4-ethereum-and-tron-account-heuristics).

### 4.1 Deposit-address detection
An address that receives from others and sends everything (at most 1% left) to one custodial or busy wallet is a deposit address at that
service: Medium; High with 3 or more sweeps from 2 or more senders, or where the collecting wallet paid its first fee money. On Ethereum a labelled service's
sweep may also leave an exact round sum for later fees, at most 0.05 ETH (ADR-0173; Medium at most). The end is at the deposit address. [Exactly](tracing/HEURISTICS_ACCOUNTS.md#41-deposit-address-detection).

### 4.1a Deposit contracts known by their code
Services make all their customers' deposit contracts on Ethereum with one code. A contract with a listed code is a deposit
address of the service that such contracts pay (ADR-0127), Medium at most.
[Exactly](tracing/HEURISTICS_ACCOUNTS.md#41a-deposit-contracts-known-by-their-code).

### 4.2 Other links
Who paid a new wallet's first fee, who made a contract, and approvals given to one spender are shown as links.
[Exactly](tracing/HEURISTICS_ACCOUNTS.md#42-other-links).

### 4.3 Value through DeFi
A swap in one transaction continues in what came back, shared out by worth as far as it is known without a price; amounts
after it are allocations. A swap paid out to another address ends at the contract, and who got the money is said beside the end.
[Exactly](tracing/HEURISTICS_ACCOUNTS.md#43-value-through-defi).

### 4.4 Bridge deposits and withdrawals
A deposit into a labelled bridge is matched to the bridge's own record in the same transaction: same bridge, asset, amount and
depositor, never by amount and time across transactions. Where two records could be meant, or one record could be of two payments, none is chosen. The recipient and amount are facts. The arrival is read
for OP Mainnet, Base, Arbitrum One ether and Circle's CCTP, and withdrawals to Ethereum are followed to their finalization.
[Exactly](tracing/HEURISTICS_ACCOUNTS.md#44-bridge-deposits-and-withdrawals).

### 4.5 Exact rules for reproducing an account trace

These rules give the report of an Ethereum, rollup or Tron trace exactly, without the engine's code. Rules cited as
"§4.5 rule *N*" are the numbered rules of
[tracing/EXACT_RULES_ACCOUNTS.md](tracing/EXACT_RULES_ACCOUNTS.md#45-exact-rules-for-reproducing-an-account-trace).

### 4.6 Look-alike addresses (address poisoning)
Two addresses that share their last 4 characters, and 7 at both ends together on Ethereum (4 on Tron), are named as a pair. That they
look alike is a fact; that one is a trap is always "possibly" (Low). No trace changes.
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#46-look-alike-addresses-address-poisoning).

### 4.7 Possibly an address at a named exchange (a note, never a stop)
Where a busy wallet nobody names sent at least 3 payments, and at least 90% of what it paid out, to wallets one exchange
lists as its own, that is said beside the result (ADR-0100). Always Low; the end stays "owner unknown".
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#47-possibly-an-address-at-a-named-exchange-a-note-never-a-stop).

### 4.8 A payment into THORChain: the network's record, and what the other chain shows (a note, never a step)
The network's own record says what was paid out for the payment in, and that payment is then read on the other chain. The
trace itself does not change; a new one can go on from there (ADR-0104).
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#48-a-payment-into-thorchain-the-networks-record-and-what-the-other-chain-shows-a-note-never-a-step).

### 4.9 A payment into NEAR Intents: the ledger it settles on, and what the other chain shows (a note, never a step)
The payment's credit is found on NEAR's public ledger and followed to the withdrawal, as long as the account holds no other money (ADR-0125).
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#49-a-payment-into-near-intents-the-ledger-it-settles-on-and-what-the-other-chain-shows-a-note-never-a-step).

### 4.10 A payment into FixedFloat or SideShift: the payment out possibly made for it (a note, never a step)
No ledger joins the two payments, so amount, rate and time are weighed, and one payment out is named only where its chance is 95% or
more (ADR-0134). Medium at most, always "possibly", with the chance.
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#410-a-payment-into-fixedfloat-or-sideshift-the-payment-out-possibly-made-for-it-a-note-never-a-step).

### 4.11 A payment into SideShift in the service's own list of swaps (a note, never a step)
Where the saved copy of SideShift's public list has no hole around the payment and exactly one swap of exactly its amount, that row says what
came out (ADR-0143). It is asked before §4.10 and corrects it.
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#411-a-payment-into-sideshift-in-the-services-own-list-of-swaps-a-note-never-a-step).

### 4.12 A payment into Bridgers, or out of it: the payment's own note, and what the other chain shows (a note, never a step)
The Bitcoin payment itself says what to pay and to whom. The payment on the other chain is named where exactly one fits (ADR-0147). The service's
Bitcoin wallets are silent since 24 December 2026. On Tron the order a payment writes into the ledger says the same, and the payment out is named by the
order's own amount (ADR-0177).
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#412-a-payment-into-bridgers-or-out-of-it-the-payments-own-note-and-what-the-other-chain-shows-a-note-never-a-step).

### 4.13 Possibly a deposit address, by who pays its fees (a note, never a stop)
On Tron a company lends its deposit addresses the energy for their fees. A loan from a wallet that lends to one company's addresses only says an
address is possibly that company's, before its money moves on (ADR-0150).
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#413-possibly-a-deposit-address-by-who-pays-its-fees-a-note-never-a-stop).

### 4.14 A payment into Relay: the number both chains carry (a note, never a step)
Relay's contract gives every payment in a number of 32 bytes, and the transaction that pays out for it ends with the same one. So the payment out is known as a
fact, whomever it went to (ADR-0180).
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#414-a-payment-into-relay-the-number-both-chains-carry-a-note-never-a-step).

### 4.15 Likely moved on to the payer's own address on another chain (a note, never a step)
Most people bridge to themselves. Where a trace ends at a bridge, swap service or contract the app cannot read, and the payer's own address got nearly the
same worth on another chain at about the same time, the note names it as "likely" or "possibly", never as a fact (ADR-0184).
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#415-likely-moved-on-to-the-payers-own-address-on-another-chain-a-note-never-a-step).

### 4.16 Whose customer's deposit address an account likely is (on its page)
The page of an account on Ethereum, Arbitrum One, Base or Tron no label names asks where its money goes on. Where all of it goes to one service's own wallets, it says
"Likely a customer's deposit address at X", or "Possibly" after a single payment into a wallet that others than deposit addresses pay too, or where the service's wallet is itself only possibly named; otherwise the owner is unknown (ADR-0190).
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#416-whose-customers-deposit-address-an-account-likely-is-on-its-page).

### 4.17 Whose own wallet an account likely is (on its page)
An account without a name on Ethereum, Arbitrum One or Base that is no customer's deposit address (§4.16) is asked two things: which companies' wallets its payers also paid, where it has many, and which
exchange's wallets it pays and is paid by. Where that is one company, the page says "Likely a wallet of X"; otherwise the owner is unknown (ADR-0197).
[Exactly](tracing/NOTES_BESIDE_A_RESULT.md#417-whose-own-wallet-an-account-likely-is-on-its-page).

## 5. Allocation in mixed wallets

When traced money lands in a wallet that also holds other money, a rule decides which payments carry it: **pro rata**
(each payment a proportional share; the default, and the only one on Bitcoin), and on Ethereum and Tron also **FIFO**, **LIFO**, **poison** (every
payment fully tainted, an upper bound) and **LIBR** (lowest intermediate balance). The rule used is recorded with every trace.

Whatever the rule, other money can cover a payment only up to what the wallet held of it. The rest is traced money for sure: `certain`, shown as "at
least …". Where that is the whole amount, as after a speck of dust, the amount is a fact.
[Exactly](tracing/AMOUNTS_AND_CONFIDENCE.md#5-allocation-in-mixed-wallets).

### 5.1 Exact rules on account chains
All arithmetic is on whole base units, exact before each division, rounded down. The two integer splits, the replay under each of the five rules and the lower
bound: [exactly](tracing/AMOUNTS_AND_CONFIDENCE.md#51-exact-rules-on-account-chains).

## 6. Confidence

| Level | Meaning |
|---|---|
| Certain | On-chain fact |
| High | Deterministic protocol match or multiple strong signals agree |
| Medium | One strong signal, or several weak ones agree |
| Low | Weak or single weak signal; shown but never followed automatically |

A path's confidence is the **lowest** confidence of any hop on it. A label, shape or busy wallet ends a branch from
Medium up (the stop level; the app and the command line offer no other).

**Amounts after mixing are allocations, not facts.** An amount is a fact while the traced money never met other money, or where all of it is
`certain` (§5). Otherwise the lead names the transaction where the mixing happened (`mixed_in`) and says "pro-rata share". Who holds an address keeps its own
confidence, beside the amount's. A lead reached through an unconfirmed Bitcoin transaction is at most Medium.
[Exactly, for each chain and each kind of lead](tracing/AMOUNTS_AND_CONFIDENCE.md#6-confidence).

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

Each case file quotes the document and states exactly what is and is not verified.

## 8. Known limits

- **Monero, shielded Zcash:** not traceable. The trace records the entry point.
- **Off-chain exchanges / instant swappers:** the link between deposit and withdrawal is
  inside the service. Matching by amount and time is reported as *probable* at best.
- **Tron token histories cost extra requests on the free APIs:** TronGrid's TRC-20 lists
  give no block numbers. They come from the times and a built-in calendar of Tron's blocks (ADR-0179);
  past its end, from the node's block headers. A first trace through busy Tron addresses can still take a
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
  ether cannot be traced through. "Check secondary source" counts the nonce the same way and reports a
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
