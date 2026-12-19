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
- Tronscan's address tags: there is no list to read; a tag is shown per address.
These follow in later changes where a route exists.

## Consequences
- About 1,095,000 labelled addresses ship with the app.
- A reader sees more names beside a trace, many of them weak, each with its caution and source.
  Traces end where they ended before, except at the 386 WalletExplorer names (Medium, exchanges
  and services of 2016 and earlier).
- The short-trace set and the measured error rates replay with the labels recorded in them and do
  not change.
