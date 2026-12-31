# ChainTrail: notes for AI sessions

Free, open-source crypto tracing desktop app. The owner has little time: Claude does most of the implementation, so
the documents have to be enough for the next session. This page is the rules; the map of the code is beside the code:
[crates/CLAUDE.md](crates/CLAUDE.md) (engine, service, commands that record and measure) and
[app/ui/CLAUDE.md](app/ui/CLAUDE.md) (screens and reports).

## Read first
- `AGENTS.md`: more than one AI works here. Branch names, claiming a task by its draft pull request, the handover note
  `docs/handoff/<branch>.md`, and what "hand over" and "pick up" mean.
- `docs/HOW_A_TRACE_FLOWS.md`, then `docs/ARCHITECTURE.md`: the way in. `docs/README.md` lists every document.
- `docs/ROADMAP.md`: what is open.
- `docs/TRACING.md`: every rule in short, the confidence levels, every threshold in one table. The exact wording, which the
  code must follow, is in `docs/tracing/`; each section links to its page.
- `docs/decisions/`: why things are as they are; its index names the ten to start with.

## Hard constraints
- **Zero running cost:** free data sources only, a standalone desktop app, no servers, no scraping
  (`docs/DATA_SOURCES.md`).
- **Accuracy first:** never present an inference or a label as a fact. Every inference carries evidence and confidence
  (`ct_core::claim`). Facts are verified independently (ADR-0015).
- **Licences** of dependencies and label data must be compatible with Apache-2.0 (ADR-0007): no copyleft without a
  decision; MPL only in `app/src-tauri` (ADR-0009).
- **Nothing private:** no personal data, API key or hint of who the owner is in code, commits, requests or on GitHub. It is
  "the owner" everywhere, and a pull request has no "Requested by" line.
- **Rust decides, the UI draws** (AGENTS.md).

## Labels are not changed here (ADR-0171)
Names and the records behind them (sources, terms, evidence, import tools) are in a private repository of the project.
They arrive on the branch `labels/incoming`; `label-take.yml` opens the pull request `labels/weekly` and
`label-merge.yml` merges it on green. So:
- Never edit `data/labels`, `data/label-corrections.toml` or `data/linked-services.toml` by hand: the next arrival
  undoes it.
- Never write where a name comes from into a file, commit, pull request or job log. A list is said by its number
  (`list-007`; `ofac-sdn`, `eu-sanctions` and `uk-sanctions` keep their ids), a court document as `document-…`.
- Credits a licence asks for are in `data/labels/CREDITS.md`, which goes into the installed notices.
- The app shows what we think a wallet is and how sure we are, never the source (ADR-0170).

## Words
- The name a person reads is "OpenChainTrail", one word (`lib/appName.test.ts`). Code, file names, the data folder and
  comments keep `chaintrail`.
- The program is not tied to any public body: a report is one "to hand over", a theft is "reported", an issuer acts "on an
  official request". Never name who receives it, in the app, documents, code names or commits.
- The short form on screen still says "labelled", "possibly", "share" or "inferred" (ADR-0055).

## Keeping the documents short
- A decision goes into a new record in `docs/decisions` (at most a page or two) and one line in its index. Everything
  else points at it by number instead of repeating it.
- `CHANGELOG.md`, "Unreleased": one plain line per change a user can see.
- `docs/ROADMAP.md`: a finished item is removed and becomes one line in `docs/ROADMAP_DONE.md`, in the commit that
  finishes it.
- A new file worth finding gets its row in one of the two code maps, not a paragraph here.
- The rule pages say what a rule is, not how it came about; counts from trying one go to `docs/tracing/MEASURED.md`. A rule
  change alters the exact page, its short section in TRACING.md, the constant and `ct_trace::rules` together.
- `tools/check_architecture.py` (CI) checks links, tab lists, the files the maps name, and the length of the pages meant to
  be read whole.

## Conventions
- Rust 2024, the one version in `rust-toolchain.toml` (ADR-0126). `thiserror` in libraries, `anyhow` in the CLI. A
  function is at most 200 lines (`clippy.toml`).
- Amounts are integers: `u128` base units with decimals in Rust; sats, or decimal strings with BigInt, in the UI. Never
  floats.
- New parsing of an API answer: save a real answer as a fixture and test against it.
- Small commits.
- Engine invariant: leads + fees + below-threshold = seed amount (tests assert it).
- Thresholds are named constants beside their tests. After changing one, or a rule: regenerate `rules.json` and the
  threshold table (commands below) and give a new rule its word in `app/ui/src/lib/glossary.ts`; tests fail otherwise.
