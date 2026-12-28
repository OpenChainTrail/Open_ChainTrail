# ChainTrail legal-risk review (2026-12-13)

Keep this file current: tick an item's status when a fix lands, and re-run the review before each release.

Research on `main` at 1ce0ec1. This is a risk review, not legal advice. Points marked **(lawyer)** are where a Canadian lawyer's opinion is worth getting before a wide release.

## Already in good shape

- **No API keys in the code or git history.** I checked every tracked file and every commit for the four keys and for key-shaped strings. Only test placeholders turned up (`alch_TESTKEY…`).
- **The app ships no keys.** Each user pastes their own free Alchemy, Infura, TronGrid, Tronscan or FastNEAR key (ADR-0042). Under Alchemy's, Infura's and TronGrid's terms, that makes the user the customer. This is the clean way to do it.
- **Code licences are compatible.** Apache-2.0 project. Every dependency is permissive. The LGPL items are the operating system's GTK/WebKit libraries, linked dynamically, plus r-efi, which is offered under MIT or Apache as well. The report fonts are SIL OFL. `THIRD_PARTY_NOTICES.md` is generated and checked in CI.
- **Exchange and protocol names are used only to identify addresses.** The app ships no logos, and wording like "Own list" avoids implying endorsement. That is nominative use: low risk.
- **Most labels already state their source.** Sanctions, court and forfeiture packs carry reference numbers, dates and cautions (ADR-0044).
- **The name.** A quick search found no "ChainTrail" trademark or company in crypto (the closest are ChainTrace and Hoptrail). A free search on Canada's trademark database (CIPO) and the US one (USPTO) before a big launch would confirm it.

## Findings, highest risk first

