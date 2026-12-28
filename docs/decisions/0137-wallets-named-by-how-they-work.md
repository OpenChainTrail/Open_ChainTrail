# 0137: Wallets named by how they work

**Status:** Accepted (2026-12-24, by the owner's decision of that day: labels that pass the checks go in on their own).

## Context
The project's linking study measured four signs that tie a wallet to a service on Tron and Ethereum
without any shared key: who pays its fees, which program's settings its payments carry, whose treasury
fills it, and what the service's own pages and the ledger say together. Each sign was written down with
its pass mark before the days it was judged on were read. This record builds in the wallets those signs
name. The rules themselves are not in the app: it holds the names, not the method (an engine rule for
the first sign is ready and waits for the owner).

## Decision
1. **Tron deposit addresses by who pays their fees.** A deposit address on Tron holds no TRX: the
   service that gave it out lends it the energy for its payments or sends it the TRX for the fee. An
   address is listed where every wallet that did so serves one service only and it paid no other
   service's wallet. 1,084,874 addresses of 38 services (1,084,296 since the correction below), seen on 10 to 12 and 20 to 22 December 2026,
   as address sets of 8-byte keys (ADR-0062), written by `tools/import_tron_deposits.py`.
2. **Company wallets**, kept by hand in `matched-company-wallets.toml` (1,785 addresses of 75 services, 1,763 of 74
   since the correction below), each group with its sign in its note:
   - the lenders, fee payers and collecting wallets the first rule finds;
   - wallets whose payments carry fee settings that, among wallets with a name, only one service uses
     (on Ethereum no longer enough by itself: see the correction below),
     and deposit addresses with that mark that pay mainly that service;
   - paying wallets that get half or more of their money from a labelled wallet of the service that
     itself pays 60 addresses or fewer: Medium when seen in two or more periods, Low in one. HTX
     uses such a wallet for a few hours; those carry the day they were seen;
   - contracts and wallets of bridges, swap routers and trading firms with two signs each.
3. **Contracts a service lists on its own page**, where the ledger agrees, go into
   `service-published-wallets.toml` (45 more).
4. **Whose name it is.** Where the wallets a match follows from are named by a third party's page only, the
   address stands in `tron-deposit-addresses-reported` or `matched-company-wallets-reported`, basis
   `third_party` with `named_by`, as in ADR-0135 point 3.
   The same update adds 14 names the owner read on Arkham Intelligence's pages on 2026-12-24 to
   `named-wallets-reported`, for Ethereum and Tron wallets the study had found and could not name.
5. **Medium at most, and never the whole truth.** A deposit address is whichever customer's was given
   it. For payment processors and wallet software (AlphaPo, Cobo, Cryptomus, Heleket) the name is the
   processor's, and the note says a business behind it may be the one that gave the address out.
6. **What is left out.** An address another pack labels stays with that pack. A wallet two signs name
   differently, or a pack names otherwise, is held back. So are settings learned from one or two
   wallets only, wallets of a program shared by sister brands, wallets of a custody firm's unknown
   customer, and any wallet that could be a private person's.

## Measured
- Fee payers, on three days not used to make the rule: 299,472 right, 38 wrong. Of the addresses named
  here that another pack already labels, 76,020 carry the same service's name and 3 another's (both
  are a sanctioned person's deposit address at the service named, so the two labels agree).
- Fee settings, on days not used: 45 of 45 wallets on Tron. On Ethereum the study's hidden-name test
  passed its mark; its deposit addresses also pay the service they are named for.
- Treasury: 104 right and 1 wrong on Ethereum, 9 and 0 on Tron.
- **`named_ends`** (sampled payments, no error rate): 45 of 66 before, 46 of 66 with these packs. The measured
  error rates are unchanged.

## Consequences
- The installer grows by about 6 MB.
- The list is a photograph of six days: an address used at other times is not in it, and the study has
  to be run again to add more. `tools/refresh_labels.py` leaves it out for that reason.

## Correction of 2026-12-25: one sign alone names nobody
Among wallets with a name, one service alone may use a setting that thousands of wallets without a name
use too. The study found that for the setting nine wallets were called Relay's by: 13,803 different
wallets pay with it, a common library's default. It then read all 91 Ethereum wallets again whose name
rested on their settings and nothing else, for a second sign: whose deposit addresses they feed or
collect from, and which labelled wallets they and their payers trade with.

- **16 are taken out**: the nine of Relay, five of CoinW (the addresses they feed empty into separate
  small businesses), and one each of Binance and Bybit, which look like customers' wallets.
- **20 are now Low**, so they never end a trace: 18 of Upbit without a second sign in the 20 days read,
  one of Coinbase that may be a large customer's, and one of Nexo with signs for and against: labelled
  Nexo wallets gave it its first ether, and what it feeds empties into a wallet that pays Binance.
- **55 stay Medium**, each with its second sign in its note.

The doubtful ones were checked a second time in their own histories, up to 1,000 payments each way. That
kept Nexo's at Low, and three of Upbit's at Medium: wallets other sources call Upbit's paid them 24 times
or more, and no other exchange's did.

From now on a wallet on Ethereum is named by its settings only where a second sign agrees. The
1,331 Ethereum deposit addresses with that mark were read again too and all hold: each sends 80% or more to
the service's labelled wallets.

**On Tron** the same question was asked of all 224 company wallets, over 21 periods from June 2023 to December
2026: do deposit addresses emptied into the wallet also pay one with a label from elsewhere? 1,257 did, over 67
wallets, always the same service.

- **12 wallets are taken out**, named only by an energy lender that serves others too: six called Wallet in
  Telegram's, three WEEX's, two WhiteBIT's, one Cryptomus's. With them go the **578 deposit addresses** that
  rested on them alone (342, 11, 3 and 222).
- **11 wallets are now Low** (Gate, OKX and WazirX two each, AlphaPo, Bitget, Mixin, Upbit and WhiteBIT one),
  and **283 deposit addresses** with them (WazirX 161, Mixin 64, AlphaPo 57, Gate 1).
- Upbit's collecting wallets on Tron have no such match. They hold by their lender, which carries one tag,
  Tronscan's; their notes say so.

The deposit addresses taken back stand in `tools/tron_deposit_corrections.json`, which the tool reads, so a later
run does not bring them back. `data/label-corrections.toml` names the packs: the next day's label file (ADR-0130)
carries the two lists of company wallets as corrected; the deposit addresses are sets, and change with the next
version of the program.

## Addendum of 2026-12-25: wallets that run copied addresses
Address poisoning sends a tiny payment from an address made to look like one the victim pays (ADR-0059).
Somebody has to give each copy the ether for its fee, and that wallet shows itself by it.

1. **The test**, written down before the days it was judged on were read: the wallet hands ether, less than
   0.01, to 20 or more wallets in the period, straight or through a contract in a transaction it signed; ten or
   more of them are copies, and copies are a tenth or more. A copy shares its first three and last four
   characters with another address its receiver had paid a dollar or more before.
2. **Measured** on six periods not used to make it, June 2025 to December 2026: 20, 106, 47, 20, 52 and 17
   wallets. With the copy's address written backwards, which measures chance: none in any period. None
   carries the label of an exchange or a service. They filled 95% of the copies found.
3. **Built in:** `poison-operators.toml`, 251 of the 252 wallets, each with its periods. Left out is one with
   13 copies among 121 wallets; every other has a fifth or more.
4. **What it says.** "Address poisoning", category `scam`, Medium, the project's own finding: what the wallet
   did, never who holds it, nor that a payment was stolen. The 251 are many operators' (the study ties them
   into about 100 groups; that was a look, not a test).
5. **Left out:** the contracts they use (9 of 78 have many other users), the wallets the stolen money is
   gathered in, and the wallets that pay the operators: leads, not tested.
6. **Tron** works another way: the copies are a stock of old wallets, and the sign is who made the first
   payment a copy ever got (1,000 sun or more, or the account's creation). A first version of the rule missed
   its mark; this one was frozen after it and judged once on other wallets, of 10 to 12 December 2026: 252 of
   300 random copies were set up by one of 14 wallets, and 0 of 600 ordinary wallets were. The 14 are built
   in; the 4 seen with fewer than ten copies are Low, because a service that opens accounts for others could
   look the same in so few. The wallets they set up are not labelled.

## Addendum of 2026-12-25: shared customers together with payment settings
A wallet that pays customers a company's labelled wallets also pay (5% of its payees or more), with payment
settings that company's wallets use and at most 60 payers in all, is that company's: 141 right and 0 wrong, 11
companies, on days not used to make the rule. It answers rarely. Three new names in
`matched-company-wallets`, now 1,766 addresses of 76 services (after the correction above): CoinSpot and BingX, Medium; Tothemoon, seen in one
period, Low. Shared customers alone do **not** name a wallet: right on hidden names (168 of 176), but on
wallets nobody has named the payment settings agree with 8 of its 95 answers, because the customers of the
largest exchanges use everything.

## Addendum of 2026-12-25: the corrected rules, judged on new days
The correction above asks for a second sign beside the first. Both corrected rules were written down and then
judged on days not used to make them.

1. **Payment settings on Ethereum** (a setting that is the company's own among all wallets, and a second sign):
   184 right and 0 wrong, 7 companies, on 18 to 20 November 2026. A wrong company would be confirmed by chance in
   62 of 13,542 tries (0.46%).
2. **Energy lenders on Tron** (a lender judged over all periods together, and a second sign): 24 right and 0 wrong,
   8 companies, on 18 new periods. One of three second signs ("the lender carries a label itself") was struck
   after the test, because it named a wallet the audit had refused; the figure is the one without it.
3. **Built in:** 408 of the 414 Ethereum wallets, most of them deposit or collecting wallets, and all 8 Tron
   ones, Medium. Before that each Ethereum wallet's own newest payments were read once more, up to 1,000 each way: in 398
   more than half of what it pays goes to the company's labelled wallets, in 10 those lead among all named ones.
   Left out: 5 where that reading showed no link (4 at Upbit, 1 at Bybit), and 1 the built-in packs hold already.
   Where the name of the wallets paid is a third party's (AlphaPo, Stake.com, Mixin, Lucky.fun), the
   new ones are in `matched-company-wallets-reported`.
4. **Ends of test payments** (the listed half only) looked at one by one: Celsius Network's payout and collecting
   wallets, OKCoin's and OKLink's payout wallets on Bitcoin (`named-wallets`), CoinW's collecting wallet of 2021 on
   Tron. The other ten of that half have no honest name. One was refused although it spent once with an
   address labelled Cash App: 21 inputs of nearly the same sum at mixed address forms look like a mixer.
5. **A sharper line for Ethereum**, drawn after this check: the five left out had been named by addresses that pay both
   wallets, or by addresses fed with a little ether. Such a sign can be a customer of two exchanges, so on
   Ethereum neither names a wallet alone any more; trading straight with a labelled wallet does.

## Addendum of 2026-12-25: payout wallets on Bitcoin
A wallet is a company's payout wallet when, on a day, five or more payments come in and nine in ten of them are from
that company's labelled addresses, the change of those payments goes on to the same wallet 95 times in 100, and it is
spent alone or with the same company only in 80 of 100 spends.

1. **Measured** on 30 days not opened before, May 2014 to March 2026: 17 right, 0 wrong, 9 companies. The first
   version, without the third sign, did not pass: a betting site kept its customers' money at an exchange, and
   the wallet was the exchange's. No such case came up in the second test, so the third sign rests on that one.
2. **Built in:** the 12 wallets seen on two days or more, in `named-wallets`, or `named-wallets-reported` where the name
   behind it is Arkham's. Each one's newest payments were read again first; none came from another named company.
   Medium, but Coins.co.th's is Low: in its newest month nearly all the money came through one wallet nobody names.
3. It needs whole days of the ledger, so it makes labels; it is not a rule of the app.

## Addendum of 2026-12-26: money that goes straight on, and more payout wallets
1. **Money that goes straight on.** An address belongs at a company when 95 of 100 dollars it pays go to that company's
   own wallets, never counting a customer's deposit address as one. Measured on Tron (6 right, 0 wrong, 5 companies) and on
   Ethereum, where the first count of 26 right, 0 wrong had let deposit addresses through; made again without them, 5 of
   its 12 names were left.
2. **Three days are too short.** Read further back, one wallet that had passed as Binance's paid 48% there and 23% to Bybit,
   and four that had passed as Bybit's paid one customer's deposit address there and other wallets besides: one operator's
   own. So a wallet goes in only when all of its newest payments, up to 3,000, go to the company's own wallets.
3. **Built in, Medium:** two Paxos wallets, one each of HitBTC, Bitget and Kraken (`matched-company-wallets`); on Tron five
   collecting wallets of HitBTC and the paying wallet they share (`matched-company-wallets-reported`: the name is Arkham's).
4. **Six more payout wallets on Bitcoin** by the unchanged rule of the addendum before, seen on two agreeing days or more. That
   condition was measured on 191 days not read before: 12 right, 0 wrong. Medium; ZB.com's is Low, because the payments that
   filled it could not be read again.

## Addendum of 2026-12-26: past vaults of THORChain and Maya, and names from fifty look-ups
1. **Vaults by their own notes.** A Bitcoin address is a vault when it makes ten or more payments out with the note `OUT:` or
   `REFUND:` and is always the only address spent. Which network follows from where a vault's funds moved on, up to a vault
   that network's node lists, or from the addresses in the orders paid in; the two may not disagree. The rule was fixed
   before December 2026 was read: of 18 vaults the nodes listed that month 14 were active, and all 14 were found, each with
   the right network. No address carried another company's label.
2. **Built in:** the 89 of 107 vaults since 1 September that the packs read from the nodes lack (`thorchain-past-vaults`,
   Medium). Those packs are read once a week, and a vault can open and close in between: four did in December. The same
   vaults' addresses on Ethereum, Arbitrum One, Base and Tron (228) are worked out from the vault's public key, which every
   payment out on Bitcoin shows: of the vaults the nodes list, 17 of 17 on Ethereum and 14 of 14 on Tron came out right,
   and each address taken has been used on its chain.
3. **Names read by the owner**, one page at a time, each wallet's own newest payments read again first. ChangeNOW's main
   Bitcoin wallet is our own match (`named-wallets`); BtcTurk's three new wallets, Bridgers, GMO Coin, CoinDCX, Harbor,
   TeleportDAO, 1win and Kyrrex are the page's (`named-wallets-reported`), Medium. Where the ledger only shows what kind of
   wallet it is, the note says so. Bridgers' payout wallets on Bitcoin and Tron are added by the ledger alone: spent together
   with the two named wallets, and paying the address a customer's note names in 110 of 110 swaps. Two GMO Coin wallets that no page was read for are Low.

## Addendum of 2026-12-26: groups whose wallet got a name later, Deribit, and scam tags
1. **Groups that were left without a name.** The fee payers' rule had found 1,090 groups of deposit addresses whose company
   nobody could name. Ten of them hold a wallet that has a name now: ChangeNOW, HitBTC, BVNK, 1win, Kyrrex, Triple-A, LBank,
   CoinEx, rhino.fi and Relay, 48,357 addresses. For all but Triple-A and LBank only addresses that emptied into the named
   wallet are taken: the second sign the correction of 25 December asks for. 22 of each were read on Tron on 2026-12-26: all
   220 paid their service's wallets. Six more groups, whose wallet's name rests on one sign, are left out.
2. **Deribit on Ethereum.** Etherscan's label page for Deribit holds 6,052 addresses without a tag of their own. Each was
   read on the ledger, and all of them pay Deribit's own wallet; 5,889 pay no one else but copies of it. Built in
   as `deribit-deposits`, Medium.
3. **Scam tags.** 454 addresses Etherscan tags as phishing or an exploit's (`etherscan-scams`), Low and Medium. They never end
   a trace. Those tagged as hacked or compromised are victims and are left out.
4. **Addresses with their role from Taiwanese judgments.** A researcher's data set (Mendeley Data 62dmsngtfb, CC BY 4.0) holds
   701 addresses no built-in pack named, as a fraud platform's or a false coin dealer's. The role is what the address was
   used for in one case, not its owner, so each address's newest payments were read first: 32 pay only into wallets of
   Binance, OKX, Huobi (HTX) or Bybit and are labelled as deposit addresses there, Medium, our match. 658 carry the role,
   Low, since the set does not say which judgment (`court-taiwan-roles`); they never end a trace. Eleven are left out.
5. **Vaults back to April 2021.** The rule for THORChain's and Maya Protocol's vaults was run over every Bitcoin day since
   13 April 2021: 2,056 more vaults, so `thorchain-past-vaults` holds 2,145. The networks had to be told apart more surely
   for the older ones: a vault's `MIGRATE:` note states the network's own block number, and the two networks' numbers lie
   about 10 million apart. On days not read before, all 1,417 vaults that already had a name agreed with it (1,411 THORChain,
   6 Maya: fewer Maya ones than the 30 the test had asked for). Two signs that do not use the notes carry Maya: the orders
   paid in (101 of 103), and the chains a key was used on (870 checks, none against). Test networks write the same notes on
   Bitcoin; their numbers give them away, and they are left out. For 14 vaults drawn at random the key, the note and the
   address on the other chains were worked out again apart from the study: all 14 agreed. Five of the 2,056 came in later, after
   numbers of a test network had been taken out of the table; each was read by itself, and its Ethereum address used the router of the network it is named for.
6. **Collecting wallets that changed.** Companies move to a new collecting wallet and their customers' deposit addresses move
   with them, so a wallet that many of one company's deposit addresses are emptied into is that company's. The rule (test 41,
   written down first) asks that most of the shared addresses pay this company only. On 47 Ethereum days not used to make it: 211
   names right, none wrong; on 188 further days, unchanged, 579 right, none wrong. The same rule on 62 Tron days: 114 right, none wrong, but only 40 of those names are independent
   of our own matches and it was no test written down beforehand. A second sign had to agree for each wallet: quiet addresses
   shared with the company, its fee payer, or money straight between them. Each wallet's newest payments were then read. That took out three on Ethereum: one trades like a customer; one
   pays Binance only, so it is an address at Binance that CoinEx uses; one pays mostly Bitget Wallet, a service of its own name. Built in: 48 on Ethereum and 72 on Tron, Medium, three of them (NoOnes) Low because the wallet they follow from is.
   Huobi (HTX) changes its Tron wallet about every day, so its 57 carry the day they were read in use; such a list never keeps up.
   Two pairs share their wallets and are named together: "HitBTC or Changelly" and "AlphaPo or CoinsPaid". Held back: those on the
   study's own lists and three more on Tron whose second sign was thin.
7. **The same on Bitcoin, with a harder second sign.** There, shared deposit addresses alone are not enough: 153 right, 15 wrong on
   107 days, because small businesses move their own collecting address from one exchange to another. With the second sign, the address is itself emptied
   whole into the company's named wallets, 47 were right and 1 wrong on days not opened before (test 45, line: 1 in 25; the one is
   WazirX called Binance). So the label says "at the service", and the note that it may be a business customer's account. Of 36
   found, seven already had the same name and ten were left out after their payments were read. Of the 19 left, seven more were
   taken back the same day: on 60 more days they look like small services' own wallets that pay into an account at Binance or
   Bybit (one so called was Quidax's own hot wallet). So the second sign is weaker than the test said, and a third is asked:
   the address is spent in one transaction together with three or more other addresses of the exchange and of no other company
   (test 46, 83 days not opened before: 777 right, none wrong, silent on all 108 wallets of other services that pay into the
   exchange). Being paid by an exchange's named wallets is no such sign: 38 right, 23 wrong. 12 are built in: six with the third
   sign, Medium, and six without it, Low, so they never end a trace.
8. **Eleven names read on Arkham Intelligence's public pages** the same day are in `named-wallets-reported`, each with what the
   ledger shows beside it. For Crypto.com, Belqi.net and Quidax's two wallets the ledger supports the name; for the others
   (Okpay, Crypto Bot, Lemon Cash, YoBit, Robinhood, Cobo, B2C2) it only fits the kind of wallet, and the note says so.
9. **Payment settings alone name nobody, not even at Low.** A Tron wallet called Gate for its settings was Okpay's payout wallet:
   337 of the last 338 million dollars it received came from Okpay's collecting wallets. Gate pays withdrawals out of its
   customers' deposit addresses, so a company that receives them looks like Gate. All 25 names with that one ground were read
   again on 2026-12-26. Seven are out (Gate two, OKX two, Bitget, Coinbase and Nexo one each). Eighteen of Upbit's stay and
   become Medium, because point 10 gives them a second sign.
10. **Upbit's ether paying wallets come in groups.** One wallet of the old group opens 20 to 100 new ones within minutes, each with
   the same tiny sum for fees. The new group takes over within a day, and the old one falls silent. Followed back by the openers:
   2023-04-10, 2023-09-06, 2024-01-04, 2024-06-01, 2024-10-01, 2025-11-27 and 2026-10-31. Why Upbit: the last two groups fill
   Upbit's one-coin wallets (one member paid 293 of them and no other company's kind); three members already carried Upbit's
   name, one of them by Etherscan's tag, and none another company's; one reserve wallet sent about 97 in 100 of its 1.24 million
   ether to the groups; and 97 of the 100 wallets of October 2024 paid for the last time on 2025-11-26, the day of Upbit's theft.
   A second check, made from other days and by another reading: of 9,414 addresses that paid 0.02 ether or more into the groups,
   25 had also paid a named company's wallet on another day, and all 25 paid Upbit's. That check took the groups as a whole; each
   wallet by itself was opened on its group's day and moved ether with others of its group.
   342 wallets and the reserve wallet are named, Medium. A wallet with fewer than 60 payees was left out (one). Point 12 is
   the rule for other exchanges.
11. **Thirty-nine more moved Tron wallets**, by point 6's rule: HTX 26 (each with the day it was read in use), Okpay 7, BitoPro and
   Crypto Bot 2 each, WestWallet and MaskEX 1 each; Crypto Bot's and MaskEX's Low. On 98 weekly days the rule was right 194
   times and never wrong.
12. **Wallets that get the same small sum together.** One address sends the very same sum of ether to five or more addresses within
   minutes, those are at least half of what it sends then, and two or more of them already carry one company's name: the others
   are that company's too. Written down first, then run once on senders not looked at before: 364 names right and 2 wrong, over
   15 companies and 43 groups. The two wrong ones are one group whose names differ, where the rule stays silent in use. It finds
   830 wallets without a name; only those with a second sign are built in, coins moved directly between them and another wallet
   of the company: 108 on Ethereum (HitBTC 42, Bithumb 21, Bidesk 21, OKX 16, GMO Coin 4, Voyager 2, Kraken 1, HTX 1), Medium.
   Each one's newest payments were read once more from another source before they went in; OKX's turned out to be customers'
   deposit addresses and Bithumb's wallets for one coin each.
   The study then read 240 days for the second sign and found 242 more. 240 are built in after the same reading: Bithumb 92,
   OKX 76, Kraken 26, Bidesk 22, HitBTC 16, Upbit 4, HTX 2, GMO Coin 2. Two said to be MaskEX's stay out: each took one real
   payment from it and passed it on. Three more Bithumb wallets went in beside them, one opened by a Bithumb wallet with
   6,767 ether, one opened by that one, and one that trades a coin both ways with a Bithumb wallet on most days read.
13. **Twelve more Bitcoin addresses by point 7's third sign** (spent together with three or more addresses of one company and with
   no other's): Binance 3, Coinbase 3, Gate 2, Bitvavo, Deribit, Belqi.net and bitFlyer one each. Names a person read on public
   pages the same evening agree for the six of Binance and Coinbase.
14. **Wallets that addresses are emptied into right after their fee was paid.** Before a company empties a deposit address on
   Ethereum it sends that address ether for the network fee. A wallet that five or more different addresses pay, right after a
   named wallet of one company paid their fee, is that company's too (test 51: 297 right, none wrong, 14 companies; an earlier
   form that counted one address once a day missed its bar with 4 wrong in 145). Ten built in, Medium: Upbit 4, Bithumb 3,
   Paxos, BingX and Bitget one each.
15. **Wallets that pay those fees.** The same seen from the other side, a wallet whose paid addresses then pay one company, missed
   its bar of one wrong in 100 (120 right, 2 wrong). So it names nobody alone: of 70 found, the 37 are built in where also (a) wallets that
   carry the company's name sent ether straight to it, half of all it got or five ether and more than any other company sent, and
   (b) five or more of up to eight addresses it had paid were read and had sent coins to the company's named wallets. Nine of them
   follow from a third party's name and stand in the `-reported` pack; BetFury's is Low, as the wallet that filled it is.
   The other 33 stay out.
16. **Two of Etherscan's tags corrected by the same reading.** One wallet tagged Binance is filled by Binance US and pays the fees
   of addresses that pay Binance US; one tagged CoinDCX is filled by CoinW and pays those of CoinW's.
17. **The wallets behind the fee payers, followed one step back.** RedotPay's payout wallet is filled by its own named wallets, 90 of
   every 100 dollars, and pays thousands of addresses; Shuffle.com's main wallet moves millions both ways with its named one and
   fills the wallet that pays its deposit addresses' fees, which with that second sign is named too. Four addresses that RedotPay's
   wallets pay and that are emptied into Binance or Circle are said as deposit addresses there, never as RedotPay's own. A trading
   firm's wallet that also fills RedotPay's fee payers names nobody, so those six stay out.
18. **Payout wallets that one company fills, on Ethereum.** On wallets that already had a name the sign was right for 285 of 290
   (120 windows of two days, 2020 to 2026). Most misses were filled by a firm that keeps money for others, so a second sign is asked:
   two or more named wallets of the company fill it, or it pays back into one. Of 23 read again payment by payment, 17 are in.
   Independent Reserve's came in once its payer was known: hundreds of the same deposit addresses pay that wallet and the two named
   ones, most of them in one rare form of address. Three older collecting wallets follow from the same reading. Five stay out, because
   unnamed wallets, or another service's, filled them too.
19. **A test payment on the day a wallet opens.** An address whose first payment goes back, the same day, to the named wallet that
   had just filled it belonged to that company in all 650 cases that already had a name (46 companies, 2016 to 2026). Among unnamed
   wallets it is weaker: customers send a similar sum back too. So the sum back must be small beside what stays, and the wallet must go
   on dealing with the company's named wallets. Of 28 read payment by payment, 24 are in: Upbit 13, Bithumb 2, and one each of OTCBTC,
   BTSE, Bit-Z, Bilaxy, Blockchain.com and Rapira; YouHodler 2, which share its private deposit address at Binance; and one of Kuna, Low
   with the wallet it pays, because a broker or large customer of Kuna could look the same. Four stay out, most because exchanges or
   unnamed wallets filled them as much.
20. **A new wallet that takes over an old one's payees.** Companies change wallets. Where a named wallet stops paying a private payee
   and an unnamed one starts within days, for two payees or more, the new one belonged to the same company in all 79 cases that
   already had a name (rule frozen before the count). Alone it is not enough: one customer who changed exchange looked the same. So a
   second sign is asked: other payers or payees shared with the old wallet, or money straight between it and the company. 17 are in,
   three of them Low; three stay out. No payee is named or listed: they are private people.
21. **One exchange's collecting wallets, each followed by the next: Garantex on Ethereum.** From late 2022 until it was shut down on
   6 March 2025 it changed its collecting wallet every few days. The row was grown from the 26 wallets a US complaint lists: the next
   wallet is the one the same customers pay. Kept are 433 wallets with two signs or more. Medium where (A) 5 or more and 10 in 100 or more of its payers
   also paid another wallet of the row and (C) money was passed on between the two through one-use addresses: the two came together in 3 of
   6,503 ten-day readings of other companies' wallets. Medium too where 20 or more and 25 in 100 or more were shared (10 of the 6,503),
   it worked 60 days or less, and its first ether or its payout wallet ties it to the row; those last ties were not measured. The rest are Low, as
   are three earlier main wallets. 29 payout wallets are in, Low where under 75 in 100 of their money came from the row.
   This was no frozen test: the rule was shaped on the same row. What it had not been shown is three wallets the US sanctions list
   added in August 2025, the only ones of its new addresses there that collect deposits; it found all three, one with a single sign.
   54 more wallets stay out. No customer is named or listed.
22. **A collecting wallet named by who pays its depositors' fees, on Ethereum.** One address of a company gives its one-use deposit
   addresses the ether they need, so the wallet they are emptied into collects for that company, also where that wallet is an account
   at another exchange. On 98 single days, 2020 to 2026, the sign was right for all 124 wallets that already had a name (counted once, not
   frozen beforehand). Payers of fees that also pay customers are left out, and so is a wallet whose payers
   were sent dollars by the fee payer itself: those are withdrawals, not deposit addresses (four names were taken out again). 40 are in: Medium where one address paid for 40 in 100 or
   more of the payers, otherwise Low. Fifteen are a company's own address at another one (SimpleSwap at Binance and KuCoin, WazirX and
   Voyager at Binance, BitoPro at FTX); the label names the company the customers dealt with and says where the address is. Four are
   Garantex's of 2020 and 2021, which raises its earlier main wallet to Medium: it paid the fees of all four. Read the other way, from a named
   collecting wallet to who pays its depositors' fees (81 of 81 right), five fee payers are in too (Pionex, Bitunix, BloFin,
   Brasil Bitcoin and, Low, NanoGPT).
