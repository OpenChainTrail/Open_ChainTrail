# What single rules did when they were tried

> **Part of [TRACING.md](../TRACING.md).** These counts are not error rates: most rest on a few companies, or on
> sources that agree with themselves, and each part says what it does not show. The measured error rates are in
> [ERROR_RATES.md](ERROR_RATES.md).

## §2 Several payments in one trace

**Measured** on Bitcoin (ADR-0178; the pass line fixed before). The payments into 40 wallets, 24 of them listed as thieves', scammers' or the like and 16 ordinary
ones, were each read alone at up to 300 transactions, then traced together from those readings in groups of five and of twenty. The share of the money that
stopped because the trace had read all it may:

| Transactions more for each further payment | 5 payments (8 groups) | 20 payments (2 groups) |
|---|---|---|
| none: 100 in all, as before | 5.7% | 22.8% |
| 10 | 3.9% | 2.5% |
| 25 | 2.1% | 0% |
| 50 | 0% | 0% |

The line: under 1% on average, and more than 5% in at most one group of ten. So 50. The middle trace of five payments read 86 transactions either way, the longest 287.
On the shorter traces of the names test 74 payments together lost 64% of the money to the limit, and 10 more each was enough. On the other chains only such short traces
were tried: 30 payments lost nothing on Tron and 8% on Ethereum, and 5 addresses more for each was enough. 15 were taken, because a scam wallet's own trace reads more.

## §3.3a Deposit addresses by where they are emptied

**Measured** (ADR-0195), rule and pass marks written down before the weeks were drawn:
- *Some of the payments out go to a wallet with a High label.* 24 random weeks, 2019 to 2026: 300,789 right, 16 wrong; without the largest company 120,949 and 16. Seven companies.
- *A busy address that hands everything on to its company's account elsewhere,* judged by High labels only: 992 right, 0 wrong, all of them one company's. A first test,
  judged by Medium labels too, did not pass (275 wrong): those labels were wrong about three wallets.
- *A busy address swept with others* (ADR-0201), 28 unseen spans, 2014 to 2026: 20,693 right and 4 wrong, 177 companies; the form in the app 17,088 and 0, by names from outside the ledger alone 7,673 and 0. Of 25,791 busy
  wallets that get their own change back the app's form can name none.
- *Tried and left out:* the one before with any High label of an exchange in place of such an account (4 right, 20 wrong).

## §3.3b The wallet that spent the coin

**Measured** on stored transactions of labelled addresses, one address hidden and named by the one paid
back to, where no list names both: the same holder in all 286 cases, and in all 69 of them that remain
without the packs that rest on shared spends (copies of one list count as one). They are services' own
payments, not sales. The signs of several parties leave out 3 more, all right. The sign not asked would
have left out 155 of the 286: a wallet that gathers coins often gets more back at one address than that
address put in.

## §3.4b A wallet that pays many people in batches

**Measured**, on days the rules were not made on:
- *One wallet?* Of the links between two batches of labelled companies on 40 days from 2017 to 2026, 25,019 joined the same
  company and 13 two different ones (64 companies). Where the change went to a new address, 4,266 and 13. The rule tested had
  a second way to link (another address type, within 3 hours at nearly the same fee rate), with 77 right and 18 wrong. It was
  left out after that test was seen, so these counts are of the part kept, not of a test of its own.
- *A company's?* On 24 days the guard kept 823 of 825 runs of 19 labelled companies, and held back 436 of 7,344 runs of
  wallets nobody names: about 6 in 100 look like one person dividing their own money.
- *Whose name?* On the days the rule was made on, a name on a later coin was right 5,167 times and wrong 25 times. That is not an
  independent test.
- *Whose name, by the payment that ends the run?* 150 right and 0 wrong, over 15 companies, on 54 unseen spans of three days, the rule written
  down before. The first 36 spans gave 79 cases where 80 were asked for, so 18 more were read, the rule unchanged. Two companies
  are half of the 150 and only 1 is Coinbase's, though it would name Coinbase most often after Kraken. Most labels on both sides
  rest on shared spends themselves; only 3 cases are free of that, all right. Any such payment, without the conditions: 581 right, 319 wrong.

