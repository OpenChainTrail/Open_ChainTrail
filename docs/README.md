# Documents

One line for each document: read it if the question on the right is yours. The project's front page is the
[README](../README.md).

**Using and trusting the app**
- [TRACING_SUMMARY.md](TRACING_SUMMARY.md): read this if you want to know in plain words what a trace states
  as fact, what it infers and how sure it is.
- [INSTALL.md](INSTALL.md): read this if you want to check a download further, use the free keys, run ChainTrail in
  your browser or on the command line, or build it.
- [TRACING.md](TRACING.md): read this if you need the rules in short, the confidence levels, every threshold in one
  table, or the known limits. The exact wording is on pages of its own:
  - [EXACT_RULES_BITCOIN.md](tracing/EXACT_RULES_BITCOIN.md) and [EXACT_RULES_ACCOUNTS.md](tracing/EXACT_RULES_ACCOUNTS.md):
    a trace step by step, exact enough to recompute a report.
  - [HEURISTICS_BITCOIN.md](tracing/HEURISTICS_BITCOIN.md) and [HEURISTICS_ACCOUNTS.md](tracing/HEURISTICS_ACCOUNTS.md):
    each rule those steps ask.
  - [AMOUNTS_AND_CONFIDENCE.md](tracing/AMOUNTS_AND_CONFIDENCE.md): how mixed money is shared out, and what is a fact.
  - [NOTES_BESIDE_A_RESULT.md](tracing/NOTES_BESIDE_A_RESULT.md): what is said beside a result and never changes it.
  - [MEASURED.md](tracing/MEASURED.md), [ERROR_RATES.md](tracing/ERROR_RATES.md) and [NAMES.md](tracing/NAMES.md): what
    single rules did when tried, how often each decision was wrong, and names against court papers.
- [DATA_SOURCES.md](DATA_SOURCES.md): read this if you want to know which free services the app asks and what
  their limits are.
- [../PRIVACY.md](../PRIVACY.md): read this if you want to know what is sent where.
- [../SECURITY.md](../SECURITY.md): read this if you found a vulnerability.
- [LABEL_CORRECTIONS.md](LABEL_CORRECTIONS.md): read this if a built-in label is wrong or a name is missing.

**Understanding the code**
- [HOW_A_TRACE_FLOWS.md](HOW_A_TRACE_FLOWS.md): read this first if you are new to the code: one page from
  pressing "Trace" to a lead.
- [ARCHITECTURE.md](ARCHITECTURE.md): read this if you need the crates and the data model.
- [decisions/](decisions/README.md): read this if you ask why something is the way it is; one record per
  decision. The index names the ten to start with.

**Where the project stands**
- [ROADMAP.md](ROADMAP.md): read this if you want to know what is still open.
- [ROADMAP_DONE.md](ROADMAP_DONE.md): the finished items, one line each, by phase.
- [../CHANGELOG.md](../CHANGELOG.md): read this if you want to know what changed for users, one line each.
- [changes/0.1-detail.md](changes/0.1-detail.md): every change made for 0.1.0, one line each.
- [UX_AUDIT.md](UX_AUDIT.md): read this if you want to know which parts of the owner's UX specification were
  adopted and which were not.

**Working on the repository**
- [../CONTRIBUTING.md](../CONTRIBUTING.md): read this before you send a change.
- [../CLAUDE.md](../CLAUDE.md): the rules every AI session follows; the maps of the code are in
  [crates/CLAUDE.md](../crates/CLAUDE.md) and [app/ui/CLAUDE.md](../app/ui/CLAUDE.md).
- [../AGENTS.md](../AGENTS.md) and [handoff/](handoff/README.md): read these if an AI assistant works here: the
  rules for more than one, and the handover notes kept per branch.
- [IF_THE_OWNER_IS_AWAY.md](IF_THE_OWNER_IS_AWAY.md): read this if you have to keep the repository going: the
  secrets by name, what runs by itself, how a release is made.
- [UPKEEP.md](UPKEEP.md): read this if you are the AI agent of a scheduled round: what each one does, and what waits for the
  owner.
- [plans/alchemy-switch.md](plans/alchemy-switch.md): a finished build plan for reading Ethereum from Alchemy,
  kept as history.
