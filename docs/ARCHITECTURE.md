# Architecture

This is the map of the code for people. It says what each part does, where data comes from, and how
accuracy is checked. The decision records in [decisions/](decisions) say why; [TRACING.md](TRACING.md)
holds the exact tracing rules ([TRACING_SUMMARY.md](TRACING_SUMMARY.md) is the short version).

## Constraints that shape everything

1. **Standalone desktop app.** One person on one computer. No server to run.
2. **Zero running cost.** Only free data sources. No paid APIs, no cloud database.
3. **Open source.** Every dependency must have a licence compatible with Apache-2.0 (ADR-0007).
4. **Accuracy over coverage.** A wrong link is worse than a missing one. An inference is never shown
   as a fact.

These rule out what commercial tools do (index every chain into a warehouse, then cluster all of it).
ChainTrail **fetches on demand** and **analyses locally**, caching what it fetches
([ADR-0004](decisions/0004-on-demand-analysis.md)).

## Overview

```
 ┌────────── Desktop app (Tauri 2, app/src-tauri) ──────────┐  ┌──── Browser (chaintrail serve) ────┐
 │ React + TypeScript UI (app/ui)                           │  │ the same UI and commands, over      │
 │ home · address · transaction · trace board · cases ·    │  │ POST /api/<command> on 127.0.0.1    │
 │ labels · accuracy · settings                             │  │ with a random per-run token         │
 └────────────────────────▲─────────────────────────────────┘  └──────────────────▲──────────────────┘
                          │ invoke(<command>, { req })                            │
                          └──────────────────────┬───────────────────────────────┘
┌────────────────────────────────────────────────▼──────────────────────────────────────────────────┐
│ ct-service     AppService: one method per UI command; case files, settings, Check secondary source           │
│ ct-trace       the trace engines (Bitcoin, account chains), reports, graphs, rules for "Why?"      │
│ ct-heuristics  pure heuristics: CoinJoin, change, service shapes, deposit addresses, links         │
│ ct-labels      label packs, index, OFAC importer          ct-store   SQLite cache of chain data    │
│ ct-providers   adapters for each data source              ct-core    domain types, no I/O          │
└───────────────────────────────────────────────▲───────────────────────────────────────────────────┘
                                                │ HTTPS, free plans only
   Bitcoin: mempool.space and three more · Ethereum, Arbitrum, OP Mainnet, Base: Alchemy (user's key)
   Tron: TronGrid · contract names: Sourcify

 ct-verify: "Check secondary source" in the app (ct-service runs it) and the accuracy gate's tests. It checks facts
 against second sources, Infura (user's key) and publicnode for Ethereum and the rollups, Alchemy or ZAN for Tron, both Esplora hosts for
 Bitcoin. No trace reads through it, and it has its own
 requests, parsers and rules; only the HTTP client (pacing, proxy, list of requests) is the readers'.
 ct-cli: the same crates on the command line (`chaintrail`), including `serve`.
```

## Crates

Each crate has one job. Dependencies point downwards in the diagram: `ct-core` depends on nothing of
ours, `ct-service` on most of the rest.

**`ct-core`** holds the domain types and nothing that does I/O. Bitcoin: `UtxoTx`, inputs, outputs,
outspends. Account chains: `Transfer` with its `ChainPosition`, `FeePayment`, `AccountSummary`,
`AccountTx`, `HistoryPage`. Amounts, assets, and `claim` (fact, inference, attribution; ADR-0005).