## §3.4c The change comes home

**Measured**, rule and pass marks written down before the days were drawn (ADR-0181):
- *Whose wallet?* 27 unseen spans of three days, 2018 to 2026: 11,311 payers of labelled companies named right, 13 wrong. Without Coinbase 2,089 and 8, over 35
  companies. By names from outside the ledger alone 410 and 11.
- *With how many other payers beside it,* without Coinbase: 3 or more, 989 right and 3 wrong; 1 or 2, 1,171 and 5. Both are Medium.
- *A person's own wallet?* Told by a sign (an address that gets the change of its own payment back): 4,874 on 24 other spans, none named (at most 0.06%). Companies on the same
  days: 7,989 right, 7 wrong; without Coinbase 926 and 5. Two checks before failed narrowly, and each made the rule stricter; the counts above are from before that.
- *The longer run and the two new starts* (ADR-0195), 120 unseen spans: 1,642 right and 1 wrong; moved first 13,472 and 6; spent beside 144 and 0; none of 3,650 payments out of people's own wallets named.
- *Round payments* (ADR-0198), 40 unseen spans, 2014 to 2026: 3,810 right and 10 wrong, over 139 companies; without Coinbase 3,024 and 8; by names from outside the ledger alone 2,401 and 3. None of 1,416 payments out of people's own
  wallets named.
- *By the fee rate* (ADR-0198), 24 other unseen spans: 3,015 right and 16 wrong, 82 companies; without Coinbase 1,846 and 14; by names from outside the ledger alone 1,587 and 12. None of 6,249 payments out of people's own wallets named.
- *Tried and left out:* a change that keeps its old address type (24 right, 107 wrong), an address used before, every day before 2018; one customer paid an uneven amount, without asking for the fee rate: at best 658 right and 39 wrong.

## §3.5 Are these wallets connected

**Measured** on 52 whole days of the Bitcoin chain from 2013 to 2026, on pairs of addresses that labels of other
sources name (labels this project derived are left out): how many pairs had one owner and how many two.

| Sign | One owner | Two owners |
|---|---|---|
| Spent together, after leaving out purchases and CoinJoins | 427 | 6 |
| Emptied together, into an address with at most 20 transactions that day | 291 | 2 |
| Emptied together, at most 100 that day | 12,339 | 6 |
| Handed back in the same block | 5 | 0 |
| Money both ways | 304 | 1 |
| One paid the other, one way | 2,103 | 977 |
| Paid the same quiet address on one day | 9,516 | 298 |
| Paid by the same quiet address on one day | 20,589 | 21,684 |

The days show an address's activity that day, not its whole history, so "quiet" was measured by the day's count. Most
labelled addresses belong to exchanges, whose wallets move in ways a person's do not, so these counts are no error rate
for two people's wallets and are not among the measured error rates. "Handed back" rests on few pairs and "money both
ways" on wallets of services: the first is kept at Medium, the second at Low. A separate check on 24 groups of addresses
with a known answer (12 mixing two owners, 12 of strangers) joined no two owners; it joined the owner's own addresses in 5.
Looking further out was tried on those sets again and on 24 new ones, each of three addresses of two owners, with labels off
(35 sets of two owners, 12 of strangers): 11 groups were found, 4 of them only by looking further out, and none joined two
owners. Of the pairs with one owner in the first sets it joined 12 of 66, against 6 before; of the new ones 5 of 142.
Among the other wallets it listed, 479 carry a label of the same owner and 3 of another. Most wallets of one
owner still show no such way.
That is the price of these rules: most real links between wallets leave no such sign.
These counts and sets were read before the rules of 2026-12-24 (deposits of two traders, one shared transaction Medium, the
half of all payments a wave must make up), which only take signs away or lower them. Why that half: of 691 quiet addresses that
labels give to scams, ransoms and one forfeiture case, 17 were paid within an hour by wallets emptied into them, 85 pairs
that would have been joined with nothing known to connect them. At 16 of the 17 those payments were less than a third of all the address got; the
last, at half, still passes. The limit was chosen on these addresses, so they do not measure its error. Since a further addendum of that day the
sign joins nobody alone, whatever that share.

