# 0101: Names at the ends: confirmed addresses first, wallet groups from the ledger second

**Status:** Accepted (2026-12-22)

## Context
The measure of ADR-0035's sampled payments (`cargo run --release -p ct-verify --example named_ends`)
showed where names are missing: of the payments that end at a service, the largest end had a name in
20 of 39 on Bitcoin, 4 of 11 on Ethereum and 0 of 8 on Tron. The owner's direction of 2026-12-22: work
out which wallets belong together from how they move money, and name a whole group from one confirmed
address.

On Tron the ends without a name were looked at first (the five the measure lists, never the others):

- one is an exchange's main wallet that no built-in pack named, though Tronscan shows a public name
  tag on it;
- two are **collecting wallets**: each receives from hundreds of addresses and pays everything it
  holds to one wallet, which in turn pays out to many. A group in the plain sense, and nobody names
  any wallet of either group: not Tronscan, not a published list, not a court record we hold;
- two are busy wallets of no visible structure (one receives from an exchange's wallets and pays
  dozens of others: a trader or a desk).

So a group can only be named where a confirmed address exists in it. Two questions followed: where do
confirmed addresses come from, and how far does one reach.

## Decision
1. **Confirmed addresses: Tronscan's public name tags, built in as `tronscan-tags`.** ADR-0063 held
   them back only because "there is no list to read". There is a route: the tag is shown beside an
   address in Tronscan's lists of the 10,000 largest USDT holders and the 10,000 largest TRX accounts,
   and its address search finds tags by a word. `tools/import_tronscan_tags.py` reads both once, with
   a pause, and keeps the answers so the pack can be made again without a request. Taken: tags of
   services that hold customers' funds (exchanges, payment processors, swap and wallet services), by
   a table in the tool that a person extends; the tag's words are kept as the role. Not taken: burn
   addresses, block producers, treasuries, energy rental, protocol contracts, and any tag the table
   does not know.