23. **Busy deposit addresses at exchanges.** 20 or more addresses pay it in a day, and on every day read, two or more, 95 in 100 or more
   of the money goes on to one company's wallet. A frozen test on new days found 35 at the right company and one that was another firm's
   account there, too few cases for the 100 it asked, so it did **not** pass as a sign of ownership. It is therefore used only for what
   the money itself shows: "busy deposit address at X", with the note that it may be another company's account. 221 are in, two of them
   Low because the wallet they pay has only a likely name.
24. **15 more around named wallets**, each with its partners read: two or more signs, or everything it got sent on to the company's hot wallet. The
   latter can also be a customer's deposit address, and the label says so. Five are Low. Trading desks that deal with several of these companies stay unnamed.
25. **Wallets that empty the same one-use deposit addresses, on Ethereum.** Such an address belongs to one company, so two wallets that both
   empty it are that company's, one often taking over from the other. Three or more shared addresses are asked. Of the wallets that already had
   a name, 43 pairs at 19 companies share some and none joins two companies (every day from 30 October 2020 to the end of 2025, counted once).
   A frozen test, run once on 1,386 days not read before (2018 to October 2020, and 2026 without 10 to 12 December), named 27 wallets of 11
   companies right and none wrong; it brought 11 more names (WhiteBIT, Tapbit, YouHodler, AlphaPo or CoinsPaid, Bidesk; three Low). 45 more of Garantex are in at Medium, where a tenth or more of the payers paid its
   named wallets too; no wallet of 84 other companies shares even one such address with it. 18 of other companies are in, eight of them Low
   for few shared addresses, a named wallet that is itself Low, or a swap service.
   **Limit:** the sign is not for swap or bridge services. They send ether to their own users, who then look like deposit addresses: it joins
   a wallet of Relay with one of Layerswap (3 shared addresses), the one wrong pair known.