## §3.8 A swap networks vault

**Measured** (test 34 of the linking study; the rule was fixed before December 2026 was read, and judged once on 1 to 24
December over whole days of payments, not single pages): of the 18 vaults the two networks' own nodes listed on 13 and 20
December, 14 were found and given the right network, none the wrong one; the other 4 had closed. On one page of the newest 25
transactions the ten payments stand there about four times in five, so about one vault in five stays unnamed. A line of 5 was not tested and is not used.

The number a vault states was judged in test 40, fixed first, on 984 days not read before: it agreed with the name known from other signs for 1,417 vaults and with none it
disagreed (1,411 of them THORChain's; the test had asked for 30 of Maya's and had 6). On 26 December 2026 the rule read the newest page of all
94 vaults of Maya in the study's list and of 100 drawn from THORChain's, without any label: 104 kept the ten payments, 100 were given the right network,
none the wrong one, 4 none. Of four vaults of test networks none was given a name.

## §4 How far a trace goes on Tron

**The step limit (8).** The app's own engine and labels, USDT, 158 wallets (124 of them scams or seized), the pass line fixed before they were read: at 5, 8, 12,
16 and 24 steps a named exchange held 12.5, 12.6, 12.6, 12.6 and 12.6% of the listed wallets' money. Under 1% of it was stopped by the limit, and 120 addresses
read instead of 60 found nothing more. So 8 stays there. Bitcoin is below; Ethereum is not measured.

**The busy-wallet stop (1,000 payments)** is what ends most traces: four fifths of the scam wallets' money, most of it at wallets with fewer than 10,000. A first look,
with no pass line: stopping at 10,000 instead raised the money at a named exchange from 13 to 24% (29 wallets) and took up to 20 minutes a trace. But of
20 known services with 1,000 to 10,000 payments whose own name was taken out, 5 were followed on to another exchange's name. So the limit stays until a
sign tells a service's wallet from a person's; "Trace onward" goes past one by hand.

## §4 How far a trace goes on Bitcoin

**Measured** (ADR-0178; samples and pass lines fixed before). 200 wallets, 120 of them named in papers on thefts, scams, ransoms and sanctions and 80 ordinary ones, each
traced forward from the largest payment into it, with the steps and the transactions read as given. Each trace counts the same. "Wrong name": the largest exchange of a
trace was taken out of the labels (123 traces), and the money counted that then ended at another one.

| Forward | 8 steps, 100 transactions | 12, 150 | 16, 200 | 24, 300 |
|---|---|---|---|---|
| Money at a named exchange | 43.7% | 46.4% | 47.3% | 48.3% |
| the same, the 120 listed wallets | 35.6% | 39.1% | 40.2% | 41.8% |
| Stopped by the number of steps | 13.1% | 7.2% | 5.2% | 3.2% |
| Wrong name | 7.4% | 8.1% | 8.3% | 8.4% |
| Questions asked: median, nine of ten under | 30, 204 | 31, 319 | 31, 408 | 31, 522 |

The limits were taken in order, each against the one before it: a gain of 1 point, or of 5 among the traces a limit stopped, wrong names up by at most a third of the gain,
ordinary wallets not worse, no more than half again the questions. 12 passed. 16 gained 0.8 points (2.4 among those stopped) and did not. All 149 Bitcoin cases of the
names test are judged the same at every one of them.

**Back**, 67 of the same wallets: 12 steps instead of 8 brought the money from a named exchange from 37.1 to 39.4%. Over the 37 traces read again without their exchange's
name that gain was 3.9 points, and wrong names went from 2.8 to 4.3%, more than a third of it. So traces back keep 8 steps and 100 transactions.