**`ct-providers`** has one adapter per data source behind per-chain traits (`BitcoinProvider`,
`AccountProvider`). It turns API JSON into `ct-core` types and tests every parser against saved real
responses in `tests/fixtures`. Bitcoin reads four Esplora hosts, one after another where one fails. Ethereum and the rollups read Alchemy
with the user's free key (`alchemy.rs`, `alchemy/`), including bridge deposits decoded from receipts
(`bridges.rs`, `bridges/`) and rollup withdrawals (`withdrawals.rs`). Tron reads TronGrid, with
block numbers from a built-in calendar (`trongrid.rs`, `trongrid/blocks.rs`; ADR-0179). Two services that swap coins across chains keep a public record of
each payment, read for the note beside a trace: THORChain's node (`thornode.rs`, ADR-0104) and NEAR's ledger for
NEAR Intents (`near.rs`, ADR-0125). `http.rs` is the one shared client: per-host pacing, backoff
on 429 and 5xx, keys only in headers, keys redacted from every error. `account_ahead.rs` fetches what an account trace says it will ask next (ADR-0160); `ahead.rs` asks for a Bitcoin
trace's next answers while it waits, at the same pace and with the same result (ADR-0113). `damage.rs`
damages saved answers for the tests: no reader may panic on one (ADR-0118).

**`ct-store`** wraps any provider with a SQLite cache (`CachedBitcoin`, `CachedAccount`). Data deep
enough below the chain tip that it cannot be reorganised away is kept for good (Bitcoin 6 blocks,
Ethereum 64, Tron 20); data nearer the tip expires.

**`ct-heuristics`** is pure functions over `ct-core` types: CoinJoin detection, change detection,
transaction shapes (sweeps, batch payouts), busy wallets, deposit addresses, links between wallets. Each returns a
scored inference with its evidence. Thresholds are named constants next to their tests, and must match
TRACING.md.