26. **Deposit addresses at Bullish, on Bitcoin.** Bullish spends up to dozens of its customers' deposit addresses in one transaction, most often
   into the hot wallet a third party's page names. 91 were found from four of them: 22 spent together in two or more payments are Medium, 69 seen once
   are Low. The labels say "customer deposit address"; whose account it is stays unsaid. Six wallets spent two or more times with Flow Traders' are in
   too; 29 seen once are left out, since they could be a partner's.
27. **FalconX on Bitcoin, and a wrong CoinW.** DefiLlama's list puts bc1q42kvqt0e3f27qhd2ucnprarl5ywpuj7tu0h9v2 among CoinW's wallets. The ledger shows a
   dealer's main wallet: 3,521 bitcoin from only 31 addresses in a day, 75 payments out to large desks, no dealings with CoinW's other wallets, and all the
   money of the wallet a third party's page names FalconX. It is named FalconX now. 155 addresses whose money goes only there, or back to that
   wallet, are its deposit addresses: Medium on two or more days or shared spends, 11 Low. 86 seen once and never spent with it are left
   out: each could be a customer's own wallet.
28. **LMAX Digital and Cumberland DRW on Bitcoin.** Addresses spent together with a wallet a third party's page names, in transactions of up to 40 inputs,
   and with the wallets so found. LMAX Digital: 72, Medium where three or more of the group were spent with it (68). Cumberland DRW: 42 Medium, spent with
   the named wallet twice or more; 19 Low, spent with three or more of the group; the rest are left out.
   One wallet that received only from BIT.com is Low, "possibly". On Ethereum LMAX Digital's deposit
   contracts keep their owner in their own storage: 21 of 24 payers read name the same wallet, which is therefore the exchange's
   (Medium); the 27 such contracts read so far are its deposit addresses.
