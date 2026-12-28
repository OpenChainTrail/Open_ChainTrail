# 0103: A wallet tag on another chain's explorer page names the same account on Ethereum

**Status:** Accepted (2026-12-22), built into `data/labels/etherscan-tags.toml` under the owner's
decisions on Etherscan's tags (ADR-0063, ADR-0101 point 7) and the standing direction that every
label is built in with its source and confidence shown. The owner has not yet read these rows; they
are the groups of that pack whose role says "on its page for", removed by taking the step out of
`tools/import_etherscan_tags.py`.

## Context
ADR-0101 point 7 built in an open copy of Etherscan's name tags and took the rows of the four
chains the app reads. The same copy holds the label pages of Etherscan's sister explorers for chains
the app does not read (Snowscan for Avalanche, Worldscan for World Chain, BscScan and others). Those
pages tag wallets of the same exchanges and custodians, and for 2,460 addresses the copy holds such
a tag there and no row at all for Ethereum.

An address on Ethereum is either a contract or an account held by a private key. The chains named
here use the same address format and the same keys: the key that holds an account on one of them
holds the account with the same address on every other. A contract is different: the same address
can be another party's contract on another chain, or nobody's.

The route was noticed at one end of the sampled traces (a swap service's payout wallet, tagged on
two other chains' pages and not on Ethereum's). The rule below takes every tag of that kind, not
that address.

## Decision
1. **What is taken.** A tag on another chain's page that names a wallet of a custodial service, by
   the same two tables as ADR-0101 point 7, for an address that has no row for Ethereum in the copy
   and whose tags on every chain name one service.
2. **Only an account that has signed on Ethereum.** A node is asked for the address's code and
   nonce on Ethereum. It is taken only with no code and a nonce of one or more: an address that has
   sent a transaction there is held by a key, so it is the same key's on the chain whose page
   carries the tag. A contract is not taken (an account that points at code, as EIP-7702 allows, is
   left out with them). An address that never sent anything on Ethereum is not taken either: without
   a signature there, nothing on Ethereum's ledger shows it is an account and not an address that
   is a contract elsewhere.
3. **Said as what it is.** Ethereum only, Medium like the pack's other wallet tags, basis
   `third_party`: the name is the explorer's word. The role says where the tag stands ("tagged
   "ChangeNOW" on its page for Avalanche and World Chain by Etherscan's sister explorers; the same
   key holds it on Ethereum") and the caution says that Ethereum's own page carried no tag, why the
   tag holds there, and that a tag can be out of date.
4. **No request without being asked.** The node's answers are kept in
   `tools/fixtures/etherscan_tags/ethereum-accounts.json` (code or not, and the nonce, per address),
   so the pack is made again from the clone alone. `--check-chain` reads the addresses the file
   lacks from a public node, twenty to a request with a pause, and stops on an answer it cannot
   read. An address with no saved answer is not taken and is counted.
5. **An address another pack names on Ethereum is left to that pack**, as for the pack's other rows.
6. **The run stops** when wallets tagged on both pages name the same service in fewer than twenty
   of twenty-one cases.

## Measurements (2026-12-22, copy of 2026-09-25)
- Of the 2,460 addresses: 1,607 taken (85 services; Bithumb 455, Coinbase Prime 170, Kraken 154,
  Coinbase 116, Huobi 104, HitBTC 94, OKX 72), 115 contracts on Ethereum, 534 that never sent
  anything there, 204 another pack already names.
- **Both pages.** 846 wallets carry a wallet tag on Ethereum's page and on another chain's. In 841
  both name the same service. The other five carry two tags on Ethereum's own page (FTX and FTX
  US), one of which is the other page's.
