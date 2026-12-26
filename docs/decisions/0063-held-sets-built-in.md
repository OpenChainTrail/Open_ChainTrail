# 0063: The held-back label sets are built in, each with its source beside it

**Status:** Accepted (2026-12-18). The owner's decision of that day, on the list of sets held back:
"i want these addresses in the program / and all the ones listed above; just put their source beside
it so its confidence can be judged by the users themselves", and "i want them all".

## Context
ADR-0008 allowed four kinds of source and ruled out sites whose terms forbid reuse; ADR-0044 kept
weaker sets as candidates until a person had read them. By 2026-12-18 a list of sets stood outside
the program for one of three reasons: weak evidence (single reports, forum posts, a plaintiff's
tracing alone), what the addresses are (users of a privacy wallet, not a service), or the terms of
the site that shows them (Etherscan's tags, River's and Twenty One Capital's pages). The owner read
the list and decided that all of them ship, and that the reader judges each label by its source.

## Decision
1. **Every held set is built in**, as it is obtainable without getting past a login or a browser
   check. Built in with this decision:
   - from GraphSense's TagPacks (MIT): `gs-walletexplorer` (386 wallet names WalletExplorer.com's
     author gave from his own test payments, to 2016; HitBTC among them), `gs-hacks` (608),
     `gs-cryptoscamdb` (3,097), Etherscan's public name tags as crawled in 2021 (`gs-etherscan-*`,
     9,745), `gs-defi-fraud-thesis` (6,699), and as address sets (ADR-0062) `sextortion-spam`
     (62,501) and `samourai-coinjoin-users` (36,548);
   - `court-order-deposits-unconfirmed` (39 addresses, the candidate pack of ADR-0044's addendum);
   - `bitwise-ethw-ens` (5), `river-reserves` (21), `twentyone-treasury` (14), written by hand;
   - `oss-directory` (32,556 labels on Ethereum, Arbitrum, OP Mainnet and Base: contracts,
     deployers and wallets that open-source projects file in OSS Directory, Apache-2.0;
     `tools/import_oss_directory.py`). No category fits a project's contract, so they are
     `unknown_service` at Low: a name beside the address, never an end.
2. **The source is beside every label.** Each pack names its original source, its publisher, how
   it reached us (`via`) and its basis; each of these packs but the two reserve pages carries a
   caution, which the app prints beside the label and first in a trace's label note.
3. **Confidence still follows the evidence**, so that "accuracy first" holds: a crawl, a single
   report, a forum post and a tag whose origin the explorer does not state are Low. A Low label is
   listed beside a trace as a labelled address passed through; it never ends one (TRACING.md,
   "Labels during a trace"). WalletExplorer's names and the sextortion research set are Medium;
   the two reserve pages are the entity's own statement, High. No label of these is ever shown as
   a fact about who controls an address beyond what its source says.
4. **Categories that would mislead are not used.** Samourai CoinJoin participants are
   `individual` (a wallet's users, followed through, never an endpoint), not `mixer`. Sextortion
   and scam reports are `scam`, which is not an endpoint.
5. **Terms of the sites.** Etherscan's, River's and Twenty One Capital's terms restrict copying
   or reuse of their sites' content. The owner has decided to include the addresses all the same,
   as facts with their source named; `docs/LEGAL_REVIEW.md` records it as an accepted risk. Each
   page was read once, by hand; nothing is fetched from these sites by the app or by a tool on a
   schedule, and no login or browser check is got around.
6. **This replaces** the "not allowed" line of ADR-0008 for the sets named here and the
   wait-for-a-reading rule of ADR-0044 point 4 for the candidate pack. Both rules stay for
   sources not named here: a new source whose terms forbid reuse is put to the owner first.

## Not obtainable yet
- The full WBTC custody list on wbtc.network (2,118 addresses): the page loads it through a
  request we have not identified without the site's own script.
- Tronscan's address tags: there is no list to read; a tag is shown per address. (2026-12-22: a route
  exists, its holder lists and its address search; built in as `tronscan-tags`, ADR-0101.)
These follow in later changes where a route exists.

## Consequences
- About 1,095,000 labelled addresses ship with the app.
- A reader sees more names beside a trace, many of them weak, each with its caution and source.
  Traces end where they ended before, except at the 386 WalletExplorer names (Medium, exchanges
  and services of 2016 and earlier).
- The short-trace set and the measured error rates replay with the labels recorded in them and do
  not change.

## Addendum, 2026-12-19: WalletExplorer's named wallets with all their addresses
The WannaCry trace's largest end (79.63%,
`1ETWkyQUY9nRpVMyGwha4vRhwKgMbomMQe`) had no name, although WalletExplorer.com shows it in the wallet it
names HitBtc.com: `gs-walletexplorer` holds only the one address per wallet that GraphSense took from
the site, not the wallet's other addresses. The owner asked for every set, with its source shown, so
the wallet's address list is copied from the site. (Since 2026-12-26 the address is no longer that trace's
end: the money was deposited at Changelly, which paid somebody at HitBTC out of it, ADR-0149.)

