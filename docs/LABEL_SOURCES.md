# Label sources: the register

Every source of address labels looked at, with where it stands. It is a working list for review:
sources are added as they are found, and move between the sections as they are built or ruled out.
The rules are ADR-0008 and ADR-0044; what is imported, pack by pack, is in
[`data/labels/SOURCES.md`](../data/labels/SOURCES.md) (generated).

Counts are what was counted on the date given, on ChainTrail's chains (Bitcoin, Ethereum, Tron,
Arbitrum, OP Mainnet, Base), unless marked "est.". "Read" means the file was downloaded and parsed;
"seen" means it was opened but not parsed in full; "reported" means a search result or a third
party says so and it must be read before use.

Status words: **imported** (in `data/labels`), **next** (usable now, not built yet), **held** (usable,
waits for something named), **blocked** (the source could not be read from the build machine; the
reason is given), **needs permission** (not pursued, ADR-0044 point 5), **rejected** (with the reason).

## 1. Exchanges' own publications

| Source | Status | Addresses | Read from | Notes |
|---|---|---:|---|---|
| Binance proof of reserves | imported `ex-binance` | 350 | `www.binance.com/bapi/apex/v1/public/apex/market/por/address` | JSON, no login; 1,212 on all chains; gives a date per address and custodian names |
| OKX proof of reserves | imported `ex-okx` (wallets) | 11,218 | newest zip linked from `www.okx.com/proof-of-reserves/download` | monthly; 686,248 rows signed "I am an OKX address" |
| OKX customer deposit addresses | held: large-set download | about 488,000 | same file | rows under 10,000 USDT-TRC20 or USDC; ground truth for a deposit-address rule |
| Bybit proof of reserves | imported `ex-bybit` | 265 | `api2.bybit.com/common-static/por/bybit_por_YYYYMM.csv` | monthly; 420 on all chains |
| HTX (Huobi) | imported `ex-htx` | 27 | GitHub `huobiapi/Tool-Node.js-VerifyAddress`, `snapshot/huobi_por.csv` | MIT repository; rows signed by HTX |
| Kraken kBTC page | imported `ex-kraken` (2026-12-13) | 1 Bitcoin | `www.kraken.com/kbtc/whitepaper` | the one wallet Kraken names itself: "The BTC held at Kraken Financial can be found in the SPDI Custody Wallet". Its custody wallet for the bitcoin behind kBTC, not an exchange hot wallet; the kBTC token contracts on the page are not taken. Kraken's proof-of-reserves page still states no address. Looked at the same day for the same kind of statement, none found: Gemini (trust centre, GUSD page: only the token contract), Crypto.com (reserves page; its 2022 cold-wallet post is already in `gs-cryptocom-reserves`), Coinbase (cbBTC reserve page: browser check) |
| Block proof of reserves (Cash App, Square, Block's treasury) | imported `ex-block` (2026-12-14) | 117 Bitcoin | `block.xyz/proof-of-reserves`, the quarter's proof archive it links (three JSON proofs) | Block publishes signed transactions that can never be mined, not a list: the addresses are those of the outputs each transaction spends, decoded as Block's open verifier documents (`github.com/block/rust-por-verifier`, Apache-2.0). Checked once on the chain (mempool.space, 2026-12-14): every decoded address is the address of the output named, and the outputs sum to Block's stated totals (19,356.81309037, 289.99797356 and 9,067.22172564 BTC). Cold wallets only: 79 hold Cash App customers' bitcoin, 9 the reserve named SQUARE, 29 Block's own bitcoin (labelled as such); Block publishes no deposit or payout wallets. The site has no terms against automated reading (robots.txt allows all; the page asks readers to download the proof and verify it). Quarterly: run the importer after each new proof |
| River reserve addresses | held: the site's terms forbid copying (read 2026-12-14) | 21 Bitcoin (seen, not stored) | `river.com/reserves/assets` | River, a US Bitcoin exchange, lists its reserve addresses with balances (as of 2026-12-05, after moving to new cold wallets). Its terms of service forbid "any robot, spider, other automatic device, or manual process to monitor, copy, or scrape" its pages without written consent, though its robots.txt welcomes crawlers; treated like wbtc.network: not imported without River's consent or the owner's decision |
| SwissBorg | imported `ex-swissborg` | 55 | GitHub `SwissBorg/pub`, `swissborg-wallets.csv` | EVM rows labelled on Ethereum only |
| Bitstamp wallet transparency | imported `ex-bitstamp` | 11 | `www.bitstamp.net/api/v2/wallet_transparency/` | 19 on all chains |
| Bitfinex `wallets.txt` | imported `gs-bitfinex-reserves` (2022) | 156 | GitHub `bitfinexcom/pub` | unchanged since 2022-12-12 |
| BitMEX reserve files | held: large-set download | about 336,000 Bitcoin | `public.bitmex.com/data/porl` (seen through GraphSense's pack) | too large for a built-in pack |
| Deribit, Crypto.com, KuCoin, Checksig (2022 lists) | imported via GraphSense (2022) | see SOURCES.md | GraphSense TagPacks | no newer direct file found |
| Deribit "List of wallets" | blocked (host not allowed) | to count | `support.deribit.com/hc/en-us/articles/31211285163165-Proof-Of-Reserves`, older list on `insights.deribit.com` | reported 2026-12-13: Deribit retired its reserves page on 2026-09-01 after moving client assets to Coinbase custody; its last list would be imported with the date it ended |
| Bitwise BITB and ETHW custody addresses | reported, to read | about 90 Bitcoin by mid-2025 | Bitwise's site | first published 2024-01-24; since replaced by a third party's daily attestation, so the list may no longer be current |
| KuCoin, Bitget, CoinEx, MEXC, Gate reserve pages | blocked | reported: tens each | their sites | lists behind a login, a browser check or an undocumented request. Tried again on 2026-12-13 with the network open: Gate, MEXC, Coinbase (cbBTC file) and Deribit (insights page) answer with a browser check or a refusal; the Bitget, Kraken, Crypto.com and Bitwise (BITB) pages load and hold no address |
| HTX's verified claim in D.D.C. 1:25-cv-03943 | nothing new (read 2026-12-14) | 47 Tron, all built in already | CourtListener RECAP PDF | the claim and answer admit the government's tracing; the 47 addresses are the seized property of that case, already in `court-defendant-property.toml`, and no filing states a wallet of HTX's own |
| Coinbase, Kraken, Gemini, Robinhood, Upbit, Bithumb, Coinone, Bitvavo, Luno, bitFlyer, Coincheck, Binance.US, Bitso, WhiteBIT | none published | 0 | n/a | see section 3 for the first seven; no public seed found for the rest |

## 2. Official acts

| Source | Status | Addresses | Read from | Notes |
|---|---|---:|---|---|
| OFAC SDN list | imported `ofac-sdn` (2026-12-10) | 1,028 | `sanctionslistservice.ofac.treas.gov/.../SDN.XML` | 1,082 entries on all chains; the rest are chains the app does not read. Refreshed by `labels update-ofac`; each address then dated (`listed_from`) by `tools/import_ofac_dates.py` from OFAC's yearly "Changes to the SDN List" files (`treasury.gov/ofac/downloads/sdnnewYY.pdf`, 2018 on): all 1,017 address entries dated, 2018-11-28 to 2026 |
| Israel NBCTF seizure orders | blocked (browser check on the API) | est. 1,200 to 2,000 | `nbctf.mod.gov.il` | official; a second route is needed |
| UK Sanctions List (FCDO) | imported `uk-sanctions` (2026-12-11; `tools/import_uk_sanctions.py`) | 59 (49 Tron, 6 Ethereum, 4 Bitcoin; 6 designations) | `sanctionslist.fcdo.gov.uk/docs/UK-Sanctions-List.xml` | sole UK list since 2026-01-28; Open Government Licence v3.0. No address field: read from the free text of "Other Information", each by its checksum, an EVM address only where the text names Ethereum |
| EU consolidated financial sanctions | imported `eu-sanctions` (2026-12-10; `tools/import_eu_sanctions.py`) | 7 (3 Bitcoin, 1 Ethereum, 3 Tron; Garantex and Grinex) | `webgate.ec.europa.eu/fsd/fsf/public/files/xmlFullSanctionsList_1_1/content` (the public token) | 26 MB; © European Union, CC BY 4.0. Addresses stand in remarks; read as the UK list is. Five of the seven are on no other list we import |
| Japan MOF asset-freeze list | nothing new (read 2026-12-13) | 26, all on OFAC's list already | `www.mof.go.jp/.../shisantouketsu<date>.csv` | Lazarus Group and two persons; the same addresses the OFAC pack has, so not imported a second time |
| Canada SEMA list | nothing to import (read 2026-12-13) | 0 | `www.international.gc.ca/.../sema-lmes.xml` (a workbook despite its name) | no address and no mention of a wallet in it |
| FBI / IC3 public notices | built in (approved 2026-12-13, with a caution): `data/labels/fbi-notices.toml`; 28 notices on virtual assets (2022 to 2026) read on 2026-12-13, one prints addresses | 51 Ethereum | `www.ic3.gov/PSA/...` | stolen-funds addresses; role "named by the FBI as holding stolen funds" |
| US official forfeiture notices (forfeiture.gov) | imported `forfeiture-notices` (2026-12-13; `tools/import_forfeiture_notices.py`) | 17 (11 Tron, 5 Ethereum, 1 Bitcoin; 8 notices) | `www.forfeiture.gov/pdf/<AGENCY>/OfficialNotification.pdf`, eight agencies | the notices now running, replaced as they expire: the tool adds and never removes, so it is worth running weekly. Category `forfeiture` with a caution; no names or account numbers kept; EVM addresses only where a node shows them used on Ethereum. Many notices mask the address ("XXXX…w5Li"): those give nothing |
| OFAC consolidated (non-SDN), UN, Australia DFAT, Switzerland SECO | nothing to import | 0 | n/a | no addresses on the lists |
| South Korea MOFA sanctions | held | est. 8 to 20 | mofa.go.kr | URL and reuse terms not established |
| Tether and Circle freezes (ledger events) | built as a fact, not a label (ADR-0051) | read per address, live | `isBlackListed` / `isBlacklisted` calls and the listing event | ADR-0008: a freeze says nothing about the owner, so never a label. Shown on the address page and in the freeze-request block as a fact read from the token contract at a block, checked by a second node; Ethereum and the rollups also give one listing transaction, Tron the current state only |
| El Salvador reserve | next (small) | about 14 Bitcoin (reported) | the Bitcoin Office's page | entity's own publication |

## 3. Court records

| Source | Status | Addresses | Read from | Notes |
|---|---|---:|---|---|
| US forfeiture complaints naming an exchange in clear | built in (approved 2026-12-13, with a caution): `data/labels/court-exchange-wallets.toml` (93 addresses, each transaction re-read on the ledger); the reader that finds new ones is next (ADR-0044 point 4) | Coinbase 26, Kraken 37, Gemini 14, Strike 3, Nexo 2, Crypto.com 2, Robinhood 1, Binance 5 (deposit addresses); Gate 1 not taken (its chain is not settled) | `storage.courtlistener.com/recap/...`, `www.justice.gov/.../media/<id>/dl` | deposit addresses stated; sending wallets derived from the named withdrawal |
| CourtListener search feed | next | est. 500 to 1,500 a year | `www.courtlistener.com/feed/search/?q=...&type=r` | keyless feed works; the search page and API do not |
| DOJ press-release API | next | 303 in 43 documents read, 171 of them one 2020 complaint | `www.justice.gov/api/v1/press_releases.json` | about one useful document a week |
| Lazarus "280 accounts" complaint, D.D.C. 20-cv-2396 | built in (approved 2026-12-13, with a caution): `data/labels/court-defendant-property.toml` | 171 | `www.justice.gov/opa/press-release/file/1310421/dl` | defendant property |
| Prince Group complaint, E.D.N.Y. 1:25-cv-05745 | built in (approved 2026-12-13, with a caution): same file (the 25 of Attachment A; 8 more appear in the text with other roles) | 25 Bitcoin | `www.justice.gov/usao-edny/media/1416266/dl` | defendant property |
| Seizure warrant D.D.C. 25-sz-34 (Tether and Binance, 2025) | built in (approved 2026-12-13, with a caution): 14 Tron addresses in `court-defendant-property.toml`, 2 Binance deposit addresses on Tron in `court-exchange-wallets.toml` | 16 Tron | `www.justice.gov/usao-dc/media/1459826/dl` | property to be seized; the Binance accounts are given with their address; account numbers not stored. Four more documents of the same release hold no further addresses in text |
| D.D.C. 1:25-cv-03943 (13.98 million USDT), verified claim | built in (approved 2026-12-13, with a caution): `court-defendant-property.toml` | 47 Tron | `storage.courtlistener.com/recap/gov.uscourts.dcd.286839/...7.0.pdf` | defendant property as the claim lists it; the complaint was not opened |
| S.D.N.Y. 26 Civ. 8010 (USDT in ten addresses, Iranian oil sales), complaint | built in (approved 2026-12-13, with a caution): `court-defendant-property.toml` | 10 Tron | `www.justice.gov/usao-sdny/media/1461216/dl` | defendant property from the caption; found by paging the Justice Department release feed back to February 2026 (12,500 releases, 13 documents not seen before read; the others hold no addresses in text) |
| Forfeiture cases that name the wallet in the caption (CourtListener search feed, `caseName:(USDT AND address)` and similar) | built in (approved 2026-12-13, with a caution): 3 in `court-defendant-property.toml` (the allegation from the Justice Department release of each); 1 OKX and 1 Binance deposit address in `court-exchange-wallets.toml`; 28 in `court-case-captions.toml` under the category "named in a forfeiture case", which states no crime (the owner's decision of 2026-12-13) | 34 of 113 cases seen carry a full address | `www.courtlistener.com/feed/search/?q=caseName:(...)&type=r` | a caption gives the address, not the alleged crime; 20 entries a query, so the reader should ask per court and per month |
| D. Mass. 1:25-cv-10413, Binance deposit address | built in (approved 2026-12-13, with a caution): `court-exchange-wallets.toml` | 1 Bitcoin | `www.justice.gov/usao-ma/media/1390101/dl` | the complaint says Binance's records attribute the transfers into the address to one account; transaction re-read on the ledger |
| Second sweep of forfeiture filings for US-facing exchanges (2026-12-13: CourtListener search feed and the per-docket feed `courtlistener.com/docket/<id>/feed/`, which gives the filing's PDF without a token; 95 filings opened, 126 findings in 24) | built in 2026-12-13, with the pack's caution, not yet read by the owner: `court-exchange-wallets.toml` | 16 new: Coinbase 5 on Ethereum (the address that submits its batched payouts, and four sending wallets of 2022; its paying contract `0xa9d1…3e43` raised from low to medium on 14 transactions of three complaints, 13 paying the printed address the printed amount), deposit addresses stated in filings: Kraken 1 Tron, Binance 7, MEXC 1, HTX 1, OKX 1 | `storage.courtlistener.com/recap/…` (each group names its document) | 37 Crypto.com and 14 Kraken withdrawal hashes of five more filings have the senders already labelled (same three wallets). Not taken: 6 Coinbase Bitcoin hashes from a private claimant's exhibit (not a government statement); 13 Robinhood Bitcoin hashes (the affidavit may describe a second hop); the 20 withdrawals printed without a hash were then matched by amount and date: Kraken's Tron payout wallet of late 2024 added (four payments, exact total); the Bitcoin ones (Coinbase 5, Kraken 2, Strike 1 found at the printed amount and time) are each paid from an address used once, which gives no label worth keeping; three Kraken rows of W.D. Mich. are the FBI's tracing over more than one hop; a police seizure account at Coinbase; nothing found for Gemini, Cash App, Binance.US, PayPal, Uphold, Bitstamp, Swan, River |
| SEC complaints (fake platforms) | held | 15 in 6 read | sec.gov | archive needs a contact in the User-Agent, which we do not send |
| Scanned or shortened addresses | rejected | 0 | n/a | never guessed; OCR only with a person's check |
| Bankruptcy adversary filings | low value | 43 in 3 read | CourtListener | owners unknown |

| Orders of US district courts in private civil cases (govinfo.gov, collection USCOURTS, full-text search through `api.govinfo.gov/search` with the public demo key, about 30 searches an hour; 53 opinions read on 2026-12-14, 7 list addresses under an exchange's name) | built in 2026-12-14 where the ledger agrees, with a caution, not yet read by the owner: `court-order-deposits.toml`; the rest a candidate: `data/label-candidates/court-order-deposits-unconfirmed.toml` | 18 built in (Binance 10 Ethereum and 4 Bitcoin, OKX 4 Ethereum); 39 candidates (MEXC 8, Cash App 7, WazirX 4, Binance 3, OKX 3, HTX 5, WhiteBIT 2, FTX 2, KuCoin, Crypto.com, Kuna, Yolo, B2C2 1 each) | `www.govinfo.gov/content/pkg/USCOURTS-<court>-<case>/pdf/<granule>.pdf` | asset-freeze and early-subpoena orders against unknown defendants print tables of exchange and deposit address from the plaintiff's tracing. Four more addresses in the tables are wallets the exchange already publishes. Nothing for Coinbase, Kraken or Gemini beyond two wallets in prose (one misprinted). More such orders exist than the first seven searches reached: a vein to keep working |
| Parties' filings in the same kind of case (complaints, tracing affidavits, motions to freeze; CourtListener's search feed `courtlistener.com/feed/search/?type=r&q=…`, then the docket's feed for the storage path and the filing's PDF from `storage.courtlistener.com/recap/…`; the filing pages themselves refuse our client; 39 filings of 30 dockets read on 2026-12-14) | built in 2026-12-14 where the ledger agrees, in the same pack | 29 (Tron: Binance 11, OKX 10, KuCoin 2; Ethereum: Binance 3, OKX 3) of 128 addresses that stand beside an exchange's name | each group names its document | the document only names the exchange to test against; kept where every transfer read goes to wallets that exchange publishes. 51 failed the test, 40 name an exchange that publishes no wallets (Coinbase, Kraken, Gemini, Crypto.com on Ethereum, MEXC, Gate, Remitano), 8 were labelled already. Unconfirmed ones from filings are not kept, not even as candidates: a filing alone is one party's claim |
| Second batch of the same route (twelve more searches, 60 more filings, 2026-12-14) | built in, same pack and rule | 319 more: Binance 244 (221 Bitcoin), KuCoin 39, Crypto.com 16, Bybit 14, OKX 8 | 283 from the tracing tables the plaintiff class filed in S.D. Fla. 9:16-cv-80060 (documents 191-1, 198-1, 213-1, 213-2, 217-3: "Owner Name" and "Address To"), the rest from E.D. Tex. 1:24-cv-00337 and 1:26-cv-00092, W.D. Tex. 5:26-cv-03723 (a court order) and an exhibit in Bankr. D. Del. 22-11068 | 1,205 addresses stood beside an exchange's name: 648 failed the ledger test, 169 name an exchange that publishes no wallets (Kraken 85, Coinbase 67, Cash App 37, Gemini 12 among them: the route gives nothing for those until one of their wallets is known), 69 were labelled already. The searches are far from exhausted |

## 4. Open datasets

| Source | Licence | Status | Addresses | Notes |
|---|---|---|---:|---|
| GraphSense TagPacks | MIT, pack by pack | imported (see SOURCES.md) | most of today's labels | each pack reviewed |
| THORChain and Maya Protocol node state | facts stated by the network | imported `thorchain` and `mayachain` (2026-12-13; `tools/import_thorchain.py`) | 38 (9 Bitcoin, 10 Ethereum, 9 Tron, 10 Base) and 11 (3 Bitcoin, 4 Ethereum, 4 Arbitrum) | vault addresses and routers from `/thorchain/inbound_addresses` and `/thorchain/vaults/asgard`; vaults change every few days, so each run keeps the earlier ones with the date last listed. Run it often: a vault that came and went between two runs is missed |
| Relay (`api.relay.link/chains`), Meson (`relayer.meson.fi/api/v1/list`) and rhino.fi (`api.rhino.fi/bridge/configs`) | facts stated by the service | imported `relay`, `meson`, `rhino` (2026-12-13; `tools/import_bridge_apis.py`) | 81, 6 and 5 | Relay: solver addresses, depositories and routers on all six chains, on Bitcoin and Tron plain addresses; Meson: the address swaps are paid into; rhino.fi: its bridge contract a chain, Tron included. Added 2026-12-13: deBridge's documented order contracts (`docs.debridge.com/dln-details/overview/deployed-contracts`, pack `debridge`, 25: five contracts on each of Ethereum, Tron, Arbitrum, OP Mainnet and Base; L2BEAT's pack had two of them, on Ethereum only). Looked at and not taken: Tron's witness list (`/wallet/listwitnesses`: the web address a witness states is its own claim, anyone can state an exchange's) and Lido's operator list (`keys-api.lido.fi/v1/operators`: reward addresses of node operators, of no use to a trace). Read and not taken: LI.FI (`li.quest/v1/chains`, its contract is already labelled from the clear-signing registry), Across and Symbiosis (their chain lists state no address), Squid (needs an integrator id), Stargate, Orbiter, Allbridge and Owlto (refused or unreachable on 2026-12-13). History kept like the exchange packs. The same tool is the place for the next services that state their addresses through an interface of their own |
| JustLend contract directory (`docs.justlend.org/developers/contracts.json`) | facts stated by the protocol | imported `justlend` (directory of 2026-06-26; `tools/import_justlend.py`) | 30 Tron | its lending markets, staked TRX, energy rental and governance contracts; implementations, rate models, the oracle and the lent tokens left out. Tron had one protocol pack before (SunSwap) |
| tayvano/lazarus-bluenoroff-research | CC0-1.0 | built in (approved 2026-12-13, with a caution): `data/labels/tayvano-thefts.toml` (`tools/import_thefts.py`) | 353 taken (319 Ethereum, 19 Bitcoin, 15 Tron, 81 thefts) of about 14,800 listed | only addresses marked as the theft itself; victims, exchange deposits, mixer withdrawals and paths left out; groups named by date, never by victim. Its "FBI List" lines (242 lines, 81 distinct addresses, one theft of 2022) are in the same pack as a role of their own: 77 that have sent a transaction on Ethereum, worded as second-hand. Second candidate pack `tayvano-service-deposits.toml`: 96 addresses a line of the notes calls a named service's deposit address (eXch 52, Huobi 16, Binance 6 and others); the other deposit mentions sit in prose or tables without a service on the address's own line |
| SunWeb3Sec/DeFiHackLabs | Apache-2.0 | built in (approved 2026-12-13, with a caution): `data/labels/defihacklabs-attackers.toml` (`tools/import_incidents.py`) | 113 on our chains (94 Ethereum, 14 Arbitrum, 3 OP, 12 Base, some on two) of 598 named on all EVM chains | kept only where the ledger shows the address sent the attack transaction named; whether the sender was a thief needs a person (front-runners, returned funds) |
| LedgerHQ/clear-signing-erc7730-registry | CC0-1.0 | imported `ledger-clear-signing` | 592 contracts of 46 projects (401 Ethereum, 191 on the rollups) | contracts with the name and owner the entry states; category set per project in `tools/import_registry.py`; 447 not taken (no owner stated, tokens, NFT projects, projects not yet placed) |
| bitcoin-data/mining-pools | MIT | built in (`mining-pools`, `tools/import_pools.py`) | 37 new of 201 payout addresses, 29 pools | 164 are already labelled by the GraphSense packs and stay with them; a third party's statement, medium. mempool/mining-pools (220) is a fork of the same list |
| Lido node-operator registry | ledger | low priority | 121 Ethereum | reward wallets of staking companies, set by DAO vote; no category of ours fits them and no trace ends there |
| Tron witness list | ledger | next, low confidence | 449 Tron | names are self-declared |
| MetaMask/contract-metadata, ethereum-lists/tokens | ISC, MIT | next (names only) | 638 and 2,104 tokens | token names, no owners |
| Trust Wallet assets | MIT | next (names only) | 346 Tron tokens, 12 validators | |
| L2BEAT project files | MIT | built in (`l2beat-escrows`, `tools/import_l2beat.py`) | 96 contracts: 71 escrows of 42 rollups and app chains (Hyperliquid, Lighter, Paradex, dYdX v3, Loopring, Gnosis Chain, Metis, Taiko and others) and 25 funds-holding contracts of Across, Stargate, deBridge, Celer cBridge, Relay and Circle CCTP | only escrows written out with their address, on our chains, holding code; a third party's statement, medium. the bridges' contracts are chosen by name in the tool (their own repositories are not openly licensed, L2BEAT's files are). Next from the same files: escrows stated through templates, the bridges' contracts on the rollups where the files list them, privacy projects after a person has placed them |
| OSS Directory (opensource-observer/oss-directory) | Apache-2.0 | held: needs a decision | 21,124 contracts of 1,534 projects (14,543 tagged OP Mainnet, 7,124 Arbitrum, 2,212 Ethereum, 1,938 Base; counted 2026-12-13) | projects name their own contracts, mostly for grant rounds. A label needs a category and the directory states none; placing 1,534 projects by hand is not feasible. Usable once labels can say "a contract of project X" without a kind, or for the projects a person places |
| WBTC custody: deposit addresses on the ledger | ledger | built in (`wbtc-custody`, `tools/import_wbtc.py`) | 40 Bitcoin, 1 Ethereum | the address the custodian set for each merchant on the WBTC Factory contract, read by contract calls |
| WBTC custody: the full list on wbtc.network | terms forbid automated access and reuse (read 2026-12-13) | not used | 2,118 Bitcoin | would need written permission; the ledger route above replaces it in part |
| Chainflip | Apache-2.0 | built in (`chainflip`): vaults and gateway | 4 contracts (Ethereum, Arbitrum, Tron) | deposit channels by RPC are next: a channel address is a per-swap deposit address |
| JustLend, SUN (their own MIT/Apache repositories) | MIT, Apache-2.0 | next | about 190 Tron | protocol contracts |
| Axelar, Chainlink CCIP | MIT | built in (`axelar-bridge`, `chainlink-ccip`) | 12 and 4 contracts | gateway, deposit service, token service; routers |
| Mayan | MIT | built in (`mayan`) | 4 (one forwarder on four chains) | the contract a Mayan swap to another chain starts at |
| Rango | Apache-2.0 | next | tens per chain | router contracts |
| Romiti et al., A Deep Dive into Bitcoin Mining Pools (Zenodo 3256313) | CC BY 4.0 | built in (`romiti-mining-pools-2019`, `tools/import_romiti.py`), credited | 37,426, 100 pools | to mid-2019; most attributions from blocktrail.com. The GitHub copy (and its 2020+ update) has no licence: never import from there |
| Coinbase of every Bitcoin block + bitcoin-data/mining-pools tags | ledger + MIT | `tools/import_coinbase_pools.py` (reads mempool.space's block list, checks a sample on blockstream.info) | see SOURCES.md | an address counts when blocks with one pool's tag pay it alone, or with one other address in 3+ blocks |
| ransomwhe.re | CC BY 4.0 (Zenodo 6512123, Jack Cable) | imported via GraphSense, credited, low confidence with a caution (crowdsourced) | 7,457 | a direct refresh is possible under CC BY with the credit kept |
| 0xB10C and ultrasoundmoney OFAC lists | MIT | not needed | n/a | derived from OFAC, which we read directly |

## 5. Needs permission (not pursued)

| Source | Why |
|---|---|
| Tronscan address tags | its terms (2022) require written consent for third-party apps and forbid duplication |
| Dune Spellbook exchange tables | Business Source License; becomes GPL-3.0 on 2027-03 |
| DefiLlama adapters | no licence; used only as an index of where an exchange publishes |
| Open Labels Initiative | terms not established for redistribution |

## 6. Rejected

| Source | Reason |
|---|---|
| Etherscan-derived label sets (eth-labels and similar) | scraped against Etherscan's terms |
| WalletExplorer bulk data and sets derived from it | scraped; no licence |
| OpenSanctions | CC BY-NC |
| ScamSniffer database | GPL-3.0, frozen since 2024 |
| Across, Stargate, deBridge deployment files | Business Source License |
| Arkham, Nansen, Chainalysis, TRM, Elliptic, OKLink, MistTrack, Bitquery, Chainabuse, CoinMarketCap, CoinGlass | proprietary or paid; terms forbid reuse |
| CryptoScamDB, lazarus.day, individual analysts' lists | no licence |
| Rekt, SlowMist Hacked, De.Fi | addresses in prose on proprietary sites: scraping |

## 7. Hosts the build machine could not reach

The owner opened the build machine's network on 2026-12-13, so the hosts below are reachable now, except
those behind a browser check. The table stays as the list of what to read next; a source read moves to its
section above (THORChain, the UK and EU lists and forfeiture.gov have).

| Host | For |
|---|---|
| `nbctf.mod.gov.il` (browser check, not a network rule) | Israel's seizure orders |
| `www.coinbase.com` (browser check) | cbBTC reserve addresses |
| `api.govinfo.gov` | court orders (forfeiture.gov's notices are read) |
| `web.archive.org` | earlier versions of the exchanges' files, for listing dates before today |
| `upbit.com`, `whitebit.com` (both answer with a browser check or a refusal), `assets.staticimg.com` | exchange notices and reserve files |
| `www.fbi.gov` | FBI press releases that print addresses (the ic3.gov notices are read) |
| `support.deribit.com`, `insights.deribit.com` | Deribit's wallet list (retired 2026-09-01) |
| `bitwiseinvestments.com` | the BITB and ETHW address lists |
| `u24.gov.ua`, `keys-api.lido.fi` | donation addresses published by a state; Lido operators |
