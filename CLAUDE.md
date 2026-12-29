# ChainTrail – notes for Claude sessions

Free, open-source crypto tracing desktop app (alternative to commercial tools).
Owner has limited time: Claude does most of the implementation. Keep docs current so the
next session can continue without re-deriving context.

## Read first
- `AGENTS.md` – more than one AI works here (Claude and GitHub Copilot CLI, ADR-0097): branch names, lanes, claiming
  a task by its draft pull request, messages on GitHub, the handover note `docs/handoff/<branch>.md` kept current on
  every branch in progress; `.github/hooks/guard.*` is Copilot's seat belt (`node --test .github/hooks/guard.test.mjs`)
  When usage is running low, or the owner says "hand over": do AGENTS.md's hand-over routine before the limit (notes
  pushed and `released`, the rest assigned as `agents` issues); "pick up" is its other half
- `docs/ROADMAP.md` – what is still open; a finished item is ticked and moved, unchanged, to the same heading in
  `docs/ROADMAP_DONE.md` in the same commit
- `CHANGELOG.md` – "Unreleased" takes one plain line per change, the detail goes in the decision record (the full
  text of the changes since the build of 2026-12-13 is `docs/changes/0.1-detail.md`)
- `docs/ARCHITECTURE.md` – crates and data model (`docs/HOW_A_TRACE_FLOWS.md` is the one-page way in for a
  person: keep its file and function names true when they move)
- `docs/TRACING.md` – heuristics and confidence rules (code must follow it), with every threshold in one table; its
  long parts are `docs/tracing/EXACT_RULES_BITCOIN.md`, `EXACT_RULES_ACCOUNTS.md` (§4.5) and `ERROR_RATES.md`
- `docs/DATA_SOURCES.md` – free APIs, limits, what is not allowed (no scraping)
- `docs/decisions/` – ADRs; add a new one for any significant decision
- `docs/decisions/0015-accuracy-standard.md` – facts verified independently, release gate; no
  release without it (test builds come from `.github/workflows/test-build.yml` on every push to main, the Mac's from `test-build-mac.yml`;
  `.github/workflows/mutants.yml` runs cargo-mutants on the heuristics, trace engines, fact checker, parsers and labels
  and StrykerJS on `lib/{format,model,routeTable,report}.ts` weekly, ADR-0079, ADR-0094; `coverage.yml` a weekly
  coverage report, never a gate;
  `security-scan.yml` CodeQL without the code only tests run, `.github/codeql/config.yml`, ADR-0131: a new kind of test file gets its line there)
- `docs/decisions/0034-release-pipeline.md` – how to release: bump the version in every manifest (a release is a
  new commit; `tools/check_versions.py` lists the files; the first release is 0.1.0), merge, run `accuracy-gate.yml` on the commit to be released (Actions
  tab, keys as secrets of the environment `keys`; Ethereum and Tron in parallel jobs, Bitcoin in parts one after another, ~6 h),
  then `release.yml` on that same commit, which refuses a commit without CI and the gate
- `app/ui/scripts/whats-new.mjs` – what is new, changed and gone between two versions, read from their code (ADR-0136): on
  every release draft; `node app/ui/scripts/whats-new.mjs . <other checkout>`; a list that moves to another file moves there too
- `docs/decisions/0035-short-traces-and-error-rates.md` – the short-trace set (sampled seeds, admission, the
  reference implementation) and the measured error rates; their rules are fixed: change them only with a new
  version of the set
- `docs/LEGAL_REVIEW.md` – legal-risk review (API terms, label licences and wording, disclaimers): open items and
  their status; update it when a fix lands
- `docs/decisions/0036-investigation-workspace.md` + `docs/UX_AUDIT.md` – UX work (ROADMAP Phase 6): what is
  taken from the owner's UX specification, in which stages, and what is not adopted

## Model, effort and agents (tell the owner; they toggle the switches)
The owner sets the model, the effort level, and whether agents or sub-agents may run; Claude
cannot. So at the start of each ROADMAP step (and whenever the kind of work changes within one),
say in one or two lines which model tier and effort suit it, and whether agents, sub-agents,
background sessions or another setting (network hosts, keys) would help, with the reason. Then
carry on with whatever is set; never wait for the switch unless the step truly needs it.
Rough guide (name the current models in chat; no model IDs in the repository):
- Following an established pattern (another bridge of a decoded family, fixtures, UI wiring,
  docs): the top model at high effort; a mid-tier model is fine for mechanical edits.
- New design where a wrong rule would present a guess as a fact (probable bridge matching,
  heuristic thresholds, accuracy rules, ADRs): the top model at extra-high effort.
- Broad sweeps (auditing many files, label sources, reviewing a large diff): sub-agents help;
  say which and why. Independent long jobs (live accuracy gate, recording fixtures):
  a background session can run them.
- Long live runs (verify gate, golden recordings) cost time, not model quality: any tier.

## Hard constraints
- Zero running cost: free data sources only; standalone desktop app; no servers.
- Accuracy first: never present an inference or label as a fact. Every inference carries
  evidence + confidence (see `ct_core::claim`).
- Licences: dependencies and imported label data must be compatible with Apache-2.0.
- Never put personal data, API keys or the owner's identity in code, commits or requests.

## Layout
- `crates/ct-core` – domain types, no I/O; `text.rs` the one check of text-direction and invisible characters
  (label packs, typed labels, imported cases; ADR-0090)
- `crates/ct-providers` – API adapters → `ct-core` types; fixtures in `tests/fixtures`; Ethereum from
  Alchemy, the user's free key required (`alchemy.rs` histories, paging, nonce completeness;
  `alchemy/reads.rs` transactions, address facts, balances; contract and method names from Sourcify,
  `sourcify.rs`, ADR-0024; `alchemy/weth.rs` WETH wraps from ether
  moves + receipts, ADR-0021; `bridges.rs` bridge deposit events from receipts (OP Stack, Arbitrum, Polygon PoS, ADR-0025; Scroll, Linea, StarkGate, Ronin, retryable ether, deposit fees, ADR-0028; ZKsync in `bridges/zksync.rs`, the chain by id, its request's contract confirmed by the Bridgehub in `alchemy/zk_chains.rs`, ADR-0030; Hop's L1 bridges and its CCTP bridge for USDC in `bridges/hop.rs`, records without a depositor, ADR-0031; Synapse in `bridges/synapse.rs`, kept only under a source-checked implementation read from the proxy's slot in `alchemy/synapse.rs`, ADR-0032; Wormhole's token bridge in `bridges/wormhole.rs`, finished in `alchemy/wormhole.rs` (both proxies' implementations, decimals, wrapped tokens, the core's message fee), ADR-0033); `withdrawals.rs` rollup withdrawals to Ethereum from rollup receipts and `alchemy/finalizations.rs` their finalization on Ethereum (portal/outbox flag bisected, one-block log), ADR-0027; Arbitrum, OP Mainnet and Base from the same reader with the same key, per `network.rs` (host, WETH9, internal listed), native pages checked against the balance, ADR-0026; bridge arrivals on the rollups from the deposit's derived transaction, `alchemy/arrivals.rs`, read after Ethereum traces by `ct_trace::account::read_arrivals` and checked by `ct_verify::account::verify_arrivals`; copies of rows from blocks the network replaced settled from the chain where they contradict, `alchemy/replaced.rs`, ADR-0029; shared EVM parsing in `evm.rs`; ADR-0023; no `eth_getLogs`: the free plan
  allows 10 blocks); without a key Ethereum fails with `KeyRequired`; Tron from TronGrid (`trongrid.rs`: TRX paid at
  TRC-10 token sales as transfers to the issuer, TRX through Bancor exchanges stated in `HistoryPage::unaddressed`
  from the node and stopped at by the trace, ADR-0039; issuer freeze lists read from the token contract, `alchemy/freezes.rs` with a listing
  found by bisection and `TronGrid::read_freeze_state`, checked by `ct_verify::account::freeze`, shown by
  `ct-service/src/freezes.rs`, UI `lib/freezes.ts` and `components/FreezeLists.tsx`; a fact, never a label, ADR-0051;
  the freeze route, a freezable token still at an address said first with what to do, `lib/freezeRoute.ts` and
  `components/FreezeRoute.tsx` on the address page and the Story, ADR-0084)
- `crates/ct-store` – SQLite cache wrapping any provider (`CachedBitcoin`, `CachedAccount`)
- `crates/ct-heuristics` – pure heuristics (CoinJoin, change, shape, services; `btc/deposit.rs` the Bitcoin
  deposit-forwarding rule on one history page, ADR-0045: pages kept in `Recording::histories`, checked by the verifier;
  `btc/payout_chain.rs` a run of quick single-coin payments at one fee rate entered by a payment at another, ADR-0098:
  "possibly a service's payout chain", always Low, never a stop, said beside a forward Bitcoin trace by
  `ct-service/src/payout_chain.rs` (`TraceView::payout_chains`), UI `lib/payoutChain.ts`, `components/PayoutChain.tsx`,
  under the Story's answer and in the reports;
  `lookalike.rs` look-alike addresses among one wallet's counterparties, ADR-0059: the shared characters a fact, "possibly
  address poisoning" always Low; shown by `ct-service/src/lookalike.rs` on the address page and at an account trace's
  start, beside the report, never in it; UI `lib/lookalike.ts`, `components/Lookalike.tsx`)
- `crates/ct-trace` – trace engine + `testing` module (in-memory provider, tx builders); the Bitcoin engine `btc.rs`, its
  forward walk in `btc/forward.rs` and backward one in `btc/backward.rs`, each step a method; the account engine in
  `account/engine/` (`mod.rs` the tracer and `trace_account`, `state.rs` its per-key state `Keys`, a held key's state
  never missing, then `reads.rs`, `leads.rs`, `forward.rs`, `deposit.rs`, `backward.rs`, `finish.rs`, `replay.rs`,
  ADR-0094); `account/deposit_code.rs` whose deposit contract an Ethereum contract likely is, by its code (ADR-0127: a pack's
  `[[code]]` rows name nobody, the name is the label of the wallet such contracts pay; the trace, the address page, the CLI;
  UI `lib/depositCode.ts`, `components/DepositCode.tsx`; the demo's `fixtures/synthetic-eth_trace_deposit_code.json` is written by
  `CT_WRITE_UI_FIXTURES=1 cargo test -p ct-service deposit_code`; `e2e/names.e2e.mjs`); `sums.rs` whether a
  result's amounts add up (the engine's accounting and every amount its graph shows, against the graph its report
  gives; checked on saving, importing and opening a saved trace, ADR-0088 part B); `account/unlisted.rs`
  places ether Arbitrum/OP Mainnet histories do not list by the balance at blocks (ADR-0026 point 9; balances
  recorded in `AccountRecording::balances`, checked by the verifier on Infura); `rules.rs` is the list of rules
  behind every verdict, thresholds from the constants (ADR-0036 stage 4; UI `components/Why.tsx`,
  `lib/rules.ts`, generated `lib/rules.json`; the glossary `lib/glossary.ts`, `views/GlossaryView.tsx` and
  `components/Term.tsx` prints the same rules under its words; Advanced view `lib/level.ts`,
  `components/Advanced.tsx` adds rule ids, raw fields and the data record, display only)
- `crates/ct-verify` – independent fact checker (ADR-0015); `tests/short_traces/<chain>/` is the short-trace set
  (manifest + gzip recordings, format in `tests/short/mod.rs`, made by `examples/short_traces.rs`, ADR-0035; the `*-scenarios` sets are chosen paths, account ones in `examples/short_traces/scenarios.rs`, A.10 and A.14), compared with the
  blind reference implementations `tests/reference_btc*` and `tests/reference_account*` (written from TRACING.md alone, never
  the engine; each keeps a `DISAGREEMENTS.md`, ADR-0035 A.8): Bitcoin raw tx hash, Merkle proof, header
  proof of work, both Esplora hosts agreeing; Ethereum/Tron cross-checked against second sources
  (`account/`; Ethereum's second source is Infura with the user's free key, `account/eth.rs` +
  `eth/infura.rs`, ADR-0023; the rollups against Infura's node for each, ADR-0026: transactions from its own node, internal transfers and native histories by
  balance/nonce arithmetic in `check/balances.rs`, token histories by `eth_getLogs` or token balance; activity
  bands by Infura's nonce, Sourcify names by its own request + Infura's code hash, ADR-0024; Alchemy,
  `eth/alchemy.rs`, checks traces read before ADR-0023; bridge deposits by its own decoder, `eth/bridges.rs` (ADR-0025, ADR-0028; ZKsync with its own Bridgehub call, `eth/zksync.rs`, ADR-0030; Hop with each bridge's own token call, `l1CanonicalToken()` or the CCTP bridge's `nativeToken()`, `eth/hop.rs`, ADR-0031; Synapse with its own slot reads, `eth/synapse.rs`, ADR-0032; Wormhole with its own decoder and reads, `eth/wormhole.rs`, ADR-0033); rollup withdrawals and their Ethereum finalization by `eth/withdrawals.rs`, ADR-0027); own request/parsing code, never the cache; tests
  on saved real responses (`tests/fixtures`); a busy Tron trace's history rows confirmed by the lists of its histories, read once before the
  transactions, their blocks dated by `TronNode::block_times` (Tron's 3-second slots), anything else checked alone (`settle_by_lists` in
  `account/check/lists.rs`, tests `tests/account_lists.rs`, ADR-0093); `tests/error_rates/` is the measured-error-rate corpus (`wasabi`/`court`/
  `bitfinex`/`bitfinex-accounts`/`court-accounts`/`wbtc`/`okx-tron` `.json.gz`, `SOURCES.md`, `baseline.json`; format in `corpus.rs`; made by `examples/error_rates.rs`
  (`wbtc`: change detection on the payments the WBTC Factory contract's mint and burn requests state, ADR-0096, builder `examples/error_rates/wbtc.rs`, rows `tests/error_rates/wbtc_rows.rs`; `okx-tron`: the deposit check alone on 150 Tron addresses drawn from OKX's own list, ADR-0096 part B, `examples/error_rates/okx_tron.rs`, `tests/error_rates/okx_tron_rows.rs`),
  recomputed by `tests/error_rates.rs`, which checks `docs/tracing/ERROR_RATES.md` and writes it with
  `CT_WRITE_ERROR_RATES=1`, ADR-0035 B)