**Ethereum, a first look** (the pass lines fixed before): USDT and USDC from 21 wallets named in cases, of the 40 planned, because the reading allowed for it ended there. The 8 steps
stopped 4 of the traces and 1.4% of the money; at 12 steps nothing was stopped and no more money reached a named exchange (14.5% at both). None met the 60 address
histories. So the limits stay. In 2 of the 21 an address with more than 2,000 movements of ETH was not followed, 5.1% of the money.

## §4.7 On Tron and Ethereum

**Measured** (ADR-0100; `crates/ct-verify/tests/named_service.rs` recomputes it offline from
`tests/named_service/tron.json.gz`: Tron, USDT, read 2026-12-21 and 2026-12-22 through the
app's reader, labels as built in then, the wallet's own label never looked at). The rule
was fixed before the first two rows were read:

| Wallets | Source of the truth | Read | Named as the source says | Named otherwise | Not named |
|---|---|---|---|---|---|
| Deposit addresses at Binance, OKX, KuCoin or Kraken | court orders and filings (`list-025`, `list-023`) | 27 | 26 | 0 | 1 (two payments out) |
| A party's own wallets | court records of defendant property; public theft notes | 40 (12 with three payments out or more) | n/a | 0 | 40 |
| Busy wallets exchanges list as their own | the exchanges' own lists | 69 | 5 | 0 | 64 |
| Busy wallets a sanctions list, a court record or a bridge names as another party's | those sources | 67 | n/a | 7, not decided (below) | 60 |

What the table does not show: 23 of the 27 deposit addresses carry a label that was admitted
by a ledger test of the same kind (ADR-0044, addendum of 2026-12-14: every payment on the
newest page goes to the exchange's published wallets), so for them the row shows that the
oldest page agrees with the newest, not an independent confirmation; the 4 others were not
admitted so (3 named, 1 not). The 7 busy wallets named in the last row are addresses a
sanctions list gives for a person, each with all of its 22 to 95 payments on the page (one
with 81 of 84) going to one exchange's listed wallets (Binance 4, OKX, Bybit and KuCoin 1 each): the list
says whose funds they are and not where the address is held, so they are neither right nor
wrong here, and the note's words fit both. The third row says how seldom the note speaks at
an exchange's own busy wallets: most pay their customers, whom no label names. One entity's
practice dominates each row, so no rate is printed (ADR-0035 B.3), and the rows are not among
the measured error rates below.

**Measured on Ethereum** (ADR-0100, addendum of 2026-12-22; the same test recomputes it from
`tests/named_service/ethereum.json.gz`: the first page of the ether history and of the USDT
history of each address, read 2026-12-22 through the app's reader, labels as built in that
day, the address's own label never looked at; the addresses were drawn by a hash before any
was read, and the rule's numbers were fixed on Tron before):

| Wallets | Source of the truth | Read | With three payments out or more | Named as the source says | Named otherwise |
|---|---|---|---|---|---|
| Addresses whose tag has the word "deposit" (Binance 40, Bitget 40, seven more services 9), ether | the label (`list-037`) | 89 | 52 | 20 | 0 |
| The same addresses, USDT | the same | 89 | 10 | 10 | 0 |
| Other parties' wallets, ether and USDT | sanctions lists, court records, notices, public theft notes | 151 pages of 78 addresses | 54 | n/a | 7, not decided (below) |

The 30 named are Bitget's (22) and Binance's (8): two exchanges' practice, so no rate is
printed. The 32 ether pages with three payments out that are not named are 8 paying wallets
of exchanges that carry a deposit tag (they pay customers no label names) and 24 Bitget
deposit addresses with fewer than three payments to Bitget's labelled wallet (nearly all
of the amount went there; their other payments, of small amounts, went to addresses no
label names). Compared
letter for letter, as the rule was first built, the 8 Binance addresses were not named: a
third party's tags call Binance's wallets "Binance 14", the exchange's own list "Binance".
The 7 named among other parties are four addresses a sanctions list gives (three of them on
both assets), each with all of its 17 to 467 payments on the page going to Binance's listed
wallets: neither right nor wrong, as on Tron. Of the two busy addresses among the sampled
payments' recipients that no label names, one is named (154 of 154 ether payments and 904
of 904 USDT payments to Binance's listed wallets); nothing states its holder. Busy deposit
addresses whose holder a source states independently are not in the sample (the eight busy
tagged ones are paying wallets), so on Ethereum, as on Tron, what is measured is the rule on
deposit addresses of every size, and the note is said at the busy ones.

## §4.7 On Bitcoin

Measured on 849 addresses whose holder a built-in label states, drawn per pack in the order of SHA-256 of the
address, each with its newest page read once from mempool.space on 2026-12-22, no pack that names the address
counted among the labels of what it pays (`tests/named_service/bitcoin-pays-into.json.gz`, recomputed by
`tests/named_service.rs`):

| Addresses | Read | Named as the source says | Named otherwise | Not named |
|---|---|---|---|---|
| An exchange's or a service's, by 9 packs | 568 | 70 | 0 | 498 |
| Other parties' (sanctions lists, ransomware and scam sets, court records of a party's property, mining pools, theft notes) | 281 | n/a | 4, not decided (below) | 277 |

