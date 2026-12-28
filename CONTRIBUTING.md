# Contributing to OpenChainTrail

Thank you for helping. OpenChainTrail is a free, open-source app for tracing Bitcoin, Ethereum and Tron
to the services where funds end. It must stay accurate, free to run and honest about what it knows.

## Before you start

Read these, in this order:
1. [docs/HOW_A_TRACE_FLOWS.md](docs/HOW_A_TRACE_FLOWS.md): one page, a trace from the button to its
   leads in five files; then [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), the map of all the code.
2. [docs/TRACING_SUMMARY.md](docs/TRACING_SUMMARY.md): how tracing works, in two pages. The exact
   rules are in [docs/TRACING.md](docs/TRACING.md).
3. [docs/ROADMAP.md](docs/ROADMAP.md): what is still open.

The rules that are never bent:
- **Never present an inference or a label as a fact.** Every inference carries its evidence and a
  confidence (`ct_core::claim`).
- **Zero running cost.** Free data sources only, no servers. No scraping of explorer label pages.
- **Licences compatible with Apache-2.0** for dependencies and label data (ADR-0007, ADR-0008).
- **No personal data or API keys** in code, commits, fixtures or requests.
- **Amounts are integers** in base units (`u128` in Rust, BigInt or decimal strings in the UI). Never
  floating point.

## Build and test

You need Node.js 22 and Rust 1.89 or later (1.94 or later for the desktop shell in `app/src-tauri`). With rustup
you get the version the checks use, named in `rust-toolchain.toml`, by itself.

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                       # offline; about 15 minutes the first time, build included
(cd app/ui && npm ci && npm test && npm run build)
(cd app/ui && npx playwright install --with-deps chromium)   # once: the browser the next line starts
(cd app/ui && npm run e2e)                    # 20 minutes or more; `npm run e2e -- story graph` runs only those
```

Plan for about 10 GB of disk with the interface and the desktop shell; a workspace test build alone takes about 5 GB. The built-in address
sets are one data file the build writes once per build profile (`chaintrail-address-sets.bin`, about 285 MB,
ADR-0092), not part of each program; tests and `cargo run` find it in the build's output folder.

Run the app in a browser on recorded data, with no network: `(cd app/ui && npm run dev)`, then open
`http://localhost:5173/?mock=1`. With live data: `CT_SERVE_TOKEN=devtoken cargo run -p ct-cli --
serve --port 7979` and open `http://localhost:5173/#token=devtoken` (`--token-file PATH` reads the
token from a file; `--token VALUE` shows it in the process list). Ethereum needs a free Alchemy key
(`CT_ALCHEMY_KEY`); Bitcoin and Tron need none.

Tests marked `#[ignore]` call live APIs: `cargo test --workspace -- --ignored`. Please run them
sparingly; the free services we use are shared by everyone.

## What a good change looks like

- **Small and focused.** One feature or fix per pull request, with its tests and the ROADMAP box
  ticked in the same commit.
- **New API parsing comes with a saved real response** as a fixture, and a test against it
  (`CT_RECORD_FIXTURES=1` records a missing fixture once).
- **A heuristic's threshold is a named constant** next to its tests, and changes together with
  TRACING.md, `ct_trace::rules` (regenerate with `CT_UPDATE_RULES=1 cargo test -p ct-trace rules`) and
  the UI glossary.
- **A rule change that alters traces** refreshes the short-trace set's stored reports and must not
  make a measured error rate worse without a decision record that says why (ADR-0035).
- **The UI contract** lives in `crates/ct-service/src/views.rs` and `app/ui/src/api/types.ts`; change
  both together.
- **A significant decision gets a decision record** in `docs/decisions` (copy the shape of a recent one).

## AI agents

Claude sessions and GitHub Copilot CLI both work on this repository. [AGENTS.md](AGENTS.md) says how they share
it: one draft pull request per task, a handover note on each branch in progress, and the same checks and
review as any other change. An AI's pull request is held to every rule on this page.

## Good first contributions

- A label source we do not have yet, with a licence that allows it (add it to
  [docs/LABEL_SOURCES.md](docs/LABEL_SOURCES.md) first).
- A documented public case that could become a golden case.
- Clearer wording in the app for someone who has never used a block explorer.
- Reading one of the blind reference implementations (`crates/ct-verify/tests/reference_*`) against
  TRACING.md and reporting where they disagree. A person's review here is especially valuable.
- Planting bugs in the fact checker and seeing whether a test fails. A check that can be removed with
  every test still passing is a gap: add the test that fails without it. A mutation tool does this
  at scale, e.g. `cargo install cargo-mutants` then
  `cargo mutants -p ct-verify --file crates/ct-verify/src/btc/check.rs -- --lib --test btc_verify`;
  23 such gaps were found there by hand in December 2026. A job set for every
  Sunday does it for the fact checker, the readers' parsers, the label index, the heuristics and the
  trace engines, and with StrykerJS for the UI's amount, model, route-table and report code (`.github/workflows/mutants.yml`; locally
  `npx stryker run --mutate src/lib/format.ts` in `app/ui`): reading their missed mutants is a good
  first contribution too. A weekly coverage report (`coverage.yml`, `npm run coverage` in `app/ui`)
  shows which lines no test runs; it is a place to look, never a target.

## Reporting a security problem

Never in a public issue: report it privately through the repository's Security tab ("Report a
vulnerability"), as [SECURITY.md](SECURITY.md) describes.

## Reporting a wrong label or a wrong result

Open an issue with the address or transaction, what the app said, and the source that shows it is
wrong. Never post private details about a victim or a suspect.

## Releases

Releases follow [ADR-0034](docs/decisions/0034-release-pipeline.md): the version is bumped in every
manifest (CI's `tools/check_versions.py` fails if one is missed), the live accuracy gate passes on the
exact commit, and only then does the release workflow build the installers. What changed goes in [CHANGELOG.md](CHANGELOG.md).
What the repository needs to keep running is in [docs/IF_THE_OWNER_IS_AWAY.md](docs/IF_THE_OWNER_IS_AWAY.md).