- `crates/ct-cli` – `chaintrail` binary
- `crates/ct-labels` – label packs (TOML; a pack's `basis` and a group's `role`, `listed_from`, `listed_to`, ADR-0044; a pack's or group's `caution`, what the label does not establish, shown beside it by `CautionTag` in `components/bits.tsx` and first in a trace's label note; UI wording `lib/labelBasis.ts`), index, OFAC importer; `build.rs` embeds `data/labels/*.toml` and writes every address set in a compact form (ADR-0087: Elias-Fano over each record's first 8 bytes, written by `src/compact/encode.rs`, searched in place by `src/compact.rs`; the files in `data/labels/sets` stay as they are; `examples/set_lookup.rs` times lookups, `-- --check` the file's check) into one data file, `chaintrail-address-sets.bin` in the build's output folder (ADR-0092: format `src/compact/file.rs`; `src/sets_file.rs` finds it in the folder the program names, beside the program or where it was built, checks its SHA-256 digests compiled in at start, on other threads while the packs parse, and memory-maps it, the one `unsafe` call; the desktop shell's `build.rs` links it into `app/src-tauri/gen/address-sets/` for `tauri.conf.json`'s resources and `main.rs` names the resource folder; the workflows check the installers carry it)
- `data/labels` – built-in label packs + `SOURCES.md` (generated)
- `tools/import_graphsense.py` – regenerates `gs-*.toml` packs from a GraphSense checkout
- `tools/import_exchanges.py` – regenerates the `ex-*.toml` packs from the exchanges' own reserve lists
  (ADR-0044: `basis = "entity_published"`, history kept with `listed_from`/`listed_to`; tested by
  `tools/test_import_exchanges.py` on `tools/fixtures/exchanges`); `docs/LABEL_SOURCES.md` is the register of
  every label source looked at (add a found source there, with its status); `tools/import_registry.py`
  regenerates `ledger-clear-signing.toml` (contracts with the name and owner their registry entry states); `tools/import_wbtc.py`
  regenerates `wbtc-custody.toml` (read from the ledger, never from wbtc.network: its terms forbid it); `tools/import_l2beat.py`
  regenerates `l2beat-escrows.toml` (rollups' and app chains' bridge escrows as L2BEAT lists them, a third party's); `tools/import_pools.py`
  regenerates `mining-pools.toml` (Bitcoin pools' payout addresses from bitcoin-data/mining-pools); `tools/import_coinbase_pools.py`
  writes `mining-pools-chain.toml` (every block's coinbase read, matched against those pools' tags); `tools/import_romiti.py`
  regenerates `romiti-mining-pools-2019.toml` (the authors' CC BY 4.0 Zenodo release; never the unlicensed GitHub copy); `tools/import_thorchain.py`
  regenerates `thorchain.toml` and `mayachain.toml` (vault addresses and routers from a node of each network, earlier vaults kept
  with their dates); `tools/import_bridge_apis.py` regenerates `relay.toml`, `meson.toml`, `rhino.toml`, `debridge.toml` and `wanchain.toml` (addresses the services state through
  their own interfaces or documentation; the place for the next such service); `tools/import_justlend.py` regenerates `justlend.toml` (Tron lending markets from the protocol's own directory); `tools/import_tronscan_tags.py` regenerates `tronscan-tags.toml` (Tronscan's public name tags of services that hold customers' funds, from its holder lists and address search; Medium, third party, ADR-0101); `tools/import_etherscan_tags.py` regenerates `etherscan-tags.toml` (Etherscan's name tags of exchange and service wallets and of customers' deposit addresses, from the open copy dawsbot/eth-labels, no request; ADR-0101 point 7; a wallet tag on another chain's page taken for Ethereum where a node says the address is an account that has signed there, the answers kept in `tools/fixtures/etherscan_tags/ethereum-accounts.json`, and such accounts named on the three rollups too, ADR-0103 and its addendum); `tools/import_cospend_published.py` regenerates `cospend-published-wallets.toml` (Bitcoin addresses spent in one transaction together with an address an exchange publishes itself, read from mempool.space; the project's match, Medium, measured in every run by the inputs that already carry a label, ADR-0102); `tools/import_swept_into.py` regenerates `swept-into-wallets.toml` (Bitcoin addresses that labelled addresses of one exchange are emptied into, whole, in three or more transactions, read from mempool.space; the project's match, Medium, measured in every run by the addresses found that already carry a label, ADR-0109); `tools/import_swept_together.py` writes `swept-together-deposits.toml` and its sets from the same saved pages, no request (the other addresses a single-output transaction spends with labelled addresses of one exchange, where two such labels meet; the project's match, Medium, ADR-0112); `tools/import_deposit_contracts.py` writes `deposit-contracts.toml` from the linking study's count of contract codes, no request (ADR-0127); `tools/import_company_keys.py` writes `company-keys.toml` the same way (ADR-0132: `[[key]]` rows, keys a company puts into all its shared-signature Bitcoin addresses, which name nobody); `tools/import_ledger_wallets.py` writes `ledger-wallets.toml`, `ledger-wallets-reported.toml` and their sets from the export of the whole-ledger study, no request (services' Bitcoin wallets as a grouping of every shared spend of the ledger finds them, each built in as a short list of its addresses; the project's match or, in the second pack, a third party's name said as that party's, Medium at most, ADR-0135; `tools/import_tron_deposits.py` writes `tron-deposit-addresses.toml`, its `-reported` twin and their sets from the linking study's export, no request (deposit addresses on Tron named by who lends them energy or pays their fees, ADR-0137; `matched-company-wallets.toml` and its twin are the same study's company wallets, kept by hand); `named-wallets.toml`, `named-wallets-reported.toml` and `service-published-wallets.toml` are kept by hand: wallets named one by one, each group with what its name rests on); `tools/import_shapeshift.py` regenerates `shapeshift-dao-treasury.toml` (the ShapeShift DAO's treasury addresses from its app's own source; a DAO's treasury, never worded as the old exchange); `tools/import_oss_directory.py` regenerates `oss-directory.toml` (addresses open-source projects file in OSS Directory; Low, never an end, ADR-0063); `tools/import_shapeshift_deposits.py` regenerates `shapeshift-deposits-2019.toml` (ShapeShift's Bitcoin deposit addresses of 2019 and 2020 as a research paper's data set matched them; Medium, third party; its `--check` is the ledger sample kept in `tools/fixtures/shapeshift_deposits/ledger-sample.json`, ADR-0111); `tools/import_defillama_cex.py` regenerates `defillama-cex-wallets.toml` (the wallets DefiLlama lists for each exchange, read from a clone of its adapters repository as text, never run; Medium, third party, measured in every run by the addresses another pack also names, ADR-0110); `tools/import_codatta.py` regenerates `codatta-sample.toml` (the named services of Codatta's public 10,000-row sample; no source per name, so Low, never an end; the rule for every source that cannot be checked, ADR-0063 addendum of 2026-12-22); `tools/import_address_sets.py` adds to the address sets (ADR-0062: lists too long for a pack file, a pack's `[[set]]` naming a file of sorted 20-byte records in `data/labels/sets`, written by `build.rs` in its compact form (ADR-0087) into the data file installed with the program (ADR-0092) and searched in place by `LabelIndex`; `okx-deposits`, OKX's customer deposit addresses, never removes; `--graphsense <checkout>` writes `bitmex-reserves`, `sextortion-spam` and `samourai-coinjoin-users`, Bitcoin sets of one address form each; `--walletexplorer DIR [--fetch]` writes `walletexplorer-wallets`, every address of every wallet WalletExplorer.com's front page names, from the site's CSV export, each kept as its first 8 bytes (`key_bytes`, ADR-0062 point 9), ADR-0063 addenda; `--walletexplorer-groups DIR [--fetch]` writes `walletexplorer-published-groups`, the wallets that site groups without a name, named where one holds three addresses one exchange publishes itself and no other service's, the project's match, Medium, ADR-0107); `tools/import_uk_sanctions.py`
  regenerates `uk-sanctions.toml` (addresses in the free text of UK designations); `tools/import_ofac_dates.py` gives each
  address of `ofac-sdn.toml` its `listed_from`, the day OFAC's yearly change file first prints it (run after `labels update-ofac`); `tools/import_eu_sanctions.py`
  the same for the EU's consolidated list (`eu-sanctions.toml`); `tools/import_forfeiture_notices.py` adds to
  `forfeiture-notices.toml` the addresses in forfeiture.gov's running notices (never removes; no names kept)
- `tools/refresh_labels.py` + `.github/workflows/label-refresh.yml` – the weekly label refresh (ADR-0106): runs the
  import tools as they are, puts a source back that fails or shrinks, `labels/weekly` merges on green (`label-merge.yml`,
  opened with the owner's secret `LABELS_PR_TOKEN` so its checks start), `labels/weekly-review` waits for a reader; a new import tool gets a line in its `SOURCES` or `LEFT_OUT` (tests `tools/test_refresh_labels.py`);
  `docs/MOST_WANTED.md` is written by `ct-verify/examples/most_wanted.rs` (`-- --write`; notes on wallets already looked
  into in `examples/most_wanted/notes.toml`; `wbtc-custody`, the official packs, `l2beat-escrows` and `oss-directory` keep what their source
  dropped, dated, only through this tool: refresh them with `--only ID`, not by the import tool alone; half of each sampled set held out so `named_ends` stays an honest measure)
- `tools/look_up_wallets.py` + `.github/workflows/wallet-look-ups.yml` – the weekly look-up of the most wanted unnamed wallets
  (ADR-0168): the list `data/wanted-wallets.tsv`, the sources and their limits in the tool's `SOURCES` (a new one needs the owner's
  yes and a measured sample), names proposed in a draft from `labels/look-ups` and read first, turned-down ones in
  `data/look-ups-left-out.tsv`; sources marked `held` (their terms forbid passing content on) are leads: only by `--only`, never in the job,
  their finds never in the repository; off unless the repository variable `WALLET_LOOKUPS` is `on`; tests `tools/test_look_up_wallets.py`
- `tools/save_sideshift_swaps.py` + `.github/workflows/sideshift-swaps.yml` – SideShift's public list of swaps saved
  before it is gone, on the branch `data/sideshift-swaps` that only this job writes, one commit a day, holes in
  `periods.csv` (ADR-0128; tests `tools/test_save_sideshift_swaps.py` run the workflow's own shell)
- What a label says to a reader (ADR-0169): its `entity`, `role` and `caution` never name a source; `tools/plain_words.py` rewrites them after ANY import tool or
  hand edit (`python3 -B tools/plain_words.py data/labels`; `--check`), keeps the source's words in `note` and in a comment, and holds every wording in one table; the refresh calls it
- `data/label-candidates` – packs prepared for review, not built in (README there; a test keeps them valid and
  free of conflicts with built-in labels); a pack moves to `data/labels` only after a person has read it (empty since
  2026-12-18: the owner had every held-back set built in, each with its source and a caution, weak ones Low so they never
  end a trace, ADR-0063; `court-order-deposits-unconfirmed.toml` is one of them, the confirmed ones are
  `court-order-deposits.toml`, ADR-0044 addendum of 2026-12-14; before that, 2026-12-13: the owner approved the first six sets, now built in with a caution each; the court packs
  `court-*.toml` and `fbi-notices.toml` are written by hand from the documents named in each group (`court-exchange-statements.toml`
  an exchange's own statement of its wallets in a court record, `entity_published`, Medium, dated, ADR-0078); `kucoin-rollup-wallets-2022.toml` is written by hand the same way from KuCoin's own wallet list of 2022 (its rows on Arbitrum One and OP Mainnet, the chain read from the post's block heights and checked by the balance there), and addresses
  a case caption names without stating a crime have the category `forfeiture`, not an endpoint);
  `tools/import_incidents.py` writes `defihacklabs-attackers.toml` (attackers kept only as the sender of the
  attack transaction named, read from a node); `tools/import_thefts.py` writes `tayvano-thefts.toml` from one
  researcher's public theft notes (theft roles only, named by date, never by victim) and
  `tayvano-service-deposits.toml`, the addresses those notes call a named service's deposit address;
  `tools/import_exchange_incidents.py` writes `exchange-incident-wallets.toml` (ADR-0091: the wallets that paid the
  address an exchange's own theft notice names, Medium, `derived`, until the notice's date; one entry per notice in
  the tool, the ledger's answers saved in `tools/fixtures/exchange_incidents`)
- `tools/import_official.py` – regenerates Ethereum/rollup/Tron packs from official protocol sources
  (DEX, bridge, mixer contracts, the rollups' own bridge contracts; USDT issuer from the ledger); `tools/label_addresses.py` is
  their shared address checks (EIP-55, Base58Check)
- `crates/ct-service` – `AppService`: every UI command (by kind in `btc.rs`, `accounts.rs`, `case_commands.rs`, `label_commands.rs`; tests in `tests/`); `views.rs` is the UI contract; `busy_start.rs` says when a forward account trace's start address is itself a busy wallet (ADR-0066: from the summary the trace read, an inference under the trace's own rule, no lead changed; UI `lib/busyStart.ts`, `components/BusyStart.tsx`, first in the Story and the reports; `historyLimit` in `lib/meaning.ts` words a history past the trace's limit as a limit); `label_notes.rs` what the label data says beside a trace (the start's label, which the engine never looks up backward, sanctions labels' listing dates, and every label the trace shows with its own record, basis and caution, ADR-0083: UI `labelRecord` and `traceLabels` in `lib/model.ts`; display only, UI `lib/labelNotes.ts`, `components/LabelNotes.tsx`); `cases.rs` keeps
  case files (ADR-0013) in `<app data>/cases`, with findings and bookmarks in `cases/memory.rs` (the finding form's simple way at Standard, "What happened, in your words", `lib/findingForm.ts`, ADR-0068), the
  activity log in `cases/activity.rs`, an import read into typed records with each trace kept as received text and every
  string checked by `cases/imported_text.rs` (ADR-0090; its tests in `cases/tests_import.rs`), whether a saved result hangs together in `cases/integrity.rs` (checked
  at saving, importing and opening; a damaged one is refused in plain words; its amounts by `ct_trace::sums`, ADR-0088) and search across cases in `cases/search.rs` (ADR-0036; UI
  `components/CaseMemory.tsx` (what a trace page needs), `components/CaseRecords.tsx` (the case page's parts), `lib/drafts.ts` (typed text kept until it is saved), `lib/memory.ts`, `components/Search.tsx`, `lib/search.ts`); `evidence.rs` keeps what each trace read (and where it was saved, so a check run after "Save to case" is logged in that case too), `recent.rs` the last finished traces, in memory and in `<app data>/recent` with their facts (only where a cache is kept; removed by "Forget my data"; a file of another version or one that does not hang together is deleted), so a reopened link shows its result with "Trace again" instead of running again, after a restart too (commands `*_trace_recall`; where neither holds it any more the page asks before tracing again, `asksBeforeRetrace` in `lib/formFold.ts`), and `verify.rs`
  runs "Verify facts" (ADR-0016; a saved trace's result made again from its facts by `remake.rs`, `Verification::remade`,
  ADR-0088 part B; the latest check of a trace of this run kept with its facts, `verify_recall`, read again by
  `lib/factCheck.ts`; the imported mark in every report, `importedBlocks` with `lib/imported.ts`; the quick check of the
  answer's facts, `VerifyRequest::scope = "answer"` with `answer_facts`, kept by `EvidenceStore::answer`, never said as the
  full check, `startQuick` in `lib/factCheck.ts`, ADR-0093; the time left `seconds_left` from the verifier's work units); every request a trace or a check sends is noted by the shared HTTP client (`ct_providers::requests`: time, host, SHA-256 of the answer, never a URL) and kept in `TraceData::requests` / `Verification::requests` for the evidence bundle (ADR-0060: UI `lib/bundle.ts` what is in the ZIP and its README, `lib/bundleExport.ts`, `lib/sha256.ts`; `trace_evidence` hands out the evidence file's text; ADR-0072, both off unless ticked in the Export menu: a trace's log also keeps the answers as received, `answers.rs` holds those naming its report for the newest four traces in memory, `trace_answers` hands out the main route's, never one holding a key; `timestamp.rs` sends one hash of the fingerprint with random bytes to two OpenTimestamps calendars, `lib/ots.ts` writes the `.ots` proof); `withdrawal.rs` the rules of "Label an exchange from your own withdrawal" (ADR-0050: who paid the user's address in a transaction; UI `components/WithdrawalSeed.tsx`, `lib/withdrawalSeed.ts`; the label goes to the user's own pack, never over a source's label); `settings.rs` keeps the Alchemy and Infura keys (asked for in place where a page needs them, ADR-0042: UI
  `components/KeySetup.tsx`, `lib/keys.ts`; a pasted endpoint address gives its key, `key_from_paste` in `verify.rs`) and the optional TronGrid
  and Tronscan keys (ADR-0020; sent in a header by the shared HTTP client, `ct_providers::HostKeys`)
  (in the system's keychain, `keychain.rs`, ADR-0172, and in `<app data>/settings.json` only where that cannot be used; UI `components/Keychain.tsx`,
  the demo's `&keychain=locked|none`; never sent to the UI, logs or exports); `update.rs` the version check, one request to api.github.com only when the user presses Settings' "Check for a newer version" (ADR-0065; UI `components/UpdateCheck.tsx`, never on its own; it reads the release list, pre-releases included, ADR-0079); `privacy.rs` the proxy setting (applied to the
  shared HTTP client at start, `ct_providers::set_proxy`) and "Forget my data" (`ct_store::Store::clear`, the log);
  `logfile.rs` the log file kept small (one older copy); `error.rs` `short_reason` keeps a parser's words to 200 characters
  wherever they reach a message (UI `lib/errorText.ts` cuts any message too); the user's own label pack is written
  without a `.bak` copy (ADR-0079); log warnings never carry addresses or hashes
  (`ct_providers::redact_ids`); an imported case's traces carry `imported` until Verify facts passes here
- Bitcoin address page: `views/AddressView.tsx` with `lib/addressPage.ts` (older pages by `btc_address`'s `after`, "Only payments out" over the rows loaded)
- Bitcoin transaction page: `views/TxView.tsx` asks "Which address did you pay?" where it finds likely change, one
  trace per payment output (ADR-0081); `components/ChangeWarning.tsx` warns on the trace form before every output of
  such a transaction is traced
- A trace from several starts (ADR-0095, TRACING.md "Several starts" and rule 1a): one trace, one accounting. Bitcoin
  `Seed::Several` in `ct-trace/src/btc.rs` (forward only, `MAX_STARTS`), accounts `AccountSeed::more` with a share and
  mixing point per start (`account/engine/mod.rs`, both directions); a traced part that reaches a seed output or
  transfer ends there in its own lead, `StopReason::AtStart`, so nothing is followed twice; requests carry `more`
  (`views.rs`), the command line `--also`; tests `ct-trace/tests/btc_several.rs`, `account_several.rs`
- A trace from several starts in the UI (ADR-0095): `lib/model.ts` `Trace.starts`, `shareBase` (the traced amount
  less the `at_start` leads, what every share is of; `isAtStart`, `leadShare`, `countedTwice`, `seedAmountAt`), the
  words in `lib/starts.ts` (the Story's first line, the reports' start blocks and table, `components/StoryView.tsx`)
  and "Counted at another start" in `lib/meaning.ts` (a new switch on stop reasons handles `at_start`: an amount,
  no share, no end, no follow-up); links carry the other starts in `more` (`lib/route.ts`, `MAX_STARTS` as the
  engine's); the forms' rows `components/MorePayments.tsx` (`lib/btcForm.ts`, `lib/accountForm.ts`: Bitcoin forward
  only); a lead of several transfers followed whole, `nextTrace` in `components/DetailsPanel.tsx`; address pages'
  ticked payments, `lib/tickStarts.ts` + `components/TickBar.tsx`; the workbook's Starts sheet; the made-up traces
  `fixtures/synthetic-eth_trace_several*.json`, checked by `lib/starts.test.ts` and `e2e/starts.e2e.mjs`
- Pages and reports that start or state a trace: the account transaction page's "Follow this payment" box, `lib/txStarts.ts`
  + `FollowBox` in `views/AccountTxView.tsx`; a trace link not pressed in this window asks before tracing, `lib/linkIntent.ts`
  with `asksBeforeRetrace` (mock mode only with `&ask=1`); `recent.rs` keeps the last 16 finished traces, a checked one
  dropped last; the reports' main route is the largest single path in order, `routeSteps` in `lib/reportParts.ts` (from
  `routeWays`' first way); `lib/freezeRead.ts` the one read of the address paid, shared by the Story and the reports
  (`TraceContext.freeze`); the "Report to hand over" button asks for the page-one details once per trace (`asksAboutFirst`, `carryAbout`
  in `lib/reportAbout.ts`); a proxy set or changed since start stops every request until the next start
  (`ct_providers::set_proxy_pending`, `SettingsView.proxy_pending`); a message names a file, never its whole path
  (`short_path`, `file_name` in `ct-service/src/error.rs`)
- The wallet that spent the coin (ADR-0139, TRACING.md §3.3b): `label.same_wallet` and `service.same_wallet` in
  `ct-trace/src/btc.rs`, a payment that also pays back to a labelled or busy address it spends from, never one a sign of
  several parties marks (`joint_but_for_price` in ct-heuristics); measured by
  `ct-verify/examples/same_wallet_eval.rs`. An end known only by its activity is "Busy wallet, owner unknown", never a
  service (ADR-0138): `isBusyOnly` in `lib/leadNames.ts`, the group `busy` in `lib/story.ts`, `shown_title` in `ct-cli`
- One name for one end (ADR-0080 addendum): `lib/leadNames.ts` (`leadName`, `leadKind`, `leadMeaning`, `changeAlsoEnd`),
  applied by `nameLeads` in `lib/model.ts`, so lists, the Route heading, "Route to", details, the spoken summary and
  reports say a not-followed lead at a labelled address as the Story does ("Stopped at a labelled address…", never an
  end, never counted as an exchange; a Low name on a busy wallet said with its caveat); `routeChoices`,
  `routeLengthText`, `finishedSummary` in `lib/story.ts`; `documentSays` in `lib/documented.ts`, a documented case's
  court claims in the Story, as the document's; `lib/autoLook.ts` + `components/AutoLook.tsx`, the look one step past a
  sweep made by itself after a trace that just finished (ADR-0077 addendum; the demo's `&sweep=1`, kept with a saved trace as `view_state.look`); backward
  "Trace further back anyway" past a service, `BEHIND_SERVICE_TEXT` in `lib/nextSteps.ts`; the freeze route first in a
  forward Story of a freezable token, its place kept, `storyFreezeAddress` in `components/FreezeRoute.tsx`, the busy
  start folded into a sentence, `busyClause` in `lib/busyStart.ts` (ADR-0084 and ADR-0066 addenda)
- The graph and the board on any window: `lib/graphFit.ts` holds the spacing (`layoutToFit`, from the graph alone) and
  which captions stand over a graph too small for all (`placeCaptions`); a trace of up to `SMALL_GRAPH_NODES` points
  opens whole; captions are at least 12 px, and no demo trace may print fewer amounts or names than `e2e/drawn.e2e.mjs` says. The main route stands straight
  across and everything else under it (`lib/mainRows.ts`, ADR-0116); side lines meet a point on the point itself
  and keep off other amounts (`components/graph/ways.ts`, `lines.ts`; `e2e/lines.e2e.mjs`); a crowded trace opens on that route alone
  (`opensOnMainRoute`, `mainOnly` in `lib/graph.ts`) with the rest in counted groups that open one route at a time
  (`lib/bundles.ts`), "Show every route" draws all; a long route is shown whole, start and end in view, down to `MIN_ROUTE_ZOOM`; `overview` in `lib/graph.ts` keeps points and lines a
  least size in a view too small for captions; amber is a caution only, the route `--route`, a choice `--select`
  (`lib/colours.test.ts`); the legend explains only what is drawn (`lib/legend.ts`). `components/PointBar.tsx` is the bar beside a
  point (its actions from `lib/pointMenu.ts`, `markMenu`; an end past the trace's limit says why it has none). `sideIsHidden` in `lib/layout.ts` (`sideHidden: null` is "by window width"); `.board.story-wide` is the
  Story at Standard with the panel as a bar under it (`.list-beside` once its list is opened: the panel beside the
  Story; while the panel is hidden its actions are `KeepActions` in the view bar); a short window (`SHORT_WINDOW`) scrolls the page. `recordsFrom`
  in `lib/nextSteps.ts` says whether the records request is the main button. A mark that opens nothing is flat
  (`.story-mark`), a word that opens its part of "More about this answer" is a `.story-opens` button; a new fold under the Story's answer goes into "More about this answer" as a `.story-more-part`
- A payment into THORChain (ADR-0104): `ct-core/src/swap.rs` (the record's types, memos, asset names),
  `ct-providers/src/thornode.rs` (the network's own record by transaction id, gateway.liquify.com), said by
  `ct-service/src/swaps.rs` beside a forward trace (`TraceView::swaps`, `AccountTraceView::swaps`: the record as the
  network's statement, each payment out read from the chain it is on; a note, never a lead or an amount), UI
  `lib/swaps.ts`, `components/Swaps.tsx`, `swapBlocks` in `lib/report.ts`; a trace that has just finished carries on
  by itself on the other chain (delivered bridge deposits too): `lib/carryOn.ts`, `components/CarryOn.tsx`, in the
  demo only with `&carry=1`; the demo trace `fixtures/synthetic-btc_trace_swap.json` is written by
  `CT_WRITE_UI_FIXTURES=1 cargo test -p ct-service swaps`; `e2e/swaps.e2e.mjs`
- A payment into FixedFloat or SideShift (ADR-0134, TRACING.md §4.10): the rule `ct-heuristics/src/payout_match.rs` (its
  rates and the services' paying wallets are constants there, never labels), measured by `ct-verify/tests/payout_match.rs`
  on `tests/payout_match/`; read after a forward trace by `ct-service/src/payout_match.rs` (`payout_matches` in both trace
  views) with `AccountProvider::payments_between` / `prices_at` and `BitcoinProvider::address_txs_between`
  (`between.rs`, `prices.rs`, `esplora/between.rs`, `esplora/raw_block.rs`); UI `lib/payoutMatch.ts`,
  `components/PayoutMatch.tsx`, `payoutMatchBlocks` in `lib/report.ts`; "possibly" with its chance, never followed by
  itself: "Follow it" starts a trace marked `via=payout` (`matched` in `lib/route.ts`), which says so first; the demo trace
  `fixtures/synthetic-eth_trace_payout_match.json` is written by `CT_WRITE_UI_FIXTURES=1 cargo test -p ct-service
  payout_match`; `e2e/payout.e2e.mjs`. Test data holds no customer's address or transaction id
- A payment into SideShift in the service's own list of swaps (ADR-0143, TRACING.md §4.11), asked before the arithmetic above:
  the rule and the list's coin names `ct-heuristics/src/listed_swap.rs`, the row's types `ct-core/src/swap_list.rs`, the saved
  list `ct-providers/src/saved_swaps.rs` (raw.githubusercontent.com, the day of the payment only), the note
  `ct-service/src/payout_match/listed.rs` (`PayoutFound::Listed`), `listedNote` in `lib/payoutMatch.ts`; the demo's
  `fixtures/synthetic-eth_trace_payout_listed.json` is written by the same test
- A payment through Bridgers (ADR-0147, TRACING.md §4.12): `ct-core/src/bridgers.rs` the notes and addresses, `ct-heuristics/src/bridgers.rs` the lines,
  `ct-service/src/swaps/bridgers.rs` the note both ways (`SwapView::back`), UI `lib/bridgers.ts` in the same `components/Swaps.tsx`; the demo's
  `fixtures/synthetic-btc_trace_bridgers{,_back}.json` are written by its tests with `CT_WRITE_UI_FIXTURES=1`
- A swap network's vault by its own notes (ADR-0148, §3.8, `service.swap_vault`): `ct-heuristics/src/btc/swap_vault.rs`, `vault_end` in `ct-trace/src/btc.rs`;
  at a busy end and on the address page `ct-service/src/swap_vault.rs` (`TraceView::swap_vaults`, laid over the busy end by `asVault` in `lib/model.ts`), UI
  `VaultNote` in `components/KeyName.tsx`; the demo's `fixtures/synthetic-btc_trace_swap_vault.json` likewise
- A payment into NEAR Intents (ADR-0125): `ct-core/src/intents.rs` (the record's types, `follow_intents`),
  `ct-providers/src/near.rs` (NEAR's public ledger through FastNEAR: about 10 requests a host without a key, then minutes
  of refusal, so one refusal ends the lookup; optional free key in Settings, `CT_FASTNEAR_KEY`; never the service's own
  1Click lookup, whose terms forbid it), the note `ct-service/src/swaps/intents.rs` (its live measurement
  `intents/measure.rs`), UI in the same `lib/swaps.ts` and `components/Swaps.tsx`; the engine's rule
  `label.change_address` (`change_to_service` in `ct-trace/src/btc.rs`, tests `tests/btc_change_address.rs`) works from
  a label whose note says "change address"
- USDC moved by Circle's CCTP (ADR-0117): `ct-providers/src/bridges/cctp.rs` (burn and mint records, contracts per chain)
  and `alchemy/cctp.rs` (the mint found on the other chain, repeated burns); `ct-trace/src/account/passed_on.rs` a burn by
  the contract a lead ends at, read after the trace and reapplied by `remake.rs`; checked by `ct-verify`'s
  `account/eth/cctp.rs` and `arrivals.rs`; UI `bridgedAmount`, `sentAcross` and `continueRoute` in `lib/cross.ts`; demo
  traces `fixtures/{eth,arb}_trace_cctp.json`, `lib/cctp.test.ts`, `e2e/swaps.e2e.mjs`; labels `circle-cctp.toml`
- An end on Tron whose fees one company's wallet pays (ADR-0150, TRACING.md §4.13, `service.fee_payer`): the rule `ct-heuristics/src/fee_payer.rs`, the list
  `energy-lenders.toml` (`[[lender]]` rows that name nobody, `LabelIndex::fee_lender`; `tools/import_energy_lenders.py`), the page
  `AccountProvider::fee_page` (`trongrid/loans.rs`), the note `ct-service/src/fee_payer.rs` (`AccountTraceView::fee_payer`; dropped where `pays_into` names
  another), its loan kept as `AccountRecording::fee_loans` and checked by `ct-verify`'s `account/check/loans.rs`; UI `lib/feePayer.ts`,
  `components/FeePayer.tsx`, `feePayerBlocks` in `lib/report.ts`; the demo's `fixtures/synthetic-tron_trace_fee_payer.json` is written by
  `CT_WRITE_UI_FIXTURES=1 cargo test -p ct-service fee_payer`; `e2e/names.e2e.mjs`
- A busy end that pays into one exchange (ADR-0100): `ct_heuristics::pays_into`, said by `ct-service/src/pays_into.rs`,
  UI `lib/paysInto.ts` and `components/PaysInto.tsx`; "possibly an address at", always Low, never the end's name;
  forward traces on Tron, on Ethereum where a token reached the end (addendum: an entity's name is compared without a
  wallet number, `without_wallet_number`) and on Bitcoin (newest page, payments out of the address's spends, published
  wallets only: the Bitcoin addendum); measured by `ct-verify/examples/name_eval.rs`, pinned by
  `ct-verify/tests/named_service.rs` on `tests/named_service/{tron,ethereum,bitcoin,bitcoin-pays-into}.json.gz` (the two
  Bitcoin rules on payments into an address were not built)
- Words and marks that must agree (an outside comparison, 2026-12-22): a step is a "step" on screen and in reports
  (`stopWords`, `leadTitle` rewrite the engine's "hop limit reached"; "hop" only in the Advanced Route table and the
  glossary); a lead stopped at a labelled address has the colour of its bar in every view (`--n-labelled`, `drawnStyle` in
  `lib/meaning.ts`); the folded form's line and "Edit" both take the result's own facts (`factsOfResult`, `formAsTraced`
  in `lib/formFold.ts`); the short report lets its bars break over a page (`flow`) before it drops a route step
  (`shortPdf`); `ownHref` in `lib/route.ts` is the Story's "This is my own payment"
- The start's own sweep (ADR-0105): forward, a transaction spending a start address is a service stop only when
  `START_WALLET_LABELLED_MIN` other addresses spent with it carry one service's label (`start_wallet_named` in
  `ct-trace/src/btc.rs`, tests in `tests/btc_trace.rs`); measured by `ct-verify/examples/same_wallet_eval.rs`
  (leave one out, no pack on both sides); `named_ends` counts `label.same_wallet` ends as named
  Ordinary payments out of a start address the same way (ADR-0162); only "Trace onward through this service" goes past it (`past_start`,
  route `pastStart`); an end's address with a label of its own: `ownLabel` in `lib/model.ts`, `lib/startEnd.test.ts`
- "Are these wallets connected?" (ADR-0115, TRACING.md §3.5): the rules `ct-heuristics/src/btc/connect.rs` (`joint` says which
  shared spends are a CoinJoin or a purchase and count for nothing; `links`, `waves`, `groups`), the reading and the answer
  `ct-service/src/connect.rs` (Ethereum, rollups and Tron: dealings, and on Tron one key that signed for two accounts joins them, said as control and
  never one owner, the key recovered in `ct-providers/src/trongrid/signer.rs`; a first ether on Ethereum is listed only, ADR-0121:
  `ct-heuristics/src/account/connect.rs`, `connect/accounts.rs`, command `account_connect`; Bitcoin: command `btc_connect`, with progress and Stop; `connect/outward.rs` looks further out
  through wallets nobody asked about, as far as `ConnectLimits` says (the person's "How far to look"), over the strong signs `connect/web.rs` in ct-heuristics keeps, the change of a payment among them by the score card
  `btc/change_card.rs`, ADR-0120; traces ask it too, ADR-0123: `with_card`, read by `ct-trace/src/btc/change.rs`, on by `TraceConfig::change_card`, what it only compares kept and
  checked as `Recording::habits` and `uses`, which reads only what the guess still hangs on (`hangs_on` in `change_card.rs`), first what `BitcoinProvider::held` says was read, measured by `ct-verify/examples/card_eval.rs` on `tests/change_signals/card.json.gz` and before/after by `examples/card_traces.rs`), `ct-cli/src/connect_cmd.rs`; UI `#/connect`:
  `views/ConnectView.tsx`, `lib/connect.ts` the words and the drawing's places, `components/ConnectMap.tsx`; a link opened
  elsewhere waits for the button; the demo's answer `fixtures/synthetic-btc_connect.json` is written by
  `CT_WRITE_UI_FIXTURES=1 cargo test -p ct-service connect`; `e2e/connect.e2e.mjs`
- A Bitcoin address named by the keys its spend shows (ADR-0132, TRACING.md §3.6): `ct_core::ShownKeys` (`TxInput::keys`,
  or the witness script, by `shown_keys()`), read in `ct-providers/src/esplora.rs`; whether an address is a company's
  `ct-heuristics/src/btc/company_key.rs`; the name `ct-trace/src/btc/keys.rs` (`key_label`; `KeyNames` for a trace, after
  the address's own label), the keys' rows recorded in `Recording::keys`; checked by `ct-verify/src/btc/keys.rs`; UI
  `lib/keyName.ts`, `components/KeyName.tsx`; the demo's `fixtures/synthetic-btc_{trace,address}_company_key.json` are
  written by `CT_WRITE_UI_FIXTURES=1 cargo test -p ct-service company_key`; `e2e/names.e2e.mjs`
- A company's payment known by where its change comes back (ADR-0149, TRACING.md §2): the pack `change-addresses.toml` (`[[change]]` rows, which name
  nobody; `tools/import_change_addresses.py` from `tools/fixtures/change_addresses/counts.json`), the words the index adds to the label's note
  (`ct_core::entity::CHANGE_COMES_BACK`), the engine's stricter reading in `change_to_service` (`ct-trace/src/btc.rs`); `ct-verify/tests/built_in_change_address.rs`
- Linked companies (ADR-0151): the hand-written list `data/linked-services.toml` (a row needs a source; names as the packs spell them), `links_of` in
  `ct-labels/src/links.rs`, `LabelView::links`; UI `lib/links.ts`, `LinkedCompanies` in `components/bits.tsx`; it changes no name, share or confidence; read again monthly
- One key on several chains (ADR-0133, TRACING.md §3.7, `label.same_key`): the recipes `ct-heuristics/src/one_key.rs`, the name
  `ct-trace/src/same_key.rs` (`account_twins`, `bitcoin_twins`, `AccountTwin::proved`; the labels asked by `LabelLookup::of_twin`, never `lookup`), the proof on
  account chains `AccountProvider::own_signature`, kept as `twins` and `own_keys`, checked by `ct-verify`'s `account/check/signed.rs`; "connected?" `LinkKind::OneKey`; UI
  `lib/keyName.ts`, `components/KeyName.tsx`; the demo's `fixtures/synthetic-tron_{facts,trace}_same_key.json` are written like the company key's
- Reading ahead on Bitcoin (ADR-0113): `ct-providers/src/ahead.rs` (`ReadAhead`, wrapped round the provider under any recorder), hints from
  `ct-trace/src/btc/ahead.rs`; no result may depend on it (every `btc_trace` test runs both ways); the second source is asked after `PATIENCE` (`bitcoin.rs`). An address paid that is
  past the history limit stops the trace; reading on is a button that says its wait (`readOn` in `lib/goOn.ts`, ADR-0114). `lib/namedBy.ts` says whether a name is confirmed
- The labelled address most of the money went through opens the answer (ADR-0141): `lib/onTheWay.ts`, used by `lib/story.ts` and
  `lib/storyMoney.ts`; `lib/goesOn.ts` the way on to another chain at a swapped or bridged end; `lib/savedTitle.ts` a saved trace's suggested
  title; a Low name says so where a view draws it (`weakLabelled` in `lib/model.ts`, `drawnName` in `lib/names.ts`); `RouteRow.step` counts 1, 2, 3
- The demo's recordings are made again by `tools/record_demo.py` (live, one payment after another; tests `tools/test_record_demo.py`):
  do so after a change to what a trace finds. `app/ui/fixtures/earlier/` keeps older ones for tests of shapes the new ones no longer show
- One result per page: `components/traceRun.ts` (`useTraceRun`) is the one hook behind both trace pages: a result is
  shown only under the request it was made for. The results panel's words are `lib/panelWords.ts` (plain at Standard, the
  trade's at Advanced). A payout chain's ends are counted apart in the answer (`MLead.pastChain`, ADR-0099)
- A coin's spend from the address page already read (ADR-0119): `BitcoinProvider::known_spend` (kept by `ReadAhead`, only a
  confirmed spender counts), recorded in `Recording::shown_spends`, proved by `check_shown` in `ct-verify/src/btc/check.rs`
- An account address page is three reads (ADR-0124): `account_address` labels and payments, `account_facts`, `account_holdings`
  (tokens, freeze lists; what the Story, reports and the freeze request ask for); the demo's `&late=1` holds the last two back
- A Bitcoin check asks both sources side by side (ADR-0122): `ct-verify/src/btc/share.rs`, fed by the requests `plan.rs` lists; a
  proof from either, agreement from every one; blockstream.info's share capped (`HELPS_MAX`: it refuses all after about 1,400)
- Fewer Tron requests and faults kept apart (ADR-0118): `ct-providers/src/trongrid/slots.rs` block heights from block times;
  `AccountProvider::transfers_past` one request that shows a token history too long to read (`known_too_long` in
  `ct-trace/src/account/engine/reads.rs`, kept in `AccountRecording::long_histories`, checked by `ct-verify`'s
  `account/check/long.rs`); `ct-service/src/fault.rs` `caught` round every command of the desktop shell and `serve.rs` (a new
  command goes through it); `ct-providers/src/damage.rs` damaged answers for the tests (a new reader or checker gets its
  line in the two `tests/damaged_answers.rs`), searched longer weekly by `.github/workflows/damaged-answers.yml`
- "Verify facts" says its time (ADR-0093 addendum): the plan counts work in requests (`ct-verify/src/answer.rs`,
  `btc/plan.rs`, `account::work`), `ct-service/src/check_time.rs` turns it into seconds per chain (command `verify_plan`),
  `ct_providers::requests` `RequestLog::waiting` names the source waited for, `second_try.rs` asks once more at the end what
  a source refused (never `ProviderError::NotHeld`); UI `components/CheckProgress.tsx` is the one place that shows it, words
  in `lib/verification.ts`. The check of the answer's facts only is on Bitcoin too. A check that confirmed no fact is
  "Not checked" (`verdict` kind `nothing`; the activity log keeps `confirmed`). A long Tron check without both keys says its
  time with them (`CheckPlanView::with_keys`); a host that suspends its callers keeps a gap (`HostPace::floor` in
  `ct-providers/src/http.rs`, ADR-0093 addendum of 2026-12-22)
- The installers open themselves (ADR-0157): `app/src-tauri/src/open_check.rs` + `open_check.js` (`--open-check <folder>`: start page, label file, a
  stored trace, its graph, a saved report), run by `tools/open_installer.py` and `.github/actions/open-installers` in `test-build.yml`, the Mac's and `release.yml`
- Reports: every one is finished by `finishReport` in `lib/report.ts`, which marks one made in the demo (`lib/demo.ts`); the
  short report's file is laid out by `shortPdf` in `lib/pdfExport.ts` (the graph where it fits). In a case the name and
  reference are the case's, the own address and what happened the saved trace's (`savedAbout` in `lib/reportAbout.ts`,
  `CaseTraceEntry::about`, `case.json` version 5)
- The desktop shell opens outside pages in the person's browser and refuses any other navigation (`app/src-tauri/src/links.rs`)
- Daily jobs (ADR-0131): `tools/live_check.py` + `live-check.yml` one stored payment per chain traced live; `tools/watch_jobs.py` +
  `tools/watch_locks.py` + `job-watch.yml` every schedule and the locks (`tools/locks.json`: a new or changed workflow's rights need
  their line, `python3 -B tools/watch_locks.py accept workflows`); posts are read with `tools/read_posts.py` and answered with
  `reply.yml` + `tools/post_reply.py`; the scheduled rounds are `docs/UPKEEP.md`; tests `tools/test_{live_check,watch_*,read_posts,post_reply}.py`
- The weekly label file (ADR-0130): `tools/publish_labels.py` with `.github/workflows/publish-labels.yml` makes, checks and signs it
  every day (tests `tools/test_publish_labels.py`; asks `ct-service`'s example `check_label_file`), into the release `labels`;
  the app looks once a week, `ct-service/src/label_update.rs` (its `PUBLIC_KEYS`; none: nothing is asked), and takes it with
  `LabelIndex::with_label_file` (`ct-labels/src/update.rs`), a pack this version cannot read staying as built in. A pull request that
  corrects or removes a wrong label names its pack in `data/label-corrections.toml`. UI `lib/labelUpdate.ts` the words and a trace's label
  file, `components/LabelUpdate.tsx`; the demo's `&labels=first|failed|newer|version|off|served|none`; `e2e/privacy.e2e.mjs`
- Privacy in the UI: `lib/privacy.ts` is the one list of hosts per chain and action (Settings' "Who sees your
  lookups", `components/Privacy.tsx`, linked from the start page; a new host in the code needs its line there,
  in PRIVACY.md and in the README: `privacy.test.ts` checks all three); `lib/imported.ts` the imported-trace mark;
  a not-found on a trace page offers the other chains whose ids look alike, by a button naming the hosts it tells,
  `lib/otherChains.ts`, `components/OtherChains.tsx` (ADR-0089); the start page's "Were you scammed? Start here",
  `components/ScamStart.tsx`
- `app/ui` – React + TS + Cytoscape UI; `src/api/types.ts` mirrors `views.rs` (change both together;
  `crates/ct-service/tests/ui_contract.rs` fails when field names, tagged variants or the command names of
  `serve.rs`, the desktop handler list and `Commands` differ, ADR-0049); hooks and oxlint's correctness rules linted by `npm run lint` (`.oxlintrc.json` says which React Compiler rules are off and why);
  `fixtures/` are real responses for mock mode and tests, except `synthetic-*.json` (Ethereum/Tron, made
  by `crates/ct-service/examples/synthetic_ui_fixtures.rs` until real recordings replace them);
  `lib/model.ts` turns Bitcoin and account traces into one model for graph, leads, details and exports;
  the graph's canvas is `components/GraphCanvas.tsx`, its parts in `components/graph/` (`shared.ts` what they share and
  remember, `events.ts` pointer and window, `update.ts` a change of the drawn graph, `arrange.ts` where points stand,
  `lines.ts`, `view.ts` and `opening.ts` what is in view, `names.ts` and `Captions.tsx`, `controls.ts`, `keys.ts`, `draw.ts`, `fonts.ts`);
  graph nodes carry an icon by label kind (`lib/glyphs.ts`, drawn by `lib/graph.ts` and the legend; display
  only, it states what the label states); the results board is `components/TraceBoard.tsx`, whose `Board` wires
  its parts in `components/board/` (`viewState.ts` the `ViewState` kept in the history entry, `drawing.ts` what
  the graph draws, `steps.ts` undo and redo, `follows.ts`, `menu.ts` the point menu, `snip.tsx`, `keys.ts`,
  `Tabs.tsx`, `Tools.tsx`, `ViewNote.tsx`, `Panels.tsx` a panel per tab, `layout.tsx` the bars, `Side.tsx` the
  results panel); every saved file of a trace is in the Export menu above it (`board/ExportMenu.tsx`, what each
  saves in `board/exports.ts`); the docs' tab lists per level are written from `lib/boardView.ts` by
  `tools/check_architecture.py --write` (CI checks them);
  the board's Route tab (`lib/routeTable.ts`, `components/RouteView.tsx`: a lead's route as a table, sharing
  the graph's selection) and cross-chain links (`lib/cross.ts`: status from a lead's bridge records, drawn
  by `lib/model.ts` and `lib/graph.ts`, details in `components/CrossDetails.tsx`) are ADR-0036 stage 4c;
  the board's Story tab (`lib/story.ts`, `components/StoryView.tsx`, ADR-0041: the trace in plain words, its headline by ADR-0064 (`headlinePoints`: the largest end first; in the money paid where a trace starts from the person's own payment, `lib/storyMoney.ts`, never "your" for a documented case, `lib/documented.ts`, ADR-0089), first
  at the Standard level, which shows <!-- tabs:standard -->Story, Graph and Route<!-- /tabs -->, with <!-- tabs:standard-more -->River and 3D<!-- /tabs --> under "More views" on the same row (`levelViews`, `moreViews`, ADR-0048, ADR-0089); `lib/boardView.ts` remembers the tab chosen at Advanced (a new trace opens on the Story at Standard, ADR-0068); `lib/names.ts` names points in lines (a court caption's first words, the short address where two points read the same; ADR-0068; any long label cut to what tells it apart, `shortLabel`, ADR-0080), and the Story tells a route one way per list (`routeWays` in `lib/story.ts`; transfers side by side one step; the board opens on the headline's first lead, `answerLead`, with a "Route to" list, ADR-0080; where a label was met, gone past, stopped at or only looked up, `labelPlace` in `lib/model.ts`); the River tab, `lib/river.ts` + `components/RiverView.tsx`, the trace as bands by share, drawn as the Stream (ADR-0056: the night panel `.night`, bits on the bands by `components/FlowBits.tsx`, drawn only while moving, the ends strip `riverEnds`; ADR-0085: columns by longest path, bands ordered by relaxation, `riverCrossings`, names placed clear of each other and the edge by `placeLabels`); the Route tab's map of the largest routes above its table, `lib/transit.ts` + `components/TransitMap.tsx` (ADR-0056: a line is a lead's own way, its end chooses the lead; the lights state nothing); the Timeline tab,
  `lib/timeline.ts` + `components/TimelineView.tsx`, the chosen route on a time axis; at Advanced either can sit
  under the graph, `Layout.under` in `lib/layout.ts`; the 3D tab at both levels, ADR-0043 and ADR-0054: `lib/scene3d.ts` the
  Deep Orbit layout, its motion and "Main routes only" as pure functions, `components/Scene3D.tsx` the tab (tools, legend,
  tour, ride card) and `components/scene3d/` the three.js stage that draws them (`createStage` in `stage.ts` wires its parts:
  `setup.ts` renderer, sky and colours, `shared.ts` what the parts share, `points.ts`, `links.ts`, `names.ts`, `camera.ts`,
  `hud.ts`, `input.ts` with the point menu, `picture.ts` a report's picture or a snip), loaded when the tab opens; display
  only, neither a position nor the motion states anything the 2D views do not; Orbit, Fly and Ride, ADR-0076:
  `lib/firstPerson.ts` the moves, their limits, a ride's stops from the Route tab's rows and its card, pure, drawn by the
  stage's `setMode`/`rideTo` (`scene3d/camera.ts`), checked by `e2e/fp.e2e.mjs`);
  River and 3D open on "Main routes only" on a trace of more than 60 points (`opensOnMainRoutes`, `mainRouteNodes` in
  `lib/river.ts`) and the "Stop motion" choice is kept for every view and the next trace (`lib/motion.ts`; the Route map
  starts still), ADR-0067;
  the theme (ADR-0065): `lib/theme.ts` keeps the choice of Settings' "Appearance" (`components/ThemeChoice.tsx`) and writes the
  theme in force on `<html data-theme>`; the night look of River, Route and 3D (`.night`, `.scene` in `styles.css`) is the dark
  theme's version, `--night` telling a canvas to add light or draw ink (a new canvas reads its colours again on
  `onThemeChange`; a report's 3D picture is always the night one, `.scene-night`);
  "What you can do now" at every end of a trace (ADR-0048): `lib/nextSteps.ts` the words by kind of end (at an end no label
  names, `lookups`: a free explorer's page from `lib/explorer.ts`, opened by the person and never read, and the
  withdrawal label at `#/labels?withdrawal=<chain>`, ADR-0086; the same offer in one line under the Story's answer where the answer's own end has no name, `nameOffer`; "Suggest a name", the public form `.github/ISSUE_TEMPLATE/suggest-a-name.yml`, only where `suggestName` finds a service likely and unnamed, never where the wallet may be a private person's, ADR-0129), the busy-wallet
  sentence, "Look one step past the sweep" (a one-step trace marked `look=sweep`, its result a lead; only at a sweep of deposits, never at a busy wallet, ADR-0077; a trace taken on through a service is marked `via=service` and says first that its ends are the service's own payments, `pastService` in `components/NextSteps.tsx`, `pastServiceBlocks` in reports) and the backward
  summary (main sources, pass-throughs), laid out by `components/NextSteps.tsx` in the Story and the lead details (a new
  kind of end needs its words there); the trace form folds to one line after a run (`lib/formFold.ts`,
  `components/FoldedForm.tsx`);
  PDF reports (ADR-0014): `lib/report.ts` says what is in them (opening with `lib/reportParts.ts`, ADR-0047: the
  answer and its bars, the main route as a picture, the records request and the transfer table), `lib/pdf.ts` lays them out (pdf-lib, fonts
  bundled by `lib/fonts.ts`; tagged for a screen reader by `lib/pdfTags.ts`: a new block kind says there what its lines are), in the look of ADR-0058: `lib/reportStyle.ts` the colours (the app's light theme; a colour always has its
  words), a cover and key figures, `lib/reportGraph.ts` the trace's graph as a picture (the Graph tab's own
  `buildDisplay`, its main route straight across by `rowsByColumn` in `lib/mainRows.ts`, ADR-0116 addendum, drawn as vectors; a wide one on a landscape page; its words where they cover
  nothing, `graphText`, ADR-0085), `lib/scenePicture.ts` the 3D
  scene as a PNG where WebGL can draw it (`scenePng` in `components/Scene3D.tsx`, drawn by `scene3d/picture.ts`; only when chosen, `lib/scenePref.ts`, ADR-0068), the label pack digests as an appendix table (`packAppendix`, ADR-0067; a one-trace report also says its packs in one line), a contents list in case reports, `lib/pdfExport.ts` saves them; the short report (ADR-0061), `lib/reportShort.ts`: a trace on two pages
  in the full report's own blocks and words, laid out with less (`SHORT_FITS`) until it fits; it states nothing the full report does not;
  "Report to hand over (PDF)" saves it once Verify facts has run, through `lib/tasks.ts`, or at once unchecked
  (`lib/handoverReport.ts`, `components/board/handover.tsx`, ADR-0089: the check is a `ReportCheck`; on an account trace its `quick` check of the answer's facts runs first and the report is saved with it, said as a quick check, then the full one, ADR-0093 addendum); a case report (ADR-0036 stage 5) starts from
  `components/CaseReport.tsx`: the check before it (`lib/caseChecks.ts`; the parts and pictured routes the
  pages name are `lib/reportSections.ts`, so that `lib/report.ts` loads only when a report is made; `lib/caseReportData.ts` reads the
  saved traces and each one's latest facts check from the activity log), the parts to print, and PDF or
  HTML (`lib/html.ts`, `lib/htmlExport.ts`: the same blocks, one file that loads and runs nothing; one trace's report
  from the Export menu's Reports group by `exportTraceHtml`, ADR-0085) or Excel
  (`lib/workbook.ts` the sheets, `lib/xlsx.ts` our own writer, `lib/xlsxExport.ts`; the report sheet holds the
  answer and key figures (`summaryBlocks`, ADR-0067), then leads, transfers, small branches and labels as tables,
  amounts as exact text, ADR-0037; a new block kind needs all three writers); "Details for page one" (ADR-0068 point 9): `lib/reportAbout.ts` the blocks after every report's
  cover (the Excel report sheet's too), `components/ReportAbout.tsx` the form (the Export menu's sheet, the case report's step 3), kept in
  `CaseFile::about` (`case.json` version 3 only when given) or, outside a case, until the app closes; ADR-0036 stage 6: traces and facts checks start through `lib/tasks.ts`
  and go on when their page is left, listed on every page by `components/TaskStrip.tsx` (a new kind of
  long work goes through it too, never around it); the board's bars `components/Splitter.tsx` with the
  remembered layout `lib/layout.ts`; the graph's overview `lib/minimap.ts` + `components/Minimap.tsx` (display only);
  dragging a point, lead or route row onto the findings tray, `lib/findingDrop.ts` + `components/FindingsTray.tsx`
  (records only, the keyboard way is "Add to a finding…"); the graph workspace (ADR-0073): `lib/pointMenu.ts` +
  `components/PointMenu.tsx` the menu on every point of the Graph and 3D tabs, `lib/workspace.ts` what the person
  hides, lights and marks (`leftOut`, `routesTo`; marks are their notes, never labels, never in a report or the PNG)
  and its undo steps, kept in `ViewState.ws` (checked by `e2e/workspace.e2e.mjs`); "Follow from here" (ADR-0074):
  `lib/join.ts` the board's one graph from the first trace and the traces followed from its leads' points (ids
  `t2~…`, dotted, `traceMark`), `components/Follows.tsx` holds them (`useFollows`, `ViewState.follows`) and draws each
  one's section, `lib/follow.ts` their requests as their own pages make them, `lib/factCheck.ts` "Verify facts" for
  any trace on a board; reports take them as `TraceContext.followed` (`e2e/follow.e2e.mjs`); snips (ADR-0075):
  `lib/snips.ts` a picture's record, caption, placement and order (pure) and those kept until the app closes,
  `lib/pictureSource.ts` the same calls in a case (`ct-service/src/cases/pictures.rs`, `case.json` version 4
  only with pictures, the fingerprint checked on every read) or outside one; a picture added is kept without
  the details its file hides unless the person keeps the original, its fingerprint of the file as kept
  (ADR-0090: `cases/pictures/clean.rs` and `lib/pictureClean.ts` give the same bytes on
  `crates/ct-service/tests/fixtures/pictures`, made by its `make_fixtures.py`); `lib/svgPicture.ts` a drawn view
  as a PNG, `lib/reportPictures.ts` read for a report (`TraceContext.pictures`, an `image` block with
  `picture`), `components/Snips.tsx` Snip on the board, `SnipSheet.tsx`, `PictureTray.tsx`, `CasePictures.tsx`
  the case page's part with pictures the person supplies (`e2e/snips.e2e.mjs`); the "?" sheet `components/Shortcuts.tsx` prints the help `lib/help.ts` (plain steps, no numbers), then lists `lib/shortcuts.ts`
  (a new key handler needs its line there; no bare character key outside the control that owns it);
  the Accuracy page `views/AccuracyView.tsx` with `lib/accuracy.ts` (plain wording per measured row; its
  numbers only from the generated `lib/errorRates.json` and `lib/factChecks.json`, ADR-0040; a new
  error-rate row needs its wording there), `components/Tested.tsx` in the Why box, `accuracyBlocks` in reports
- A round share instead of change (ADR-0144, TRACING.md §3.2): the sign `ct-heuristics/src/btc/split.rs`, said beside a forward Bitcoin trace
  by `ct-service/src/splits.rs` (`TraceView::splits`) only where a label names a crime; UI `SplitRole` in `lib/model.ts`, `splitWords` in
  `lib/meaning.ts`. How far labels can be checked: `docs/tracing/LABEL_AGREEMENT.md`, counted by `ct-labels/examples/label_agreement.rs`.
  How a name is confirmed: `lib/namedBy.ts`, `NameFromView`; a single end before a sum of scraps: `endBeforeScraps` in `lib/story.ts` (ADR-0145)
- Where a trace stops and what comes next (2026-12-23): `lib/goOn.ts` "Follow it further" and "Read all of its
  movements" (the same trace, higher limits; the demo says it cannot), `stoppedAtStart` and `BusyStartNote.large` in
  `lib/busyStart.ts`, `oneExchange` in `lib/story.ts`, `sameDocumentNote` in `lib/documented.ts`; `&busy=stopped` in
  the demo is a trace stopped at the address paid
- "Find and filter" and several points at once (ADR-0146): `lib/ends.ts` what is listed and the routes of what is ticked (pure, tested on every demo
  trace), `components/board/ends.tsx` the list, `board/several.ts` its state and what is done with points chosen, `board/severalBar.tsx` the tabs and
  buttons; the picture's part is `these`, `gone` and `gather` in `lib/workspace.ts`, drawn by `lib/graph.ts` (`gather:` ids); `e2e/ends.e2e.mjs`
- A Bitcoin wallet that pays many people in batches (ADR-0156, TRACING.md §3.4b, `service.batch_run`, `label.batch_run`): `ct-heuristics/src/btc/batch_chain.rs` the link and
  the guard, `ct-trace/src/btc/batches.rs` the reading and the name, on by `TraceConfig::batch_runs` (off in older recordings); UI `isBatchPayer` in `lib/leadNames.ts`, the group
  `batches` in `lib/story.ts`: never "a service", no public name suggestion; the demo's `fixtures/synthetic-btc_trace_batches.json` like the vault's
- A swap that pays back several assets is shared by worth (ADR-0152), never by count: same asset by amount, dollar coins as a dollar each, else equal and
  said so. A share carried over from an earlier trace is never a fact (`lib/carriedShare.test.ts`)
- One list of what to do under an answer (ADR-0153): on the Story the words to copy come first (`copyFirst` in `lib/nextSteps.ts`), the report second. The
  results panel's `KeepActions` stand at its top, one instance (moved, it loses what it said after saving). + and − on the graph: `components/graph/controls.ts`
- A look-up seen working (ADR-0155): `lib/lookingUp.ts`, `components/LookingUp.tsx` (the demo's `&lookup=<ms>`); several sources of one answer
  `ct-providers/src/race.rs` (`tx_soon` for a single look-up, never a trace), `ProviderError::DayUsedUp`; a contract's own name cleaned by `ct_core::text::given_name`;
  a document's short name `lib/documented.ts`, `shortLabel`; "Draw: main route, every route, every point" in `components/board/Tools.tsx`; the short report's two print sizes `TIGHT` in `lib/pdf.ts`
- An address over the history limit read in part (ADR-0158): where the traced money had left it within the movements read, the trace goes on and says so
  (`lib/readInPart.ts`, error-rate row `deposit-court-accounts-eth`); only a history too short to show that stops. "Forget my data" ends the work under way first
  (`ct-service/src/work.rs`, `forget` in `lib/tasks.ts`). `lib/pasteHint.ts` says what is wrong with a paste; `whoToTell` in `lib/nextSteps.ts` whom to tell where
  no exchange is named; a table column marked `under` prints as a line under its row in the PDF; a graph too wide to read is wrapped into blocks (`placeWrapped`
  in `lib/mainRows.ts`, ADR-0116 addendum)
- A check that ends, and who holds the money (ADR-0160, ADR-0161): `CheckScope::{Payment,Answer,All}` in `ct-verify/src/report.rs` (words in `lib/verification.ts`,
  `SCOPES`), `ct-providers/src/account_ahead.rs` with `ct-trace/src/account/engine/ahead.rs` (hints only), `ct-service/src/swap_payees.rs` with `lib/swapPayees.ts` and
  `components/SwapPayees.tsx`, `restLabel` in `lib/leadNames.ts`, `lib/late.ts`, `stepOf` in `lib/model.ts` (every step number shown goes through it),
  `lib/secretWords.ts` with `components/SecretGuard.tsx` (a box of several lines says `data-takes-ids`), `components/MainAction.tsx` (the main button stays in view),
  `components/DamagedSettings.tsx` (the demo's `&damaged=1`)
- A sanctioned person's deposit address at a service ends a trace there, the listing said first (ADR-0165): `LabelIndex::lookup` decides, `listed_customer` and
  `LabelLookup::listed` hold the listing (`shown_name` says both); UI `MLead.listed`, `listedCustomerText` and `listedFirst` in `lib/labelNotes.ts`; `listed_first` in `ct-cli`
- An answer that names nobody, a swapped coin and grouped rows (ADR-0163): `namesNobody` in `lib/story.ts` (the short Story), `asSwapped` in `lib/swaps.ts` (`MLead.swapped`),
  `lib/leadGroups.ts` one row for leads at one place, `transferGroups` in `lib/reportParts.ts`, `lib/nameOutsideCheck.ts` what a check leaves out, `TRIED` in `lib/accuracy.ts`,
  `stepNumbers` in `lib/story.ts`
- One rule for an answer's name and route (ADR-0166): `answerName` in `lib/story.ts` (title and headline), `mainRouteLead` in `lib/reportSections.ts`, `endsAtSame` in
  `lib/nextSteps.ts` (every address at a company in the words to copy), `leadPayment` for an end's time, `parseViewState` in `components/board/viewState.ts`; `lib/oneAnswer.test.ts`
- The answer page and the reports (ADR-0167; over older words here on the Story's layout and the short report's blocks): `lib/shortAnswer.ts` the page's short words
  (`placeRows`, `nameCaution`, `shortSteps`), `components/story/` its parts (`Rows`, `Know`, `Steps`, `Todo`, `UnderRow`); a caution is a line in sight, its whole words behind it;
  `lib/reportPlaces.ts` the full report's numbered transactions (T1…) and its one list of places; `lib/reportShort.ts` page one complete by itself (`shortCautions`, `askedPlaces`),
  fitted by `shortPdf`; `lib/reportCase.ts` the first page of a case with several payments (`caseTotal` adds nothing that could count money twice); block kinds `answer` and `points`
- A name never says where it comes from (ADR-0170; over older words here on sources beside labels): `lib/quiet.ts` takes packs, sources and links out of every answer in
  `api/client.ts` (`quietCaution` rewords a caution, `reference` is a record's handle), `ct-service/src/quiet.rs` out of the facts file and the command line; `lib/noSources.test.ts`
  reads every demo trace through every report and export. Saved cases, `--record` and `--json` keep the engine's record whole; credits are in the notices only. A new view gets no source to show
- What the payment was worth in dollars (ADR-0164): `ct-providers/src/coin_price.rs` (bitcoin, mempool.space) and `prices.rs`, `ct-service/src/worth.rs` (command
  `coin_worth`; asks only a host the trace was read from), UI `lib/worth.ts` (kept as `view_state.worth`), the demo's prices `api/mockWorth.ts`; beside the amounts, never in them
- `docs/ARCHITECTURE.md` names every rule file; `tools/check_architecture.py` fails CI when one is missing there or a named file is gone
- The payment a report opens with: `ct-service/src/start_payment.rs`, `lib/reportPayment.ts`; the build that made it,
  `lib/madeWith.ts`; a saved trace's facts check kept beside it, `ct-service/src/cases/kept_check.rs` (bound to the result and
  the facts by SHA-256, never exported or imported)
- `app/src-tauri` – Tauri 2 shell (own Cargo workspace; MPL deps allowed here only, ADR-0009)

## Commands
```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                 # offline
cargo test --workspace -- --ignored    # live API tests (needs network)
CT_RECORD_FIXTURES=1 cargo test -p ct-providers <test>   # record a new test's missing API fixtures once
cargo run -p ct-cli -- btc address <addr>
cargo run -p ct-cli -- btc trace <txid> [--vout N | --to ADDR] [--backward] [--verify]
cargo run -p ct-cli -- btc connect <addr> <addr> … [--max-wallets N] [--max-steps N]   # are these wallets connected? 2 to 20 addresses (ADR-0115; eth|tron|arb|op|base connect lists dealings)
cargo run -p ct-cli -- btc verify <recording.json> [--tip H]   # check a --record file against the chain
CT_DAMAGE_ROUNDS=20000 [CT_DAMAGE_FROM=N] cargo test -p <ct-providers|ct-verify> --test damaged_answers   # damaged answers over more seeds, offline (ADR-0118; `-p ct-service --lib damaged_case` for case files)
CT_ALCHEMY_KEY=… CT_INFURA_KEY=… cargo test -p ct-verify -- --ignored --nocapture --test-threads=1 <bitcoin_|ethereum_|tron_>   # accuracy gate for one chain: golden recordings + short-trace and scenario sets checked live (Ethereum needs the keys, and checks the rollups' scenario sets too; `CT_SHORT_PART=k/n` checks every n-th short trace from the k-th: the gate runs Bitcoin in parts, one after another, never two clients of blockstream.info at once)
cargo test -p ct-verify --test short_traces   # the short-trace set offline: every recording replays to its live report (CI); CT_WRITE_FACT_CHECKS=1 rewrites app/ui/src/lib/factChecks.json after the set changes
cargo test -p ct-verify --test reference_btc --test reference_account   # stored reports and generated graphs equal the blind references; every mutation caught (CI; larger runs: CT_REFERENCE_CASES=N for Bitcoin, CT_REF_CASES=N for accounts)
cargo run -p ct-verify --example short_traces -- refresh <set> "<commit>: <why>"   # after an engine fix changes reports: replay offline, store the new reports, recordings kept, listed in the manifest (ADR-0035 A.13)
cargo run --release -p ct-verify --example short_traces -- card <bitcoin|bitcoin-scenarios> <cache.sqlite>   # done once, 2026-12-24: those sets run again with the change card on, its reads added live, every new fact checked (A.15)
cargo run -p ct-verify --example change_eval [read]   # Bitcoin change detection on stored transactions with known change, offline (ADR-0038); `read` refetches the fresh-address corpus tests/change_signals/ live from mempool.space, slowly
# the gate and the measuring tools count what they use of the keys and end before a run's most (`ct_providers::allowance`, docs/DATA_SOURCES.md); CT_MOST_ALCHEMY=N lets one run use more: agree on it first, the month is shared; a new tool that reads with a key calls `allowance::watch` first
CT_ALCHEMY_KEY=… [CT_TRONGRID_KEY=… CT_TRONSCAN_KEY=…] cargo run -p ct-verify --example deposit_eval -- <sample.jsonl> <results.jsonl> [cache.sqlite]   # rule 15 (account deposit addresses) alone on addresses whose holder is known, labels on and off, through the app's readers and a cache (ADR-0053; the sample lists stay out of the repository)
cargo test -p ct-verify --test named_service   # ADR-0100's measurement offline: the Tron note's counts and the two Bitcoin rules that were not built
cargo run --release -p ct-verify --example named_ends [-- --list]   # how much of the sampled short-trace payments ends at a service the built-in labels name, offline: compare two builds with it, no error rate (--list also says where each listed end is, ADR-0101)
cargo test -p ct-service --test names   # the names test offline (ADR-0154): saved cases traced again, labels on, against the documents; CT_WRITE_NAMES=1 writes results.json (its `explained` by hand) and docs/tracing/NAMES.md
cargo run --release -p ct-service --example names -- read <bitcoin|ethereum|tron> [ids]   # read its cases live (keys as above, resumable, hours; readings over 150 kB stay in target/names-read); `show ID…` prints a saved case's ends
cargo test -p ct-verify --test error_rates    # measured error rates offline: recomputes docs/tracing/ERROR_RATES.md and app/ui/src/lib/errorRates.json from tests/error_rates/ (CT_WRITE_ERROR_RATES=1 writes both); fails if a row's errors rise or its decided cases fall against baseline.json without an accepted ADR naming the row (ADR-0035 B)
cargo run -p ct-verify --example error_rates -- <wasabi|wasabi-sources|court|bitfinex|wbtc|okx-tron|all>   # rebuild that corpus live (no keys; `wbtc` and `okx-tron` are not part of `all`: the first reads the WBTC contract's requests from two keyless Ethereum nodes, about 40 min, the second the Tron deposit sample through the keyless reader, about 2 h, resumable, ADR-0096; both Esplora hosts must agree; court needs pdftotext, takes an hour or more, resumes after a stop; `court-histories` then adds the history pages the court traces read, ADR-0045)
CT_ALCHEMY_KEY=… CT_INFURA_KEY=… cargo run -p ct-verify --example error_rates -- <bitfinex-accounts|court-accounts>   # the Ethereum/Tron rows (ADR-0035 B.7): read through the app's reader, checked by "Verify facts"; court-accounts needs pdftotext; not while the gate's Ethereum job runs (shared Infura credits)
cargo run -p ct-verify --example short_traces -- <bitcoin|ethereum|tron> <count>   # sample/extend the short-trace set live (ADR-0035; resumable; Ethereum: CT_ALCHEMY_KEY + CT_INFURA_KEY; Tron keys optional; a wrong fact stops it)
cargo run -p ct-verify --example short_traces -- <ethereum|arbitrum|optimism|base|tron>-scenarios 0   # the account scenario sets (ADR-0035 A.14: labels and address checks on; queries and paths in examples/short_traces/scenarios.rs; resumable; keys as above, the rollups too)
CT_RECORD_FIXTURES=1 cargo test -p ct-verify --test <btc_verify|account_verify|eth_verify> -- --test-threads=1   # record verifier fixtures
cargo run -p ct-cli -- eth|tron|arb|op|base tx <hash> | address <addr> [--cursor C]   # arb/op/base: Alchemy key too
CT_ALCHEMY_KEY=… cargo run -p ct-cli -- eth …   # every Ethereum command needs the key
CT_TRONGRID_KEY=… CT_TRONSCAN_KEY=… cargo run -p ct-cli -- tron …   # optional Tron keys: faster (ADR-0020)
cargo run -p ct-cli -- eth|tron trace <hash> --to ADDR [--token CONTRACT] [--backward] [--rule pro-rata|fifo|lifo|libr|poison] [--verify]
cargo run -p ct-cli -- eth|tron|arb|op|base verify <recording.json>   # cross-check a --record file (Tron: node API + Tronscan; Ethereum: CT_INFURA_KEY=… for Infura, else public node ~1 week; rollups: Infura only, key required)
CT_RECORD_FIXTURES=1 CT_ALCHEMY_KEY=… CT_INFURA_KEY=… cargo test -p ct-verify --test <infura_verify|alchemy_verify|rollup_verify> -- --test-threads=1   # record Ethereum verifier fixtures (filed without keys)
# record an account golden case: … trace … --no-labels --record crates/ct-trace/tests/golden/account/<case>.json
cargo run -p ct-cli -- labels lookup <addr> [--chain C] | labels packs | labels add <addr> [--chain C] ... | labels remove <addr> [--chain C] --entity NAME | labels update | labels update-ofac   # a 0x address: lookup asks every EVM chain without --chain, add needs it (labels are per chain)
cargo run -p ct-cli -- labels from-withdrawal <chain> <hash> --to ADDR --exchange NAME [--save]   # ADR-0050: who paid the user's own withdrawal, saved as their label of that exchange (Ethereum: the Alchemy key saved in Settings)
# regenerate built-in OFAC snapshot: labels update-ofac --file SDN.XML --out data/labels/ofac-sdn.toml
#   then date each address from OFAC's yearly change files (download commands in the tool's first lines; needs pdftotext):
#   python3 -B tools/import_ofac_dates.py <folder of sdnnewYY.pdf> data/labels && python3 -B tools/test_import_ofac_dates.py
# regenerate GraphSense packs: python3 -B tools/import_graphsense.py <graphsense-tagpacks checkout> data/labels
# regenerate Israel's seizure orders and Elliptic's theft list (live, two requests; ADR-0168): python3 -B tools/import_israel_elliptic.py data/labels [--only israel|elliptic] && python3 -B tools/test_import_israel_elliptic.py
# regenerate exchange packs (live, one request per source, a pause between; a failed source keeps its pack):
#   python3 -B tools/import_exchanges.py data/labels [--only binance,okx] [--save DIR | --from DIR] [--allow-shrink]
#   python3 -B tools/import_exchanges.py data/labels --only htx --replay DIR   # an exchange's earlier files, saved as <YYYY-MM-DD>.<file>, read oldest first so retired wallets keep their dates (ADR-0078)
#   python3 -B tools/test_import_exchanges.py && python3 -B tools/test_import_registry.py
# regenerate the WBTC custody pack (bitcoin deposit addresses the custodian set on the WBTC Factory contract, by calls):
#   python3 -B tools/import_wbtc.py data/labels [--eth-rpc URL] && python3 -B tools/test_import_wbtc.py
# regenerate the bridge-escrow pack from L2BEAT's project files (clone command in the tool's first lines):
#   python3 -B tools/import_l2beat.py <clone of l2beat/l2beat> data/labels --check-chain [--eth-rpc URL] [--rpc CHAIN=URL]
# regenerate the THORChain and Maya packs (live, two requests each; run often, vaults change every few days): python3 -B tools/import_thorchain.py data/labels [--network thorchain|maya] [--node URL]
# regenerate the Relay, Meson, rhino.fi, deBridge and Wanchain packs (live, one request each): python3 -B tools/import_bridge_apis.py data/labels [--only relay,meson,rhino,debridge,wanchain]
# regenerate the UK sanctions pack: curl -L -o UK.xml https://sanctionslist.fcdo.gov.uk/docs/UK-Sanctions-List.xml && python3 -B tools/import_uk_sanctions.py UK.xml data/labels
# regenerate the EU sanctions pack (2026-12-19: the download redirected to EU Login; see docs/LABEL_SOURCES.md for the check by the acts): curl -L -o eu.xml "https://webgate.ec.europa.eu/fsd/fsf/public/files/xmlFullSanctionsList_1_1/content?token=dG9rZW4tMjAxNw" && python3 -B tools/import_eu_sanctions.py eu.xml data/labels
# exchange wallets from the exchanges' own theft notices (live, public Ethereum nodes, a pause between requests; ADR-0091):
#   python3 -B tools/import_exchange_incidents.py data/labels [--eth-rpc URL] [--save FILE | --from FILE] && python3 -B tools/test_import_exchange_incidents.py
# add this week's official forfeiture notices (live, eight PDFs with a pause; needs pdftotext): python3 -B tools/import_forfeiture_notices.py data/labels --eth-rpc URL [--save DIR | --from DIR]
# add the newest OKX file's deposit addresses to the built-in set (live, two requests, about 110 MB; before a release, not more often: each run adds about 11 MB to the repository):
#   python3 -B tools/import_address_sets.py data/labels [--save DIR | --from DIR] && python3 -B tools/test_import_address_sets.py
#   python3 -B tools/import_address_sets.py data/labels --prune   # drop from the sets every address a pack lists (before a release; until then it may be in both under one name, ADR-0062 addendum)
#   python3 -B tools/import_address_sets.py data/labels --graphsense <clone of graphsense/graphsense-tagpacks>   # BitMEX's 2022 reserve file, the sextortion and Samourai sets, no request
#   python3 -B tools/import_address_sets.py data/labels --walletexplorer DIR --fetch   # every wallet WalletExplorer names, one request a wallet, 15 s apart (~380 requests, ~1.7 GB, two hours, resumable; into an empty DIR to refresh, before a release only: each refresh adds ~306 MB)
#   python3 -B tools/import_address_sets.py data/labels --walletexplorer-groups DIR --fetch   # which unnamed WalletExplorer wallet each exchange-published Bitcoin address is in (one request an address, 6 s apart, ~2.5 h the first time, resumable), then the exports of the wallets taken (ADR-0107); before a release at most
# regenerate the OSS Directory pack (no request): python3 -B tools/import_oss_directory.py <clone of opensource-observer/oss-directory> data/labels && python3 -B tools/test_import_oss_directory.py
# regenerate the Codatta sample pack (download line in the tool's first lines; a fixed file of 2025-12-08): python3 -B tools/import_codatta.py Crypto-Address-Annotation-10K.csv data/labels --as-of 2025-12-08 && python3 -B tools/test_import_codatta.py
# regenerate the ShapeShift deposit pack (no request without --check; clone command in the tool's first lines): python3 -B tools/import_shapeshift_deposits.py <clone of blocksecteam/bitcoinmixing> data/labels && python3 -B tools/test_import_shapeshift_deposits.py
# regenerate the DefiLlama exchange-wallet pack (no request; clone commands in the tool's first lines): python3 -B tools/import_defillama_cex.py <clone of DefiLlama/DefiLlama-Adapters> data/labels && python3 -B tools/test_import_defillama_cex.py
# regenerate the JustLend pack (live, one request; or give a saved contracts.json): python3 -B tools/import_justlend.py data/labels [contracts.json]
# regenerate the Tronscan tag pack (live, about 600 requests at a pause with CT_TRONSCAN_KEY, resumable; --from DIR makes it again from the saved answers; before a release at most):
#   python3 -B tools/import_tronscan_tags.py data/labels --fetch DIR [--unclassified] && python3 -B tools/test_import_tronscan_tags.py
# regenerate the 2026 Etherscan tag pack (no request; `--check-chain [--eth-rpc URL]` reads from a node the code and nonce of other-chain tagged addresses the saved file lacks, ADR-0103): python3 -B tools/import_etherscan_tags.py <clone of dawsbot/eth-labels> data/labels && python3 -B tools/test_import_etherscan_tags.py
# regenerate the pack of exchange wallets spent with published addresses (live, about 630 requests to mempool.space at a pause, resumable; --from DIR makes it again from the saved file; before a release at most):
#   python3 -B tools/import_cospend_published.py data/labels --fetch DIR [--limit N] && python3 -B tools/test_import_cospend_published.py
# regenerate the pack of wallets that exchanges' labelled addresses are swept into (live, about 1,330 requests to mempool.space at a pause, resumable; --from DIR makes it again from the saved file; before a release at most):
#   python3 -B tools/import_swept_into.py data/labels --fetch DIR [--limit N] && python3 -B tools/test_import_swept_into.py
# then, with no request, the addresses emptied together with those labelled addresses (ADR-0112; a few minutes):
#   python3 -B tools/import_swept_together.py data/labels --from DIR && python3 -B tools/test_import_swept_together.py
# the codes of deposit contracts on Ethereum (no request; the two files are the linking study's count, ADR-0127):
#   python3 -B tools/import_deposit_contracts.py families.json families-unnamed.json tools/fixtures/deposit_contracts/seen-since.json data/labels --as-of 2026-12-22 && python3 -B tools/test_import_deposit_contracts.py
# the keys companies put into shared-signature Bitcoin addresses (no request; the file is the linking study's count, ADR-0132):
#   python3 -B tools/import_company_keys.py company-keys.json data/labels --as-of 2026-12-24 && python3 -B tools/test_import_company_keys.py
# write the list of wallets that pay one company's fees again from the linking study's table (no request; ADR-0150): python3 -B tools/import_energy_lenders.py lenders-judged-again.json data/labels && python3 -B tools/test_import_energy_lenders.py
# the addresses companies' change comes back to (no request; the counts are in the repository, ADR-0149):
#   python3 -B tools/import_change_addresses.py tools/fixtures/change_addresses/counts.json data/labels --as-of 2026-12-26 && python3 -B tools/test_import_change_addresses.py
# write the whole-ledger packs again from the study's export (no request; ADR-0135): python3 -B tools/import_ledger_wallets.py EXPORT data/labels && python3 -B tools/test_import_ledger_wallets.py
# write the Tron deposit packs again from the linking study's export (no request; ADR-0137): python3 -B tools/import_tron_deposits.py EXPORT data/labels && python3 -B tools/test_import_tron_deposits.py
# regenerate the ShapeShift DAO treasury pack (no request without --check-chain; clone commands in the tool's first lines): python3 -B tools/import_shapeshift.py <clone of shapeshift/web> data/labels [--check-chain] && python3 -B tools/test_import_shapeshift.py
# regenerate the mining-pool pack (payout addresses no other pack labels): python3 -B tools/import_pools.py <clone of bitcoin-data/mining-pools> data/labels
# mining pools read from the chain (live, ~65,000 requests to mempool.space at a pause, resumable; parts may run apart and be joined):
#   python3 -B tools/import_coinbase_pools.py read DIR [--from H --to H] && python3 -B tools/import_coinbase_pools.py check DIR && python3 -B tools/import_coinbase_pools.py build DIR[,DIR2…] <clone> data/labels
# the 2019 mining-pool set (CC BY 4.0, credited): download line in tools/import_romiti.py, then python3 -B tools/import_romiti.py miners.json data/labels
# regenerate the clear-signing registry pack (contracts named by their projects, category set per project in the tool):
#   python3 -B tools/import_registry.py <clone of LedgerHQ/clear-signing-erc7730-registry> data/labels --check-chain [--rpc CHAIN=URL]
# regenerate official packs: python3 -B tools/import_official.py <dir of source clones> data/labels --check-chain
#   (prints the clone commands for missing sources; --check-chain needs network; add
#   --eth-rpc URL and --rpc CHAIN=URL where publicnode is not reachable, and --only ID,ID to check just new packs)
cargo run -p ct-service --example synthetic_ui_fixtures -- app/ui/fixtures   # synthetic Ethereum/Tron UI fixtures
CT_UPDATE_RULES=1 cargo test -p ct-trace rules   # regenerate app/ui/src/lib/rules.json from ct_trace::rules
CT_UPDATE_THRESHOLDS=1 cargo test -p ct-trace thresholds   # rewrite TRACING.md's threshold table from the constants (a new constant needs a row in crates/ct-trace/src/thresholds.rs)
python3 tools/check_architecture.py   # tab lists, links and anchors in the documents, line limits of README and ROADMAP (CI)
python3 -B tools/check_code_shape.py   # the fact checker names nothing of the readers that parses an answer (CI); a function is at most 200 lines (clippy.toml)
cargo run --release -p ct-labels --example set_lookup   # time label lookups against the built-in address sets (ADR-0087), no request
CT_SERVE_TOKEN=devtoken cargo run -p ct-cli -- serve --port 7979   # API + built UI for browser testing (or --token-file PATH; --token VALUE shows in the process list; 8-256 of A-Z a-z 0-9 - _)
CT_RECORD_FIXTURES=1 CT_ALCHEMY_KEY=… cargo test -p ct-providers alchemy   # record the reader's fixtures (filed without keys)
(cd app/ui && npm ci && npm run licences && npm run lint && npm test && npm run build)
(cd app/ui && npm run e2e)            # graph, case-file, report (PDF, HTML, Excel), glossary, layout, accuracy and 3D browser checks on recorded traces (after build)
#   every script runs to its end and the failed ones are named last; `npm run e2e -- story graph` runs only those;
#   CT_E2E_BROWSER=<path> starts that browser (the build machines' is older), CT_E2E_PORT_SHIFT=<n> lets two checkouts run at once
#   CT_E2E_PDF_DIR=<folder> keeps the reports the checks make; read the PDFs with pdftotext / pdftoppm, the .xlsx with
#   soffice --headless --convert-to pdf or python3 -c "import openpyxl; …"
(cd app/ui && npm run dev)            # http://localhost:5173/#token=devtoken (proxies /api to 7979)
http://localhost:5173/?mock=1         # UI on recorded fixtures, no network (&delay=5000: traces and checks take that long, to try the running-work strip)
cargo clippy --manifest-path app/src-tauri/Cargo.toml -- -D warnings
(cd app/src-tauri && npm exec --no --prefix ../ui -- tauri build --bundles deb)   # Linux installer (the Tauri CLI is app/ui's devDependency: npm ci there first)
# after any desktop/UI dependency change, or any change to data/labels packs (their licences are listed there; CI checks it is current):
cargo fetch --manifest-path app/src-tauri/Cargo.toml && cargo metadata --format-version 1 --manifest-path app/src-tauri/Cargo.toml | python3 tools/third_party_notices.py --npm app/ui > app/src-tauri/THIRD_PARTY_NOTICES.md
python3 -B tools/check_lock_agreement.py   # after a change to either Cargo.lock: the shell's lock builds ChainTrail's crates on the versions the root lock tests (CI checks it)
```
Linux GUI testing: `xvfb-run` + `import -window root` screenshots; Playwright is pre-installed.

## Conventions
- Wording (owner, 2026-12-21): the program is not tied to any public body. A report is one "to hand over", a theft is
  "reported", an issuer or exchange acts "on an official request"; never name who receives it, in the app, the docs,
  code names or commits.
- The name a person reads is "OpenChainTrail", one word (owner, 2026-12-26): screens, messages, reports, label notes, the installed app and its files; checked by
  `lib/appName.test.ts`. Code names, file names, the data folder and comments keep `chaintrail` / ChainTrail.
- The owner is "the owner" everywhere (owner, 2026-12-24): never their name, initial or address, in files, commits, branch
  names or texts on GitHub; a pull request leaves out any "Requested by" line.
- Rust 2024 edition, the one version `rust-toolchain.toml` names on every machine (ADR-0126). Errors via `thiserror` in libraries, `anyhow` in the CLI.
- Amounts: raw base units `u128` + decimals. Never floats for amounts.
- New API parsing → save a real response as a fixture and test against it.
- Small commits; tick and move the ROADMAP item in the same commit as the feature.
- Trace engine invariant: leads + fees + below-threshold = seed amount (tests assert it).
- Heuristic thresholds/weights live as named constants next to their tests; change them
  together with `docs/TRACING.md`. `ct_trace::rules` (the UI's "Why am I seeing this?") is written
  from those constants: a new heuristic id needs a rule there (a test fails without one), and after any
  change to it or to a constant it prints, regenerate `app/ui/src/lib/rules.json` and TRACING.md's threshold table. A new rule also needs a
  word in the UI's glossary (`app/ui/src/lib/glossary.ts`, a test fails without one); glossary entries
  state no numbers (the rule under the word has them).
- Dependency licences: see ADR-0007 (no copyleft without a decision).
- UI layout: the app shell never scrolls as a whole; a panel that scrolls is a containing block (`position:
  relative`) so nothing inside it stretches the page; marks that carry meaning are 3:1 or more (ADR-0082).
- UI text sizes: a rule in `styles.css` (its parts are `src/styles/NN-*.css`, in the order of the cascade) takes one of the steps `--text-xs` … `--text-xxl`, never a size of its own
  (the start page's headings and the 3D scene's floating names keep theirs).
- UI: answer first, details on click (ADR-0055): a screen shows the short form, longer sentences open in
  place in a `<details className="fold">`; the short form still says "labelled", "possibly", "share", "inferred".
- UI: amounts are integer base units (sats; wei/sun/token units as decimal strings), formatted with the
  BigInt helpers in `app/ui/src/lib/format.ts` (`formatUnits`); never present an inference or label as a
  fact (use `describeClaim`, `Basis`; account amounts after mixing or a swap are allocations, `isAllocated`).
- Label data: only sources allowed by ADR-0008; never scrape explorer label pages. Add the
  pack to the allowlist in `tools/import_graphsense.py` or document the source in SOURCES.md.
