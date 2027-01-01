# The Rust side: where things are

What each crate is for is in [ARCHITECTURE.md](../docs/ARCHITECTURE.md#crates), with the rules file by file. This page is
the finer map, by subject, for whoever changes something. The why is in the decision record of the number given.
A new file worth finding gets a row here; CI fails when a named file is gone.

## Reading the chains (`ct-providers`)

| Subject | Files | ADR |
|---|---|---|
| Ethereum and rollup histories, paging, nonce check; no `eth_getLogs` (10 blocks at most) | `alchemy.rs`, `alchemy/reads.rs`, `network.rs`, `evm.rs` | 0023, 0026 |
| WETH wraps; rows of replaced blocks | `alchemy/weth.rs`, `alchemy/replaced.rs` | 0021, 0029 |
| Contract and method names | `sourcify.rs` | 0024 |
| Bridge deposits from receipts, a file per bridge | `bridges.rs`, `bridges/zksync.rs`, `bridges/hop.rs`, `bridges/synapse.rs`, `bridges/wormhole.rs`, `alchemy/zk_chains.rs`, `alchemy/synapse.rs`, `alchemy/wormhole.rs` | 0025, 0028, 0030 to 0033 |
| Arrivals on the rollups; withdrawals and their finalization | `alchemy/arrivals.rs`, `withdrawals.rs`, `alchemy/finalizations.rs` | 0026, 0027 |
| Circle's CCTP | `bridges/cctp.rs`, `alchemy/cctp.rs` | 0117 |
| Ethereum's backup, since January 2024 only: Alchemy's list made from Blockscout's | `blockscout.rs` | 0193 |
| Tron; block heights from times; who signed | `trongrid.rs`, `trongrid/blocks.rs`, `trongrid/counts.rs`, `trongrid/node.rs`, `trongrid/slots.rs`, `trongrid/signer.rs`, `trongrid/loans.rs` | 0020, 0039, 0121, 0150, 0179 |
| Relay's payments and their answers, by call data | `alchemy/relay.rs` | 0180 |
| Issuer freeze lists | `alchemy/freezes.rs`, `trongrid.rs` | 0051 |
| Bitcoin: two Esplora hosts, reading ahead, payments between two times | `esplora.rs`, `bitcoin.rs`, `ahead.rs`, `esplora/between.rs`, `esplora/raw_block.rs` | 0113, 0119, 0134, 0194 |
| Account traces: reading ahead | `account_ahead.rs` | 0160 |
| Swap services' own records | `thornode.rs`, `near.rs`, `saved_swaps.rs` | 0104, 0125, 0143 |
| Prices | `prices.rs`, `coin_price.rs` | 0134, 0164 |
| The one HTTP client: pace per host, keys in headers, proxy | `http.rs` | 0020 |
| Several sources of one answer, giving one up soon; a list of the requests sent | `race.rs`, `bitcoin.rs`, `requests.rs` | 0155, 0185, 0060 |
| What our tools may use of the shared keys (a new tool calls `allowance::watch` first) | `allowance.rs` | |
| Damaged answers for the tests (a new reader or checker gets its line in both `tests/damaged_answers.rs`) | `damage.rs` | 0118 |

## Following the money (`ct-trace`, with the rules in `ct-heuristics`)

| Subject | Files | ADR |
|---|---|---|
| Bitcoin engine | `ct-trace/src/btc.rs`, `btc/forward.rs`, `btc/backward.rs`, `btc/ahead.rs` | |
| Account engine: per-key state never missing, one file per concern | `account/engine/mod.rs`, `engine/state.rs`, `engine/reads.rs`, `engine/leads.rs`, `engine/forward.rs`, `engine/deposit.rs`, `engine/backward.rs`, `engine/finish.rs`, `engine/replay.rs`, `engine/ahead.rs` | 0012, 0094 |
| Several starts, one accounting (`Seed::Several`, `AccountSeed::more`, `StopReason::AtStart`) | `btc.rs`, `account/engine/mod.rs` | 0095 |
| Whether a result's amounts add up | `sums.rs` | 0088 |
| Rules in words (`rules.json`); every threshold | `rules.rs`, `thresholds.rs` | 0036 |
| Change: signals, then the score card; reads only what a guess hangs on | `btc/change.rs` in both crates, `btc/change_card.rs` | 0123 |
| Deposit forwarding on Bitcoin | `ct-heuristics/src/btc/deposit.rs` | 0045, 0159 |
| The wallet a coin was already in; the start's own sweep | `label.same_wallet`, `start_wallet_named` in `ct-trace/src/btc.rs` | 0105, 0139, 0140, 0162 |
| Named by a key in the script; by one key on several chains | `btc/company_key.rs`, `ct-trace/src/btc/keys.rs`, `one_key.rs`, `ct-trace/src/same_key.rs` | 0132, 0133 |
| Deposit contracts by their code | `account/deposit_code.rs` | 0127 |
| Change that comes back to a company | `change_to_service` in `btc.rs` | 0149 |
| A wallet paying many in batches | `btc/batch_chain.rs`, `btc/batches.rs` | 0156 |
| A wallet named by where its change went | `btc/change_home.rs` in both crates, `btc/rest_home.rs` in ct-trace | 0181, 0197 |
| A swap network's vault | `btc/swap_vault.rs` | 0148 |
| Ether the rollups do not list, placed by balance; money passed on by CCTP | `account/unlisted.rs`, `account/passed_on.rs` | 0026, 0117 |
| Swaps that pay back several assets | `account/swap_split.rs` | 0152 |

## Labels (`ct-labels`)
`index.rs` the lookup (`LabelIndex::lookup` decides which label names an address; `listed_customer` a sanctioned person's address at
a service, ADR-0165), `links.rs` companies that have to do with each other (ADR-0151), `update.rs` the weekly file
(ADR-0130), `compact.rs` and `sets_file.rs` the address sets in one memory-mapped file with the one `unsafe` call
(ADR-0087, ADR-0092). `build.rs` embeds the packs and writes that file.

## Beside the trace (`ct-service`)
`AppService` has a method per UI command (`btc.rs`, `accounts.rs`, `case_commands.rs`, `label_commands.rs`); `views.rs` is the
contract with the UI. A note beside a trace changes no lead and no amount.

| Subject | Files | ADR |
|---|---|---|
| A busy start; look-alikes; what labels say | `busy_start.rs`, `lookalike.rs`, `label_notes.rs` | 0066, 0059, 0083 |
| "Possibly an address at"; who pays the fees; payout chains; round shares | `pays_into.rs`, `fee_payer.rs`, `payout_chain.rs`, `splits.rs` | 0100, 0150, 0098, 0144 |
| Swaps through THORChain, NEAR Intents, Bridgers, Relay; vaults; who got the other coin | `swaps.rs`, `swaps/intents.rs`, `swaps/bridgers.rs`, `swaps/bridgers/orders.rs`, `swaps/relay.rs`, `swaps/own_address.rs`, `swap_vault.rs`, `swap_payees.rs` | 0104, 0125, 0147, 0148, 0161, 0177, 0180, 0184 |
| Whose deposit address an account without a name likely is | `whose.rs`; the rule in `ct-heuristics/src/whose.rs`, the wallets only deposit addresses pay in `ct-labels/src/paid_by.rs` | 0190 |
| Which company's own wallet it likely is | `whose.rs`; the rule in `ct-heuristics/src/own_wallet.rs` | 0197 |
| FixedFloat and SideShift | `payout_match.rs`, `payout_match/listed.rs` | 0134, 0143 |
| "Are these wallets connected?" | `connect.rs`, `connect/accounts.rs`, `connect/outward.rs`; the rules in `ct-heuristics/src/btc/connect.rs`, `connect/web.rs`, `account/connect.rs` | 0115, 0120, 0121, 0142 |
| Freeze lists; worth in dollars; the payment a report opens with | `freezes.rs`, `worth.rs`, `start_payment.rs` | 0051, 0164 |
| Case files, findings, activity, search, pictures | `cases.rs`, `cases/memory.rs`, `cases/activity.rs`, `cases/search.rs`, `cases/pictures.rs` | 0013, 0036, 0075 |
| Imported text checked; does a saved result hang together; its kept check | `cases/imported_text.rs`, `cases/integrity.rs`, `cases/kept_check.rs` | 0090, 0088 |
| What a trace read, recent traces, the answers as received, the timestamp | `evidence.rs`, `recent.rs`, `answers.rs`, `timestamp.rs` | 0016, 0072 |
| "Check secondary source" ("Verify facts" in comments and older records): scopes, time, a result made again from its facts | `verify.rs`, `check_time.rs`, `remake.rs` | 0016, 0093, 0160 |
| Watched wallets | `watch.rs` | 0199 |
| Keys, settings, proxy, "Forget my data", the log | `settings.rs`, `keychain.rs`, `privacy.rs`, `work.rs`, `logfile.rs` | 0172 |
| A label from one's own withdrawal; new labels; a newer version | `withdrawal.rs`, `label_update.rs`, `update.rs` | 0050, 0130, 0065 |
| No sources in what is handed out | `quiet.rs` | 0170 |
| A fault ends its own command only; short messages | `fault.rs`, `error.rs` | 0118 |

The desktop shell (`app/src-tauri`) opens outside pages in the person's browser and refuses other navigation (`links.rs`).

## Checking (`ct-verify`)
It shares nothing with the readers but the HTTP client. Bitcoin: `btc/check.rs`, `btc/plan.rs`, `btc/share.rs` (both sources side by
side, ADR-0122), `btc/keys.rs`. Accounts: `account/check/` with `balances.rs`, `life.rs` (a Tron token history by the wallet's whole life, ADR-0179),
`long.rs`, `loans.rs`, `signed.rs`; `account/eth.rs` and `account/eth/` with a decoder of its own per bridge. `second_try.rs`
asks once more at the end; `answer.rs` is the quick check's plan.

| Test data | What it is | ADR |
|---|---|---|
| `tests/short_traces/` | sampled traces replayed in CI, checked live by the gate; the `*-scenarios` sets are chosen paths | 0035 |
| `tests/reference_btc*`, `tests/reference_account*` | second implementations written from TRACING.md and the pages of `docs/tracing` alone, each with a `DISAGREEMENTS.md`: never write them from the engine | 0035 |
| `tests/error_rates/` | measured error rates; a row may not get worse without a record that names it | 0035, 0096 |
| `tests/named_service/`, `tests/payout_match/`, `tests/change_signals/` | the measurements behind single rules | 0100, 0134, 0038 |
| `ct-service/tests/names/` | names over whole traces | 0154 |

The rules of the short-trace set and the error rates are fixed: change them only with a new version of the set.

## Commands

```sh
# Looking and tracing. eth, arb, op and base need CT_ALCHEMY_KEY; CT_TRONGRID_KEY makes tron faster
cargo run -p ct-cli -- btc|eth|tron|arb|op|base address <addr> | tx <id>
cargo run -p ct-cli -- btc trace <txid> [--vout N | --to ADDR] [--also …] [--backward] [--verify]
cargo run -p ct-cli -- eth|tron trace <hash> --to ADDR [--token CONTRACT] [--backward] [--rule pro-rata|fifo|lifo|libr|poison] [--verify]
cargo run -p ct-cli -- btc|eth|tron|arb|op|base connect <addr> <addr> …
cargo run -p ct-cli -- btc|eth|tron|arb|op|base verify <recording.json>      # checks a --record file; Ethereum: CT_INFURA_KEY
cargo run -p ct-cli -- labels lookup|add|remove|packs|update|update-ofac|from-withdrawal …   # --help says the rest

# Live tests. One client per host at a time; the keys and their monthly limits are shared with the gate
cargo test --workspace -- --ignored
CT_RECORD_FIXTURES=1 cargo test -p ct-providers <test>                       # records a missing fixture once
CT_RECORD_FIXTURES=1 cargo test -p ct-verify --test <btc_verify|account_verify|infura_verify|alchemy_verify|rollup_verify> -- --test-threads=1
CT_ALCHEMY_KEY=… CT_INFURA_KEY=… cargo test -p ct-verify -- --ignored --nocapture --test-threads=1 <bitcoin_|ethereum_|tron_>   # the accuracy gate for one chain; CT_SHORT_PART=k/n takes a part

# Accuracy tests, offline
cargo test -p ct-verify --test short_traces          # CT_WRITE_FACT_CHECKS=1 rewrites app/ui/src/lib/factChecks.json
cargo test -p ct-verify --test reference_btc --test reference_account        # more cases: CT_REFERENCE_CASES=N, CT_REF_CASES=N
cargo test -p ct-verify --test error_rates           # CT_WRITE_ERROR_RATES=1 rewrites ERROR_RATES.md and errorRates.json
cargo test -p ct-service --test names                # CT_WRITE_NAMES=1 rewrites results.json and NAMES.md
cargo test -p ct-verify --test named_service
cargo run --release -p ct-verify --example named_ends [-- --list]            # how many sampled payments end at a name
cargo run -p ct-verify --example change_eval         # change detection on known change
CT_DAMAGE_ROUNDS=20000 cargo test -p <ct-providers|ct-verify> --test damaged_answers

# Making the test data again. Live, hours, resumable; CT_MOST_ALCHEMY=N lets a run use more, agree on it first
cargo run -p ct-verify --example short_traces -- <bitcoin|ethereum|tron> <count>              # or <chain>-scenarios 0
cargo run -p ct-verify --example short_traces -- refresh <set> "<commit>: <why>"              # after an engine fix, offline
cargo run -p ct-verify --example error_rates -- <wasabi|court|bitfinex|wbtc|okx-tron|bitfinex-accounts|court-accounts|all>
cargo run -p ct-verify --example deposit_eval -- <sample.jsonl> <results.jsonl> [cache.sqlite]
cargo run --release -p ct-service --example names -- read <bitcoin|ethereum|tron> [ids]
cargo run --release -p ct-verify --example most_wanted -- --write            # docs/MOST_WANTED.md

# The demo's data (app/ui/fixtures). tools/record_demo.py records it live; do so after a change to what a trace finds
cargo run -p ct-service --example synthetic_ui_fixtures -- app/ui/fixtures
CT_WRITE_UI_FIXTURES=1 cargo test -p ct-service <deposit_code|swaps|payout_match|fee_payer|connect|company_key|same_key|bridgers|swap_vault|batches>
cargo run --release -p ct-labels --example set_lookup                        # times label look-ups
```
The builder's own header says what each example needs. An account golden case is recorded with
`… trace … --no-labels --record crates/ct-trace/tests/golden/account/<case>.json`.