2. **Medium, third party, with a caution, and never over an exchange's own list.** Tronscan says how
   a public tag is given: the requester signs a message with the address ("TronScan Address Public
   Tag Verification Guide"). It publishes neither the proof nor the date, and older tags may be its
   own attribution, so this is not the exchange's statement. Measured on 2026-12-22: of the tagged
   addresses that an exchange also publishes in its own list (`ex-*`, and GraphSense's copies of the
   2022 lists), the tag named the same exchange in every case (the pack's description carries the
   count, and the tool prints it on every run; a difference is printed, never dropped). Those
   addresses stay with the exchange's pack. Medium ends a trace at the default stop level, as
   WalletExplorer's names do (ADR-0063 addendum).
3. **How far one confirmed address reaches: rule 15, unchanged.** A deposit address is named from
   the labelled wallet it sweeps into (TRACING.md §4.5 rule 15, ADR-0053). Read on 2026-12-22 for
   the wallets of ten exchanges and custodians named by a list or a tag (the newest 1,000 USDT
   transfers into each; of the payers that paid at least twice or at least 20,000 USDT, up to 25 a
   wallet, each one's newest 200 USDT payments): 181 of 188 payers with ten or more payments had
   paid that exchange's wallets and nobody else; the other seven paid mostly that exchange. So on
   Tron a tagged main wallet names its deposit addresses through the rule that exists, and no new
   rule is added for it.
4. **No wider grouping rule now, because none could be measured to a stated error.** Three were
   tried on the ledger and are recorded here so they are not tried blind again:
   - *"Paid only by an exchange's wallets, pays many" as that exchange's payout wallet.* Not
     adopted: a customer who withdraws to a wallet of their own and pays others from it looks the
     same (one of the five ends above does).
   - *A second, unnamed wallet that several of one exchange's deposit addresses also sweep into*
     (wallet rotation seen from many deposit addresses at once). On the sample of point 3 it found
     one wallet, of a custodian: nothing to measure. ADR-0053 step 1b already covers the case
     within one trace.
   - *The deposit check on a busy address* (an address with thousands of movements whose every
     payment goes to one exchange's wallets: a busy customer's deposit address). Such addresses
     exist (most of the 181), but of the 119 busiest USDT wallets without a name, drawn from 60,000
     transfers in twelve windows over 30 days, none paid only into a named service: nine paid
     everything to one wallet that nobody names (collecting wallets). The rule would also need a history read the
     short-trace recordings do not hold (ADR-0035: a new version of the set). Left for a decision of
     its own, with a row measured on OKX's own deposit list first.
5. **The measure prints where each listed end is** (`named_ends --list`), so the next source is
   chosen from what the ends are, on the odd half only.

6. **Ethereum: Etherscan's exchange wallet tags of 2022 are Medium.** `gs-etherscan-exchanges`
   (ADR-0063 point 1: GraphSense's copy of Etherscan's list of exchange tags, September 2022) was
   Low as a whole, so none of its names ended a trace. The list holds two kinds of thing: an
   exchange's wallets ("Binance 14", "Bithumb", "Kraken 4") and whatever else carries an exchange's
   name (its token's contract, a deployer, a charity, a market maker's account). Measured on
   2026-12-22 against the packs an exchange publishes itself (basis `entity_published`: reserve
   lists, and exchanges' statements in court records): 64 tagged addresses are in both, and the
   tag names the same exchange in all 64; 61 of them are wallet tags. So the wallet tags (a name
   with at most a number after it: nothing after a colon, no "(TICKER)", none of the words the tool
   lists; 333 addresses) are Medium and can end a trace, with the pack's caution unchanged ("may be
   out of date"); the other 313 stay Low. The other Etherscan copies (`gs-etherscan-labels` of
   2021 and the lists of gambling sites, markets, miners and mixers) stay Low: nothing to check
   them against, and in the 2021 label cloud 2 of 41 checked tags named someone other than the
   exchange that lists the address.

7. **Ethereum and the rollups: a 2026 copy of Etherscan's tags, built in as `etherscan-tags`.**
   The 2022 copy knows none of the wallets exchanges have opened since. The repository
   dawsbot/eth-labels (MIT) keeps a newer copy of the label pages of Etherscan and its sister
   explorers (its file dated 2026-09-25). ADR-0063 built Etherscan's tags in as the owner's
   decision; this is the same source in a newer copy, so it follows that decision and is flagged
   to the owner. `tools/import_etherscan_tags.py` reads the copy's one file, no request, and
   takes only tags that name a wallet of a service holding customers' funds (two tables in the
   tool: the services, and the words that name a wallet). Token contracts, deployers, funds,
   traders and protocols are not taken; an address another pack names stays with that pack; an
   address the copy shows with tags of two services is left out.
   - **Wallets** (751 of 85 services, on Ethereum, Arbitrum One, OP Mainnet and Base): Medium.
     Of the wallet tags on addresses an exchange publishes itself, 79 of 79 name the same
     exchange.
   - **Customers' deposit addresses** (24,037: Etherscan's "Binance Dep", "Bitget Dep" and
     "Gate Dep" tags): Medium, with a caution of their own (one customer's address; the exchange
     alone knows whose). No exchange but OKX publishes deposit addresses, so these were checked
     on the ledger: of 40 "Binance Dep" addresses drawn with a fixed seed, the 37 that had paid
     ether out paid only into wallets Binance lists itself; of 40 "Bitget Dep" addresses, all 40
     paid into the wallet Etherscan tags "Bitget 6" (the same explorer's tag, so a check that the
     tags hang together, not an independent one; Bitget publishes no list we can read).
   The same reading showed a gap in rule 15, left for a decision of its own: on ether, 36 of the
   37 Binance deposit addresses are not found by the sweep test, because Binance's sweep leaves
   a fixed reserve for fees (0.002 ETH) that is more than 1% of a small deposit. The tags name
   those addresses now; the rule's change needs its own measurement on addresses that are not
   deposit addresses.