- **The exchanges' own lists.** 165 of the 2,460 are also in a list an exchange publishes itself
  (those are left to that list's pack). The tag names the same exchange in 165 of 165.
- **On the ledger.** 80 of the 1,607 were drawn with a fixed seed and their newest 100 payments out
  read. 41 had paid a wallet that a built-in label of Medium or above gives to an exchange: 36 of
  them only wallets of the exchange in the tag, 5 that exchange's wallets and one or two of another
  (Kraken wallets that also paid Bitget, SwissBorg or bitFlyer, as a wallet that pays customers'
  withdrawals does), none only another exchange's. The other 39 had paid no labelled wallet.
  Payments received were counted too and say little: an exchange's wallet is paid from everywhere.
- **Named ends.** `named_ends`, same recordings: 28 of 59, before 27 (Ethereum, the listed half: 3
  of 5, before 2). Outside the sampled set, on the 515 recipients of ADR-0101's reading of 751
  larger payments: 28 carry a name that ends a trace, before 26 (98 payments, before 95).

## What these numbers do not carry
- The sister explorers show one shared set of tags for an address, so "both pages agree" shows that
  the tag carries over, not that two parties found the same name. The independent rows are the
  exchanges' own lists and the ledger.
- A tag says who held the key when the explorer wrote it. A key can change hands with a business;
  the caution says a tag can be out of date.
- One exchange can fill a row: 455 of the 1,607 are Bithumb's. No rate is stated beyond the counts.

## Not decided here
- The same step toward Arbitrum One, OP Mainnet and Base (an account's key is the same there too),
  and for the labels of every other pack: a label of an account on Ethereum saying the same on a
  rollup. That changes what every pack means on four chains and needs its own decision.
- The 534 tagged addresses that never sent anything on Ethereum.

## Consequences
- 1,607 more wallets of exchanges and custodians end a trace on Ethereum at their name, with the
  page the tag stands on and the caution.
- Etherscan's terms restrict reuse of its content: the accepted risk of ADR-0063, unchanged.
- The short-trace set and the measured error rates replay with the labels recorded in them and do
  not change.

## Addendum (2026-12-22, after the outside review of that day): more service names, and the rollups

**More names in the table.** The review traced a documented case to an Ethereum wallet no label named.
The copy tags it "ProBit 2" on two other chains' pages; the tool's table of services did not hold the
name, because the table was written from the names on Ethereum's own page. 93 names that stand on the
other pages were added (exchanges such as Bybit, BingX, LBank, XT.com, WhiteBIT, Bitpanda, Nobitex and
ProBit, the swap services ShapeShift, SimpleSwap, FixedFloat and SideShift, three payment processors,
eight custodians). Gambling sites, software vendors and names not known to hold customers' funds were
left out. Ceffu was left out too: Binance lists wallets held at Ceffu as its own, so the tag and the
exchange's own list would name one wallet two ways. With the table as it is now: 2,216 wallets taken
for Ethereum (before 1,607), 168 contracts and 637 never-used addresses not taken; both pages agree
in 866 of 871 (the same five FTX wallets); exchanges' own lists name the same exchange in 201 of 201.

**The rollups, for this pack's wallets.** "Not decided here" left open whether an account's name
holds on Arbitrum One, OP Mainnet and Base. For the wallets this pack takes on Ethereum it is decided
here; other packs stay as they are.
1. A wallet taken on Ethereum, by Etherscan's own tag or by another chain's page, that a node says is
   an account which has signed on Ethereum (no code, a nonce of one or more) is named on each of the
   three rollups too: the same key holds the address there. No read of the rollup is needed for that,
   and none is made.
2. Not on a rollup where the copy holds a tag for the address (that page decides) or another pack
   names it. Customers' deposit addresses are not carried.
3. Its own groups, Medium, third party, with a role ("the same key as the account tagged ... on its
   page for another chain") and a caution that says the explorer's page for this chain carried no tag.
4. Measured: 2,828 wallets carried. The copy tags 8 wallets on Ethereum and on a rollup, the same
   service in 8 of 8. Among the carried names, an exchange's own list for the rollup names the same
   exchange in 6 of 6; over every wallet-tagged address, those left to other packs included, 68 of 68.
   These rows are small: the rule rests on the address format, and the counts only show that nothing
   contradicts it.
5. A label on a rollup does not say the wallet was ever used there.

## Addendum (2026-12-28): every service in the copy read, and names nobody has placed yet

The weekly refresh reads this copy (ADR-0106), but the tool takes a tag only where its table holds the
service, and nothing said which names it passed over. The names of all wallet and deposit tags on the
copy's pages for exchanges, gambling sites, payments, sports betting, trading desks and hot and cold
wallets were read one by one.

1. The table has 70 more names of 64 services, spelled as the other packs spell them. New kinds:
   gambling sites, which hold their customers' money as an exchange does and which other packs already
   name (the addendum above had left them out), and custodians for companies.
2. Ceffu is taken now. A wallet on Binance's own list stays with that list; the tag names only wallets
   the list does not hold. Where both name one wallet they agree: Binance's list says of its wallets
   there that they are held with Ceffu.
3. 23 names are left out on purpose, in `NOT_PLACED`, by reason: trading firms (named by the project's own
   work, with a role that says so), names another project bears too, a company's own money or a
   contract, and services nobody here could place.
4. A run names every other service it meets on those pages, in its output and in `data/labels/SOURCES.md`,
   where whoever reads the week's labels sees it. Today there is none.
5. Result on the copy of 2026-09-25: 134 more wallets on Ethereum, of 61 services (48 new to the pack),
   and the same accounts on the three rollups; no label gone or changed. The tags name the same exchange
   as exchanges' own lists in 79 of 79 and 206 of 206, and both pages agree in 892 of 897. Not taken: 9
   contracts and 42 addresses never used on Ethereum.
6. One check from outside the copy: the project's linking study had found fourteen wallets that took over
   from one another, one company's, without a name (2021 to 2025). Four of them now carry a tag, and all
   four say 1xBet.
7. The labels come in with the weekly refresh, after they are read (ADR-0106), not with this change.