29. **Listed persons' deposit addresses.** Of the 444 addresses the United States' sanctions list gives for persons, 72 (of 39 of
   its 77 persons) are deposit addresses at a service: 51 on Bitcoin, 8 on Ethereum, 13 on Tron. 50 of the 51 Bitcoin ones were
   spent in one transaction with ten or more addresses the built-in packs name as that service's; the others pay out to the
   service's own wallet only. Each has its service's label beside the listing, 67 Medium and 5 Low (few payments read).
   What a trace does with them is ADR-0165.
30. **78 more wallets, from the study's tests.** 27 on Ethereum (26 of Garantex, one of BVNK), 49 on Tron, and two at Low (UPay, VIR8),
   whose sign is one owner's keys on two chains, which no test covers yet. Names whose test still runs are held back.
31. **1win on Ethereum.** The owner read the name of one wallet on a public page (`named-wallets-reported`). A second gives gas to and
   empties the same 1,631 one-use deposit addresses, point 25's sign, and began the day the first stopped: Medium.
32. **Bitmain on Bitcoin.** 302 addresses: the wallet that collects the company's payments, its cold storage and the addresses spent
   together with it. AntPool paid one of them 7,850 BTC in 27 payments and HashNest another 4,930 BTC in 16, both Bitmain's
   businesses. What was looked for against it, a customer's address at an exchange, is ruled out by where the money goes: about
   415,000 BTC to 134 receivers, five of them under 10 BTC, mostly to exchanges. Medium.