## Measurements (2026-12-22)
- `named_ends`, before and after, same recordings: of the payments that reach a service the
  largest end has a name in 27 of 59, before 24 of 58. Tron 0 of 8, then 2 of 8 (one in the half
  that is listed, one in the half that is not). Ethereum 4 of 11, then 5 of 12 (the half that is
  not listed: one more payment now ends at a named exchange wallet and so counts as reaching a
  service). Bitcoin unchanged, 20 of 39 (neither change holds a Bitcoin address).
- Tag against the exchange's own list: 39 of 39 (point 2; the pack's description carries the count).
  The pack: 445 addresses of 74 services; 41 tagged addresses were left to the pack that already
  names them, 69 tags are of no custodial service, 2 tags the table does not know.
- Outside the sampled set: addresses that had paid a newly named wallet once, drawn with a fixed
  seed from the transfers of point 3, run through rule 15 alone
  (`crates/ct-verify/examples/deposit_eval.rs`) with the labels on and off: 144 addresses, six or
  more at each of 22 services. With the pack 123 are named as a deposit address, every one with
  the service it had paid and none with another; 20 are not deposit addresses and one history was
  too long. Without the pack 104 are found as a deposit address of a busy wallet, with no name.
  The sample and the results stay in the project files (ADR-0045's reason).
- Outside the sampled set, Ethereum: the recipients of 751 payments of at least 1,000 USDT or 0.5
  ETH, read from ten short block windows spread over 30 days (515 addresses), looked up in the
  built-in labels. Recipients with a name of a custodial service that ends a trace: 14 before
  (76 payments), 17 with the 2022 wallet tags at Medium (79), 26 with the 2026 copy (95).
  `named_ends` does not move with the 2026 copy (its Ethereum sample is 20 payments).

## Consequences
- Traces on Tron end at a name at more of the large exchanges that publish no list (Gate, MEXC,
  KuCoin's newer wallets, Bitget's, Kraken's Tron wallet, Upbit, Bithumb, WhiteBIT and others) and
  at their deposit addresses, each with "Tronscan's tag" as its source and the caution.
- Tronscan's terms restrict reuse of its content: an accepted risk, the owner's decision of
  2026-12-18 (ADR-0063; `docs/LEGAL_REVIEW.md`). The tool runs by hand, before a release at most;
  the app never reads a tag.
- Most of what Tron's traces still end at unnamed are services that no public source names. A name
  for those has to come from a confirmed address: the user's own withdrawal (ADR-0050), a court
  record, or a new published list. The collecting-wallet structure seen in point 4 can say "these
  wallets are one service" without a name; whether the app should say that is a separate decision.
- The short-trace set and the measured error rates replay with the labels recorded in them and do
  not change.

## Addendum (2026-12-22): three more routes looked at, none built

- **Bitcoin, grouping by shared spends.** The thirteen unnamed service ends in the listed half of
  the Bitcoin short-trace set were read up to 250 payments deep each (mempool.space). In the
  payments they made, they were spent together with 3,142 other addresses. Not one of those
  carries a built-in label, the WalletExplorer wallets included. A group worked out from the
  ledger has no name unless one of its addresses is confirmed, and none here is: these are
  services no built-in source names. Several of them pay into named exchanges (Kraken, Bittrex,
  OKCoin, Bitstamp), which says where their money goes, not who they are.
- **Bitcoin, a research set of labels** (BitcoinTemporalGraph, `docs/LABEL_SOURCES.md` section 6):
  most of its names were read out of forum posts by a language model. Of its exchange rows that
  meet a built-in label, 12 of 97 name another owner, so it is not built in at any confidence.
- **Ethereum, a looser sweep test in rule 15** (point 7). What tagged deposit addresses leave
  behind is not a fixed reserve (Binance 0.002 to 0.04 ETH, Bitget 0.001 to 0.095 ETH), so no
  leftover bound separates them. The other form, "every payment out goes to one exchange's
  labelled wallet", was tried on a live trace of an address that paid Binance's wallet directly:
  it was an ordinary wallet that also swapped and paid other services. The rule stays as it is.
  At a real deposit address the trace goes on one step and ends at the labelled wallet, so the
  name is not lost.