What the table does not show: of the 70, 39 are court-named deposit addresses admitted to their pack by a
ledger test of this kind and 24 were found by being spent together with a published wallet, so 63 show that
the lists agree with themselves; 7 come from sources that rest on neither (4 of `list-023`, 3
of the deposit addresses that were *not* admitted). The 4 named in the second row are three addresses a
sanctions list gives for a person and one from a forfeiture record, each paying its page into one exchange's
published wallets (Binance 3, KuCoin 1): the list says whose funds they were and not where the address is
held, so they are neither right nor wrong, and the note's words fit both. With every exchange label at Medium
or above counted, as on Tron, 82 were named and 2 of them otherwise, which is why only published wallets
count. No rate is printed, and the rows are not among the measured error rates below.

## §4.10 FixedFloat and SideShift

**Measured** (ADR-0134; `crates/ct-verify/tests/payout_match.rs` recomputes it offline from
`tests/payout_match/`). The rule and its numbers were fixed before these days (10 to 12 December 2026) were
read. "Wrong by chance, at most" is how often one is named for the same deposits moved to other
times of the day, when the true payment cannot be there. The last three columns are the deposits whose sender was
also paid by the service at that same address, so that the right one is known:

| Service | Deposits of $100 or more | Named | Wrong by chance, at most | Known: right | Known: wrong | Known: not named |
|---|---|---|---|---|---|---|
| FixedFloat, at 95% | 7,260 | 2,728 | 3.4% | 172 | 2 | 86 |
| FixedFloat, at 99% | 7,260 | 1,728 | 1.3% | 119 | 0 | 141 |
| SideShift, at 95% | 314 | 63 | 1.4% | 5 | 0 | 4 |
| SideShift, at 99% | 314 | 55 | 0.4% | 4 | 0 | 5 |

What the table does not show: people who swap back to their own address are not all customers, and the rates may
change. Where they do, payments stop fitting and fewer are named; the rule does not follow by itself. The rows
are not among the measured error rates below. The note is not in the trace's record and is not checked by
"Check secondary source"; a trace started at the payment out is checked like any other.

## §4.12 Bridgers

**Measured** (linking study, both rules fixed before the days were read). Backward, the rule above: 113 of 115 payments out right. Forward, with the
service's own median price of the day in place of the market's: the payment found for 279 of 289. The market's price is what this app can read, and its line, 10% below to
2.5% above, was set afterwards on those same days and then tested on others: on 17 and 18 December exactly one payment fitted for 255 of 263, on 19 and
20 December for 215 of 223. Payments that fit by chance were 0.3% on the second pair; the first pair missed its own line for chance, which was set wrongly (ADR-0147).

**On Tron** (rule and pass line fixed before the days were read; eight days from October 2024 to September 2026). A payment that fits came for 2,042 of 2,051 orders on
Ethereum and 1,838 of 1,875 on Tron, by chance for 1 and 0. Exactly one, which is what the app names: 1,917 and 1,808. An earlier test, which knew only one of the
two wallets on Ethereum, had found 69 of 2,026 (ADR-0177).

## §4.13 By who pays the fees

