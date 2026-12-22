# Roadmap

## Where things stand

A map of the lists below, which hold the detail and are the record. Open means a box not yet ticked.

**Done:** [Phase 0](#phase-0-foundations) foundations; [Phase 1](#phase-1-bitcoin-tracing-cli) Bitcoin tracing
from the command line; [Phase 2](#phase-2-labels) label packs and address sets; [Phase 3](#phase-3-desktop-app)
the desktop app, installers and case files; [Phase 4](#phase-4-ethereum-and-tron) Ethereum, Tron and the rollups;
[Phase 5](#phase-5-cross-chain-and-reports) bridges and the PDF, web page and Excel reports;
[Accuracy control](#accuracy-control-adr-0015) the fact checker, short-trace set, error rates and release gate;
[Phase 6](#phase-6-investigation-workspace-adr-0036-after-the-release-gate) the Story, views, findings, search and
graph workspace; [more than one AI](#working-with-more-than-one-ai-adr-0097) the rules for Claude and Copilot.

**Open, grouped:**
- Releases: code signing for the installers (macOS needs Apple's paid programme; Windows may use a free route).
- Measuring more: change detection at ordinary wallets, more truth for the account rows, more scenario paths and
  golden cases ([Accuracy control](#accuracy-control-adr-0015), [Phase 1](#phase-1-bitcoin-tracing-cli)).
- Fact checks that go further: bridge arrivals and deposits compared more fully, EIP-7702 wallets, the order of
  internal transfers, fewer requests for activity counts.
- Labels: the next sources in the label register, exchange lists refreshed, OKX's earlier files ([Phase 2](#phase-2-labels)).
- Tests of the tests: missed mutants of the first mutation runs, runs for the reference implementations and for a
  changed rule.
- The app: a few small items on the 3D view, the graph engine, the desktop window's permissions and one scroll region.
- Not started: [Later](#later), such as watchlists, more chains and a mobile app.

Each phase ends with something usable and must pass its tests before the next starts.
Dates are not committed; quality is.

## Phase 0: Foundations
- [x] Architecture, tracing methodology, data sources, decision records
- [x] Rust workspace, CI (fmt, clippy, tests)
- [x] `ct-core` domain model: chains, addresses (with checksum validation), assets, amounts, claims, UTXO txs
- [x] Bitcoin provider (Esplora: mempool.space / blockstream.info) with fixture tests
- [x] CLI: `btc address`, `btc tx`
- [x] Move to the dedicated GitHub repository

## Phase 1: Bitcoin tracing (CLI)
- [x] `ct-store`: SQLite cache for txs, outspends, address pages (confirmed data kept forever)
- [x] Provider fallback (mempool.space → blockstream.info) and shared rate limiter
- [x] Heuristics: tx shape, CoinJoin detection (Whirlpool, WabiSabi, generic), change detection, peel chains, clustering with evidence
- [x] Forward and backward trace with hop / transaction / value limits, pro-rata allocation
- [x] Behavioural service detection (busy wallets, deposit consolidations, batch payouts) → "likely service"
- [x] Leads output (CLI + JSON) with accounting that always adds up to the traced amount
- [ ] Golden cases from public documents (moved to Phase 2: needs sourced labels)

### Follow-ups found during Phase 1
- [x] Reorg safety: Bitcoin data is cached forever only once 6 blocks deep when fetched (nearer the tip it expires
      like other volatile data; rows from older versions are trusted only if fetched a day after their block)
- [x] Measured error rates published (ADR-0035 Part B): TRACING.md "Measured error rates", recomputed offline
      from `crates/ct-verify/tests/error_rates/` by `cargo test -p ct-verify --test error_rates`; Wasabi 1.x
      CoinJoin rounds, service stops at exchange accounts and at the defendants' own addresses in two forfeiture
      complaints (reached one transaction in, default settings), Bitfinex's busy wallets; no row meets the
      printing rule yet (reworked after two independent audits, 2026-12-10; the court rows are not held out: rules
      were added from 1:20-cv-00606)
- [ ] Calibrate heuristic weights against labelled data (ADR-0035 B.6: a separate decision, judged on held-out
      cases). First lead: exchange accounts 27 of 37 not stopped (19 spent with no service shape, 5 in sweeps
      of 20–49 addresses, 2 in batch payouts to 20–49, 1 sweep followed by the dormancy rule); the stops among
      the other documented transfers rest on the service-spend clause alone
- [x] Deposit-forwarding stop (ADR-0045): an exchange deposit address recognised from its first history page
      (forward, not as of a block, Medium; named by a label every sweep paid); pages kept in recordings and checked
      by "Verify facts"; court exchange accounts 27 → 7 of 37 (tuned on them); held out on other complaints'
      deposit addresses and OKX's reserve list (recall low there: slow sweeps, repeat senders)
- [x] Account deposit addresses (ADR-0053): with labels, sweeps to several wallets of one labelled exchange count
      (an unlabelled newer or earlier collector only with the exchange paying the fee, at most Medium); a labelled
      fee payer is a hint in the evidence, never the name; rule 15 measured on OKX's own deposit addresses
      (`ct-verify --example deposit_eval`)
- [x] Change detection: fresh-address and fiat-round-amount signals considered, neither adopted (ADR-0038):
      `ct-verify --example change_eval` measures the rules on stored transactions with known change (rarely
      wrong, no usable guess for about half); fresh address, read once for them, added 32 guesses of which the
      4 checkable were 1 right, 3 wrong, and it contradicts address reuse; fiat-round is noise at daily prices
- [x] Possibly a service's payout chain on Bitcoin (ADR-0098): a run of quick single-coin payments at one fee rate,
      entered by a payment at another, said under the answer as a Low possibility with both readings; never a stop
      (a documented thief's own chain shows the shape too)
- [ ] A measured row for payout chains (chains whose owner a court record or the service states), before any
      rule stops at one or folds the ends behind it
- [x] Change detection measured against a truth the rule does not read (ADR-0096): the payments the WBTC
      Factory contract's approved mint and burn requests state, two rows in TRACING.md's "Measured error rates"
      with counts per confidence level (`ct-verify --example error_rates -- wbtc`)
- [x] Deposit addresses on Tron measured (ADR-0096 part B): rule 15 alone, labels off, on 150 addresses drawn
      from OKX's own list (`ct-verify --example error_rates -- okx-tron`); ADR-0053's sample stays held out
- [ ] The same row for OKX's Ethereum deposit addresses (needs the keys; about 300 addresses for 35 decided)
- [ ] Change detection at ordinary wallets: still not measured (published test seeds' wallets hold too few
      payments with change, ADR-0096); needs wallets whose own descriptor is published and used
- [ ] Let the user "continue through" a detected service or CoinJoin from a lead

## Phase 2: Labels
- [x] Label pack format (TOML) with source, publisher, licence, date and confidence; packs validated in tests
- [x] OFAC SDN importer (`labels update-ofac`), built-in snapshot of 1,028 addresses (2026-12-10)
- [x] Exchange-published wallet lists: Bitfinex, OKX, Huobi, Binance, KuCoin, Bybit, Deribit, Crypto.com, Checksig (via GraphSense)
- [x] Mixers (ChipMixer, Blender, Sinbad, Wasabi fees, Tornado Cash), darknet markets, ransomware, hacks, scams, mining pools, DeFi contracts
- [x] GraphSense TagPacks import, reviewed pack by pack (`tools/import_graphsense.py`, `data/labels/SOURCES.md`)
- [x] User labels (`labels add`) stored locally; same-id packs replace built-in ones
- [x] Traces name detected services through labels on addresses of the same wallet
- [x] Golden cases: 3 publicly documented traces replayed offline as regression tests (Colonial Pipeline, Silk Road "Individual X", Bitfinex hack)
- [x] Golden-case quotes checked against the original court documents (Colonial and Silk Road verified; Bitfinex document names no addresses)
- [x] Dormancy rule: consolidations of long-dormant coins are not mistaken for service sweeps (found by the Bitfinex golden case)
- [ ] Bridge deposit addresses (needed with Ethereum support, Phase 4): bridge **contracts** are labelled
      (canonical L2 bridges, Wormhole, BTTC, Hop, Synapse, Ronin; Phase 4); Celer, Across, Stargate and
      Allbridge lack a permissively licensed official list (`tools/import_official.py` REJECTED)
- [x] Fresh exchange lists directly from the exchanges (ADR-0044): `tools/import_exchanges.py` reads the reserve
      lists of Binance, OKX, Bybit, HTX, SwissBorg and Bitstamp from their own addresses (about 11,900 addresses,
      2026-12-12; history kept: an address no longer listed stays with its last date at medium confidence)
- [x] A label states who stands behind it and for which time (`basis`, `role`, `listed_from`, `listed_to` in
      packs, the index, the label views and the UI wording, ADR-0044)
- [x] Contracts named by their own projects: `tools/import_registry.py` reads Ledger's clear-signing registry
      (CC0; 592 contracts of 46 projects on Ethereum and the rollups, every address checked for code; medium
      confidence, worded as a third party's)
- [x] Cross-chain services from their own repositories (`tools/import_official.py`): Chainflip's vaults and
      gateway (Ethereum, Arbitrum, Tron), Axelar's gateway, deposit service and token service, Chainlink CCIP's
      routers, Mayan's forwarder (Ethereum and the rollups); 24 contracts, each checked for code on its chain
- [x] WBTC custody from the ledger (`tools/import_wbtc.py`): the 40 bitcoin deposit addresses the custodian has
      set for its merchants on the WBTC Factory contract, and the custodian's Ethereum address
- [x] Bridge escrows of rollups and app chains as L2BEAT lists them (`tools/import_l2beat.py`, MIT): 71 escrows
      of 42 projects, and 25 funds-holding contracts of Across, Stargate, deBridge, Celer cBridge, Relay and
      Circle CCTP; each checked for code; a third party's statement at medium confidence
- [x] THORChain's vault addresses and routers from its nodes' own state (`tools/import_thorchain.py`, pack
      `thorchain`: 38 addresses on Bitcoin, Ethereum, Tron and Base; earlier vaults kept with the date last
      listed) and the UK Sanctions List's crypto addresses (`tools/import_uk_sanctions.py`, pack `uk-sanctions`:
      59 addresses of 6 designations, read from the designations' free text by checksum)
- [x] The EU's consolidated sanctions list (`tools/import_eu_sanctions.py`, pack `eu-sanctions`: 7 addresses of
      Garantex and Grinex, from the list's remarks) and the US government's official forfeiture notices
      (`tools/import_forfeiture_notices.py`, pack `forfeiture-notices`: 17 addresses of 8 notices on the first
      day; the notices change, the pack only grows; category `forfeiture` with its caution, no names kept)
- [x] More cross-chain services from their own statements: Maya Protocol's vaults and routers (pack `mayachain`,
      the THORChain tool), Relay's solver addresses, depositories and routers, Meson's swap addresses and
      rhino.fi's bridge contracts (`tools/import_bridge_apis.py`, packs `relay`, `meson` and `rhino`; Bitcoin and
      Tron addresses included)
- [x] deBridge's order contracts from its documentation (pack `debridge`, 25 addresses on five chains, Tron included;
      `tools/import_bridge_apis.py`)
- [x] Listing dates on the OFAC labels (`tools/import_ofac_dates.py`): each of the 1,017 address entries carries
      `listed_from`, the day OFAC's yearly "Changes to the SDN List" file first prints it (2018-11-28 to 2026), so a
      transfer can be read against the day the address came onto the list; shown in the label's sentence and by
      `labels lookup`
- [x] More exchange addresses from court filings (second sweep, 24 filings): Coinbase's payout contract confirmed on
      14 withdrawals of three complaints and its submitting address and four 2022 sending wallets added; deposit
      addresses a filing states for Kraken (Tron), Binance, MEXC, HTX and OKX (16 new addresses in
      `court-exchange-wallets.toml`); then Kraken's Tron payout wallet of late 2024, matched by amounts and dates
      from a filing that prints no hash
- [x] The Colonial Pipeline seizure address and trail and the Bitfinex seizure wallet (`court-redacted-addresses.toml`,
      5 Bitcoin addresses): the court documents redact or omit the addresses, so they are matched from the ledger;
      built in by the owner's decision of 2026-12-13 with a caution that says so
- [x] JustLend's contracts on Tron from its own contract directory (`tools/import_justlend.py`, pack `justlend`:
      30 contracts: the lending markets, staked TRX, energy rental, governance)
- [x] Mining pools' payout addresses not yet labelled (`tools/import_pools.py`, bitcoin-data/mining-pools, MIT): 37
- [x] Court records, FBI notices and research notes built in after the owner's review (2026-12-13, ADR-0044
      point 4 addendum): exchange wallets from forfeiture complaints (93), property named in complaints, a
      warrant and case captions (270 + 28), the FBI's Bybit notice (51), DeFiHackLabs attackers (113), one
      researcher's theft notes (353) and the deposit addresses they name (96); a `caution` per label, shown
      beside it in the app and first in a trace's note; the category `forfeiture` ("named in a forfeiture
      case": no crime stated, followed through)
- [x] "Label an exchange from your own withdrawal" (ADR-0050; Labels page, `labels from-withdrawal`): the app
      reads who paid the user's address in their withdrawal and, after a preview, saves that wallet in the user's
      own labels as the exchange (Medium; the exchange is the user's statement, said so in the note); a wallet
      another label names differently is never written; Bitcoin by the input addresses, CoinJoins refused
- [x] Kraken's own stated wallet (`ex-kraken`, `tools/import_exchanges.py`): the Bitcoin custody wallet its kBTC
      page names, the only address Kraken publishes
- [x] Kraken and Gemini wallets by co-spending (ADR-0052, `cospend-exchange-wallets`): 6,606 Bitcoin input
      addresses (Kraken 6,504, Gemini 102) of 108 transactions that also spend a government filing's address and a
      tracing table's address for the same exchange; Medium, worded as the project's match with a caution
      (built in 2026-12-16 by the owner's approval); the rerunnable tool `tools/import_cospend.py` not yet written
- [x] Exchange wallets on Bitcoin grown from the addresses each exchange publishes (ADR-0102,
      `cospend-published-wallets`, `tools/import_cospend_published.py`): 26,360 input addresses of 11 exchanges
      (OKX 17,057, Bybit 7,284, SwissBorg 1,035, Deribit 455, Bitstamp 347 and six more), Medium, the project's
      match with a caution; of the inputs that already carried a label, 31,604 of 31,608 named the same exchange
- [x] A payment into an address that a named service sweeps ends at that service (ADR-0105): forward, the start
      address's own sweep is a service stop when three or more of the other swept addresses carry one service's
      label. Held-out labels: the same service at 130 of 131 addresses on unrelated sources (the other is the same
      company's mining pool); named ends on the sampled payments, same-wallet names counted, 30 of 60 to 35 of 62
      (`--example same_wallet_eval`, `--example named_ends`); with the packs of ADR-0107 on main as well, 37 of 64
      (30 of 58 without the same-wallet names)
- [x] "Possibly an address at" on Bitcoin (ADR-0100, addendum of 2026-12-22): a busy end whose latest payments out
      go to wallets one exchange publishes; 849 addresses read, 70 named as their source says, none otherwise; of
      the 11 unnamed busy ends of the listed half one gains the note (Binance)
- [ ] Name the wallet such a sweep pays (a service's next main wallet) as a label pack: needs live reads of
      labelled addresses' spends and a sample whose truth is not the naming list (ADR-0105, ADR-0100)
- [ ] Carry account labels between Ethereum and Tron where one key holds both addresses and has signed on the
      target chain (30 of 30 labelled on both chains agree, ADR-0105)
- [x] Wallets WalletExplorer.com groups without a name, named from the addresses an exchange publishes itself
      (ADR-0107, `walletexplorer-published-groups`, `import_address_sets.py --walletexplorer-groups`): every one
      of the 7,899 published Bitcoin addresses placed, 7 wallets taken, 3,469,804 addresses (Bybit 2,012,550,
      OKX 1,424,864, Bitstamp 32,343, Binance 47), Medium, the project's match with a caution; none of 22
      candidate wallets held another service's address; court-named deposit addresses agree in 20 of 21;
      `named_ends` 28 of 59 to 31 of 62. This closes the full co-spend run over every published address
- [ ] The same grouping read for other confirmed addresses (court-named deposit addresses, third parties' tags):
      a weaker name on the same grouping, to be measured before anything is built
- [x] "Possibly an address at a named exchange" on Ethereum too (ADR-0100 addendum of 2026-12-22): the same rule at
      busy ends a token reached; an exchange's name is compared without a wallet number ("Binance 14" is Binance);
      measured on 167 addresses read whole: 30 tagged deposit addresses named, all as the tag says
- [ ] The same note on the rollups, and for ether on Ethereum once a busy wallet's first payments can be read
      without a request per transaction
- [x] Coinbase's cbBTC custody wallets (`coinbase-cbbtc-reserves`, 44) and the Bitwise Bitcoin ETF's wallets
      (`bitwise-bitb`, 65), from Internet Archive copies of the companies' own pages (2026-12-18, the owner's decision)
- [x] Cash App's and Block's reserve wallets (`ex-block`, `tools/import_exchanges.py`): the 117 Bitcoin addresses
      behind Block's quarterly proof of reserves, decoded from its signed proof transactions and checked on the chain
- [x] Deposit addresses in US civil court orders (govinfo.gov court opinions; ADR-0044 addendum of 2026-12-14):
      366 at Binance, KuCoin, OKX, Crypto.com and Bybit built in where every outgoing transfer goes to the
      exchange's own published wallets (`court-order-deposits.toml`: court orders and parties' filings read on
      govinfo and CourtListener; 283 from one class action's tracing tables);
      39 more wait as candidates at Low
- [ ] Labels, next stages (ADR-0044 point 6; sources in `docs/LABEL_SOURCES.md`): official acts beyond OFAC and
      an OFAC refresh, the court-record reader, incident packs from open datasets; a label update channel
      (scheduled regeneration, signed set, fetched by the app); an entity register; time-aware endpoint decisions for ended listings
- [x] Large lists built in, not optional downloads (ADR-0062, the owner's decision of 2026-12-18): a pack may hold
      address sets, sorted 20-byte records compiled in and searched in place; OKX's customer deposit addresses
      are the first (`okx-deposits`: 528,090 on Tron, 16,551 on Ethereum, from its file of 2026-12-03;
      `tools/import_address_sets.py`, which only ever adds)
- [x] Address sets for Bitcoin (one address form per set) and BitMEX's reserve file of 2022-11-15 built in
      (`bitmex-reserves`: 306,707 P2SH, 29,496 P2WSH, from GraphSense's copy, `import_address_sets.py --bitmex`)
- [x] The held-back sets built in, each with its source and a caution (ADR-0063, the owner's decision of
      2026-12-18): WalletExplorer's names, Etherscan's 2021 tags, scam, hack and sextortion reports, Samourai
      CoinJoin participants, the unconfirmed court-order deposits, Bitwise ETHW, River, Twenty One Capital,
      OSS Directory's project contracts (`tools/import_oss_directory.py`)
- [x] Sources that can be true and cannot be checked are built in at Low, each import counting its agreement with
      labels already held (ADR-0063 addendum of 2026-12-22, the owner's standing rule); first: the named services
      of Codatta's public sample (`codatta-sample`, 2,475 addresses of 69 services, `tools/import_codatta.py`)
- [x] WalletExplorer's HitBTC wallets with all their addresses (`walletexplorer-wallets`, 194,824, Medium, third
      party; ADR-0063 addendum of 2026-12-19, after the fifth review found WannaCry's largest end unnamed;
      `import_address_sets.py --walletexplorer`)
- [x] Every wallet WalletExplorer names, all their addresses (38,298,120 of 275 services, Medium, third party,
      each kept as its first 8 bytes: ADR-0062 point 9 and ADR-0063 addendum 2 of 2026-12-19, the owner's
      choice; label lookups work out an address's bytes once for all sets)
- [x] Address sets stored compactly (ADR-0087): each set compiled in as Elias-Fano over its records' first 8
      bytes, the rest as it is, searched in place with the same answers (`crates/ct-labels/src/compact.rs`,
      written by `build.rs`); the files in `data/labels/sets` unchanged; embedded sets 326 MB to 239 MB, the
      program 357 MB to 271 MB, lookups about twice as fast (`examples/set_lookup.rs`)
- [x] Exchange wallets from the exchange's own notice of a theft (ADR-0091): the wallets that paid the address the
      notice names, many times in its hours, each busy before; KuCoin's two Ethereum hot wallets of 2020 and CoinEx's three of 2023 at Medium
      as our match, until the notice's date (`tools/import_exchange_incidents.py`, `exchange-incident-wallets`);
      the next notices are listed in the ADR
- [x] The ShapeShift DAO's treasury addresses from its app's own source (`tools/import_shapeshift.py`, pack
      `shapeshift-dao-treasury`: 4 multisig contracts on Ethereum, OP Mainnet, Arbitrum One and Base, 1 Bitcoin
      address; the DAO's own statement, High, category DeFi protocol, with a caution that it is not the
      2014-2021 exchange)
- [x] One more round on exchange names with no allowed source (2026-12-20, every source in the register): built in
      KuCoin's wallets on Arbitrum One and OP Mainnet from its own list of 2022 (`kucoin-rollup-wallets-2022`, 6
      labels, Medium; the chain read from the post's block heights and confirmed by the balances there) and the
      Bitget Protection Fund's three Bitcoin wallets from Bitget's page (`ex-bitget`); the Etherscan-derived packs
      state one date
- [x] Tronscan's public name tags on Tron, built in (`tronscan-tags`, `tools/import_tronscan_tags.py`, ADR-0101):
      445 addresses of 74 services, Medium, third party, with a caution; of the sampled Tron payments that reach a service the
      largest end has a name in 2 of 8 (0 before); what one confirmed wallet reaches, and the three grouping rules
      measured and not adopted, are in the decision record
- [x] Etherscan's exchange wallet tags of 2022 raised to Medium (`gs-etherscan-exchanges`, 333 of its 646
      addresses; the same exchange as the exchange's own list in 61 of 61; token contracts and other accounts stay
      Low, ADR-0101 point 6): of the sampled Ethereum payments that reach a service, 5 of 12 named (4 of 11 before)
- [x] A 2026 copy of Etherscan's tags (`etherscan-tags`, `tools/import_etherscan_tags.py`, ADR-0101 point 7): 751
      wallets of 85 services on Ethereum and the rollups (Coinbase, Kraken, Gemini, MEXC, Upbit, OKX, KuCoin and
      others; 79 of 79 agree with exchanges' own lists) and 24,037 customers' deposit addresses at Binance, Bitget
      and Gate, Medium, third party, with a caution
- [x] The same copy's tags on other chains' pages taken for Ethereum (ADR-0103): 1,607 wallets of 85 services
      (Bithumb, Coinbase Prime, Kraken, Coinbase, Huobi, HitBTC, OKX and others) that are accounts which have
      signed on Ethereum, so held by the same key; 165 of 165 agree with exchanges' own lists; of the sampled
      Ethereum payments that reach a service, 6 of 12 named (5 before)
- [x] More service names in that table after the outside review (ProBit, Bybit, BingX, ShapeShift and about 90 more):
      2,216 wallets taken for Ethereum, 201 of 201 agree with exchanges' own lists; and this pack's wallets that
      are accounts which have signed on Ethereum named on Arbitrum One, OP Mainnet and Base too (2,828 wallets,
      ADR-0103 addendum)
- [x] The label sources read again every Monday by a workflow that opens pull requests, and the ranked
      list of unnamed wallets, `docs/MOST_WANTED.md` (ADR-0106)
- [ ] The same step for every other pack's labels of accounts (ADR-0103)
- [ ] Rule 15 on ether: a sweep that leaves a fixed fee reserve fails the 1% test (36 of 37 tagged Binance deposit
      addresses missed); a change needs its own measurement and decision record (ADR-0101 point 7)
- [ ] Still to find a route for: the full wbtc.network list, ProBit's wallets (no list of its own,
      no court record found, 2026-12-20; ProBit closed in February 2026), and anything above Low for the hot
      wallets of Coinbase, Gemini, MEXC and Upbit (Upbit's 2019 theft notice would fit ADR-0091 once it can be
      read: its site answers our client with a browser check), fixed Bitcoin addresses of Changelly or the old
      ShapeShift (none exists by their own word; no filing prints one)
- [x] Address sets in one data file installed with the program (ADR-0092): `chaintrail-address-sets.bin`, made at
      build time, an installer resource of every kind, its digests compiled in and checked at start, memory-mapped
      and searched in place with the same answers; `chaintrail` 271 MB to 31 MB plus the file, a workspace test
      build 6.9 GB to 3.7 GB, the largest test programs 300 MB to 62 MB

## Phase 3: Desktop app
- [x] Shared service layer (`ct-service`) and local browser mode (`chaintrail serve`, token-protected)
- [x] Tauri 2 shell with the same commands and live trace progress; Linux .deb verified
- [x] React + TypeScript UI: search, address view, transaction view, labels page
- [x] Interactive graph (Cytoscape, left-to-right by time), meaning shown by shape, colour and border
- [x] Leads panel with share of funds, confidence, basis (fact / inferred / label) and accounting
- [x] Selected lead's path highlighted; details explain every claim in plain words
- [x] Readable large graphs: small flows hidden (adaptive, with notice), branches grouped, chains collapsed, parallel transfers combined, mid-edge arrows, stable layout, readable opening zoom (ADR-0011)
- [x] All-outputs traces start from the traced transaction (exact amount to each output)
- [x] Funds followed through outputs without an address (P2PK): flows record their coins (`from_coin`, `to_coin`)
- [x] Independent audits of the trace part (correctness vs mempool.space, graph, investigator workflow, QA/accessibility) and fixes: perpetrator labels followed, CoinJoin/consolidation rules, backward per-output allocation, per-coin "not followed" leads, symmetric hops, amounts after mixing marked as pro-rata allocations
- [x] Continue a trace with the share it traced (not the whole output); request-ready endpoint details; result summary by category; history/back/reload
- [x] Exports carry provenance (time, app version, data source, label data, settings, path per lead); PNG with header; CSV safe against formulas
- [x] Keyboard use of the graph and leads; contrast; narrow screens; graph browser checks in CI (`npm run e2e`)
- [x] Large graphs (300+ addresses) laid out off the main thread; worst interaction on a 1,663-address trace under 0.5 s
- [x] Fourth audit fixes (cases): mining pool payouts traced back are named as newly mined coins; likely Lightning channel closes (2-of-2 witness script, BOLT 3 markers) make later amounts allocations; continuation percentages say what they are of
- [x] Fourth audit fixes (robustness): failed address checks are "not followed: data error"; the budget limits lookups (address checks have their own budget; heap queue; budget leads grouped past 200); Stop with partial results and live progress in the browser and the desktop app; activity counts cached 7 days; a damaged cache or label pack is worked around and reported; label writes locked and atomic with a backup; failing data sources cooled down, 403 falls back, bad spend lists never cached, inconsistent transactions are data errors; warnings logged (CLI stderr, desktop log file); server security headers and Host check; label text limits
- [x] Fourth audit fixes (engine): a coin reached again after it was followed is no longer split into a "small branch"; change back to the start address is not an endpoint; sanctioned individuals followed through (entities still stop) with sanctions exposure shown; JoinMarket change matched by amount and followed (forward and backward); leads on unconfirmed routes capped at Medium; seed outputs carry their traced share; records requests name the swept-from deposit address; CSV adds the largest transfer and rows for fees and small branches
- [x] Fifth audit fixes (engine and cases): peel-chain steps along the change use neither hops nor the transaction budget (Lazarus 2018 chain traced at defaults; golden cases added); one owner regathering coins it spread out is followed, not called a service; hot-wallet spends of many deposits are services; a sanctioned person's or perpetrator's deposit among many is a service lead naming the holder (majority needed to call it their own wallet); a mixing decision only trusts coins wholly of traced funds; one service verdict per transaction; failed input samples are data errors; Whirlpool Tx0 needs the coordinator fee (else followed); mining payouts High only with half the value checked; Stop ends requests in flight
- [x] Fifth audit fixes (UI and desktop): desktop exports open a save dialog and say where they went; partial results (stopped, data errors) flagged on screen and in every export; PNG is a neutral exhibit with the largest leads listed; the lead's confidence alone on the card; unfetched steps not called "unconfirmed"; an example's limits reset for a new transaction id and non-default limits shown; progress against the budget with pace; continuations keep the whole trail back to the first trace; records block names the swept deposit correctly and flags sanctions with every label on the address; leads at one address grouped; details and list scroll separately; views avoid cutting nodes at the edges; both trace directions on address rows; CSV adds address labels and trace status
- [x] Fifth audit fixes (robustness): a cache written by a newer version is left in place (run without it), only damaged ones are moved aside; trace registry entries removed however a request ends, and a Stop sent before its trace starts is honoured (browser and desktop); Host check accepts any letter case and [::1]; labels reject zero-width and other invisible characters; OFAC updates written under the label lock
- [x] Third correctness audit fixes: labelled perpetrator wallets followed however busy; Whirlpool Tx0 (premix = mixer lead, change followed); Wasabi 1.x mixing levels; postmix merges and chip splits not called CoinJoins; whole-transaction starts check their outputs as endpoints; service and backward continuations carry the right share and mixing; oversized share or minimum refused; small branches listed with their coins; unconfirmed funds at rest are inferences
- [x] Third UI audit fixes: left-to-right kept when routes are revealed (block shift); backward wording for sources; label-named nodes ringed; selecting never toggles off; notice and tools outside the graph; actions at the top of the details card; Back restores the view and reuses the trace; labelled exposure in the summary; "+X BTC hidden" on nodes; level labels on steep lines; CSV lists every transfer into an endpoint
- [x] Second UI audit fixes: records block lists every deposit; fees and unfollowed small branches shown apart (re-run with a lower minimum offered at 5%+); continuations name their source trace; router takes the least-crossing curve; "(N tx)" labels with fan stubs sized to fit; dimmed labels keep 3:1 contrast; busy notice before large redraws; start node never cut in half
- [x] System audit fixes (2026-11-30): Bitcoin cache final only 6 blocks deep (schema 3); Tron replays keep
      the block order of the history (an outflow had been replayed before the inflow that funded it); Safe
      multisigs followed as wallets; a share of 0 refused everywhere (it had traced the whole output or
      transfer); repeated page cursors stop a history; file work off the async workers (the desktop label
      write froze the window); atomic writes unique per call and synced; CLI amounts read as the forms
      read them; built-in packs name their file
- [x] First user test fixes (2026-11-30): backward traces count peel-chain steps along the change as no hop
      and outside the budget, as forward (a wallet paying from one address with its change back to it had used
      all 8 hops inside itself: "hop limit reached" at its own address); golden cases fail when a replay reads
      data its recording lacks; the start of a trace no longer shows "Traced funds in 0"; PDF reports list the
      label packs after the findings (the leads had started on page 4)
- [x] Exports: report JSON, leads CSV, graph PNG
- [x] Mock mode with recorded data; UI unit tests; browser checks with Playwright
- [x] Release workflow for Windows / macOS / Linux installers (unsigned for now)
- [x] Case files: save and reopen investigations with notes (ADR-0013): cases kept on this computer, traces
      saved as found (request, result, what was on screen) and reopened as saved or run again with current
      data; case notes, trace notes and notes on addresses and transactions (with a conflict check between
      windows); export and import of a whole case; the current case named in the top bar
- [x] PDF report (ADR-0014): one trace or a whole case, with the record (time, source, chain tip, label
      digests), every lead with amount, confidence, basis and path, and the investigator's notes marked as theirs
- [ ] Code signing for installers (ADR-0034 point 7: macOS needs Apple's paid programme; Windows maybe free
      through SignPath Foundation, the owner applies)
- [x] macOS installer for Intel Macs (ADR-0034): built for `x86_64-apple-darwin` on the Apple Silicon runner,
      in releases and test builds (test builds check the binary is Intel code)
- [x] Release gate enforced (ADR-0034): `accuracy-gate.yml` runs the live golden checks in Actions (keys as
      repository secrets); `release.yml` builds only for a commit on which CI and the gate passed, and not
      at all until the short-trace set and measured error rates below exist (owner's decision); release
      notes link both runs
- [x] Checking a download: `SHA256SUMS` on every release, GitHub build provenance for every installer
- [x] First release through the gate: 0.4.0 (2026-12-12, commit 3fd0170): the accuracy gate passed on it with
      no fact wrong (Actions run 48903156429, its failed Bitcoin parts re-run once), then `release.yml` built the
      draft (run 48965821456: installers, `SHA256SUMS`, provenance); publishing it is the owner's step.
      ADR-0034 and ADR-0035 Accepted. Its last step had dropped the draft's tag (fixed, ADR-0034)
- [x] Third-party licence notice in release bundles (ADR-0009): `THIRD_PARTY_NOTICES.md` (generated by `tools/third_party_notices.py`, checked current in CI) and LICENSE installed with the app

## Phase 4: Ethereum and Tron
- [x] Blockscout adapter (native, internal, ERC-20 transfers)
- [x] TronGrid adapter (TRX, TRC-20), Tronscan fallback; account-chain cache (`CachedAccount`)
- [x] Ethereum and Tron labels from official sources (`tools/import_official.py`): DEX routers
      and vaults, canonical bridges, Hop, Synapse and Ronin bridges, Tornado Cash pools, USDT issuer; every address checked on
      its chain; wrong-chain and testnet GraphSense labels removed; OFAC ETH/TRX/USDT mapping
      tested
- [x] Deposit-address detection
- [x] Gas-funding links (evidence for deposit addresses)
- [x] Allocation rules: pro-rata (default), FIFO, LIFO, poison, LIBR (account chains; timeline replay per address and asset, exact integer maths)
- [x] Account trace engine, forward and backward, with endpoints (labels, contracts, busy wallets), fees, re-arrivals and seed equivalents (ADR-0012)
- [x] DEX swap decoding (value continues in output token; backward through what was given)
- [x] UI for Ethereum and Tron: transaction page (every transfer, official/look-alike token check), address page (activity newest first, paged), trace form with asset and allocation rule (Poison marked as an upper bound), swaps drawn as their own step, records/freeze blocks, exports with the asset and rule per row, continuations; one trace model shared with Bitcoin (`lib/model.ts`)
- [x] Ethereum and Tron on by default in the app, `chaintrail serve` and the CLI (`eth`/`tron` `tx`, `address`, `trace`), behind the local cache
- [x] Golden cases on real chain data: Exchange 10 (USDT) and Exchange 3 (YEE) on Ethereum, Hamas donations (USDT) and the SDNY 2025 Tether seizure (backward) on Tron
- [x] First real runs' fixes: a transfer known by transaction and index (token lists give no position in the block); Tron blocks take inflows first; a rate-limited source is tried last, not skipped, and the client slows a refusing host down; Tron block-height lookups run in parallel
- [x] UI review fixes: zero address is mint/burn before labels ("Destroyed" leads); only custodial services collect deposits (a wallet paying one DEX pool is swapping); Poison amounts never facts; report carries the seed transfer; structured swap contract on flows and edges; small branches with seed equivalent and mixing; status names the Ethereum/Tron sources; account trails checked
- [x] Real Ethereum UI fixtures (Exchange 10 case: transaction, trace, address) in mock mode and the browser checks; they found an amount label drawn over its own start node (fixed in the router)
- [x] Real Tron UI fixtures (Hamas case: transaction, trace, address) in mock mode and the browser checks
- [x] Phase 4 audit fixes (engine): leads that take more funds later record the mixing (an exchange lead's
      second part through a mixed wallet was shown as a fact); backward swaps at the hop limit counted twice (200%);
      funds parked at the hop limit at a later endpoint counted twice (170%); transfers numbered differently by two
      sources matched by transaction and counterparty (TronGrid TRC-20 lists vs event logs, Tronscan); backward from
      a swap output goes through the swap; swaps not decoded at labelled bridges, mixers or exchanges; a randomized
      test with services, swaps and budgets catches these
- [x] Phase 4 audit fixes (sources, CLI, UI): TRC-20 heights from Tronscan (50 a request); Blockscout waits 120 s for
      answers it computes on demand; the CLI states every lead's amount basis; shares under 100% never shown as
      "100.00%"; golden cases re-read against the documents
- [x] Real backward account trace as a UI fixture (SDNY Tether seizure, Tron); the Ethereum/Tron court cases are on
      the home page's documented cases (live, and recorded in mock mode)
- [x] Real swap and Poison account traces as UI fixtures: WETH received by 0x6462…30f9 and unwrapped into ether
      (pro-rata and Poison; transaction and address too) in mock mode and the browser checks. They found the
      swap count off under Poison (funds coming back through the same swap were counted again: 5 swaps, 3
      drawn); swaps are now counted once per transaction, address and contract. The synthetic fixtures were
      regenerated (they predated `certain` amounts, trace provenance `data` and `tokens_error`)
- [x] Token balances on the address page (official tokens first, look-alikes flagged, others folded); the freeze
      block re-checks the token's balance too
- [x] Issuer freeze lists as facts (ADR-0051): whether Tether's USDT (Ethereum, Tron) and Circle's USDC (Ethereum,
      Arbitrum, OP Mainnet, Base) list the address, read from the token contract at a block and checked by a second
      node; on EVM chains one listing transaction found by bisection. Never a label, never in traces
- [x] Faster Tron token histories: TRC-20 block heights from Tronscan's transfer list (50 a request) instead of one lookup per incoming transfer; lookups only for what Tronscan does not list
- [x] Rule-independent lower bound for amounts after dust or address-poisoning deposits (`certain` on leads, flows and edges; an amount mixed only with dust is a fact; CLI, UI and CSV say "at least X whatever the rule")

## Phase 5: Cross-chain and reports
- [ ] Bridge matching (deterministic where the protocol allows, probable otherwise)
  - [x] Bridge deposits read from the bridge's own events (ADR-0025): forward, a lead at an OP Stack,
        Arbitrum or Polygon PoS canonical bridge says who receives on the other side (fact) and where
        the bridge leads (label); ambiguous or missing records said, never guessed; verified by the
        verifier's own decoder against Infura; CLI, app, PDF and CSV; real UI fixture and browser check
  - [x] Arbitrum, OP Mainnet and Base as account chains (ADR-0026): Alchemy reads with the same key;
        native histories checked against the balance (Arbitrum and OP Mainnet list no internal
        transfers: unlisted ether stops the branch with the reason); OP Stack deposit mints; L1 fees;
        CLI `arb|op|base`, app chain choice
  - [x] Rollup traces verified against Infura per network (ADR-0026 point 7): fees with L1 data
        fees, OP Stack mints, native histories by balance and nonce with the recorded unlisted ether
  - [x] The trace continues at the recorded recipient (ADR-0026 point 8): the rollup transaction
        derived from the deposit's records (OP Stack portal deposits and standard bridge, Arbitrum
        ether) read there and confirmed by its own transfer or the L2 bridge's delivery event;
        "Continue on …" in the app, the command in the CLI; verified on Infura per chain
  - [x] Arbitrum and OP Mainnet: unlisted ether placed by balance at blocks (ADR-0026 point 9), so
        a forward or continued trace goes past wallets that contracts also paid; every balance
        recorded and verified on Infura
  - [x] Ether withdrawals from Arbitrum One, OP Mainnet and Base back to Ethereum (ADR-0027): the
        rollup's record (OP Stack standard bridge and message passer, hash recomputed; Arbitrum
        ArbSys) matched at the rollup's labelled bridge; its finalization on Ethereum found by the
        portal's or outbox's flag (bisected) and that block's event, and what it paid; "not
        finalized yet" said; "Continue on Ethereum"; verified by a second decoder on Infura
  - [ ] Token withdrawals from the rollups (burned on the rollup: matched at the burn, not at a bridge)
  - [ ] Withdrawals not read yet (ADR-0027 Consequences): OP Stack messages carrying ether through
        the messenger other than the standard bridge's; a withdrawal whose relay failed and was
        replayed later (followed to the replay); Arbitrum Nova; withdrawals before OP Mainnet's
        Bedrock and Arbitrum's Nitro
  - [x] Backward traces through unlisted ether on Arbitrum and OP Mainnet (ADR-0026 point 10): each
        placed piece a source of its own, "Not followed" at the wallet (who paid it is not listed);
        the listed sources followed as usual
  - [ ] Unlisted ether in the same block as the wallet's own transaction (a swap or withdrawal paying
        it ether): balances cannot order them within the block, so the branch stops there; a
        transaction's own internal transfers (receipt logs, or a trace API on a free plan) could
  - [x] Deposits into Scroll, Linea, Starknet (StarkGate) and Ronin, and Arbitrum retryable tickets
        carrying ether (ADR-0028): read from the bridges' own events; the fee a record states is
        part of the match (Scroll's unstated fee only when one transfer and one record match);
        verified by a second decoder on Infura (twelve real deposits)
  - [x] Deposits into the ZKsync chains (ADR-0030): ether, tokens and the legacy bridge, from the
        shared bridge's records to before it; the chain named by its id (ZKsync's list names it, an
        attribution), a chain's own request counted only where Ethereum's Bridgehub names its
        contract for that id; verified by a second decoder and Bridgehub call on Infura (eight
        real deposits)
  - [ ] ZKsync deposits not read yet (ADR-0030 Consequences): base-token deposits into chains whose
        currency is not ether (their fee is in that token); tokens of the chains bridged back
  - [x] Records that do not name the depositor, and Hop's L1 bridges (ADR-0031): matched only as
        the transaction's one transfer of the asset into the bridge and its one record of it; token
        from Hop's list (the verifier asks each bridge), relayer fee stated, chain by id (Hop's
        names, an attribution); verified by a second decoder on Infura (seven real deposits)
  - [x] Records without a depositor paired by amount within the transaction (ADR-0031 amendment): a
        batch of deposits of one asset reads each as its amount's; matching records are identical
        only when they say the same (chain and fee too), else ambiguous
  - [x] A trace whose starting transfer goes into a bridge reads the deposit record (a starting
        address that is a contract ends at its label, like any contract)
  - [x] Hop's CCTP bridge for USDC (ADR-0031 amendment): read only with Circle's burn of the rest
        for the recipient in the same receipt; fee to Hop's fee collector stated; verified by a
        second decoder and the bridge's `nativeToken()` on Infura (five real deposits)
  - [ ] Hop not read yet (ADR-0031 Consequences): arrivals (Hop's message through the other
        chain's bridge, Circle's mint for CCTP); deposits from the other chains to Ethereum
  - [x] Synapse's bridge (ADR-0032): `TokenDeposit` and `TokenDepositAndSwap`, read only where
        its proxy ran a source-checked implementation before and after the block (both readers
        read the slot); pairing through the bridge's zap and router (exact intake, ordered
        pass-through) and ether paid for a record of WETH the bridge's contracts wrapped; the
        swap a record asks for kept (Hop's too) and part of "identical"; the payment there said
        as Synapse's design; verified by a second decoder and slot reads on Infura (seven real
        deposits) and live through the zap's and the router's ether paths
  - [ ] Synapse not read yet (ADR-0032 Consequences): deposits that swap first (into nUSD, paired
        with no transfer), its redeem records (burns), its CCTP router and bridge, its RFQ bridge
        (`FastBridge`), arrivals
  - [x] Wormhole's token bridge (ADR-0033): the core's `LogMessagePublished` naming the token
        bridge (`Transfer`, `TransferWithPayload`), read only where both proxies ran
        source-checked implementations before and after the block; amounts scaled by the
        token's decimals read before and after it, wrapped tokens named by the bridge and burned, the
        core's message fee read; chains by Wormhole's own ids (names from its SDK); records
        naming their caller paired by caller and count, ether by the split the bridge's code
        makes (the part below its units sent back); verified by a second decoder and reads on
        Infura (twelve real records)
  - [ ] Wormhole not read yet (ADR-0033 Consequences): messages under the token bridge
        implementation not on Sourcify (blocks 15,521,728 to 15,575,860); other apps publishing
        through the core (NTT, relayers, its CCTP integration); deposits back to Ethereum;
        redemptions (arrivals)
  - [ ] Decode more bridges: Starknet's legacy
        `LogDeposit` and `DepositWithMessage`; Scroll's USDC gateway (not in Scroll's published
        list, so not labelled)
  - [ ] Arrivals of those deposits: Scroll, Linea, Starknet, Ronin and the ZKsync chains as account
        chains; Arbitrum
        retryable tickets followed to their redemption
- [x] Report export: PDF + CSV/XLSX with path, amounts, evidence, confidence (PDF and CSV, ADR-0014; Excel
      workbook of a trace or a case: the report, then leads, transfers, small branches and labels as tables,
      amounts as exact text, ADR-0037)
- [x] Case reproducibility (pinned block heights and label version): every trace records the chain tip when it
      finished and the label data used (SHA3-256 of each pack file and of all of them), in saved traces and
      every export; a saved trace runs again *as of* its recorded tip ("Run again as of block N", CLI
      `--as-of`): later transactions are ignored (address activity counts, contract checks and labels are
      those current when it runs, and the record says so)

## Accuracy control (ADR-0015)
- [x] Accuracy standard and release gate (ADR-0015); test builds on every push to main, version
      `+test.<commit>` recorded in traces
- [x] Bitcoin fact checker (`ct-verify`, `btc verify`, `btc trace --verify`): every transaction a trace
      read proved (txid hash, prevouts, Merkle proof, header proof of work, block agreed by both
      hosts); spends and address counts cross-checked; tampering tests on real data; the golden
      recordings pass live
- [x] Ethereum and Tron cross-checks (`eth|tron verify`, `trace --verify`): Tron against the TronGrid node
      API (raw transaction hash-checked) and Tronscan; Ethereum against a public node; every transfer, fee,
      block and contract flag, and each read history complete in the transactions seen; tampering tests on
      real data; both Tron golden recordings agree live (SDNY: 1,170 transactions, 13 addresses, 0 wrong)
- [x] Ethereum full-history second source: Etherscan with the user's free key (Settings page; tried before
      it is kept; never shown, logged or exported), its proxy for the whole history plus internal transfers;
      the free public node second (receipts for about a week only)
- [x] Etherscan checked live with a real key: both 2019 Ethereum golden cases agree in full (Exchange 10:
      117 transactions, 6 addresses), in the app too; real answers saved as fixtures (filed without the key);
      a free key allows 3 calls a second (paced at 400 ms, rate-limit answers retried)
- [x] Account chains: cross-check activity counts and whole histories (transfers in transactions the trace
      never saw): Tron via Tronscan's lists and TronGrid's counts, Ethereum via Etherscan (with a key);
      recordings keep the chain tip; a lacking transfer its own transaction confirms is "wrong"
- [x] Ethereum histories from Etherscan while a key is saved (ADR-0017): Blockscout lacks the logs of some
      2020 transactions and has wrong gas used (so fees) for others; never a silent switch between sources;
      cache keeps first pages apart by source; recordings keep their history source and are checked against
      other sources only (Blockscout's Etherscan-compatible lists as the second index, transfers only); a
      history no source can list is a gap. The four account golden recordings re-recorded with a chain tip
- [x] Verification in the app (ADR-0016): every trace keeps what it read; "Verify facts" with progress and
      Stop on live and saved traces (evidence saved with case traces, carried by case export/import);
      the verdict never passes while anything is wrong, unverified or not checked; PDF "Verification of the
      facts" section (or "Not verified"), JSON export
- [x] Ethereum traces from Etherscan only, key required (ADR-0018): transactions from Etherscan's `proxy`
      receipt and `txlistinternal&txhash=`, contract flag from `eth_getCode`, counts from the lists, token
      balances via `tokenbalance` for tokens the address moved; without a key a clear "add your free
      Etherscan key in Settings" (CLI and UI, link to Settings); cache keeps facts apart by source;
      Blockscout only as "Verify facts"' second index (REST v2, its contradiction alone "not verified").
      Both 2019 Ethereum golden cases re-recorded with the new reader. (The keyless unprocessed-blocks
      check is no longer needed: traces never read Blockscout.)
- [x] Optional TronGrid and Tronscan keys (ADR-0020): Settings sections and `CT_TRONGRID_KEY` /
      `CT_TRONSCAN_KEY`; sent only to their host in `TRON-PRO-API-KEY` by the shared HTTP client; keyed paces
      measured under the services' lockouts (TronGrid ~3/s, Tronscan 5/s); SDNY verification 2,019 s → 1,292 s
- [x] Re-read TronGrid's and Tronscan's API terms: the owner supplied both on 2026-12-07 (Tronscan's site
      blocks the build environment); recorded in DATA_SOURCES.md and ADR-0020; Settings gives Tronscan's real
      key steps (Developer → API → Create API Key), its excluded places, and TronGrid's allowlist/JWT hint
      (2026-12-13: the Tronscan text supplied was the TRON Foundation's 2018 terms; Tronscan's own 2022 terms
      need written consent for third-party apps, recorded in DATA_SOURCES.md as a known open risk)
- [x] Etherscan's API terms read (supplied by the owner 2026-12-07; DATA_SOURCES.md): "Powered by
      Etherscan.io APIs" with a link on every Ethereum screen, PDF record, JSON/CSV provenance and PNG header
- [x] Etherscan terms, owner's decisions (ADR-0022): Settings and the README say a free key is personal and
      research use only (organisations need a paid plan, the user's responsibility); trace-only tool, no
      general explorer features
- [x] Ethereum from Alchemy, verified against Infura; Etherscan removed entirely (owner's decision
      2026-12-08; build plan `docs/plans/alchemy-switch.md`; replaces the two items below)
  - [x] Phase 0: Infura's terms and free plan read and tested (DATA_SOURCES.md); owner's answers in the plan
  - [x] Phase 1: ADR-0023 (Proposed until the gate passes)
  - [x] Phase 2: Alchemy reader (`ct-providers`), wired into ct-service and the CLI
  - [x] Phase 3: Infura verifier (`ct-verify`, `EthRpc::infura`, `CT_INFURA_KEY`, Settings): transactions from
        Infura's own node; internal transfers by balance (one unknown per address at a time, so amounts passed
        through a contract cannot cancel out; other activity in the block is a stated gap); native histories by
        balance and nonce at the window's ends; token histories by `eth_getLogs` (≤ 10,000 blocks a query,
        from the token's first block, at most 800 queries), wider windows by token balance at both ends,
        stated as such; tests on real answers (`tests/infura_verify.rs`)
  - [x] Phase 4: Etherscan removed (provider, verifier, fixtures, key setting, CLI variable, Tauri command,
        UI Settings, attribution in screens/exports/PDF/PNG, docs); Ethereum back in the disk cache; an old
        key left in `settings.json` is dropped from the file when it is next read
  - [x] Phase 5: golden cases and fixtures re-recorded (same leads, amounts and accounting): both 2019
        golden cases from Alchemy at their earlier blocks give identical reports; the real UI fixtures
        (`eth_*.json`) recaptured through `serve`, traces pinned to their earlier blocks: same leads and
        amounts; what changed is only that contract names and decoded method names are gone (ADR-0023)
        and address views now give first/last seen
  - [x] Phase 6: checks and the live accuracy gate; ADR-0023 Accepted (2026-12-08): workspace and UI tests,
        clippy (workspace and desktop), browser checks; gate `golden_account_live` (Ethereum checked by
        Infura, Tron by its second sources) passed in 44 min, `golden_live` (Bitcoin) in 9 min
  - [x] Capped activity counts (Alchemy's bands, TronGrid's one page, Tronscan's `total`) said "at least"
        in evidence, the verifier, the CLI and the address view; Tronscan's token count from `rangeTotal`
- [x] Contract names, method names and activity counts back (ADR-0024): names from Sourcify's verified
      source (`ct_providers::Sourcify`), Safe wallets by code hash, method names in the transaction view
      (verified ABI a fact; proxy implementation or signature database "probably"); "Verify facts" checks
      activity bands by Infura's nonce (sent transactions; wallets that mostly receive and busy contracts stay
      stated gaps) and each Sourcify name and code hash against Infura's code; tests on real answers
- [x] Etherscan cache and case-file retention (ADR-0022 decision 3): moot, no Etherscan data is read or
      cached any more (ADR-0023); Ethereum data cached before was in memory only
- [x] Raw Etherscan fixtures (ADR-0022 decision 4): removed from the tree with the provider (ADR-0023); they
      remain in git history unless the owner decides to rewrite it
- [x] WETH deposits and withdrawals (ADR-0021): read as WETH from and to the WETH contract (its `Deposit` /
      `Withdrawal` events), so ether into WETH and back is followed as a swap; WETH histories from the
      contract's event logs (`getLogs`, numbered by log index like transactions), transactions from receipts;
      "Verify facts" reads them the same way (a Blockscout-era burn still agrees); cache migration 4 drops
      WETH pages and transactions cached without them. Real fixtures: an account that wrapped and unwrapped
      (balance replay never below zero, ends at zero), a wrap transaction. Checked live: WETH received by
      that account traced through its unwrap into ether (3 swaps, accounting exact), and "Verify facts"
      against Alchemy passed (82 transactions, 6 addresses, 4 histories agreed, none wrong)
- [x] Activity counts of very busy addresses: Etherscan answered 999 rows (34 repeated) for the WETH
      contract's token list, which failed the address check (so the swap rule, so an unwrap ended at the
      contract); a short answer that is not the end is now banded from its rows alone (fixture)
- [x] Alchemy replaces Blockscout as Ethereum's second source (ADR-0019): the user's free key in Settings
      ("Alchemy key", `CT_ALCHEMY_KEY` in the CLI); archive receipts for the whole history, internal
      transfers, whole histories and activity counts from `alchemy_getAssetTransfers`; a contradiction no
      source agrees with is "wrong" again; pre-Byzantium success "unavailable", never guessed. Blockscout
      removed everywhere (verifier source, old reader, fixtures, host limits, golden-case defect entries);
      the four Exchange 10 transfers Blockscout lacked are now verified
- [ ] Report the Blockscout defects upstream (block 23,397,594, missing logs in blocks 10081906 and
      10340642, wrong gas used): only with the owner's OK
- [x] Large set of short real traces checked against a reference implementation (ADR-0035 A): 150 Bitcoin,
      40 Ethereum, 40 Tron sampled traces and 11 Bitcoin scenarios, checked live by the gate (no wrong fact) and
      replayed in CI against blind reference implementations written from TRACING.md (`tests/reference_btc*`,
      `tests/reference_account*`); they found 11 engine bugs, all fixed with tests
- [x] Account scenario sets (ADR-0035 A.14): real transactions per account path of TRACING.md §4.5, found
      by fixed queries, traced with labels and address checks on, admitted by A.5, replayed in CI against the
      blind reference and checked live by the gate (`ethereum_`/`tron_` scenario tests): Ethereum 23 (swaps,
      WETH wrap, exchange label, deposit addresses, busy wallet, contract, Safe, every decoded bridge family,
      a start at a bridge), Arbitrum One, OP Mainnet and Base (unlisted ether, "Brought from Ethereum",
      withdrawals; OP Mainnet's unlisted ether both ways), Tron (exchange label, busy wallet)
- [ ] Scenario paths not covered yet (ADR-0035 A.14): a WETH unwrap, Arbitrum One's unlisted ether
      (forward and backward: every candidate stopped first), a SunSwap swap
      and a deposit address on Tron; the verifier leaves a contract's first nonce (1, EIP-161) unconfirmed
      in a native history, which kept 8 Safe candidates out
- [x] Tron: read TRX paid for TRC-10 tokens (`ParticipateAssetIssueContract`) as a transfer to the
      issuer, and state the Bancor exchanges' TRX legs (all four exchange contracts) as a gap, in
      the reader and the verifier (found reviewing the pre-VM result fix, 2026-12-10; ADR-0039): the
      trace stops at an address that used an exchange, saying so; real fixtures (a SEED sale,
      Bancor exchange 1); cache migration 17
- [ ] More golden cases from court documents (about 30, all chains)
- [ ] Exchange wallet lists refreshed from proof-of-reserves
- [x] Heuristic error rates measured and published for Ethereum and Tron (ADR-0035 B.7): busy wallets from
      Bitfinex's Ethereum and Tron lines; service stops at the Ethereum exchange accounts three complaints
      name (1:20-cv-00606, 1:20-cv-02396, 1:25-cv-01907), each reached one transfer in; read through the
      app's reader, checked by "Verify facts" against Infura/publicnode (Tron: TronGrid and Tronscan)
- [ ] Deposit addresses that sweep to several collecting wallets without labels (OKX's, ADR-0035 B.7): the
      Ethereum exchange-account row is measured with labels off and still reads 3 errors of 16. ADR-0053
      covers the labelled case only ("several wallets of one labelled exchange"); what is open is a
      label-free rule, a decision to re-measure the row with labels on (a new version of the row), or to
      accept the 3 errors as the labels-off result
- [ ] More truth for account rows: a Tron exchange account and an owner's own Ethereum or Tron wallet
      described as such in a document (none found yet), rollups
- [x] Rows Alchemy's Transfers API keeps from blocks the network replaced (ADR-0029, found by a live
      verified trace): where rows contradict each other or a receipt, the block is read and copies
      settled (a duplicated token transfer dropped, the block's time used) or the page is an error;
      cache migration 10. A lone copy is left to "Verify facts"
- [ ] EIP-7702 wallets (audit IO-1): a wallet that signed EIP-7702 authorizations raises its nonce for each,
      so the nonce completeness check of its ether history cannot close and the trace ends there with a
      data error (TRACING.md §8). A rule that counts the address's authorizations (recover each tuple's
      signer, or accept the residual where the code shows a delegation change and the block has type-4
      transactions), an ADR-0023 addendum, a real type-4 fixture, and the same allowance in the
      verifier's nonce arithmetic
- [ ] Ethereum internal transfers numbered by the transaction's own order in histories too (audit IO-2):
      today a history numbers an address's own rows, so one transfer can carry different numbers in the
      sender's and recipient's histories and two transfers between one pair in one transaction can be
      counted twice (TRACING.md §8). Changes stored history pages: recordings and goldens re-recorded
- [ ] "Verify facts" recomputes each bridge arrival's derived transaction hash from its own reading of the
      Ethereum receipt (audit DC-3, ADR-0026 addendum of 2026-12-18): OP Stack type `0x7e` and Arbitrum
      ether type `0x64`, own RLP and keccak; fixtures of each kind recorded live
- [x] Tron transactions TronGrid gave the trace are no longer agreed by TronGrid's node API alone (owner's
      decision 2026-12-18, ADR-0020 addendum): its agreement counts only for what the raw bytes prove; the
      rest needs Tronscan, else "checked by one source only". Not yet through a gate run
- [ ] "Verify facts" compares a bridge deposit's protocol too (audit DC-4): `DepositFact` gains the
      protocol, stated by each of the verifier's own decoders; with the next bridge work
- [ ] Gate re-runs (audit REL-11): each gate job uploads a "wrong fact seen" marker parsed from its log, and
      `release.yml` refuses a commit when any attempt's jobs left one; until then the written rule in
      `accuracy-gate.yml` (a wrong fact is never re-run away) is what keeps it
- [x] Histories checked to the height they were read at (ADR-0088 part A, an outside review's false "wrong
      fact" on a busy Tron address): each history page says how far it is complete (`HistoryPage::complete_to`:
      Alchemy's query end, TronGrid's solidified block read before the lists, less a minute of blocks; kept by
      the cache); "Verify facts" says a later movement as a note, never wrong, and still calls a row missing
      below the height wrong; older recordings say what they cannot place as not verified; Bitcoin keeps the
      tip read before the trace (`Recording::start_height`). Not yet through a gate run
- [x] Saved results that follow from their facts (ADR-0088 part B, an outside review's hand-changed case file
      that imported and printed 113%): every saved trace's sums and graph amounts checked on saving, importing
      and opening (`ct_trace::sums`), refused in plain words; "Verify facts" makes a saved trace's result again
      from its facts and never passes one that differs (`ct-service/src/remake.rs`, `Verification::remade`;
      Bitcoin records keep their labels); the imported mark printed in every report; the latest check of a trace
      of this run kept with it for the page opened again and its exports (`verify_recall`)
- [x] Follow-ups of the whole lead (ADR-0088 part C, an outside review's "Trace further back" that took 0.23% of a
      lead of 7 transfers unsaid): a lead or point of several transfers continues from the largest, its button
      saying "1 of N transfers", the others listed, each a trace of its own; a follow-up keeps the trace's history
      limit; none is offered where that limit stops it at once, the form instead; such a lead reads "too busy to
      follow", never "data error". A trace from several seeds at once stays open (done since: ADR-0095, below)
- [x] "Verify facts" on a busy Tron trace (ADR-0093, an outside review's 85-minute check with a time left that
      stood still): each history listed once before the transactions; a transaction the trace read only in
      histories confirmed by those lists where every history was listed whole (every transfer and fee with its
      ends, amount, block and time; blocks dated from TronGrid's node headers by Tron's 3-second slots,
      `TronNode::block_times`), any other checked alone as before; the time left from the work done and left
      (`Progress::work_done`/`work_total`, `TraceProgress::seconds_left`), busy counts in steps of 1,000; a quick
      check of the answer's facts (`VerifyRequest::scope = "answer"`, `CheckScope::Answer`), said "The facts behind
      the answer: checked" in the app, the reports and the case log, never as the full check. Measured with keys on
      a busy USDT trace of 2,181 facts: 1,996 s and 6,689 requests → 464–508 s and 827; its quick check 271 s.
      Not yet through a gate run
- [ ] Activity counts beside the history lists, or several at once (ADR-0093 "Measured": about 150 s more off a
      busy Tron check; the address step has to run apart from the run's state). Looked at on 2026-12-20, not
      done: the lists are Tronscan's (about 54 requests on the measured trace), so the time to win is TronGrid's on
      both sides, the block headers `settle_by_lists` reads and the count pages; running them together means two
      requests to TronGrid in flight at its pace. Whether TronGrid answers that without suspending the key, and
      what it saves, only a live run with keys can show; `check_address` also writes the run's tallies and
      progress as it goes and would first have to return its outcome instead
- [x] The "Report to hand over" action starts the quick check first (`useFactCheck().runQuick`), saves the
      report with its result said as a quick check, then runs the full one and saves it again, never both checks
      at once (ADR-0093 point 5 and addendum; `HandoverReports`, `ReportCheck::quick`)

## Phase 6: Investigation workspace (ADR-0036, after the release gate)
Gap audit of the owner's UX specification: `docs/UX_AUDIT.md`.
- [x] Stage 0: audit of the specification against the app; ADR-0036
- [x] Stage 1: keep my place: each case remembers the saved trace left open and what was on screen
      (`workspace.json`, never read by the engine, not exported); "Pick up where you left off" on the case page
      with incomplete traces listed; recently opened addresses, transactions and traces on the start page
      (this window only); save status in the top bar for every case write
- [x] Stage 1 follow-up: the graph's zoom and pan are kept in the screen state (`lib/camera.ts`: the zoom and
      the graph's point at the canvas's middle, so another window size shows the same place): Back, Forward,
      reload, a saved trace reopened and "Pick up where you left off" open the graph where it was left; a link
      to a lead opens on that lead; a damaged state opens as before
- [x] Stage 2: findings in the case: title, observation (the investigator's summary) with the records it rests
      on (addresses, transactions, saved traces, leads), assessment labelled as the investigator's, their own
      confidence, limitations, open questions; bookmarks; an append-only activity log (`activity.jsonl`: traces,
      notes, findings, bookmarks, reports, verifications) with earlier versions of notes and findings to put
      back; findings in the case PDF; added from a trace's details; a lead link opens the saved trace on it.
      Case files are version 2 (an older app refuses them rather than drop findings); import keeps ids
- [x] Stage 3: Ctrl+K (⌘K) to the top bar search: ids looked up on their chain as before, and any text found
      in the cases (titles, notes, saved traces, notes on addresses, findings, bookmarks; ids also in saved
      traces' data), each result with its case, place and chain, keyboard and screen reader friendly;
      breadcrumbs on case pages
- [x] Stage 4a: "Why am I seeing this?" under every verdict: on leads, flows (change outputs with the
      signals that picked them, peel steps, swaps, allocations), labels and a transaction's page: the rule,
      how it decides, the records it rests on and what it does not establish. The rules and their thresholds
      are the engine's own list (`ct_trace::rules`, written from the code's constants; `rules.json` for the
      UI is generated from it and a test fails when it is out of date)
- [x] Stage 4b: a glossary page (the words the app uses, in plain language, by section, with a search box;
      a word the engine decides by a rule shows that rule under it from the same list as "Why am I seeing
      this?", so an entry states no number of its own), and its words across the app: hovering shows the
      short meaning, pressing opens it in place with a link to the entry, so looking a word up never
      leaves a trace. A Standard/Advanced switch in the top bar: Advanced adds rule ids, the raw fields of
      a lead, flow or point as the report has them, the record of what a trace was made with value by
      value, and a looked-up page's data source and when it was received. It changes only what is shown
- [x] Stage 4c: a Route tab beside the graph: the selected lead's route as a table, one row per transfer in
      the order the funds moved (when and in which transaction, from, to, what it is, the traced amount, how
      the amount is known, and the chain where a route crosses one), with a notice above the first amount
      that is an allocation: from there on amounts are what the rule counts as traced, not the same coins.
      The rows are the lines the graph highlights for the lead, and the two views share one selection.
      Cross-chain links on the graph: every transfer into a bridge is drawn from the bridge to the recipient
      its record names, a point "on another chain" with a shape of its own, by a dash-dot line whose ending
      and label say how far it is known (arrived, recorded, not delivered, recipient not known), with its
      own details, legend lines and glossary entry; never by colour alone
- [x] Stage 5: "Report…" on a case page opens a panel in three steps. First a check of the case
      (`lib/caseChecks.ts`): saved traces that cannot be read, are incomplete, have no record of what they
      were made with, or have no full check of their facts recorded (never checked, checked in part, checked
      with wrong facts: the latest "Verify facts" outcome in the case's activity log); findings with no
      records, with records no longer in the case, with no text, or with open questions; notes on something
      no saved trace shows. It lists, in three groups by weight, with a link to each trace or finding; it
      stops nothing and leaves nothing out. Then the parts: nine can be left out (the limits, case notes,
      findings, lead tables, lead details, labels, notes on items, method, label packs), and a report with a
      part left out says which at its start and in the case's activity log; the case's details, the reading
      guide, the list of saved traces and each trace's warnings, record, verification and accounting are
      always printed. The report gains "Limits of this report" (what the check pointed out), the recorded
      outcome of each saved trace's facts check under that trace (a report on one saved trace says it too),
      and "Method": the rules behind the verdicts the report holds, from the list behind "Why am I seeing
      this?", naming the version whose rules they are and every trace another version made (that box now
      says the same on such a trace). Last the file: PDF as before, or one HTML file written from the same blocks (`lib/html.ts`),
      with every text escaped, no script, nothing loaded, and a policy in the file that forbids both.
      Browser checks run the panel, open the HTML file and see that it asks the network for nothing.
- [x] Stage 6: layout. The bar between the graph and the results panel resizes the panel (dragged, or
      from the keyboard as a window splitter: arrows, Home, End, Enter for the default) and hides or shows
      it; a second bar under the details of a selection sets their share of the panel. Width, hidden or
      shown, and share are remembered (`lib/layout.ts`, `components/Splitter.tsx`); the panel gives way
      before the graph gets too small, is always shown where graph and results are stacked, and stays open
      while it says an error or a facts check with wrong facts. A trace, and a check of a trace's facts, now
      goes on when its page is left (`lib/tasks.ts`): every one that runs is listed in a strip at the
      bottom of every page with its progress, how long it has run and a Stop, and counted in the top bar
      (`components/TaskStrip.tsx`); one that ends unseen stays listed with how it ended until it is opened
      (its page shows the result without running again) or dismissed. At most three run at once and
      nothing is queued; closing or reloading the window stops them all. "Shortcuts" in the top bar and
      Ctrl+/ open a sheet of the keys the app handles (`lib/shortcuts.ts`, `components/Shortcuts.tsx`); the
      graph gains F (the selection, or the whole graph, into view) and R (lay out again), only while it has
      the focus. Reduced motion holds across the app: the running trace's sweeping bar and the graph's
      fading highlights followed the setting nowhere, and now do. The top bar takes a second line instead
      of making the page wider than a narrow window. Demo mode takes `&delay=<ms>` to make the recorded
      answers slow enough to try this; browser checks (`e2e/layout.e2e.mjs`) run all of it
- [x] Design pass after stage 6: every page in light and dark checked with an automated WCAG 2.1 AA audit
      (no contrast failures; landmarks and headings fixed): the page is the one main region under one banner,
      a "Skip to content" link is the first Tab stop (it moves the focus and leaves the address alone),
      every page has one first-level heading and no skipped heading level (the trace board, the selection's
      details and the request and rule blocks moved up a level, at the same size), both search forms are
      named, the table of an address's moves names its actions column. Alignment: summary cards lose the
      list's stray margin, buttons and the copy chip share a line, the start page's three cards end on one
      row of buttons, a row's two trace links start at the same edge, a selection's title and Close sit on
      one baseline; fields take the buttons' rounding, the file picker's button follows the theme, and the
      search boxes' hints fit. Browser checks (`e2e/layout.e2e.mjs`) keep landmarks, headings and the skip link
- [x] Story view (ADR-0041): a Story tab beside Graph and Route, first at the Standard level (the graph first
      at Advanced; the tab chosen last opens the next trace). The short answer first: where the traced funds
      ended up by kind of end (exchanges, other services, mixer, sanctioned or crime-linked, still held, not
      followed, created or destroyed), largest share first, a label named as a label. Then the route to the
      chosen end, one step per transfer, transfers within the hour told as one, a rest of a day or more said
      before its step; each step says how its amount is known (on-chain fact, share under the rule, inferred
      change with its confidence). The end with its meaning and "trace onward", and beside it what the trace
      establishes and what it does not. Written from the report only (`lib/story.ts`, tested on every
      recorded trace); browser checks in `e2e/story.e2e.mjs`
- [x] Money river (ADR-0041 point 7): a River tab after Story, the trace as bands as wide as their share of
      the traced amount, one column per hop; flows under 1% or past 8 a column drawn together as "Smaller flows",
      lines back to an earlier step counted, allocations said; a lead's end chooses the lead, its way in amber.
- [x] Timeline (ADR-0041 point 8): a Timeline tab after Route, the chosen lead's route on a time axis: a lane
      per point, how long the funds sat there, a mark per transfer (selects it); long waits shortened and written
      on the axis, dates exact, no reading of the pace.
- [x] Investigator board (ADR-0041 point 9, Advanced): the route table or the timeline under the graph, both at
      once, resizable and remembered; the Standard level does not offer it.
- [x] Views by level (ADR-0041 point 10): the Standard level shows only Story and River; Graph, Route and
      Timeline at Advanced, a choice made there kept for when Advanced is on again.
- [x] 3D view (ADR-0043, the owner's ask): a "3D" tab at both levels with two scenes, Skyline (the board on the
      ground, a strip per step, towers as tall as the share that reached them) and Orbits (rings around the
      start); free rotation, the board's selection, "Flatten to 2D", "Follow the money" (the story as a flight),
      "Play over time"; solid = on chain, dashed = inferred change or cross-chain link, shape and colour per
      kind; a message where 3D cannot be drawn. three.js, loaded when the tab opens.
- [x] Deep Orbit (ADR-0054, the owner's ask after 0.5.0): one sci-fi scene in place of Skyline and Orbits. A
      glowing core, a ring per step, points that keep their place while the rings turn together and sway, bits
      travelling each line the way the money moved (more bits = more of the amount), "Main routes only",
      "Stop motion"; the motion and the glow state nothing, and the legend says so.
- [x] Stream and transit map (ADR-0056, the owner's choice from three prototypes after finding the River bland):
      the River tab drawn on the night panel with bits riding each band the way the money moved, a strip above it
      naming the largest ends, the text behind "How to read this", top to bottom in a narrow pane (`lib/river.ts`,
      `components/RiverView.tsx`, `components/FlowBits.tsx`); the Route tab opens with a map of the largest routes,
      one line per end, the end of a line choosing its lead, the table under it (`lib/transit.ts`,
      `components/TransitMap.tsx`). The lights state nothing; tests hold every line to transfers of the trace.
- [ ] 3D view, later: every point of the largest traces (the view now draws
      the 600 largest and says so); a look at WebGL in WebKitGTK on a Linux test build.
- [x] Graph overview (minimap): while part of the graph is out of view, a small map of the whole graph sits in
      its bottom right corner (the selected lead's route in the trail colour, a frame where the view is); a
      click or a drag on it moves the view there at the same zoom. "Overview" in the graph tools turns it off,
      remembered with the layout (`lib/minimap.ts`, `components/Minimap.tsx`). Display only, and a pointer's
      shortcut: the keyboard has the same moves in the graph (arrows, F, Start, Fit)
- [x] Drag into findings: with a case open, a point of the graph, a lead of the list or a transfer of the route
      table is dragged onto the findings tray that appears over the board: "New finding" (titled after what was
      dropped) or a finding already in the case. It adds records only (the address or transaction, and the lead
      when the trace is saved in the case), each once; a point dropped there goes back where it was. The keyboard
      way stays "Add to a finding…" in the details (`lib/findingDrop.ts`, `components/FindingsTray.tsx`,
      `addToFinding` in `components/CaseMemory.tsx`); browser checks in `e2e/board.e2e.mjs`
- [x] Graph arrows: slim open heads in ink, a little wider than the line (`arrowWidth` in `lib/graph.ts`), so
      thick lines no longer get large heads; cross-chain links keep their filled or hollow markers.
- [x] Accuracy shown in the app (ADR-0040): an Accuracy page in the top bar (the three marks, how facts
      are checked and that a wrong fact stops a release, a card per measured error-rate row in plain words
      with a percentage only where one was printed, what is not measured); "Why am I seeing this?" says how a
      measured rule did where it was tested; reports gain "How accurate the method is". The numbers are
      generated by `error_rates.rs` and `short_traces.rs` into `lib/errorRates.json` and
      `lib/factChecks.json`, which fail when stale; browser checks in `e2e/accuracy.e2e.mjs`
- [x] First run without a setup wall (ADR-0042): the start page says what can be traced now (Bitcoin and
      Tron ready, Ethereum and the rollups need one free key) and sets the key up in place; a page that stops
      for a missing key shows its setup instead of an error and carries on by itself once the key is saved
      (the trace runs again, a page loads again); a pasted endpoint address gives its key; Verify facts
      offers in place each key a gap asks for (Infura, then Alchemy), then asks to press it again; the steps are written once for Settings and every setup in place;
      demo mode `&nokey=1` and browser checks (`e2e/keys.e2e.mjs`)
- [ ] Later (ADR-0042): recorded real Ethereum examples that run without a key, marked as recordings
- [x] Dependency and release hygiene (independent review 2026-12-13, M1/M2): serde_json and the bundled
      SQLite past their advisories (rusqlite 0.44, Rust 1.89), yanked crates replaced; a CI job runs
      `cargo audit` on both lockfiles (warnings denied since 2026-12-18; accepted advisories with a reason each in
      `.cargo/audit.toml`) and `npm audit`; Dependabot for Cargo, npm and Actions; every action
      pinned to a commit hash, CI's token read-only, no build cache in the release build; a redacting
      `Debug` for the settings, request logs name the host only, `serve --token` needs 8 characters (or
      `CT_SERVE_TOKEN`), a panic no longer poisons the server's trace list
- [ ] Code signing (SignPath Foundation for Windows, free for open source; the owner applies)
- [x] Installers name their publisher, "ChainTrail contributors", with a copyright line (`tauri.conf.json`); test
      builds' installers carry the build number `<version>+<run number>` (audit REL-14, 2026-12-18). macOS stays
      ad-hoc signed (`signingIdentity: "-"`) until code signing above
- [ ] Narrow the desktop window's permissions to `core:event:default` (drop `core:default` from
      `app/src-tauri/capabilities/default.json`; the UI uses only `invoke` and `listen`, the save dialog runs in
      Rust), after a smoke test of a test build on each system: a trace with progress, Verify facts, every save
      (audit REL-14)
- [x] One dagre engine for the graph (done 2026-12-22: `lib/graphFit.ts` lays every graph out, cytoscape-dagre is gone; audit DEP-4, 2026-12-18): graphs up to `BIG_GRAPH` nodes are laid out by
      cytoscape-dagre's bundled dagre 3.0.0, larger ones in a worker by the installed @dagrejs/dagre 3.1.3
      (comment in `components/layout.worker.ts`); run the worker's layout on the main thread for small graphs too
      (a `preset` layout) and drop cytoscape-dagre, after a visual check of small graphs and the e2e positions
- [x] Documentation for people (independent review 2026-12-13, F2, F4, F11): ARCHITECTURE.md rewritten as the
      map of the code (every crate, ct-verify and the gate, current data sources; CI checks every crate is in
      it), a two-page TRACING_SUMMARY.md, CONTRIBUTING.md, CHANGELOG.md, a pull-request template
- [x] Privacy controls (independent review 2026-12-13, suggestion 9; security m1–m4): Settings lists who sees
      your lookups, per chain and action, from one list (`lib/privacy.ts`; each chain on the start page links
      to its part; PRIVACY.md and the README print the same hosts, a test checks them against the code); a
      proxy (HTTP, HTTPS, SOCKS5, SOCKS5h) for every request, checked, saved, applied from the next start
      (from 2026-12-21, until that start no request is sent at all: a proxy set or changed stops every lookup,
      and Settings says so; removing one does not);
      Forget my data (cache, log and recent list; case files kept, with where they are); no addresses or
      hashes in log warnings, the log kept under 2 MiB with one older copy; traces from an imported case
      file marked until Verify facts passes on this computer
- [x] Report design (owner's ask 2026-12-18; ADR-0058): a cover and four key figures, the answer in a panel with
      share bars in each outcome's colour, the trace's graph as the Graph tab draws it in the PDF and HTML
      reports (vectors; a wide one on a landscape page), a picture of the 3D scene where the computer can draw
      one, clearer headings, tables and panels, a contents list in case reports. What a report states is unchanged.
- [x] Short report (review 2026-12-18, package F; ADR-0061): "Save short report (PDF)" in the Export menu, a trace on
  two pages to hand over beside the full report: key figures, the answer, the route to the largest service,
  who to ask for records, whether the facts were checked and what to do if not (`lib/reportShort.ts`).
- [x] Reports for a professional reader (independent review 2026-12-13, suggestion 5; ADR-0047): trace
      and case reports open with the Story's answer and its share bars, then a picture of the main route
      (boxes and arrows, dashed where a step is inferred or allocated; vector in the PDF, inline SVG in the
      HTML file, a route table in Excel); "For a records request" (service, how it is known, address, each
      transfer into it) and "Transfers" are parts of their own; the label packs are one line of digests
- [x] Links from the desktop window open only in the system browser, never in the window or a new one
      (`app/src-tauri/src/links.rs`: `https` only, one argument, no shell)
- [x] Bitcoin lower bound (review 2026-12-13, investigator M1; ADR-0046): forward leads state `certain`, the part
      that is traced funds whatever the allocation rule, so one dust input no longer leaves only "pro-rata,
      Medium" (Colonial's Subject Address: at least 63.69 BTC whatever the rule, asserted by the golden case);
      a lead all certain is a fact again; CLI, UI, reports and CSV say "at least X whatever the rule"; the
      reference has the rule too; the Story says where an unfinished trail stopped and why
- [ ] Later (ADR-0046): the bound on backward Bitcoin traces and on Bitcoin flows and graph edges
- [x] A trace page a first-time user can act on (review 2026-12-13, suggestions 2, 4 and 8; ADR-0048): "What you
      can do now" at every kind of end (Story and lead details, `lib/nextSteps.ts`), the busy-wallet sentence,
      "Look one step past the sweep" (a two-hop trace, its result a lead; one step since ADR-0077), main sources and pass-throughs in
      backward traces, the trace form folded to one line after a run, Graph and Route at the Standard level,
      the allocation rule and method ids at Advanced, a start-page search, drawn Alchemy key steps with cost
      and privacy
- [x] Small credibility and code fixes (review 2026-12-13, suggestion 12 and engineering F3/F7/suggestion 11;
      ADR-0049): `types.ts` and the three command tables checked against the Rust sources by
      `crates/ct-service/tests/ui_contract.rs`; the UI's hooks linted in CI (`npm run lint`, oxlint's
      react-hooks rules, every kept exception with its reason); README describes the gate per release; the
      start page's label count from the loaded index; amber text at 4.5:1 or more (`--amber-text`); no
      `aria-controls` naming an absent element (checked in `story.e2e.mjs`); 3D names kept off the legend
      and tools; the River draws the largest ten ends and groups the others as "N other endings"
- [x] Tron Verify facts progress and speed (review 2026-12-13, investigator m1: 5 min 18 s with no sign of
      progress): the running check says how many facts are checked and what kind it checks now (`CheckStep`:
      transactions, addresses, histories…; a busy address's activity count is said to take minutes), in the
      task strip and on the trace page; a refusal that states its suspension (TronGrid, Tronscan: "suspended
      for 30 s") is waited out once and holds the host, instead of six tries into it; each transaction asked
      of every source at once (other hosts). Measured with keys: a busy wallet's check 149 s → 96–128 s, 84
      transactions 74 s → 72 s, 30 transactions 28 s → 25 s; the busy-wallet count (50 pages of TronGrid's
      list) is the floor
- [ ] Later: count a busy Tron address's activity with fewer requests (a second counting source)
- [x] Review rerun 2026-12-13, medium suggestions 7, 8 and 10: graph nodes carry an icon by label kind
      (`lib/glyphs.ts`, also in the legend), dimmed names at 4.5:1 (tested), the first fit may zoom to 1.6
      and must fill half the canvas (`graph.e2e`), the hide-small slider starts at 0.1% with "Show all";
      one Export menu above the trace; one-trace reports give twelve leads in full plus exchanges and noted
      ones, the rest in the Excel/JSON exports, long paths by their ends, 60 transfer rows; the tab lists
      in the docs generated and checked (`tools/check_architecture.py`); TRACING.md opens with a link to
      TRACING_SUMMARY.md; short ids on one line; top bar one row at 1024–1440 px; no stale lookup error;
      the User-Agent in PRIVACY.md
- [x] Review 3 (2026-12-15), suggestion 2: an end found by behaviour that no label names says so in the
      Story ("behave like a service (an exchange or similar); no label names them"), so "a service" never
      reads as "an exchange"; a label the trace did not stop on (a low-confidence one) at such an end is
      said as "possibly X, to be confirmed" in the headline (`namedEnd`) and in the records request
      (`suggestedOwner`), never as the owner
- [ ] Later: one scroll region in the results column (the review's #8): the details/list split is the
      ADR-0036 stage 6 design and stays until the owner decides
- [x] Less text on screen (ADR-0055, the owner's pick of four mocked-up options, 2026-12-17): answer
      first, details on click. The Story's headline is the answer's first point (`storyAnswer().short`, still
      "labelled" for a label), a line when the trace stopped at a limit, and "The full answer" in a fold;
      each step is one line (from → to, amount, date, "share"/"inferred"), its sentence, basis and
      transaction opening on click; the end's meaning and "What you can do now" and what is known and not
      known are folds. The side panel keeps the name, address, marks, actions and amount, with "What you
      can do now", "What this means" and "Times and amounts" as folds. The start page: one sentence, a chip
      per chain, the disclaimer's short form with the whole text in a fold. The top bar: Glossary, Accuracy
      and Settings under "More" (with the label count), Shortcuts as "?". River's words go with its redesign
- [x] The same rule (ADR-0055) for the trace form (the rule's explanation, the history-limit note and the
      empty board's "How it works" in folds; the Poison rule's upper bound stays said), the results list
      (labelled addresses passed through, "How this adds up" and "What the trace read" as one line each,
      the last open already when a limit or a failed check changed the result; a lead's address short) and
      the address and transaction pages (a label keeps its name, category, confidence, basis and caution;
      "Who says so", evidence lists and how-to notes open in place)
- [ ] Later (ADR-0055): the 3D view's overlays (left to the Deep Orbit work)
- [x] Review 4 (2026-12-18), quick correctness fixes (suggestions 2, 6 and 10): "Verify facts" run before
      "Save to case" is recorded in the case's activity log with the time it ran (`EvidenceStore::set_check`,
      carried by `case_add_trace` when the facts checked are the saved trace's), so the case report no longer
      prints a verified trace as not verified; tests for the verifier's success-flag comparison and the Merkle
      position past the branch's end; `chaintrail serve` checks the token and the Host before any request body
      is read (`guard`), and only `case_add_trace` and `case_import` may send a large one; every file and
      folder made in the data folder is owner-only (`ct_store::owner_only`, `create_private_dir_new`);
      PRIVACY.md says what a browser keeps; `court-redacted-addresses.toml` states `derived` ("Our match"),
      and an `official_act` label reads "Official record", not "Official list"
- [x] Look-alike addresses named (address poisoning, ADR-0059, TRACING.md §4.6): an address among a wallet's
      counterparties that begins and ends like the wallet or like an earlier counterparty is named on the
      address page and at the start of an Ethereum, rollup or Tron trace (Story, reports), both addresses in
      full with the shared characters set apart; the characters and movements are facts, "possibly address
      poisoning" a Low inference with its rule and glossary word; display only, the trace report unchanged;
      the transactions named are kept in the evidence and checked by "Verify facts"; thresholds set on the
      affidavit address's real page (3 of its 11 dust senders named, the rest copy too few characters)
- [x] Evidence bundle (ADR-0060): "Save evidence bundle (ZIP)" in a trace's Export menu saves the PDF report,
      the result, the leads, every fact the trace read, the list of every request sent for the trace and its
      facts check (time, host, HTTP status, SHA-256 of the answer; never a request's address) and a SHA-256 of
      each file; the bundle's fingerprint is shown, is in the file name and goes into the case's activity log;
      its README says a checksum shows the files were not changed, never that the trace is right
- [x] Review 4, suggestion 1 (ADR-0064): the headline names the main end. `headlinePoints` in `lib/story.ts`:
      the largest group leads, a labelled stop is said with it only when it is at least half of that group
      (inside "not followed" where the trace stopped there), exchanges or a labelled stop elsewhere are a
      second sentence from `SECOND_SHARE` (10%), a backward trace not traced to a source opens with what the
      funds passed through; "the largest part" not followed is counted by address
- [x] Review 4, suggestions 4 and 5 (plain words where a victim reads; slow traces): "proportional share"
      for "pro-rata share" (glossary word added) and one sentence saying what a share is (`sharesNote`);
      the service group reads "services that are not known exchanges: wallets a label names as a service,
      or that behave like one"; the Story's "What this end means and what you can do" is open (ADR-0055
      addendum); "?" opens Help (`lib/help.ts`: four steps, Glossary, Accuracy, Settings) above the
      shortcuts; a pasted text that is no id or address, and an invalid address, are answered in plain
      words; a running trace says roughly how long to expect and that the page can be left (`waitNote`);
      a finished trace's link opened again shows the result the app still holds, with when it was traced
      and "Trace again", instead of reading everything again (`ct-service/src/recent.rs`, commands
      `btc_trace_recall` and `account_trace_recall`; in memory only, emptied by "Forget my data")
- [x] Review 4, suggestions 7, 11 and the update notice of 13 (ADR-0065): Settings' "Appearance" (as the
      system, light, dark; `lib/theme.ts`, the theme in force on `<html data-theme>`); River, the Route map and
      3D follow the theme, the night look being the dark theme's version (`--night` tells the canvases to add
      light or draw ink; a report's 3D picture stays the night one); the results panel opens 460 px wide with
      two thirds for the details, "Save to case…" and "Save report (PDF)" first in it, the PDF first in the
      Export menu; the Route table's, the keys' and the case report dialog's long explanations are folds;
      Settings' "Version" asks api.github.com for the latest published version only on its button
      (`ct-service/src/update.rs`, command `update_check`; in the privacy list, PRIVACY.md and the README)
- [x] Review 5 (2026-12-19), suggestions 2 and 3 (ADR-0066): a forward Ethereum or Tron trace whose start
      address is itself a busy wallet says so first (`AccountTraceView::busy_start` from the summary the trace
      read, `ct-service/src/busy_start.rs`; words `lib/busyStart.ts`, `components/BusyStart.tsx`; in the full
      and the short report before the answer), the engine unchanged; a history past the trace's limit is worded
      as a limit, not a data error to retry (`historyLimit` in `lib/meaning.ts`); "Look one step past the
      sweep" is no longer offered at a busy wallet on those chains
- [x] Review 5, suggestions 4 (the lost check), 5 and a first step of 7: "Verify facts" run on a trace's page
      after "Save to case" is recorded in that case (`EvidenceStore::note_saved`, `record_check_where_saved`
      in `ct-service/src/verify.rs`); the Bitcoin address page goes back through the whole history ("Show
      older transactions": `btc_address` takes `after`) and has "Only payments out" (`lib/addressPage.ts`);
      "Verify facts" stands beside "Save to case…" at the top of the results panel and says how long a check
      takes by chain (`verifyPace`);
      the stylesheet's text sizes are six steps, `--text-xs` to `--text-xxl` (29 sizes before, the smallest
      texts raised)
- [x] Review 5, suggestion 12 (idle memory): a label group's record is kept once and shared by all of its
      addresses (`LabelIndex::by_address` holds `Arc<LabelRecord>`, the address filled in at lookup;
      `PackFile::group_addresses`): the idle local server measured about 100 MB instead of about 350 MB
- [x] Review 5, suggestion 6 and designer M1/M2 (ADR-0068): the Colonial headline leads with the labelled
      address most of "not followed" stopped at, "In all, 99.92% was not followed further" after it, and that
      stop is its own bar in its label's colour (Story and reports); SDNY's backward headline names the
      labelled defendant address it passed through first; the services group says its parts in the results
      panel's terms; court captions by their first words and same-named points with their short address in
      the Story's lines, graph captions, Route table, river and map (`lib/names.ts`); one way per numbered
      list in the Story, other ways folded (`routeWays`); the start of the graph and 3D captioned with the
      traced amount (`startAmount`), a report's "up to N hops" counted as a lead's are (`traceHops`), a
      service found by its sweep says when the funds arrived and when the sweep was (`foundBySpend`), the
      Route map and heading say where several leads end at one address; a new trace opens on the Story at
      the Standard level (`openingView`)
- [x] Review 5, m2: "Verify facts" says how many facts there are before the first is checked (both verifiers
      report the count before their first request), counts up, and from the first fact on says the time left at
      the check's own pace (`verifyLeftText`, "about a minute left at the pace so far")
- [x] Review 5, m7 (ADR-0068 point 9): "Details for page one" (a name, a reference, the victim's own address,
      what happened) in a trace's Export menu and step 3 of a case's "Report…", printed after the cover of every
      report (`lib/reportAbout.ts`, `components/ReportAbout.tsx`); kept in `case.json` (`CaseFile::about`,
      version 3 only for a case that holds them) or, outside a case, until the app closes; never sent anywhere
- [x] Review 5, first-time user's polish: the start page has one search, its big box (the top bar's is not shown
      there), which says "Paste a transaction id or an address first" when pressed empty and its look-up's error
      under itself; a transaction page prints its id once, with Copy; a Tron token payment's method is "probably
      transfer: a token payment" by the standard's method id, and the called contract is named where it is an
      issuer's own (`lib/methods.ts`), otherwise by the name it gives itself; "Active … to ?" says which end is
      not known; "Shown as traced at", "Saved" and the recent list in UTC; "Report the theft" only "if these
      funds were stolen or taken in a scam"; an unnamed service says how its name may still be found; an end at
      the start is not "0 transfers to this end"; "checked 1 address"
- [x] Review 5, m9: a trace link opened again (Back, a reload) whose result neither the window nor the app holds
      any more (a restart, a partial result) asks "Trace again" instead of reading everything anew unasked
      (`asksBeforeRetrace`, `RetraceAsk`); a link followed for the first time still runs at once
- [x] Review 5, m3: "Save to case…" opens its form over the page (`components/Sheet.tsx`, the help sheet's look:
      focus in, Tab kept inside, Escape, focus back), not below the fold of the results panel; Save to case,
      the PDF and Verify facts stay first in that panel (review 4 and 5), the other formats in the Export menu
- [x] Review 5, m8 (ADR-0068 point 10): the 3D picture is in reports only when chosen (`lib/scenePref.ts`; the
      Export menu and the case report's parts); a one-trace report says the label packs in one line (each pack's
      digest in the JSON export and the bundle); the Export menu offers the short report first, "to hand over"
- [x] Review 5, m1: a running trace's line says what it waits on before the first count ("Reading the first
      address's history… page by page") and then the counts in plain words, the limit named as the form names it
      ("it stops at 60, the “Max addresses” limit"), never "budget" or "queued" (`runningText` in `lib/formFold.ts`)
- [x] Review 5, m10 (ADR-0068 point 11): at the Standard level a new finding is "What happened, in your words"
      with the case's saved traces to attach, "All fields" for the analyst's form (`lib/findingForm.ts`); such a
      finding is shown and printed as the writer's account, not as an investigator's summary of the records
- [x] Review 5, suggestion 9 (the verifier's untested checks): a header whose target is easier than
      Bitcoin allows is refused (`a_header_easier_than_bitcoin_allows_is_refused`), a fee one satoshi off
      either way is wrong; a hand sweep of planted bugs in `ct-verify/src/btc/check.rs` found 21 more
      comparisons removable with every test passing, each now has its test (every field compared with the
      chain's bytes, a coinbase, a header of another block, a spender whose input spends something else, a
      transaction kept under another id, spent and unspent both ways with the tip margin, a source listing
      another number of outputs); the one left, "pays out more than its inputs", no real transaction can
      reach alone. `header.rs` says what it does not check (the difficulty the chain required at that
      height); CONTRIBUTING.md says how to plant bugs with a mutation tool
- [x] Review 5, suggestion 8 (the local server; ADR-0070 for the whole batch): `chaintrail serve` takes its token from `--token-file` or
      `CT_SERVE_TOKEN` as well as `--token` (whose help says the process list shows it), 8 to 256 letters,
      digits, `-` or `_` (`serve::choose_token`); the Host is checked first, for the page's files too
      (`this_computer_only`), so a rebinding page cannot tell a right token from a wrong one; a connection
      must send a request's headers within 15 s (`serve_connections`, hyper's header-read limit: half-sent
      requests were held open); the three long commands register through one `Registration::new`
- [x] Review 5, suggestion 8 (reporting a vulnerability): SECURITY.md (private report through the Security
      tab's "Report a vulnerability", what is in scope, what to expect), linked from the README,
      CONTRIBUTING.md and the new-issue page (`.github/ISSUE_TEMPLATE/config.yml`); the owner switches on
      private vulnerability reporting in the repository's settings
- [x] Review 5, suggestion 8 (a user's own label): "Remove my label" under a looked-up address on the Labels
      page (`components/OwnLabels.tsx`, `lib/ownLabels.ts`), command `label_remove` and `labels remove`
      (`ct_service::labels::remove_user_label`: the user's own pack only, by address and name; a built-in
      label is never changed and is reported instead); a label's name and source are one line, and a source
      is a web address or a plain reference, never another kind of link (`javascript:`, `data:`, `file://`)
- [x] Review 5, suggestion 8 (a damaged or changed saved trace, ADR-0070): a trace's result is checked for parts
      that do not hang together (`ct-service/src/cases/integrity.rs`: every link joins two points the graph
      holds, a point's lead is one of the trace's) when it is saved, imported and opened; a damaged file is
      refused in plain words with what to do (run it again, or remove it; the rest of the case opens), an
      import says nothing was imported and which trace, a damaged record of facts says so in "Verify facts"
      (`unreadable_record`); a saved trace the page still cannot draw says so with "Run again with current
      data" and "Back to the case" (`ErrorBoundary`'s `what`/`after`, `DamagedWays` in
      `views/CaseTraceView.tsx`), the program's own message folded away for a bug report
- [x] Review 5, engineering F6 and F9: the program is built as `chaintrail` (`[[bin]]` in
      `crates/ct-cli/Cargo.toml`; `cargo run -p ct-cli` unchanged), and the workspace's release profile is
      the desktop shell's (`lto = "thin"`, `strip`)
- [x] Review 5, engineering F7: `npm run lint` runs oxlint's whole correctness category (two findings
      fixed: a comma expression in a test, an error boundary that set state after an update, now
      `getDerivedStateFromProps`); the React Compiler's own rules stay off, with the reason in
      `.oxlintrc.json`
- [x] Review 5, engineering F8 and security m1: what to do when the gate is blocked by a provider or by
      the one account holding the keys (ADR-0034 addendum: re-run after the day's credits, another
      account's keys as the secrets, Blockstream's keyed endpoint; a gate run on the owner's computer is
      not accepted without a new ADR); the README gives Windows users the hash check too
- [x] Review 5, suggestion 9, second sweep (`ct-verify/src/btc/header.rs`, `raw.rs`, `script.rs`): 21
      more planted bugs survived; five were in code that could not matter (an unused `prev_hash`, a branch
      no target reaches, two witness-program checks that repeated each other), now removed; the other 16
      each have a test (targets at the edges of their encoding, the longer forms of a length refused for a
      number the shorter holds, inputs past what the bytes can hold, a witness flag other than 1, what a
      coinbase is, every script type at the edges of its rule with BIP 173/350 vectors)
- [x] Review 5, suggestion 9, the account verifier's comparison of one transaction
      (`compare` in `ct-verify/src/account/check.rs`): 13 of 24 planted bugs survived (time, position and
      a position not given, sender, the fee a history records and its payer, a failed transaction's
      movement and a deposit's mint, the token of a transfer, a move made twice, the sender's fee and the
      blocks a history covers, moves of nothing); each now has its test in `tests/account_compare.rs`
- [x] Review 5, engineering F10: `docs/HOW_A_TRACE_FLOWS.md`, a trace from the button to its leads in
      five files, for a person new to the code; first in CONTRIBUTING.md's reading list
- [x] Review 5, first-time user m1 and engineering F5 (a Tron trace's count stayed at 0 for half a
      minute): a running account trace tells what it reads as each request starts (`ct_trace::Reading` in
      `Progress::reading`: a page of a history, a transaction, an address check, balances, then the last
      lookups); both shells send it as `views::TraceProgress` (in the UI contract), the desktop shell through
      `ct_service::progress::ProgressPump` (the latest every 100 ms, also while a slow request runs); the
      line under "Following the funds…" and the strip's words from `lib/progress.ts` (`readingNow`,
      `traceTaskText`); the CLI's progress line too; `ct-verify`'s `tests/replay_time.rs` replays the five
      largest recordings of each engine in CI and fails past 5 s (0.45 s measured)
- [x] Review 5, engineering F6 (the UI part): the Cytoscape graph is a chunk of its own (`lazy` in
      `components/TraceBoard.tsx`, in an error boundary as the 3D view is), loaded when a trace board first
      shows: the main chunk 1,469.7 kB → 951.4 kB (gzip 463.6 → 294.6 kB), the graph's 518.1 kB apart
- [x] Review 5, visual design (designer's M4, M5, m5, m6, m10; ADR-0067): one type scale of six steps, 13 to
      26 px with 15 px body text, mono at the size of the text around it (`styles.test.ts` holds it); the graph
      opens with captions between 11 and 14 px, the whole graph or the start and the main route with one line
      saying so (`openingView` in `components/GraphCanvas.tsx`), worked out again on a resize until the view is
      moved; the overview box off the points or faint, not drawn on a small canvas (`overviewPlace` in
      `lib/minimap.ts`); at the Standard level the details open once something is chosen (`ViewState.details`)
      and the accounting and what the trace read are one fold; small branches drawn once opened; 24 px targets;
      a lead's row named by its own words, River and Route-map ends named from their share and name; no button
      in a fold's line; the results summary in two lines in a narrow panel
- [x] Review 5, visual design (designer's m2, m3; ADR-0067 points 8 and 9): the tabs in the order Story, Graph,
      Route, River, 3D (`levelViews`); River and 3D open on "Main routes only" on a trace of more than 60 points
      (`opensOnMainRoutes`, `mainRouteNodes` in `lib/river.ts`; the River's own button and line); the motion
      choice kept for every view and the next trace (`lib/motion.ts`), the Route map still until asked
- [x] Review 5, visual design (designer's m1, m4, m7, m8, m9, m10 and polish; ADR-0067 points 10 to 13): 3D names
      with the amount always whole, placed clear of other points and names, the legend one closed line; the start
      page's look-up error under its box (`aria-describedby`); the top bar's search a button under 860 px; the demo
      line on one row at 1024 px; PDF routes kept on one page with their key, the 3D picture only when chosen (the one
      choice of `lib/scenePref.ts`), label pack digests an appendix table (`packAppendix`), the cover naming the HTML report for
      screen readers (pdf-lib cannot tag); HTML headings never skip a level; the Excel report sheet the answer and key
      figures with its title row frozen (`summaryBlocks`, `Sheet.freeze`); 18-decimal amounts faint past the sixth
      decimal; 24-hour UTC save time; "Recently opened" without repeats; a Settings gear; aligned fields and row links;
      the Route map's shared ends counted (`TransitLine.count`) and the route's lead said to be one of them;
      a browser check that every control's name holds its visible words (`story.e2e.mjs`)
- [x] Review 5, investigator finding 7: an activity count the second source makes of what an address sent
      alone, agreeing with the trace's band, is "counted differently, nothing changed" (`activity_bands` in
      `ct-verify/src/account/check.rs`), and a note's heading is "Note", no longer "Changed since"
      (`SEVERITY_NAMES` in `lib/verification.ts`; `Severity::Note` says it is not a fault)
- [x] Review 5, investigator findings 6 and 8: beside a trace's report, the service notes what the label data
      it used says of its start (a backward trace's start, which the engine never looks up) and the listing
      dates of its sanctions labels (`ct-service/src/label_notes.rs`, `TraceView`/`AccountTraceView::label_notes`;
      display only, no report or recording changes); the UI names the start by its label in the graph, the
      Story, the route pictures and the reports ("Start address" in "What was traced"), and sets each listing
      against the dates of the traced transfers there, as two dates (`lib/labelNotes.ts`,
      `components/LabelNotes.tsx`; the Story, a point's details, the sanctions note, "Sanctions lists: the
      dates" in the full and short reports)
- [x] Review 5, investigator's polish (the label lookup): labels with one name, category, confidence and
      basis tag are one line with "N sources" (`groupLabels` in `lib/labelBasis.ts`, `LabelList` in
      `views/AddressView.tsx`: the Labels page and both address pages), every source under "Who says so";
      the CLI's text lookup the same (`lookup_text` in `ct-cli/src/labels_cmd.rs`; `--json` keeps a row per label)
- [x] Review 5, investigator's polish (the search box): the start page already has one box (review 5's
      first-time user); the top bar's box now empties when another page opens, unless it has the focus
      (`page` of `components/Search.tsx`, from the route's address)
- [x] Review 5, investigator finding 9 (ADR-0072): the evidence bundle's two choices, off by default. The
      answers as received for the main route's transactions (`RequestLog::keeping_answers` in
      `ct_providers::requests`, never one holding a key sent or a token's answer; `ct-service/src/answers.rs`
      holds those naming the report's transactions for the newest four traces, in memory; command
      `trace_answers` drops any holding a saved key; UI `bundleAnswers` in `lib/bundle.ts` keeps a file only
      where its bytes hash to a listed request, `mainRouteTxids` in `lib/reportParts.ts`). A timestamp of the
      fingerprint: one hash of it with 16 random bytes to two OpenTimestamps calendars
      (`ct-service/src/timestamp.rs`, command `timestamp_digest`, `HttpClient::post_bytes`), answers read
      strictly and written as a standard `.ots` file by our own writer (`lib/ots.ts`, tested on two recorded
      answers, `fixtures/ots_calendar_answers.json`), with `TIMESTAMP.txt`; hosts in `lib/privacy.ts`,
      PRIVACY.md and the README; the calendars' terms read in `docs/LEGAL_REVIEW.md` (free to use, no account)
- [x] Review 5, suggestion 12 (maintainability): the giant engine and verifier functions broken up into
      steps, each a function or method with a one- or two-line doc comment, while the golden recordings,
      the short traces, both blind references and the error rates held them steady (no stored report,
      golden file or JSON changed). Bitcoin `forward` 752 lines → 29 (`btc/forward.rs`, longest step 99),
      `backward` 599 → 28 (`btc/backward.rs`, longest 93), `trace_bitcoin` 340 → 93; the account engine's
      `replay_forward` 321 → 41 and `backward` 298 → 6 (longest step 103); `rules::build` 530 → 8 (four
      lists, longest 194); `verify_account_recording_stoppable` 644 → 74 (`AccountRun`, longest step 103),
      its `compare` 286 → 16 and `check_history` 234 → 90; the Bitcoin `verify_recording_stoppable` 249 →
      142; `graph::build` 209 → 18 (`Builder` steps, longest 87). Functions over 300 lines in the crates'
      own code (tests, references and examples apart): 6 → 0; over 200: 19 → 8 (providers' readers and
      bridge decoders, the CLI's bridge-exit text, two verifier readers); in all of `crates/`, over 300:
      14 → 8, all in tests, the blind references and examples
- [x] Graph workspace, stage 1 (the owner's ask of 2026-12-19, ADR-0073): one menu on every point in the Graph
      and 3D tabs, by right-click, the Menu key or Shift+F10 (`lib/pointMenu.ts`, `components/PointMenu.tsx`):
      highlight its route, show only its routes, hide what follows it (`leftOut` in `lib/workspace.ts`; the point
      captioned with the amount hidden by you), pin it, open or close its group, fly to it in 3D, a mark in one
      of four colours with its word (the person's note, never a label, never in a report or the PNG), the next
      trace, "Add to a finding…", open or copy the address; kept with the view (history and case); undo and redo
      of 100 steps (Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y); the workspace bar above the view; one Find for both views;
      display only (`e2e/workspace.e2e.mjs`)
- [x] Graph workspace, stage 1's rest (ADR-0073): a long press opens the menu on a touch screen (both views);
      "Add a note…" with a case open (the case's note on the item); dragged and pinned points kept with the
      view (`parsePins`); Find takes an amount (`amountQuery` in `lib/graph.ts`)
- [x] Graph workspace, stage 2: "Follow from here", a second trace joined to the first on one board (ADR-0074):
      on a lead's card and in its point's menu; the next trace runs through the strip and is drawn on from the
      point (dotted lines, its number before its points' names), its own section under the leads (its leads,
      "Verify its facts", "Save to case", Close), at most 8 on a board, kept with the view and recalled on
      opening; reports print each as a part of its own after the first trace, the short report names them
      (`lib/join.ts`, `components/Follows.tsx`, `e2e/follow.e2e.mjs`)
- [x] Snips: a picture of the view with a caption, ordered into the report, with its fingerprint in the
      evidence bundle (ADR-0075; the owner chose this before the first-person view): Snip and Ctrl+Shift+S on
      the Graph, 3D, River, Route map and Timeline; the sheet (crop, the app's caption, the person's words);
      kept in the case (`cases/pictures.rs`, `case.json` version 4 only with pictures) or until the app closes;
      placed after the main route, with the 3D picture, in a lead's details or under "Your pictures"; the tray
      (Export ▸ "Your pictures…" and the case page) to reorder, leave out, crop or remove; pictures supplied by
      the person (paste, drop, "Add a picture…") in a part of their own; PDF, HTML, the Excel "Pictures" sheet,
      the short report's line, `pictures/` and `pictures.csv` in the evidence bundle (`lib/snips.ts`,
      `components/Snips.tsx`, `e2e/snips.e2e.mjs`)
- [x] A first-person view in 3D, Fly and Ride (ADR-0076): a switch under the 3D picture (Orbit, Fly, Ride); Fly
      by W A S D or the arrow keys, Q and E, Home and End, Shift faster, a drag to look, thumb sticks on a touch
      screen; Ride along the chosen lead's route from the start to its end (Space, Backspace, Esc), each stop's
      card from the Route tab's row (amount still followed, share, how it is known, a label as a label); a map
      of the whole trace and a compass to the start; speed capped, level horizon, no bobbing, the rings still,
      reduce motion jumps from stop to stop, far points simpler past 150 points (`lib/firstPerson.ts`,
      `components/Scene3D.tsx`, `e2e/fp.e2e.mjs`)
- [x] The look past a sweep without being asked (ADR-0077 addendum of 2026-12-21): where the answer's first lead is
      an unnamed swept deposit address, the one-step look starts when the trace finishes, as its own task in the
      strip, its outcome one line under the headline (`lib/autoLook.ts`, `components/AutoLook.tsx`; the demo's
      `&sweep=1`)
- [x] Further back from a service, backward (ADR-0077 addendum of 2026-12-21): "Trace further back anyway" at a
      backward end at a service, with the pooled-funds warning, marked `via=service`; its result says first that
      what lies behind is the wallet's own sources (`nextTrace`, `BEHIND_SERVICE_TEXT`)
- [x] The freeze route first in the Story, its place kept; a busy start said in a sentence of the answer there
      (ADR-0084 and ADR-0066 addenda of 2026-12-21: `storyFreezeAddress`, `busyClause`)
- [x] One name for one end (ADR-0080 addendum of 2026-12-21): `lib/leadNames.ts`, `leadName`/`leadKind`/
      `leadMeaning` in `lib/model.ts`; the results panel's groups are the Story's bars; a place reached through
      many coins once in "Route to" (`routeChoices`); a documented case's court document said as its claim
      (`documentSays` in `lib/documented.ts`); a Low name on a busy wallet with its caveat (`possiblySays`);
      change at an end said in one line (`changeAlsoEnd`), hop counts by `routeLengthText`, counts by `plural`
- [x] Past a service, a payment is the service's own (ADR-0077): "Look one step past the sweep" only at a sweep of
      deposits (deposit-address rules, a consolidation), one step, with the time between the payment and its
      sweep; never at a busy wallet or a payout; a trace taken on through a service (`via=service`) says so first
      on its Story and in its reports, asks no one to hold funds and sends no records request to whoever the
      service paid; a deposit address paid by the start itself can be continued (`lib/nextSteps.ts`,
      `components/NextSteps.tsx`, `e2e/story.e2e.mjs`)
- [x] The answer in one vocabulary (ADR-0080): "other than exchanges" only of named services, ends no label names
      "an exchange or similar"; a labelled stop "stopped at" in its bar's and the results panel's words, the rest
      of its group as "another" share; the board opens on the headline's first lead and the Story has a "Route to"
      list; short names for long labels in lines (`shortLabel`); labels said as gone past, stopped at or only
      looked up (`labelPlace`, a "Where" column in reports and Excel); hop counts above the limit say peel steps
      do not count; transfers side by side are one step; an official record taken off its list with both
      dates; six decimals with the exact amount on hover (`lib/story.ts`, `lib/names.ts`, `lib/model.ts`,
      `lib/labelBasis.ts`, `components/StoryView.tsx`, `components/LeadsPanel.tsx`, `components/bits.tsx`)
- [x] Trace the payment, not the change (ADR-0081): a Bitcoin transaction with likely change asks "Which address
      did you pay?", one button per payment output, the first the main one, every output said as including the
      change; the trace form warns when every output of such a transaction is asked for, with a trace of each
      payment output (`views/TxView.tsx`, `components/ChangeWarning.tsx`, `e2e/story.e2e.mjs`)
- [x] The shell stays put and the graph opens on the answer (ADR-0082): the app never scrolls as a whole (each
      panel a containing block, checked in `e2e/story.e2e.mjs`); the Graph opens on the whole main route at 10 px
      captions or more, else on its end; its note first in the one line above the canvas; not-followed points
      3:1 or more, dimmed ones at half strength, captions under 9 px hidden (`components/GraphCanvas.tsx`,
      `lib/graph.ts`, `styles.css`, `e2e/graph.e2e.mjs`)
- [x] Exchanges' earlier reserve files and an exchange's own word in a court record (ADR-0078):
      `tools/import_exchanges.py --replay DIR` reads HTX's snapshot tags and Bybit's monthly files oldest first, so a
      retired wallet keeps its dates; `tools/import_address_sets.py --prune` drops a set's address once a pack lists
      it; `data/labels/court-exchange-statements.toml` holds Kraken's 14 Ethereum hot wallets from its reply in
      N.D. Cal. 4:23-mc-80248 (entity_published, Medium, dated, with a caution; the owner reads it before a
      release); both Tornado Cash packs carry OFAC's 2022 listing and 2025 removal
- [ ] OKX's earlier snapshot files read back with `--replay`, as HTX's and Bybit's are
- [ ] More RECAP searches for exchanges' own statements of their wallets (ADR-0078 lists the gaps)
- [x] The inference rules under mutation testing (ADR-0079): `.github/workflows/mutants.yml` runs cargo-mutants on
      ct-heuristics and ct-trace's engines weekly, in nine parts, missed mutants listed in the run's summary; tests
      for the CoinJoin one-address condition (a 14th boundary mode in the Bitcoin reference) and the tip margin
- [x] Small fixes with it (ADR-0079): the version check reads the release list, pre-releases included; parser
      errors kept to 200 characters (`short_reason` in `ct-service/src/error.rs`, `lib/errorText.ts`); CORP on
      `chaintrail serve`; no backup copy of a removed own label; the Accuracy page and README counts as stated
- [ ] Read the first weekly mutation run's missed mutants and add a test for each that matters
- [x] Mutation runs for ct-verify's checkers (ADR-0094): eight parts with its unit and fact-check tests
- [ ] Mutation runs for the reference implementations (`tests/reference_*`: they are tests, so a run needs its own
      check of what would catch a mutant there)
- [x] Wider mutation runs (ADR-0094): the parsers (`evm`, `esplora`, `trongrid`, the Alchemy reader), `ct-labels`,
      and StrykerJS on `lib/{format,model,routeTable,report}.ts`, weekly; tests for the three survivors an outside
      review found (a topic word with non-zero high bytes, a lead in another asset and a Poison lead without
      `mixed_in`) and for those the first small samples found (`word_hex` in the arrivals reader, 128-bit hex
      numbers, a checker source without balances, `format.ts` edges, a signature database's name never a fact)
- [x] Coverage as a weekly report, never a gate (ADR-0094): `.github/workflows/coverage.yml`, cargo llvm-cov and
      vitest's v8 coverage, kept as artifacts
- [x] The account engine's per-key state typed (`Keys`/`Held` in `account/engine/state.rs`: a held key's state
      cannot be missing) and `engine.rs` split into `account/engine/` by concern, behaviour unchanged (ADR-0094)
- [ ] Read the first Stryker runs of `model.ts`, `routeTable.ts` and `report.ts`, and what is left of `format.ts`
      (53 of 517 after the sample, most equivalent: a `BigInt` that throws the check's own `RangeError`, message
      words; `distinctShortIds`' round limit and `shortSeed`'s optional groups to look at)
- [x] `esplora.rs` survivors the sample found (`name`, `tip_height` answering a constant): tested against a listener
      on 127.0.0.1 that serves saved answers by path (the tip height recorded 2026-12-20); cargo-mutants on the file
      now misses none (12 caught, 16 unviable)
- [x] The verifier's `facts::hex_u128` and zero: looked at, and the note in ADR-0094 was wrong (see its correction):
      `0x0` and an all-zero word always read as zero, held now by tests on saved answers (a zero token balance, a
      log at index 0) and on a transfer and a bridge delivery of zero; a transfer of zero is asked of no history,
      as the reader keeps none. Tightened: no digit (`0x`, empty), a sign or a second `0x` is no number
- [x] The first weekly mutation run read (2026-12-20, on the commit before ADR-0094's wider parts: heuristics, the
      Bitcoin and account engines only; no coverage run yet). Nine parts, 7 to 44 minutes each against a limit of
      350: no part count changed. 459 missed and 20 timed out of 2,315. Tested from it: the Lightning close rule
      (every token of the 2-of-2 script, both force-close markers), dormancy's edges and wording, the account
      deposit pattern's edges, cluster evidence and a change guess below High, look-alikes never on Bitcoin; those
      five files now leave two equivalent mutants (`deposit_pattern`'s guard, which `sweep_test` repeats, and
      `mostly_dormant`'s `sampled > 0`)
- [ ] The rest of that run's survivors to read: ct-heuristics `btc/coinjoin.rs` 30, `btc/shape.rs` 13, `btc/change.rs`
      7, `btc/deposit.rs` 6 (threshold edges and arithmetic); ct-trace `btc.rs` 86, `btc/backward.rs` 51,
      `btc/forward.rs` 25, the account engine 131 (now `account/engine/`), `account/allocate.rs` 41, `bridge.rs` 16,
      `graph.rs` 13, others 14. Only the crate's own tests ran: plant each by hand against ct-verify's reference
      comparison before adding a test. The first runs of the fact checker, parsers, labels and Stryker parts are
      still to come
- [ ] A mutation run on a pull request that changes a rule, limited to the files it changes
- [x] The 3D view's stage split into its parts (`components/scene3d/`: `createStage` in `stage.ts` wires set-up, points,
      links, names, camera, map, input and picture), behaviour unchanged (`e2e/space`, `fp`, `snips` the same)
- [x] The results board (`components/TraceBoard.tsx`) split the same way: `Board` keeps what is chosen and wires
      the parts in `components/board/` (`viewState.ts`, `drawing.ts`, `steps.ts`, `follows.ts`, `menu.ts`,
      `exports.ts` with `ExportMenu.tsx`, `snip.tsx`, `keys.ts`, `Tabs.tsx`, `Tools.tsx`, `ViewNote.tsx`,
      `Panels.tsx`, `layout.tsx`, `Side.tsx`), behaviour unchanged (`e2e/board`, `story`, `graph`, `layout`,
      `cases`, `workspace`, `follow`, `snips`, `accuracy`, `keys` the same)
- [x] A label travels with its caution (ADR-0083): each label a trace shows goes with the label data's own record
      of it (`label_notes.rs`, `TraceLabelView`); the lead's details show its basis tag and caution and the
      source's statement; Low labels said "labelled … (Low)" in Story lines; reports' "How it is known" and a
      "Caution" row; the labels table and the Excel "Labels" sheet list the ends too, with basis and caution; CSV
      and Excel leads gain `label_stated_by` and `label_caution` (`labelRecord`, `traceLabels` in `lib/model.ts`)
- [x] The freeze route (ADR-0084): an address holding an official token its issuer can freeze says so first on its
      page ("holds 21,836.00 USDT now, and it is not on Tether's freeze list … report it quickly"), and the
      Story of a forward trace of such a token says it for the address paid (read once per session); reports say
      the route and where the balance is read (`lib/freezeRoute.ts`, `components/FreezeRoute.tsx`)
- [x] Where the labels run out (ADR-0086): at an end no label names, "What you can do now" links to a free
      explorer's page for the address (Etherscan, Arbiscan, Optimistic Etherscan, Basescan, Tronscan; opened by the
      person, a lead and not proof, never read by the app) and to "Label an exchange from your own withdrawal",
      opened on the trace's chain (`lib/explorer.ts`, `lib/nextSteps.ts` `lookups`, `components/NextSteps.tsx`,
      `#/labels?withdrawal=<chain>`, `e2e/story.e2e.mjs`)
- [x] A calmer screen (ADR-0085): River names placed clear of each other and of the edge (`placeLabels`), bands
      ordered so they do not cross (`riverCrossings`: 903 to 0 on the large Bitcoin recording), no lights with motion
      stopped (River and Route); the Export menu in four headed groups (Reports, Data, Evidence, Picture) with "Save
      report (HTML)" for one trace (`exportTraceHtml`); Glossary and Labels short form first (4,267 and 3,025 words on
      screen to 2,455 and 399), a "Find a source" filter; at 1024 × 768 the case chip only off the case's pages and
      one-line saved and imported notes; the Route table stacks "How the amount is known" below 1100 px; nothing
      widens a 360 px page; the report graph's words placed where they cover nothing (`graphText`), the short report's
      start in full; one motion wording, Settings marked once, short card names, a sheet that dims in both themes
- [x] Hidden details and imported text (ADR-0090, an outside security review): a picture added to a case is kept
      without what its file hides (EXIF, XMP, IPTC, PNG text, comments, thumbnails, appended data; the orientation
      kept), unless the person ticks "Keep the original file" (unticked); the fingerprint is of the file as kept,
      the one as added in `hidden.added_sha256`; imported pictures cleaned unless kept by choice
      (`cases/pictures/clean.rs`, `lib/pictureClean.ts`, the same bytes on `tests/fixtures/pictures`); one check
      of text-direction and invisible characters (`ct_core::text`) for label packs, typed labels and every string
      of an imported case (`cases/imported_text.rs`), refused in words with the place named; imports read into
      typed records with each trace kept as received text (a 30.5 MiB file at 5.5 times its size); PRIVACY.md's
      update check, the explorers and OFAC's store in "Who sees your lookups"; the README checks a download first
- [x] The victim's answer and the report to hand over (ADR-0089): the Story's headline in the money paid where a
      trace starts from the person's own payment (`lib/storyMoney.ts`; "your" at Standard, never for a documented
      case, `lib/documented.ts`), one sentence under it, the rest in folds, the panel beside it to its actions;
      "Report to hand over (PDF)" runs Verify facts through `lib/tasks.ts` and saves the short report with the
      result, or at once unchecked (`lib/handoverReport.ts`, `components/board/handover.tsx`), first in the Export menu;
      "Look it up on Tron" under a not-found (`lib/otherChains.ts`, `components/OtherChains.tsx`); "Were you
      scammed? Start here" (`components/ScamStart.tsx`); River and 3D under "More views" (`moreViews`); captions
      never under 11 px, the one under the pointer shown when the graph is too small (`captionsShown`); the Route
      table's amount second; selects, placeholders and dark buttons at contrast; no PDF page left under a third
      full, the pack appendix to the packs a trace shows (`usedPacks`), every Excel sheet set up to print
      (`printsLandscape`, `pagesWide`, `printTitles`)
- [x] A trace from several starts in the app (ADR-0095): `lib/model.ts` knows a trace's starts and what they
      count twice (`Trace.starts`, `shareBase`, `countedTwice`; the `at_start` leads have an amount and no
      share, are no end, no "not followed" and offer no follow-up, "Counted at another start" in
      `lib/meaning.ts`); the Story says first how many payments and their sum, and what is counted once
      (`lib/starts.ts`), never "your"; a lead or point of several transfers is followed whole, "Trace further
      back (all 7 transfers)", the single ones in a fold, "1 of N" only above the engine's limit of starts
      (`nextTrace` in `components/DetailsPanel.tsx`); links carry the other starts in one `more` parameter
      (`lib/route.ts`), kept by saved traces, recents, "Trace again" and the folded form; the trace forms'
      "Add another payment" (`components/MorePayments.tsx`); address pages' tick boxes and "Trace these N
      payments together" (`lib/tickStarts.ts`, `components/TickBar.tsx`: one asset, all received or all paid
      out, else a plain refusal); the reports list the starts, their sum and what is counted once, the workbook
      a Starts sheet; a made-up trace of three payments with one paying into another for the demo, tests and
      `e2e/starts.e2e.mjs`

- [x] Fixes from outside reviews of the pages and reports (2026-12-21): the reports' main route is the largest
      single path in order, with the steps and paths left out counted and where they are (`routeSteps` in
      `lib/reportParts.ts`, ADR-0089 addendum); a report prints the freeze reading with its time and source
      (`lib/freezeRead.ts`, ADR-0084 addendum); "Details for page one" asked on the first press of the report
      to hand over and carried into the case (`lib/reportAbout.ts`); an Ethereum or Tron transaction page opens with
      "Follow this payment" (`lib/txStarts.ts`, ADR-0081 addendum); a link asks before it traces, 16 finished
      traces kept, a checked one dropped last (`lib/linkIntent.ts`, `recent.rs`); the Route table fits or says
      there is more to the right, the id field shows the whole id (ADR-0082 addendum); Snip's reason on the
      Story is in sight (ADR-0075 addendum); a proxy set since the start stops every request until the next
      start (`ct_providers::set_proxy_pending`); the privacy list names enterprise.blockstream.info and
      login.blockstream.com, asked only with a Blockstream key in the environment; messages name a file by
      its name, never its whole path (`short_path` in `ct-service/src/error.rs`)
- [ ] "Possibly an address at" on Ethereum and the rollups: measure first (ADR-0100)
- [ ] Bitcoin "swept into it" as a name for a busy address: needs a sample whose truth does not come from the
      exchanges' own lists (ADR-0100's measurement)
- [ ] Run the deposit check before the busy-wallet check: an engine change, needs busy deposit addresses stated
      by an independent source
- [x] From an outside read of 2026-12-21: a trace link or "Back" never shows an earlier trace's result under
      another header (`components/traceRun.ts`); the ends behind a possible payout chain counted apart in the
      answer (ADR-0099); each saved trace keeps its own address and account of what happened (`case.json`
      version 5, ADR-0068 addendum of 2026-12-22); a demo report says so on every page, and a check that
      confirmed no fact is "Not checked"; the short report's pages filled, a graph's page never cuts a table
      (ADR-0061 addendum); the panel speaks the Story's words (`lib/panelWords.ts`); desktop links open in
      the person's own browser (`app/src-tauri/src/links.rs`); a busy Tron end that pays into one exchange
      said as "possibly an address at" it (ADR-0100); an ordinary graph opens whole with its names, the Story has
      the board's width, the panel folds on narrow windows (`lib/graphFit.ts`, ADR-0082 and ADR-0089 addenda)
- [x] "Verify facts" is predictable: work counted in requests on every chain, a time band before the start,
      waits named, the answer's check on Bitcoin, one second try (ADR-0093 addendum of 2026-12-21)
- [ ] Still open from the same reviews: a shortened address can break across two lines in the Story and the
      lead panels (it is plain text there); the graph at 200% zoom shows part of itself; the PDF reports are
      not tagged for screen readers

## Working with more than one AI (ADR-0097)
- [x] Rules for Claude sessions and GitHub Copilot CLI on one repository: `AGENTS.md`, `.github/copilot-instructions.md`,
      the handover note template `docs/handoff/README.md`, the hook `.github/hooks/guard.*` with its tests
- [x] A rule on `main`, set by the owner (2026-12-20): changes only by pull request, six CI checks required (the
      advisories job is not one: an outside advisory would block every merge), no force-push, no deletion
- [ ] A first Copilot task that tries the hook and the handover end to end; Copilot's training opt-out (the owner's)

## Later
- Several starts (ADR-0095), not done: starts chosen by a typed date range on an address page; several Bitcoin
  starts traced backward; a sampled short-trace set of traces from several starts
- Watchlists and alerts when traced funds move
- Self-hosted node presets for privacy
- More chains (e.g. BNB Smart Chain via own node, Litecoin via Esplora)
- CoinJoin demixing, ML-based entity classification
- Mobile app (same Tauri codebase)
- Court-oriented reporting (methodology appendix, error rates)