### 1. Tronscan's terms forbid third-party apps without written consent (conflict)
- Tronscan's Terms of Service (PDF, last updated 4 Jan 2022), §6: you must not "Develop any third-party applications that interact with our Services without our prior written consent." Source: https://static.tronscan.org/pdf/TRONSCAN_Terms_of_Service.pdf
- The same terms exclude residents of the US, mainland China, Hong Kong, Taiwan and Singapore (§1(d)).
- The app uses Tronscan as an optional key, in "Verify facts", and in the CI accuracy gate with the developer's own key.
- `docs/DATA_SOURCES.md` (around line 317) and ADR-0020 cite the wrong document: the TRON Foundation's 2018 developer terms, not Tronscan's.
- **Status (2026-12-13):** the owner chose to keep Tronscan as it is for now (no free independent replacement: PublicNode's Tron node keeps only about 14 days of blocks). DATA_SOURCES.md and ADR-0020 now record the right terms. Open risk.
- **Fix, if taken up later:** email Tronscan to ask for written consent, and keep the reply. Until consent arrives, either make Tronscan opt-in (off by default, with its terms linked and the excluded countries named) or replace it as Tron's second source. Correct the docs either way.

### 2. Crime labels shown as fact without a caution (defamation / false light) (lawyer)
- **Status (2026-12-28): changed by the owner's decision (ADR-0169).** A label no longer names who accuses; its caution still says that it is unproven and does not say who holds the address. The source stays in the pack. Naming the accuser was part of the fix below, so a lawyer should see this change.
- **Status (2026-12-13): fixed.** Every crime label now has a basis and a caution (a test enforces it); the endpoint wording names the source; source and date show beside crime tags; the weakest sets are low confidence and marked not verified.
- None of the 41 `gs-*` packs (imported from GraphSense) has a `basis` or a `caution`. That includes:
  - `gs-ransomwhere`: 7,457 crowdsourced addresses
  - `gs-ransomware-2019`: 7,176 addresses
  - `gs-ponzi-schemes`: from a research paper
  - `gs-plustoken`: from one blog post
  - `gs-africrypt`: from a news article, marked high confidence
  - `gs-alqaeda-forfeiture`: from a 2020 DOJ complaint (an allegation), shown as high-confidence "Terrorist financing"
- `app/ui/src/lib/meaning.ts` (lines 155–162) tells users that funds reached "an address linked to criminal activity" for every scam, ransomware, hack or darknet label. That holds even when the only source is one researcher or a crowdsourced report.
- The same file says "an address on a sanctions list" for every `terrorist_financing` label. That is false for the court-filing packs (`court-defendant-property`, `gs-alqaeda-forfeiture`).
- Where a caution does exist, it shows only as a hover tooltip.
- **Fix:**
  - Add `basis` and `caution` to every gs-* crime pack in `tools/import_graphsense.py`, and extend the caution test to every crime category, not just the seven reviewed packs.
  - Rewrite the endpoint text to name the source: "an address that [source] attributes to ransomware". Say "on a sanctions list" only for real sanctions packs.
  - Show the source and date next to the category tag, for example "Ransomware (per Ransomwhere, 2022)".
  - Lower `gs-alqaeda-forfeiture` and `gs-africrypt` to low or medium confidence.
  - Move `gs-ransomwhere`, `gs-plustoken` and `gs-ponzi-schemes` to candidates until someone reviews them, or keep them at low confidence with "Crowdsourced report; not verified".

### 3. Wrong licence on some label data, and no data attribution in the app
- **Changed 2026-12-28 (ADR-0170, the owner's decision):** the credits are in the notices installed with the app and in `data/labels/SOURCES.md` only; the Labels page and the labels themselves no longer name a source and point to the notices. The same holds for the inline sources and dates of item 1 and the weekly file's packs in item 4: the confidence and the caution stay beside every crime tag.
- **Status (2026-12-13): fixed.** CC BY credits are in the packs, the notices (generated from the packs) and the Labels page; the Romiti mining-pool sets are no longer imported from GitHub. Update 2026-12-13 (owner's ask): the 2019 set is back as `romiti-mining-pools-2019`, read from the authors' own Zenodo release (record 3256313, CC BY 4.0) with the credit and a note of changes; the 2020+ update exists only in the unlicensed GitHub repository and stays out. Current pool addresses come from `tools/import_coinbase_pools.py`, which reads every block's coinbase and matches the MIT tags of bitcoin-data/mining-pools; built in 2026-12-15 as `mining-pools-chain` (1,533 addresses; only ledger facts and the MIT tags, nothing copied from an unlicensed set).
- Every gs-* pack says "MIT (GraphSense)", but two of the upstream datasets are CC BY 4.0:
  - Ransomwhere (Zenodo 6512123)
  - Paquet-Clouston et al., ransomware payments 2019 (Zenodo 1238041)
- CC BY 4.0 data can ship in an Apache project, but it needs a credit line, a licence link and a note of changes.
- `gs-mining-pools` comes from a repository with no licence at all. The newer, MIT-licensed `mining-pools.toml` covers the same need, so drop it.
- `gs-ponzi-schemes`: the data licence is unclear.
- `THIRD_PARTY_NOTICES.md` has no label-data section. The UK list's Open Government Licence wants an attribution sentence, the EU list (CC BY 4.0) wants a credit, and the MIT notices of L2BEAT, bitcoin-data and GraphSense should be reproduced.
- **Fix:**
  - Correct the licence fields.
  - Add a "Label data" section to the notices, generated from each pack's `licence` field, plus a credits line in the app's About or Labels page.
  - Correct `docs/LABEL_SOURCES.md` line 97, which says Ransomwhere's licence is "unclear".

### 4. No way to dispute a wrong label, and labels go stale
- **Status (2026-12-13): fixed.** Wrong-label issue form, `docs/LABEL_CORRECTIONS.md`, a report link under each label, `tools/forfeiture_outcomes.toml`; GraphSense's OFAC copies dropped; old exchange lists read as of their date.
- **Added 2026-12-24 (ADR-0130):** installed copies fetch new labels once a week, so a correction reaches people within days, not with the next version; a copy with the weekly look switched off still waits for one. A fetched pack shows its name, source and licence on the Labels page as a built-in one does.
- There is no issue template, contact or correction policy. Labels ship with the app (the packs compiled in, the address sets in a data file installed with it, ADR-0092), so a fix reaches users only with the next release.
- `forfeiture-notices.toml` never removes an entry, even after an owner wins the property back.
- The GraphSense copies of official lists (`gs-lazarus-ofac`, `gs-blender-io`, `gs-sinbad-io`, `gs-hydra-market`) won't follow a delisting. The direct OFAC pack does: Tornado Cash is correctly gone.
- The 2022 exchange reserve snapshots have no end date.
- **Fix:**
  - Add a "Wrong label" issue template and a short `docs/LABEL_CORRECTIONS.md`: how to report, review within a set number of days, hide the label while a credible challenge is checked, and log removals.
  - Add a "Report this label" link on the address page.
  - Drop the gs-* copies of official lists in favour of the direct packs.
  - Mark the 2022 snapshots "listed in 2022".
  - Let the forfeiture importer mark a notice as withdrawn or decided.

### 5. No disclaimer, no privacy note (lawyer for the wording)
- **Status (2026-12-13): fixed.** Disclaimer in the README and on the start page, `PRIVACY.md`; the name-bearing link and "one user" wording removed.
- Neither the README nor the app has a no-warranty notice, a "not legal or financial advice, labels are attributions not findings" notice, or a statement of what is sent where. Apache-2.0's own warranty disclaimer covers the code, but users of the app never see it.
- A trace sends the addresses being investigated to Alchemy, Infura, TronGrid, Tronscan, the Esplora servers and Sourcify. Users should know that, because investigators may care.
- Personal data:
  - Sanctions packs name 77 people (OFAC) and 1 (UK). That is official public data, but the UK licence excludes personal data from its grant.
  - One court note has a DOJ link whose address contains part of a charged person's name.
  - `court-exchange-wallets` says some addresses "belong to one user", tied to a docket number that may name the person.
- **Fix:**
  - Add a short "Disclaimer and data" section to the README and a first-run or About notice in the app: provided as is, no warranty, labels are third-party attributions, verify before acting, names used only to identify.
  - Add `PRIVACY.md`: nothing is collected by the project; which providers receive which addresses; keys stay on the device; sanctions names are kept only for screening.
  - Remove the name-bearing link, and soften "belongs to one user".

### 6. Alchemy's terms: two broad clauses (unclear)
- **Status (2026-12-13): done.** Provider terms recorded in `DATA_SOURCES.md`; results are stated as facts checked against the chain, never as a provider comparison.
- Alchemy terms v3.0 (legal.alchemy.com, 27 Jun 2025), §2.2(ix): no use "for benchmarking or competitive analysis with respect to competitive or related products". The gate checks Alchemy against Infura. That reads as fact-checking, not benchmarking, but the docs (for example ADR-0029) describe where Alchemy was wrong.
- **Fix:** frame results as facts checked against the chain. Publish no provider-vs-provider scorecard. Optionally, an email to Alchemy can settle it.
- The README should say that users accept each provider's terms when they use their own key.

### 7. Heavy keyless Bitcoin use in the gate (yes, with conditions)
- **Status (2026-12-13): ready, needs the key.** The gate uses Blockstream's keyed endpoint when the repository secrets `CT_BLOCKSTREAM_CLIENT_ID` and `CT_BLOCKSTREAM_CLIENT_SECRET` are set (free key from Blockstream's Explorer API page); without them it stays keyless as before.
- Blockstream calls keyless blockstream.info "rate-limited for prototyping and light use". mempool.space may ban clients that repeatedly go over its limits. The ~6-hour gate and the corpus builds are more than light use.
- **Fix:** keep the current pacing (parts one after another), and consider a free Blockstream key for the gate's own runs.

### 8. Other sources
- **Fine:** Infura (credentials "for your use only"; you supply your own), TronGrid (no reselling of keys; you don't), PublicNode (explicitly allows automated use and reuse of data), GitHub Actions (testing use is allowed; runs stay under 6 hours).
- **Low risk, unclear:** Sourcify (no terms found; add a credit), the exchanges' reserve pages (bot protection hid their terms; the files are published for public checking and fetched once per run), and the THORChain, Maya, Relay, Meson, rhino.fi and JustLend endpoints (not read; one or two requests each).
- **Added 2026-12-24 (ADR-0125): FastNEAR's index of NEAR's public ledger.** Asked only when a trace pays into NEAR Intents, without a key or with the user's own free one, which makes the user the customer, as with Alchemy. No terms page was found. Its documentation asks for a key with every request but answers a few without: the app stops at the first refusal. Low risk. The service's own lookup is left out because its terms exclude this use (business only, answers not kept for more than a day, an indemnity).

- **Accepted risk, 2026-12-18 (ADR-0063, the owner's decision): sets from sites whose terms restrict reuse are built in.** Etherscan's public name tags (crawls of 2021 and September 2022 carried by GraphSense's MIT TagPacks, `gs-etherscan-*`, `gs-defi-fraud-thesis`), River's reserve addresses (`river-reserves`) and Twenty One Capital's disclosed addresses (`twentyone-treasury`) were held back because the sites' terms restrict copying or republication. Addresses and names are facts, each label names its source, and nothing is fetched from these sites by the app; a site could still object under its terms, and the remedy would be to remove the pack. The same decision built in weaker sets (single scam reports, forum notes, sextortion lists, Samourai CoinJoin participants, court-order deposits on a plaintiff's tracing): each is Low or Medium with a caution that says what the label does not establish, and the Samourai set labels users of a privacy wallet as that and nothing more. A lawyer's reading of the wording of these cautions before public launch stays advisable.
- **Added 2026-12-19 (ADR-0063 addendum, the owner's decision): WalletExplorer.com's HitBTC wallets are built in with all their addresses** (`walletexplorer-wallets`, 194,824). Read from the site's own CSV export in two requests; the site states no terms and no licence (no terms page, no robots file; its API page says there are no rate limits for now). Addresses and the site's wallet name are facts, the pack names the site as the source, Medium with a caution that the site's co-spend rule, not the exchange, put the address in the wallet. A site or HitBTC could still object; the remedy would be to remove the pack. One line to the lawyer with the other label questions. **Widened the same day (ADR-0063 addendum 2, the owner's decision): every wallet the site names**, 38,298,120 addresses of 275 services, among them darknet markets, mixers and CryptoLocker, read in 383 requests 15 s apart. The same terms, wording and remedy apply; the crime kinds carry the same caution and stay Medium, a third party's inference, never a finding.
- **Added 2026-12-18 (ADR-0062): OKX's customer deposit addresses are built in** (`okx-deposits`, 544,641 addresses). Same file and same basis as `ex-okx` (the exchange's own reserve file, read from its public download). What is new is the kind of address: one OKX gives a customer to pay into. The label names OKX only, on OKX's own signed statement, and says nothing of the customer; an address is not a name. Low risk, worth one line to the lawyer with the other label questions.
- **Added 2026-12-22 (ADR-0101, under the owner's decision of 2026-12-18): Tronscan's public name tags are built in** (`tronscan-tags`). Read once by hand with a pause, from its lists of the largest holders and its address search, through its public interface with a free key; only the address and the tag's words are kept, attributed to Tronscan, each with a link to its page there. Tronscan's terms (2022) restrict reuse of its content, the same accepted risk as item 1 above. The app itself never reads a tag. The same day a 2026 copy of Etherscan's tags of exchange and service wallets is built in (`etherscan-tags`, from the MIT repository dawsbot/eth-labels, no request to Etherscan): the accepted risk of 2026-12-18 for Etherscan's tags, in a newer copy.
- **Added 2026-12-22 (ADR-0063 addendum, the owner's decision): the named services of Codatta's public sample are built in** (`codatta-sample`, 2,475 addresses, Low). One file read once from Hugging Face. The data set's page tags it OpenRAIL, a licence family that restricts some uses and asks that the restrictions be passed on; Apache-2.0 passes none on, so the pack's licence line says OpenRAIL and the notices file lists it apart. Only addresses, entity names and categories are taken, attributed to Codatta. The names carry no source, so each is shown as Low with a caution that says so, and a wrong one is removed by one line in the tool. Open: whether OpenRAIL's terms reach a list of facts at all (a lawyer's question, with the label wording).
- **Added 2026-12-23 (ADR-0110), kept by the owner's decision of that day ("leave them in and just be honest about confidence"): the wallets DefiLlama lists for each exchange are built in** (`defillama-cex-wallets`, 2,559 addresses, Medium, third party). Read from a clone of its public adapters repository, as text. The repository has no licence file, so nothing grants reuse of its files; what is taken is each address and the exchange it is listed under, which are facts, attributed to DefiLlama in the pack, the app and the notices file. The same kind of accepted risk as Etherscan's and Tronscan's tags above, but this source was not among those the owner named on 2026-12-18: if they would rather not carry it, deleting the pack, the tool and its line in `tools/refresh_labels.py` removes it. No file of DefiLlama's is in the repository but short parts kept as the tool's test fixture.
- **Added 2026-12-23 (ADR-0111), kept by the owner's decision of that day: ShapeShift's Bitcoin deposit addresses of 2019 and 2020 are built in from a research data set** (`shapeshift-deposits-2019`, 6,306 addresses, Medium, third party). Read from the public repository of a paper at The Web Conference 2021 (`blocksecteam/bitcoinmixing`), which has no licence file. Only the addresses are taken, each a fact of the ledger, credited to the paper in the pack, the app and the notices file. The label names a company's old service from a third party's match: the caution says so, and a ledger sample by this project agrees with the data set in every row checked. Deleting the pack, the tool, its test and fixture removes it.
- **Added 2026-12-24 (ADR-0135), by the owner's decision of that day: names read on a third party's public pages are built in, worded as that party's** (`named-wallets-reported`, 92 addresses; `ledger-wallets-reported`, 1,430,309 Bitcoin addresses, the short lists of the wallets so named). A person opened Arkham Intelligence's public pages one at a time and noted the name each gives an address; no program fetched a page of the site, which refuses automated reading. Its terms restrict use of its data and nothing grants reuse; what is taken is the name of a service for an address, a fact, attributed to Arkham Intelligence in the packs, in every answer that uses such a name (`named_by`) and in the notices file. No page, table or text of the site is in the repository. The owner judges which sources' terms the project follows (2026-12-24) and accepted this one; if they would rather not carry it, deleting the two packs and their sets removes it. Names resting only on a site whose terms forbid copying its data outright (Whale Alert) are not built.
- **Added 2026-12-24 (ADR-0135): services' wallets named by the project itself from the whole Bitcoin ledger and from public facts** (`ledger-wallets`, 1,188,745 addresses; `named-wallets`, 738). The ledger copy is open data; a name rests on what each label's note says. These are the project's own inferences about named companies: each is worded as a match (`derived`), carries a caution that the service has not confirmed it, is Medium at most, and names only a service's wallet, never a person, a customer or a trading partner. A customer's public post is cited by its page, never by who wrote it.
- **Added 2026-12-19 (ADR-0072): the OpenTimestamps calendars** (`a.pool.opentimestamps.org`, `b.pool.opentimestamps.org`). Asked only when the user ticks "add a timestamp" and saves an evidence bundle: one POST of a 32-byte hash each, no key, no account. Read 2026-12-19: the pages of both aggregators, of the Alice calendar they forward to, and opentimestamps.org state no terms; the project's site says its calendar servers "are free to use and they don't require any registration or api key" and lists a.pool and b.pool's calendars (Alice, Bob) among its "free to use, default calendars", run on donations. Low risk: the use is the one the project offers, one request each at the user's press. The `.ots` writer is our own, from the format's description; the reference client's code (LGPL-3.0) is not used.

## Where a lawyer is worth it
- Wording of the disclaimer and of the crime and terrorist-financing labels. Canadian defamation law (Ontario's anti-SLAPP rules help, but don't prevent a claim) and the US are the likely forums.
- Whether to keep crowdsourced crime labels (Ransomwhere, ponzi) built in at all.
- Tronscan, if they refuse consent or don't answer.
- The Coinbase cbBTC and Bitwise BITB reserve addresses (built in 2026-12-18 from Internet Archive copies, the owner's decision): Bitwise's terms forbid copying its site content and Coinbase's were not readable; the addresses are facts the companies published for public checking.

## Suggested order of fixes
1. Tronscan: opt-in, docs corrected, consent email sent.
2. Label wording and cautions: meaning.ts, gs-* basis and caution, inline source and date.
3. Licence fields and a label-data notice section.
4. Disclaimer in the README and app, plus `PRIVACY.md`.
5. Wrong-label process and staleness fixes.
6. Small items: Alchemy framing, a Blockstream key for CI, Sourcify credit, the name-bearing link.