**Measured** by the linking study on days it had not opened before (10 to 12 December 2026, the
lenders and the gas payers together): 299,472 addresses named as the company they then paid, 38
otherwise. The corrected rule for the list (95% over all periods together) was tested on 18
further periods: 26 lenders right, none wrong. The 180 days, the 10 payees and the 2 periods are
choices that only make the rule quieter; they were not measured.

**Ends past the third** (ADR-0178; the pass line fixed before they were read). Until then this look and the one of §4.7 read only a trace's three largest ends. In the Tron
traces of §4, 257 ends without a name held 5% or more of the money. The two looks together named 1 of the 215 among the first three and 1 of the 42 after them. The line
was at least half as often, so every end of 5% or more is looked at now.

## §4.14 Relay

**Measured** (linking study; the rule and its pass line fixed before three days were read: 27 June, 7 and 29 November 2026; Ethereum, Arbitrum One and Base). 17,345 payments
had their number in a transaction on another of the three chains, never in two. Where both sums have a known worth, 10,439 of them, they agree in 98.8%. 11,561 went to
the payer's own address, 4,781 to somebody else's.

**The seconds looked through** were set on four days (those three and 15 December). Of the payouts to somebody else's address after a payment on Ethereum, 5% came more than 9 seconds
before its block, 50% within 3 seconds after it, 90% within 28, 95% within 35.

**The app itself**, live, on 36 payments of 7 and 29 November, 28 of them paid out on those chains, mostly to somebody else's address: the right
transaction for 27, and none for the last, which came after 38 seconds. The eight others have no payout there; the first try took one of them for its own payout, which
was put right before the second. 2 to 26 seconds each, and about 4,000 of the free month's 30 million units.

## §4.15 The payer's own address

**Measured** (linking study; rule, odds and pass line fixed before four days were read: 18 May 2025, 17 June, 30 July and 23 September 2026; Ethereum, Arbitrum One and Base).
Judged by the bridges' own numbers (Across, LayerZero), which the rule never reads; a payment whose number leads elsewhere counts as wrong.

| Said | Right | Wrong | At most wrong, at 95% certainty |
|---|---|---|---|
| "likely" (95% or more) | 9,224 | 18 | 0.3% |
| "possibly" (80% to 95%) | 1,428 | 50 | 4.3% |

"Likely" found 76% of the payments that did arrive at the payer's own address. The odds were learned on four other days (5 March, 12 August, 19 November and 15 December 2026).
**OP Mainnet**, rule and pass line fixed before anything there was read: of 632 payments whose number leads there, 377 right and 6 wrong as "likely" (at most 3.1% wrong). Of the
wrong answers of an earlier, wider test, 174 of the 191 that had truly gone there were put right or fell silent; of 369 right ones none was lost to it and 3 fell silent.
Live in the app, 12 of them: 6 named there as "likely", none elsewhere, nothing said for 6, four of them ether (what a contract pays out in ether is in no list there).

**More chains,** rule unchanged and pass line fixed before anything there was read, on payments whose bridge number leads there:

| Chain | Payments | "likely", right | wrong | At most wrong (95%) | "possibly", right / wrong |
|---|---|---|---|---|---|
| BNB Chain | 200 | 105 | 1 | 4.4% | 9 / 0 |
| Polygon | 200 | 85 | 0 | 3.5% | 9 / 2 |
| Avalanche | 166 | 58 | 0 | 5.0% | 49 / 0 |
| Linea | 195 | 97 | 2 | 6.2% | 11 / 0 |

Of 150 right answers elsewhere none was lost. Of 60 wrong ones that had truly gone to one of six new chains 42 still stood: reading more chains finds more and cures few old mistakes.
Unichain (51 right, 4 wrong) did not pass and Scroll (22 and 2) gave too few answers. Looked at one by one, all three sure wrong ones in ether on Unichain were the payer's own next transaction,
which the app leaves out and that reading had not. Read again that way on 343 payments not seen before: **Unichain 97 right, 0 wrong** (at most 3.0%), "possibly" 24 and 3, so it was added. Scroll: 11 right,
0 wrong on 74, too few to tell there.
Live in the app, 48 of them, twelve a chain: 26 found, 22 as "likely", none on another chain, nothing said for 22. About 7 seconds each.