1. **What is built in.** `walletexplorer-wallets`: every address of the wallets named in
   `WE_WALLETS` of `tools/import_address_sets.py` (since the second addendum: every wallet of the
   site's front page), as WalletExplorer.com's own "CSV Export: all
   pages" gives them (HitBTC's two wallets, `HitBtc.com` and `HitBtc.com-old`: 194,824 addresses to
   block 980709, 2026-12-18, P2PKH and P2SH), as address sets (ADR-0062), one set per wallet and form,
   each naming its wallet page as the source and the site's wallet id in its note. An address another
   built-in pack labels is left to that pack (the two GraphSense seeds). None of the addresses was
   labelled as another entity by any built-in pack.
2. **How strong it is.** The site joins addresses spent together in one transaction, transitively,
   and its author named the wallet from test payments in or before 2016. That is a third party's
   inference twice over: Medium, `basis = "third_party"`, category `exchange`, the level of
   WalletExplorer's names already (point 3), with a caution that says the address joined the wallet
   by the site's rule alone and that such a rule can join another owner's addresses. The app's own
   co-spend rule (ADR-0052) is narrower; this pack is not it and does not claim to be.
3. **How it was read.** The site has no robots file and no terms page; its API page says there are no
   rate limits for now. Two requests, ten seconds apart, with a User-Agent naming the project and no
   personal details. The tool reads saved exports (`--walletexplorer DIR`) and downloads them only with
   `--fetch`; the app never asks the site anything.
