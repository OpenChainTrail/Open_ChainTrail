# Names, measured over whole traces

Written by `crates/ct-service/tests/names.rs` (`CT_WRITE_NAMES=1`, ADR-0154); do not edit by hand.

Each case is an address a document speaks of: a customer's deposit address at a named exchange, or a
wallet the document calls a person's own. A payment is followed as the app follows it, with its normal
settings and its labels, from one payment before that address. What the documents gave the labels is
switched off: every case's address, the court packs, and every list of this project's own that says it
rests on them. So a right name comes from the app's rules and its other labels.

How an answer is judged is in ADR-0154 and `tests/names/judge.rs`, and was fixed, with the list of
cases, before the first run. Since 2027-01-01 a company's account at another one ("Nexo's account at
Kraken") counts as that company's name (ADR-0196). These are counts of the cases in the list, not a forecast for your trace:
court papers speak of thefts and frauds in the United States, most of them through Binance. The group
"the ledger agreeing" flatters the app and stands apart: its addresses are in the label pack because
their payments go to the exchange's published wallets, which is close to what a trace looks for.

## New cases: how the app does on what it was not built on

The Bitcoin cases a court paper states from an exchange's records, further down, were used to find out why names were missing, and
the rules were then made better on them. Their result shows that nothing got lost since. It does not say how often the app is right.

These cases do. Each set was listed and sealed before the first was traced, and scored once, on that first run.

| New cases, Bitcoin | Cases | Right name | Wrong name | A name two companies share | No name | Not read |
|---|---|---|---|---|---|---|
| The company's own records, or said outright (ADR-0195) | 21 | 15 | 6 | 0 | 0 | 0 |
| A party's own tracing, in long lists (ADR-0195) | 34 | 25 | 0 | 3 | 5 | 1 |
| Papers not seen before (ADR-0201) | 9 | 3 | 5 | 0 | 0 | 1 |
| The same long lists again, other addresses (ADR-0201) | 20 | 20 | 0 | 0 | 0 | 0 |
| **All** | 84 | 63 | 11 | 3 | 5 | 2 |

- The long lists are likely the easy part: most of their addresses are at large exchanges.
- Six of the wrong names have one cause: the company spends a customer's deposit alone on one other customer, which looks like a person
  paying. The other five are one event: a swap service held a victim's coins for eight months and handed them to an account at Coinbase,
  which is what the app names.
- The first 55 were later used to make two more rules, so the app's better result on them today is not given here.

## The fixed list: has anything got worse?

Read from the chains 2026-12-27 to 2027-01-01: 299 of 324 cases.

## Payments into a named service

| Cases | Chain | Right name | Wrong name | No name | Not decided | "Possibly" the right one | "Possibly" another |
|---|---|---|---|---|---|---|---|
| Deposit addresses a court paper states from the exchange's records | Bitcoin, used to improve the rules | 41 | 0 | 0 | 0 | 0 | 0 |
| Deposit addresses a court paper states from the exchange's records | Ethereum | 3 | 0 | 1 | 1 | 0 | 0 |
| Deposit addresses a court paper states from the exchange's records | Tron | 4 | 0 | 3 | 2 | 2 | 0 |
| Deposit addresses in court orders, not confirmed | Bitcoin | 12 | 3 | 10 | 3 | 0 | 0 |
| Deposit addresses in court orders, not confirmed | Ethereum | 6 | 1 | 1 | 2 | 0 | 0 |
| Deposit addresses in court orders, not confirmed | Tron | 0 | 0 | 1 | 0 | 0 | 0 |
| Deposit addresses in court orders, the ledger agreeing | Bitcoin | 50 | 0 | 4 | 7 | 0 | 0 |
| Deposit addresses in court orders, the ledger agreeing | Ethereum | 29 | 0 | 0 | 1 | 0 | 0 |
| Deposit addresses in court orders, the ledger agreeing | Tron | 10 | 0 | 5 | 8 | 4 | 0 |

The last two columns are part of "No name": the app gave no name to the end and says beside the trace what it is possibly.