**Ether that contracts pay, by the jump of the balance,** on payments in ether not seen before (pass line fixed first; on these chains nothing was said of nearly all of them until then):

| Chain | Payments | "likely", right | wrong | At most wrong (95%) | "possibly", right / wrong |
|---|---|---|---|---|---|
| Linea | 208 | 150 | 2 | 4.1% | 14 / 0 |
| Unichain | 172 | 141 | 0 | 2.1% | 22 / 0 |
| Arbitrum One | 200 | 136 | 1 | 3.4% | 23 / 0 |
| OP Mainnet | 198 | 141 | 2 | 4.3% | 9 / 1 |
| Scroll, one more day, all coins | 96 | 77 | 0 | 3.8% | 17 / 0 |
| Scroll, three other days, all coins | 530 | 282 | 1 | 1.7% | 134 / 1 |

On 50 payments to Scroll before that: 33 right, 0 wrong, fewer answers than asked for, so one more day was read, with the pass line fixed again.
Reading the payer's other payments as well gave 8,776 right and 13 wrong and found 73%: not worth the longer reading.

**Payments that leave OP Mainnet**, pass line fixed first, 360 payments into bridges on eight days, whatever chain they went to: "likely" 96 right, 1 wrong (at most 4.8%), "possibly" 41 and 2,
nothing said for 220. All three wrong ones are one trading robot that holds money on several chains.

**The app itself**, live, on 30 payments of 30 July and 23 September with a known answer: 22 right, 20 of them as "likely", none wrong, nothing said for 8. 2 to 8 seconds each, and about 1,600
of the free month's 30 million units.

## §4.16 Whose customer's deposit address

**Measured** with the app's own command (rule and pass line fixed before any of these 890 addresses of 24 to 27 December 2026 was read; no label of the address itself is looked at).

| Addresses | "likely" | "possibly" | Unknown | Not read |
|---|---|---|---|---|
| 370 known deposit addresses of 40 services | 256, all right | 24, all right | 87 | 3 |
| 33 services' own wallets | 3, all right | 0 | 30 | 0 |
| 187 private wallets, where any name is wrong | 0 | 1, wrong | 186 | 0 |
| 300 random receivers, answer not known | 88 | 26 | 185 | 1 |

"Likely": 259 right, none wrong, at most 1.2% wrong at 95% certainty; without the largest service 208 and none. Half the answers came within 1.5 seconds, 95% within 4. The one
wrong "possibly" had paid an exchange's bridge, which people pay from their own wallets; labels that say "bridge" were left out after the test. An outside list may have worked out
some of its deposit addresses the same way; the private wallets and the services' own do not have that weakness.

**Second version,** the same way, on 1,061 other addresses of 28 to 30 December 2026:

| Addresses | "likely" | "possibly" | Unknown | Not read |
|---|---|---|---|---|
| 361 known deposit addresses of 18 services | 307, all right | 5, all right | 46 | 3 |
| 100 exchanges' own wallets | 7, all right | 0 | 93 | 0 |
| 300 private wallets, where any name is wrong | 0 | 0 | 300 | 0 |
| 300 random receivers, answer not known | 100 | 0 | 199 | 1 |

"Likely": 314 right, none wrong, at most 1.0% wrong at 95% certainty. 24 of the 46 unknown are one closed swap service's, whose wallet has only a Low label.
The wallets only deposit addresses pay were counted on 14 to 20 December 2026: of 195 own wallets with 100 payers or more, 146 had 99% or more that paid nobody else; 145 are listed.

**On Arbitrum One and Base,** the same rule, on addresses of 20, 22 and 24 December 2026:

| | Arbitrum One | Base |
|---|---|---|
| "Likely", right | 69 | 68 |
| "Likely", wrong | 0 | 0 |
| Known deposit addresses named | 69 of 100 | 64 of 84 |
| Private wallets named | 0 of 100 | 0 of 100 |
| Random receivers answered | 14 of 100 | 7 of 100 |

