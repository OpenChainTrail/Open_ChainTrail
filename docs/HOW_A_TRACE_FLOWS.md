# How a trace flows through the code

One page for a person new to the code: what happens between pressing "Trace" and seeing a lead,
with the file for each step. A Bitcoin trace is followed; an Ethereum, rollup or Tron trace takes the
same road through the files named in brackets. For the rules themselves read
[TRACING_SUMMARY.md](TRACING_SUMMARY.md) first, then [TRACING.md](TRACING.md) where it points;
[ARCHITECTURE.md](ARCHITECTURE.md) has the map of every part.

## The five files to open first

| Step | File | What it does |
|------|------|--------------|
| 1. The page | `app/ui/src/views/TraceView.tsx` (`AccountTraceView.tsx`) | Reads the form, starts the trace through `lib/tasks.ts` (so it goes on when the page is left), shows progress, then hands the result to `components/TraceBoard.tsx` (its parts in `components/board/`). |
| 2. The command | `crates/ct-service/src/btc.rs`, `AppService::btc_trace` (`accounts.rs`, `account_trace`) | Checks the request, opens the data source behind the local cache, runs the engine, records everything it read, builds the graph and returns a `TraceView` (`views.rs`, mirrored by `app/ui/src/api/types.ts`). |
| 3. The engine | `crates/ct-trace/src/btc.rs`, `trace_bitcoin` (`account/engine/mod.rs`, `trace_account`) | Follows the coins hop by hop, largest first: forward in `btc/forward.rs` (`follow_coin` takes one coin through its steps, each a method), backward in `btc/backward.rs` (`trace_back`); on the account chains each address's history is replayed (`replay_forward` in `account/engine/forward.rs`, `replay_backward` in `account/engine/backward.rs`). It asks the heuristics at each transaction, stops at a service (labelled, or one its behaviour suggests), at amounts too small to follow and at its limits, and returns a `TraceReport`: leads, fees and the amount below the threshold, which add up to the seed. |
| 4. The rules it asks | `crates/ct-heuristics/src/btc/` (`account.rs`) | Pure functions, no I/O: CoinJoin, change, peel chains, deposit addresses, services. Each answers with a confidence and its evidence; thresholds are named constants beside their tests and in TRACING.md. |
| 5. The picture | `app/ui/src/lib/model.ts`, `toTrace` | Turns a Bitcoin or account result into one model that the Story, River, Graph, Route and 3D tabs, the details panel and every export read. |

## Around them

- **How the command arrives.** In the desktop app through the Tauri shell (`app/src-tauri/src/main.rs`,
  one command per `AppService` method); in a browser through `chaintrail serve`
  (`crates/ct-cli/src/serve.rs`, token and Host checked before anything else). `app/ui/src/api/client.ts`
  speaks to both.
- **Where the data comes from.** `crates/ct-providers` (Esplora for Bitcoin; Alchemy, TronGrid for the
  others), through the SQLite cache in `crates/ct-store`. Free sources only (DATA_SOURCES.md).
- **Labels.** `crates/ct-labels`: the built-in packs of `data/labels`, the user's own, looked up by the
  engine at each address. A label is an attribution by its source, never a fact.
- **Several payments at once (ADR-0095).** The forms' "Add another payment" (`components/MorePayments.tsx`),
  an address page's tick boxes (`lib/tickStarts.ts`) and a lead of several transfers
  (`nextTrace` in `components/DetailsPanel.tsx`) all make one request with the other starts in `more`
  (`lib/route.ts` writes them into the link). The engine gives one result with one accounting; money one
  start paid into another ends in a lead with the stop reason `at_start`, which `lib/model.ts` keeps out of
  every share (`shareBase`) and `lib/starts.ts` words.
- **Why a verdict was given.** `crates/ct-trace/src/rules.rs` lists every rule with its numbers; the
  UI's "Why am I seeing this?" prints it.
- **Checking the facts afterwards.** "Verify facts" (`crates/ct-service/src/verify.rs`) hands what the
  trace read to `crates/ct-verify`, which asks other hosts with its own code and never the cache
  (`btc/check.rs`, `verify_recording_stoppable`; `account/check/`, `verify_account_recording_stoppable`,
  whose `AccountRun` checks transactions, addresses, balances and histories in that order).
- **Saving.** `crates/ct-service/src/cases.rs` keeps a trace exactly as found in a case file.

## Where to look when you change something

- A rule or a threshold: the heuristic, its constant and test, TRACING.md and `rules.rs` together
  (CLAUDE.md, Conventions). The blind reference implementations in `crates/ct-verify/tests/reference_*`
  will say at once if the engine's behaviour moved.
- A field the UI shows: `views.rs` and `api/types.ts` together; `crates/ct-service/tests/ui_contract.rs`
  fails when they differ.
- The commands to build and test are in [CONTRIBUTING.md](../CONTRIBUTING.md).