4. **Consequences.** A trace that reaches one of these addresses ends at "HitBTC", Medium, with the
   caution beside it (the WannaCry case's largest end among them). The short-trace set and the
   measured error rates replay with the labels recorded in them and do not change. Another named
   wallet is added by a line in `WE_WALLETS` and one more request (replaced by the second addendum).

## Addendum 2, 2026-12-19: every wallet WalletExplorer names
The owner asked for "the more labels the better", each saying how confident it is and kept up to
date, and chose every named wallet of the site, kept compact.

1. **What is built in.** `walletexplorer-wallets` now holds every address of all 383 wallets the
   site's front page lists (its Exchanges, Pools, Gambling, Services/others and Old/historic lists),
   as the CSV exports of 2026-12-18 (to block 980709) give them: 38,298,120 addresses of 275
   services, a service's older wallets ("Kraken.com-old") under its one name. By kind: 19.0 million
   exchanges', 10.7 million payment processors' (CoinPayments.net alone 9.6 million), 3.2 million
   gambling sites', 2.4 million darknet markets', 1.4 million wallet services', 0.5 million mixers'
   (Helix, Bitcoin Fog, BitLaunder), 0.1 million mining pools', 965 CryptoLocker's, and 1.1 million
   of services whose kind is not plain. An address another built-in pack labels is left to that pack
   (point 1 of the first addendum): 7,040 of the 38,305,160 read. Most are the same service in another
   pack (6,485 of Kraken's are the co-spend Kraken labels, ADR-0052); the others are addresses inside a
   service's wallet that a sanctions list, a scam or ransomware report or a hack names, where the other
   label says more about the address than the wallet's name.
2. **The kind of service.** The Exchanges, Pools and Gambling lists give theirs. A wallet of the two
   mixed lists takes the kind of its service's wallet in another list, else the kind its own name or
   site states plainly (`WE_CATEGORY`: a dice site, a pool, a market), else the category
   GraphSense's copy of the site's names gives it (`gs-walletexplorer`), else `unknown_service`. A
   kind is never guessed from a name that does not say it.
3. **Kept compact.** Each address is kept as its first 8 bytes (ADR-0062 point 9): 306 MB instead
   of about 770 MB whole. A set of more than 4 million addresses is written in equal sorted parts
   (`WE_SET_MAX`; CoinPayments.net's P2SH addresses in three), so no file comes near the size GitHub
   warns about.
4. **How strong it is.** Unchanged: Medium, `basis = "third_party"`, the first addendum's caution
   beside every one of them, the darknet, mixer and ransomware ones included. A trace that reaches
   one ends at the service's name with the caution, and the app treats that end as it treats any
   label of the same kind and confidence.
5. **How it was read.** 383 requests, one at a time and 15 seconds apart (about 1.7 GB, two hours),
   with the first addendum's User-Agent. A refresh is a run of `--walletexplorer DIR --fetch` into an
   empty folder, then the same without `--fetch`; each refresh adds about 306 MB to the repository
   (the records are hashes and do not compress), so it is done before a release, not more often.
6. **Consequences.** The installers grow by about 306 MB. A lookup works out the address's bytes
   once and searches each set of its form (ADR-0062 point 9), so hundreds of sets cost a binary
   search each, not a decoding each. The short-trace set and the measured error rates replay with
   the labels recorded in them and do not change.

## Addendum, 2026-12-20: the dates of the Etherscan copies
Point 1 says Etherscan's tags were "crawled in 2021". The TagPacks repository's history says more exactly:
the label cloud (`gs-etherscan-labels`) was added on 2021-03-29 and is dated 2021-11-04; the five lists by
kind (`gs-etherscan-exchanges`, `-gambling`, `-markets`, `-miners`, `-mixers`) were added on 2022-09-05 and
2022-09-06. GraphSense's file of exchange names carries the date 2023-08-16, the day it last linked "actors"
to the tags; its 646 addresses and names are unchanged from 2022-09-06. The packs now state the date their
tags entered the repository (`tools/import_graphsense.py`), and the five lists' caution says "by September
2022" where it said "in 2021". No label, confidence or category changes.

## Addendum, 2026-12-22: the exchange wallet tags are Medium, and Tronscan's tags have a route
ADR-0101. Of `gs-etherscan-exchanges`, the 333 tags that name an exchange's wallet are Medium since
they were checked against the exchanges' own lists (the same exchange in 61 of 61); the pack's other
tags and every other Etherscan copy stay Low. Tronscan's public name tags are built in as
`tronscan-tags` (Medium, third party, with a caution). A 2026 copy of Etherscan's tags of exchange
and service wallets (dawsbot/eth-labels, MIT) is built in as `etherscan-tags` under point 5's decision
for Etherscan's tags.

## Addendum, 2026-12-22: sources that can be true and cannot be checked
The owner, 2026-12-22: build in Codatta's sample and "keep confidence real"; and as a standing
rule, a source we find that can be true but that we have no way of verifying is labelled with a
confidence that says so, and the weekly refresh adds and removes as we see fit.

1. **Three levels, so the confidence stays true.** A source whose names cannot be checked is built
   in at Low with its source and a caution that says no source is given: a name beside an address,
   never the end of a trace. Every import counts how often the source agrees with labels already
   built in, and writes the count into the pack. A label becomes Medium, where it can end a trace,
   only when the ledger or a second source confirms it, under a decision record of its own.
2. **A row the source itself shows to be about someone else is left out**, whatever the level.
3. **`codatta-sample`** (`tools/import_codatta.py`): the named services of the 10,000-row sample
   Codatta publishes on Hugging Face (file of 2025-12-08): 2,475 addresses of 69 services, Low,
   third party. Where a row and another built-in pack both name an exchange, the same one in 47 of
   47; the 80 addresses another pack or set labels are left to it. Left out: 6,809 rows with a category
   and no name (a category alone names nobody), 470 whose label is "Coinbase_Commerce_caller" (the
   addresses that called the service), and 153 of kinds no trace ends at.
4. **Licence.** The page tags the sample OpenRAIL, a licence family with restrictions on use that
   Apache-2.0 does not carry; the sample's text gives no licence file of its own. Only addresses,
   names and categories are taken, attributed to the source. Built in by the owner's decision, as
   the sets of point 5 above were; LEGAL_REVIEW.md lists it with them.
5. CryptoLabel, measured the same day, is not built in: it has no file to take, only a lookup of
   one address at a time (docs/LABEL_SOURCES.md).

## Addendum, 2026-12-23: the kind of service each imported label gives
The Ronin Bridge was shown as "Darknet market". GraphSense's category "market" was mapped to it
everywhere, and in its copy of Etherscan's page "market" is marketplaces for collectibles and their tokens.
Every built-in pack's categories were then read, against each other and against a 2026 copy of Etherscan's tags.

1. **A "market" is no longer mapped by itself.** A pack says what its markets are (`tag_category`), and the tool
   stops on a category nobody has mapped. Only WalletExplorer's names, each a darknet market of its time, are
   darknet. All 239 groups of `gs-etherscan-markets` are named services of no stated kind, the two Ronin
   Bridge contracts bridges.
2. **Eight addresses called a fraud that are not one** leave `gs-defi-fraud-thesis`: 1inch's two routers and its
   token, the donation addresses of Etherscan, MyEtherWallet and MyCrypto, and Upbit's two "savior" addresses;
   and the two the thesis itself calls "whitehat". The named hacks and exploits in it are "hack", not "scam".
3. **A token's contract is not the service it is named after**: "BNB (BNB)" was an exchange, "TORN Token" a mixer.
   In the four other Etherscan lists by kind such tags give no kind now. Changelly, ShapeShift and four like them
   are swap services there, as elsewhere.
4. **The same service has one kind**: WalletExplorer's names in the older copy take the kinds of the full one;
   ShapeShift's deposit addresses are a swap service's; CoinPayments and Celsius are no exchanges. A scam
   reported "on Telegram" is said so, not named "Telegram".
5. Two tests hold it (`crates/ct-labels/src/kinds_tests.rs`): well-known addresses and the kind each must have,
   and no crime label beside a service's own label unless a court or the source says both are true.