None wrong of 137: at most 2.2% at 95% certainty.

**Third version,** the rule on 1,580 other addresses of 16 and 31 December 2026 (and 15 to 31 December for the private ones):

| Addresses | "likely" | "possibly" | Unknown |
|---|---|---|---|
| 232 known deposit addresses of 13 services | 214, all right | 10, all right | 8 |
| 698 more, of 123 services | 635, all right | 27, all right | 36 |
| 400 private wallets, 78 of which had paid a company's own wallet directly | 0 | 0 | 400 |
| 250 random receivers, answer not known | 101 | 3 | 146 |

"Likely" on the 232: none wrong of 214, at most 1.4% at 95% certainty. The 698 were found by whom they pay and confirmed by who pays their fees: partly the same sign, so they are
counted apart. Of the 99 known deposit addresses the two tests before had left unknown, 84 are named, all right; the rule was made on those.

On Tron (728 addresses of 2026): 206 of 247 known deposit addresses named, 204 "likely" and 2 "possibly", none wrong; none of 269 private wallets; 43 of 212 addresses drawn at random got a name. The silent ones pay a
collecting wallet without a name (20) or pay others too (19). In the app's own code 106 of 124 known ones named, none wrong, and none of 110 private wallets; half within 1.3 seconds, 95% within 1.8.

The third version in the app's own code on Ethereum, 407 addresses: 220 of 249 known ones named, one under the name of a payment firm that may hold the address there; none of 158 private wallets. Five were silent
because no ether or dollars had left them at all, only other tokens: put right. Half within 1.9 seconds, 95% within 8.6.

## §4.17 Whose own wallet

**Measured** on Ethereum (rule and pass line fixed before any of these 1,317 addresses was read; no label of the address itself is looked at).

| Addresses | "likely", right | wrong | Unknown |
|---|---|---|---|
| 673 own wallets of companies people hold an account at | 147 | 1 | 525, 334 of them with fewer than 10 payers |
| 344 own wallets of payment firms, gambling sites, wallet and swap services, bridges | 8 | 0 | 336 |
| 300 private wallets, where any name is wrong | 0 | 0 | 300 |

155 right, of 74 companies, and 1 wrong: at most 3.0% wrong at 95% certainty. By its payers alone 134 right and 1 wrong, by its own payments alone 55 and none; the two never
named different companies. The one wrong has only a label that leaves the company open.

**Money both ways with one exchange, whatever the number of payers,** on 1,634 other addresses:

| Addresses | Right | Wrong | Unknown |
|---|---|---|---|
| 976 own wallets of exchanges | 190 | 0 | 786 |
| 194 own wallets of other firms | 0 | 0 | 194 |
| 154 known deposit addresses (the company counts) | 5 | 0 | 149 |
| 200 private wallets, and 106 that had paid a company's own wallet directly | 0 | 0 | 306 |

190 right, of 69 companies, none wrong: at most 1.6%. Of them 122 have fewer than 10 payers, and 42 pay one address only.

**In the app's own code,** the wallets either test had named, those of its first run, 186 private ones and some other firms', 467 in all, read again: 189 named (36 of them as a customer's deposit address
by §4.16, though 32 are the company's own: the company is right, the role is not), none with another company's name, none of the private ones. Half the answers came within 3 seconds, 95% within 11.

On Arbitrum One 25 of 73 named, all right, 13 companies, none of 200 private wallets. On Base 14 of 46, all right, where the test had asked for 15; of 22 more from
other days 14, all right, and none of 200 more private wallets: switched on there too.
Asked for once more before it went in, on five other days: 6 of 20, all right, none of 200 private ones. In all on Base 34 of 88, none wrong, none of 600 private wallets.

Of those 28 on Base 14 were called a customer's deposit address. The service fills its own wallets, customers fill deposit addresses: of 923 known deposit addresses 20 got 10% or more of their
money from the service's own wallets, of 58 own wallets called deposit addresses 26 did. Those are now "an address of" the service.