33. **Four single wallets.** Kraken's that pays ether into staking, two customers' addresses at Binance, and the wallet AntPool
   paid its miners from in 2017. 27 more names from the same search had no proof on the ledger and are left out.
34. **Bitbank, Bittrex and B2C2 on Bitcoin.** Bitbank stopped withdrawals for three days in August 2026 and said when. Ten wallets
   emptied themselves in the hour after, paid nobody until the hour it opened again, and are its hot wallets. The wallet they emptied
   into collects customers' deposits: 5,887 deposit addresses paid it, or the one before it, and nothing else in that payment. 35 of
   them were read again and led to three earlier collecting wallets, five in a row since 2018 whose months do not overlap. Bittrex's
   wallet for coins of the Omni layer gave Tether 69.2 million USDT on the day of Bittrex's announced move to Ethereum; 2,399
   addresses spent together with it are its deposit addresses. B2C2: a wallet that got 1,788 of its 2,530 BTC from B2C2's named
   wallets, and 62 addresses spent together with it. All Medium.
35. **1xBet on Ethereum.** Fourteen wallets took over from each other, 2021 to 2025, and empty the same 3,838 one-use deposit
   addresses (point 25's sign). Six of them are tagged 1xBet in public and none otherwise. Ten are named here, Medium; the other
   four come with the weekly refresh.
36. **Indodax on Tron.** Its reserve wallet, whose whole life was read, and four wallets used before the end of 2022, which handed
   what they held to the wallets named already. Three deposit addresses at Binance and Poloniex that only Indodax pays into are
   labelled as those exchanges'. All Medium.
37. **SoFi's payout wallet on Ethereum.** All but about 2% of what came into it in four months came from SoFi's hot wallet, and it
   pays hundreds of addresses a day. Medium.
38. **Kraken's Bitcoin payout wallets since April 2026.** Kraken changes the wallet it pays customers from several times a day, and
   each wallet hands its change to the next. 866 of them are named "payout wallet, in use for hours", Medium: 593 are paid directly by
   Kraken's collecting wallet, 273 stand between two others of a row. The 164 with one neighbour only stay unnamed. A sample of
   20, read again on another source, agreed.
39. **SoFi's collecting wallet on Ethereum**, by where its money goes and by who pays in and is paid out: 20 in 100 of its payers are
   also paid by SoFi's payout wallet, where the next best of 379 other wallets reaches 2 in 100. Medium.
40. **Luno's Bitcoin wallets of 2019 and 2020.** Two wallets that gather deposits from hundreds of addresses named Luno, and the three
   payout wallets they fill in equal halves; when two of those stopped in November 2020, what they held went to wallets already named
   Luno. All Medium.
41. **Bitcoin wallets kept at Coinbase (custody).** One address lends these wallets a little bitcoin for a payment's fee and they pay
   it back. The sign passed a test fixed beforehand; every day from 10 March 2025 to 23 December 2026 was read, and only wallets tied
   both ways are taken: 6,472, Medium, "wallet kept at Coinbase (custody)", with the warning that the bitcoin may be a client's, such as
   a fund or another exchange. 88 more had a name and keep it; all of them fit. The helper and the wallets that refill one payout wallet
   stand as groups of their own. Eleven read again on another source agreed.
42. **The same people pay in and get paid.** On Ethereum, the people who pay in to a company's collecting wallet are paid by its payout
   wallet: right for 29 of 30 pairs in a test fixed beforehand; the miss was a payment processor. With a second sign from the money's own
   way it names seven wallets of Newton, HTX and Paxos, Medium; alone it names one of Bit2Me and one of Metawin, Low.