- A UI contract change alters `crates/ct-service/src/views.rs` and `app/ui/src/api/types.ts` together (ADR-0049).
- Every command of the desktop shell and of `serve.rs` goes through `caught` (`ct-service/src/fault.rs`, ADR-0118).
- A new host the app asks needs its line in `app/ui/src/lib/privacy.ts`, PRIVACY.md and the README (a test checks).
- A change to a workflow's rights needs `python3 -B tools/watch_locks.py accept workflows` (ADR-0131).
- Log warnings and errors never carry addresses, transaction ids, keys or whole paths.

## Model, effort and agents
The owner sets the model, the effort and whether helper agents run. At the start of a ROADMAP step say in a line or two
what suits it, then carry on with what is set. Established patterns, fixtures, wiring and docs: high effort is enough. A
new rule that could present a guess as a fact: the highest. Wide sweeps over many files: helper agents. Long live runs:
any tier, in the background. No model names in the repository.

## Everyday commands
```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                                    # offline
(cd app/ui && npm ci && npm run licences && npm run lint && npm test && npm run build)
(cd app/ui && npm run e2e)                                # after build; `npm run e2e -- story graph` runs only those
cargo clippy --manifest-path app/src-tauri/Cargo.toml -- -D warnings
python3 tools/check_architecture.py                       # the documents (CI)
python3 -B tools/check_code_shape.py                      # the fact checker shares no parsing with the readers (CI)
python3 -B tools/check_lock_agreement.py                  # after a change to either Cargo.lock (CI)

CT_UPDATE_RULES=1 cargo test -p ct-trace rules            # rewrites app/ui/src/lib/rules.json
CT_UPDATE_THRESHOLDS=1 cargo test -p ct-trace thresholds  # rewrites TRACING.md's table (a new constant: thresholds.rs)

CT_SERVE_TOKEN=devtoken cargo run -p ct-cli -- serve --port 7979   # API and built UI in a browser
(cd app/ui && npm run dev)       # http://localhost:5173/#token=devtoken, or /?mock=1 for recorded data without network

# after a dependency change, or when label data arrives (CI checks it is current):
cargo fetch --manifest-path app/src-tauri/Cargo.toml && cargo metadata --format-version 1 --manifest-path app/src-tauri/Cargo.toml | python3 tools/third_party_notices.py --npm app/ui > app/src-tauri/THIRD_PARTY_NOTICES.md
(cd app/src-tauri && npm exec --no --prefix ../ui -- tauri build --bundles deb)   # Linux installer, after npm ci in app/ui
```
Playwright is installed in the cloud containers. The command line's own commands, the live tests, recording and measuring
are in [crates/CLAUDE.md](crates/CLAUDE.md#commands).

## Releases and jobs
- A release is a new commit with the version bumped in every manifest (`tools/check_versions.py`; the first is 0.1.0),
  then `accuracy-gate.yml` on that commit (about 6 hours), then `release.yml`, which refuses a commit without CI and the
  gate (ADR-0034). Every installer is installed and opened first (ADR-0157: `app/src-tauri/src/open_check.rs`,
  `tools/open_installer.py`). Nothing is released without the owner's word.
- `app/ui/scripts/whats-new.mjs` prints what changed between two versions, read from their code (ADR-0136); a list it reads
  that moves to another file moves there too.
- Test builds: `test-build.yml` and `test-build-mac.yml` on every push to main. Weekly: `mutants.yml`, `coverage.yml` (never a
  gate), `damaged-answers.yml`, `publish-labels.yml` with `tools/publish_labels.py` (daily; ADR-0130).
- `security-scan.yml` is CodeQL without test code: a new kind of test file gets its line in `.github/codeql/config.yml`.
- `copilot-jobs.yml` gives Copilot its waiting jobs (ADR-0182; how to write one: AGENTS.md).
- Daily: `live-check.yml` traces one stored payment per chain; `job-watch.yml` watches every schedule and the locks in
  `tools/locks.json` (ADR-0131). Posts are read with `tools/read_posts.py` and answered with `reply.yml`; the rounds are in
  `docs/UPKEEP.md`. `sideshift-swaps.yml` saves SideShift's public list to `data/sideshift-swaps` (ADR-0128).