- Deposit addresses a court paper states from the exchange's records: no percentage (27 of the 52 are Binance's, more than a quarter).
- Deposit addresses in court orders, not confirmed: no percentage (34 decided cases, 35 needed).
- Deposit addresses in court orders, the ledger agreeing: no percentage (71 of the 98 are Binance's, more than a quarter).

## People's own wallets

| Chain | No service named there | A service named there (wrong) | Of the first: taken for a service, without a name | Not decided |
|---|---|---|---|---|
| Bitcoin | 48 | 0 | 0 | 3 |
| Tron | 13 | 0 | 1 | 27 |

## Every wrong name

- `ordered-014` (Bitcoin, `38r6qe12gLJJy2N1UTjUVrkn7rneQKjwAN`): the app names Huobi (52.1%), THORChain (0.7%); the document says OKX. No label names the deposit address or the wallet it was emptied into, so the trace goes on through it, and half of the money reaches a wallet of Huobi's five payments after the address. Open: ROADMAP, Accuracy control.
- `ordered-022` (Bitcoin, `bc1qa4w7tr5vfhd5c67jufrgwequ8s7cetfk5t82cf`): the app names Binance (1.0%), CoinCola (0.9%), CoinsPaid (0.1%), Coins.co.th (0.0%); the document says Cash App. The address is itself a wallet that pays out to about 200 addresses at a time, and the app says so: a service, without a name. The names hold 1% of the money, on side branches.
- `ordered-032` (Bitcoin, `bc1qh7evj2clmp4y5c564hvq00l22qv2psmwy3kjf0`): the app names Binance (100.0%); the document says WazirX. The coins did go to a deposit address at Binance: WazirX gathered 654 customers' coins in one payment and sent exactly 2 BTC of them there, most likely to its own account. No label names the gathering or the account, so the trace goes on through WazirX; before ADR-0201 it ended at the same address without a name.
- `ordered-038` (Ethereum, `0xd5e5bcd233582a6558dd163130c5e1f3eb45ca50`): the app names Bitcasino (100.0%); the document says Yolo. Two names of one company: the document names the company (Yolo Group), the label its casino (Bitcasino), whose wallet the deposit address paid the money on to in one step. The judge's fixed list of names does not hold the pair, and it is not changed after a case was seen.

## Why no name was given, and why some cases decide nothing

| Group | Reason | Cases |
|---|---|---|
| Deposit addresses a court paper states from the exchange's records | no name: stopped at the address, not named | 4 |
| Deposit addresses a court paper states from the exchange's records | not decided: needs reading again (ethereum history) | 1 |
| Deposit addresses a court paper states from the exchange's records | not decided: no payment into it that a trace can start before | 1 |
| Deposit addresses a court paper states from the exchange's records | not decided: none of the 5 payments tried is followed as far as the address | 1 |
| Deposit addresses in court orders, the ledger agreeing | no name: stopped at the address, not named | 8 |
| Deposit addresses in court orders, the ledger agreeing | no name: the right name on less than half of it | 1 |
| Deposit addresses in court orders, the ledger agreeing | not decided: its history is too long to find the oldest payment | 7 |
| Deposit addresses in court orders, the ledger agreeing | not decided: needs reading again (ethereum history) | 1 |
| Deposit addresses in court orders, the ledger agreeing | not decided: needs reading again (tron own_signature) | 1 |
| Deposit addresses in court orders, the ledger agreeing | not decided: no payment into it that a trace can start before | 3 |
| Deposit addresses in court orders, the ledger agreeing | not decided: none of the 4 payments tried is followed as far as the address | 2 |
| Deposit addresses in court orders, the ledger agreeing | not decided: none of the 5 payments tried is followed as far as the address | 2 |
| Deposit addresses in court orders, not confirmed | no name: stopped at the address, not named | 11 |
| Deposit addresses in court orders, not confirmed | no name: the right name on less than half of it | 1 |
| Deposit addresses in court orders, not confirmed | not decided: its history is too long to find the oldest payment | 3 |
| Deposit addresses in court orders, not confirmed | not decided: no payment into it that a trace can start before | 2 |
| People's own wallets | not decided: needs reading again (bitcoin tx) | 1 |
| People's own wallets | not decided: no payment into it that a trace can start before | 28 |
| People's own wallets | not decided: none of the 5 payments tried is followed as far as the address | 1 |