**`ct-trace`** runs traces. `btc.rs` is the Bitcoin engine (its forward walk in `btc/forward.rs`, the
backward one in `btc/backward.rs`), `account/` the Ethereum, rollup and Tron engine (allocation rules,
replaying an address's history in order, swaps, bridges, rollup arrivals and withdrawals; the engine itself in
`account/engine/`, one file per concern, its per-key state in `state.rs`, ADR-0094). It produces a
report and a graph, and keeps the invariant that leads, fees and below-threshold amounts add up to the
seed amount. `rules.rs` describes the rule behind every verdict
(generated into the UI's `lib/rules.json` for the glossary). `testing` has an in-memory
provider and transaction builders; `tests/golden` holds recorded public cases.

**`ct-labels`** reads label packs (TOML, embedded from `data/labels` at build time), builds the lookup
index, and imports OFAC's list. A pack or group can carry a caution
saying what the label does not establish. Lists are known by a number (`list-007`); where the names come from is kept with the
project's own records (ADR-0171), and nothing about it is shown (`app/ui/src/lib/quiet.ts`, ADR-0170). A list too long for a pack file is an
address set: sorted fixed-width records (one address form per Bitcoin set) in `data/labels/sets`, stated in
its pack with a count and a digest (ADR-0062), written by `build.rs` in a compact form (Elias-Fano over each
record's first 8 bytes, `src/compact/encode.rs`, ADR-0087) into one data file, `chaintrail-address-sets.bin`,
installed beside the program (`src/compact/file.rs`; found, checked against the digests built in and memory-mapped
by `src/sets_file.rs`, ADR-0092) and searched in place there (`src/compact.rs`). The lists arrive on the branch
`labels/incoming` and go in by a pull request that `label-take.yml` opens.

**`ct-service`** is `AppService`, one method per UI command. `views.rs` is the contract with the UI.
Its commands sit by kind in `btc.rs`, `accounts.rs`, `case_commands.rs` and `label_commands.rs`.
It also keeps case files (`cases.rs`, `cases/`), what each trace read (`evidence.rs`), "Check secondary source"
(`verify.rs`) and the settings with the users' keys (`settings.rs`, the keys in the system's keychain, `keychain.rs`, ADR-0172; never sent to the UI or logs).
`fault.rs` keeps a panic to the command it happened in (ADR-0118).

**`ct-verify`** is the independent fact checker (ADR-0015) and the home of the accuracy tests. It
re-reads every fact a trace used with its own request and parsing code, never the app's cache: Bitcoin
by raw transaction hash, Merkle proof, header proof of work and both Esplora hosts agreeing (`btc/`);
Ethereum, the rollups and Tron against a second operator (`account/`, the comparison in
`account/check/`, a file per kind of fact). It may name nothing of the trace's readers but the HTTP
client and its errors (`tools/check_code_shape.py`, run by CI). Its tests hold:
- the **golden cases** checked live (`golden_live.rs`, `golden_account_live.rs`);
- the **short-trace set** (`tests/short_traces/`): traces from sampled seeds, replayed offline in CI and
  checked live by the gate (ADR-0035 A);
- the **blind reference implementations** (`tests/reference_btc*`, `tests/reference_account*`), written
  from TRACING.md alone and compared with the engine, each with a `DISAGREEMENTS.md`, which marks as "Not blind"
  the later rules that the session which changed the engine wrote here too;
- the **measured error rates** (`tests/error_rates/`), recomputed offline into [ERROR_RATES.md](tracing/ERROR_RATES.md) and the app's
  Accuracy page (ADR-0035 B).

The names a whole trace gives, labels on, are measured in `ct-service` (`tests/names/`, written into
[NAMES.md](tracing/NAMES.md), ADR-0154).

**`ct-cli`** is the `chaintrail` binary: `btc`, `eth`, `tron`, `arb`, `op`, `base` lookups, traces and
`verify`; `labels`; and `serve`, which runs the API and the built UI for a browser (ADR-0010).

**`app/src-tauri`** is the Tauri 2 desktop shell: one command per `AppService` method, native save
dialogs, nothing else exposed to the page. Started with `--open-check` it opens a stored trace and saves
a report by itself, which is how the build tests each installer (`src/open_check.rs`, ADR-0157). It is its own Cargo workspace (MPL dependencies are allowed
there only, ADR-0009).

**`app/ui`** is the React, TypeScript and Cytoscape interface. `src/api/types.ts` mirrors `views.rs`.
`lib/model.ts` turns Bitcoin and account traces into one model that every view and export uses (a trace
from several starts, ADR-0095: its `starts`, and `shareBase`, the traced amount less what the starts count
twice, which every share is a share of; `lib/starts.ts` words it, `lib/route.ts` carries the other starts in
a link's `more`, `lib/tickStarts.ts` builds one from an address page's ticked payments). The
trace board shows it in tabs: at the Standard level <!-- tabs:standard -->Story and Graph<!-- /tabs -->; at the Advanced
level <!-- tabs:advanced -->Story, Graph and Timeline<!-- /tabs --> (`levelViews` in `lib/boardView.ts`).
Route, River and 3D are parked: their code and tests stay, no level shows them (ADR-0186). Reports come out as PDF, HTML or Excel from the same blocks (`lib/report.ts`
and its writers). `?mock=1` runs the UI on recorded fixtures with no network.

## The rules, file by file

In `ct-heuristics/src`, on Bitcoin (`btc/`): `coinjoin.rs` mixing transactions; `change.rs` which output came back to the sender, by the
payment alone, and `change_card.rs` by what its addresses did before and after (ADR-0123);
`shape.rs` sweeps and batch payouts; `service.rs` wallets as busy as a service's; `deposit.rs` addresses that only forward to a service (ADR-0045); `payout_chain.rs` a
run of payouts that may be a service's (ADR-0098); `split.rs` a round share of a crime's money (ADR-0144); `lightning.rs` the closing of a
Lightning channel; `dormancy.rs` long-held coins gathered by their owner, which are no deposit sweep. On every chain: `lookalike.rs` addresses made to look like another (ADR-0059);
`pays_into.rs` a busy wallet that pays into one exchange (ADR-0100),
`fee_payer.rs` a Tron address whose fees one company's wallet pays (ADR-0150). Who a swap that paid another address paid is `ct-service/src/swap_payees.rs` (ADR-0161). The account chains' deposit and busy-wallet rules are in `account.rs`.

## What is said beyond the route

A trace ends where a label, a rule or a limit ends it. These parts name an end or carry it on; each states its own
source and confidence, and each has its decision record.

| Part | Rule in | Read and said by | Record |
|---|---|---|---|
| A company's key in a shared-signature Bitcoin address names it | `ct-heuristics/src/btc/company_key.rs` | `ct-trace/src/btc/keys.rs` | ADR-0132 |
| One key on several chains carries a label across | `ct-heuristics/src/one_key.rs` | `ct-trace/src/same_key.rs` | ADR-0133 |
| Ethereum deposit contracts named by their code | `data/labels/list-033.toml` | `ct-trace/src/account/deposit_code.rs` | ADR-0127 |
| A payment known by the address its change comes back to | `data/labels/list-013.toml` | `change_to_service` in `ct-trace/src/btc.rs` | ADR-0149 |
| A wallet that pays many people in batches | `ct-heuristics/src/btc/batch_chain.rs` | `ct-trace/src/btc/batches.rs` | ADR-0156 |
| A wallet named by the company its change goes home to | `ct-heuristics/src/btc/change_home.rs` | `ct-trace/src/btc/change_home.rs` | ADR-0181 |
| A swap network's vault known by its own notes | `ct-heuristics/src/btc/swap_vault.rs` | `ct-service/src/swap_vault.rs` | ADR-0148 |
| Where the money likely went behind a bridge nobody reads: the payer's own address | `ct-heuristics/src/own_address.rs` | `ct-service/src/swaps/own_address.rs` | ADR-0184 |
| Whose customer's deposit address an account without a name likely is, on its page | `ct-heuristics/src/whose.rs` | `ct-service/src/whose.rs` | ADR-0190 |
| Which company's own wallet it likely is | `ct-heuristics/src/own_wallet.rs` | `ct-service/src/whose.rs` | ADR-0197 |
| Swaps through THORChain, NEAR Intents, Bridgers and Relay, from their public records | `ct-core/src/{swap,intents,bridgers,relay}.rs`, `ct-heuristics/src/{bridgers,relay}.rs` | `ct-service/src/swaps.rs`, `swaps/` | ADR-0104, 0125, 0147, 0177, 0180 |
| Whose deposit address an unnamed end on Tron possibly is, by who pays its fees | `ct-heuristics/src/fee_payer.rs` | `ct-service/src/fee_payer.rs` | ADR-0150 |
| The payout FixedFloat or SideShift possibly made for a payment | `ct-heuristics/src/{payout_match,listed_swap}.rs` | `ct-service/src/payout_match.rs` | ADR-0134, 0143 |
| "Are these wallets connected?" | `ct-heuristics/src/btc/connect.rs`, `account/connect.rs` | `ct-service/src/connect.rs` | ADR-0115 |

Jobs on GitHub keep the project running between releases: a signed label file every day, which the app looks for once a
week (`tools/publish_labels.py`, `ct-service/src/label_update.rs`, ADR-0130; a correction may only take away or lower at once,
[LABEL_CORRECTIONS.md](LABEL_CORRECTIONS.md)), one stored payment per chain traced live each day
(`tools/live_check.py`) and a watch over every schedule (`tools/watch_jobs.py`, ADR-0131).

## Data model

Two transaction models, one graph.

- **UTXO (Bitcoin):** `UtxoTx` with inputs (spending earlier outputs) and outputs. Forward tracing
  follows *outspends* (which transaction spent each output), read from the address page already
  fetched where that holds the spending transaction (ADR-0119).
- **Account (Ethereum, rollups, Tron):** `Transfer` records (native, internal, token) between addresses.
  An address's history of one asset is replayed in chain order with the traced inflows marked; each
  outgoing transfer is split into a traced and an untraced part under the trace's allocation rule
  (pro-rata, FIFO, LIFO, LIBR, poison; ADR-0012). Swaps continue in the asset received; every amount
  carries its asset and a seed equivalent so the accounting holds across assets.

Both become flows in the trace graph:

```
Node = Address | Transaction (such as a CoinJoin) | NoAddress    + name, category and confidence where one is known, and its lead
Edge { source: Node, target: Node, txid, step, time, amount, role }
```

Points are never merged into one owner: that two addresses may be one wallet's is said in words, with its evidence. How a name or an
end is known (a claim) is on the labels and the leads, not on the lines, which are payments read from the chain.

### Claims: facts, inferences, attributions

Every piece of information says how it is known ([ADR-0005](decisions/0005-claims-model.md)):

| Kind | Example | Confidence |
|---|---|---|
| **Fact** | "transaction abc sent 0.5 BTC to bc1q…" | certain |
| **Inference** | "bc1q… is change, so the same owner as the sender" | scored, with evidence |
| **Attribution** | "1Kr6… belongs to Exchange X" | scored, with a source |

The UI draws each kind differently, and nothing is upgraded from inference to fact.

## Amounts

Raw base units (`u128`) plus decimals: satoshis, wei, sun, token units. Never floating point. Values
too large for `u128` come from spam tokens and are flagged, not parsed. The UI keeps them as decimal
strings and formats them with BigInt helpers (`lib/format.ts`).

## Case files

An investigation is a case: a folder of JSON files in the app's data folder, kept by `ct-service`,
never in the disposable cache ([ADR-0013](decisions/0013-case-files.md)). `case.json` holds the title,
notes, a summary of each saved trace, findings and bookmarks; `traces/t<n>.json` each saved trace as the
engine returned it, with what it was made with (app version, data source, chain tip, and a hash of every
label pack). A saved trace is never re-run in place. `workspace.json` remembers what was on screen, and
`activity.jsonl` is the case's append-only log (ADR-0036). `pictures/p<n>.png` (or `.jpg`) are the
investigator's snips and supplied pictures, each listed in `case.json` with its SHA-256, checked every time
it is read ([ADR-0075](decisions/0075-snips.md)); a picture is kept without the details its file hides
(position, camera, name), taken out part by part by `cases/pictures/clean.rs` unless the person keeps the
original, and the SHA-256 is of the file as kept ([ADR-0090](decisions/0090-hidden-details-and-imported-text.md)).
An exported case file is imported into typed records, its traces kept as the text received and read one at
a time, and every string in it is checked for text that reads as something it is not (`ct_core::text`,
`cases/imported_text.rs`), as label packs are when they load.

## Networking

- One shared HTTP client with per-host pacing, backoff on 429 and 5xx, and the system's proxy and CA
  settings.
- Bitcoin has a fallback: mempool.space, blockstream.info, btcscan.org and mempool.emzy.de speak the same Esplora API. Ethereum and
  the rollups have none: without an Alchemy key they stop and say so. Tron reads TronGrid; when it
  does not answer, single transactions come from Alchemy's or ZAN's node.
- Connecting to your own node is not supported yet (see the ROADMAP's "Later").
- Which host sees which lookup is listed in [DATA_SOURCES.md](DATA_SOURCES.md).

## How accuracy is checked

- **Unit and fixture tests** on pure logic and on saved real API responses, offline.
- **Golden cases**: publicly documented traces (court filings, post-mortems) the engine must reproduce.
- **Blind references**: a second implementation of TRACING.md, compared with the engine on generated
  and recorded cases, with mutations that must be caught.
- **Short-trace set and measured error rates** (ADR-0035): what a release's accuracy statement rests on.
- **The live gate** (`.github/workflows/accuracy-gate.yml`, ADR-0015 and ADR-0034): every recorded fact
  re-read live from second sources. No release without it.
- **CI** on every push: fmt, clippy with warnings as errors, all offline tests on Linux and Windows (on a Mac after
  each merge, ADR-0108), the UI's
  tests and browser checks, licence and advisory checks.
- **Mutation testing** (`.github/workflows/mutants.yml`, ADR-0079, ADR-0094): cargo-mutants on the heuristics, the trace
  engines, the fact checker, the readers' parsers and the label index, and StrykerJS on the UI's amount, model,
  route-table and report code, every Sunday and by hand, never on a pull request; the mutants no test caught are the
  run's artifact, to read.
- **Coverage** (`.github/workflows/coverage.yml`, ADR-0094): cargo llvm-cov and vitest's v8 coverage weekly, a report
  kept as an artifact, never a gate.
