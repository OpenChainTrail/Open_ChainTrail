# Names, measured over whole traces

Written by `crates/ct-service/tests/names.rs` (`CT_WRITE_NAMES=1`, ADR-0154); do not edit by hand.

Each case is an address a document speaks of: a customer's deposit address at a named exchange, or a
wallet the document calls a person's own. A payment is followed as the app follows it, with its normal
settings and its labels, from one payment before that address. What the documents gave the labels is
switched off: every case's address, the court packs, and every list of this project's own that says it
rests on them. So a right name comes from the app's rules and its other labels.

How an answer is judged is in ADR-0154 and `tests/names/judge.rs`, and was fixed, with the list of
cases, before the first run. These are counts of the cases in the list, not a forecast for your trace:
court papers speak of thefts and frauds in the United States, most of them through Binance. The group
"the ledger agreeing" flatters the app and stands apart: its addresses are in the label pack because
their payments go to the exchange's published wallets, which is close to what a trace looks for.

Read from the chains 2026-12-27 to 2026-12-31: 299 of 324 cases.

## Payments into a named service

| Cases | Chain | Right name | Wrong name | No name | Not decided | "Possibly" the right one | "Possibly" another |
|---|---|---|---|---|---|---|---|
| Deposit addresses a court paper states from the exchange's records | Bitcoin | 28 | 3 | 9 | 1 | 0 | 0 |
| Deposit addresses a court paper states from the exchange's records | Ethereum | 4 | 0 | 1 | 0 | 0 | 0 |
| Deposit addresses a court paper states from the exchange's records | Tron | 4 | 0 | 3 | 2 | 2 | 0 |
| Deposit addresses in court orders, not confirmed | Bitcoin | 9 | 2 | 14 | 3 | 0 | 1 |
| Deposit addresses in court orders, not confirmed | Ethereum | 6 | 1 | 1 | 2 | 0 | 0 |
| Deposit addresses in court orders, not confirmed | Tron | 0 | 0 | 1 | 0 | 0 | 0 |
| Deposit addresses in court orders, the ledger agreeing | Bitcoin | 50 | 0 | 4 | 7 | 0 | 0 |
| Deposit addresses in court orders, the ledger agreeing | Ethereum | 28 | 0 | 0 | 2 | 0 | 0 |
| Deposit addresses in court orders, the ledger agreeing | Tron | 9 | 0 | 4 | 10 | 3 | 0 |

The last two columns are part of "No name": the app gave no name to the end and says beside the trace what it is possibly.

- Deposit addresses a court paper states from the exchange's records: no percentage (28 of the 52 are Binance's, more than a quarter).
- Deposit addresses in court orders, not confirmed: no percentage (34 decided cases, 35 needed).
- Deposit addresses in court orders, the ledger agreeing: no percentage (70 of the 95 are Binance's, more than a quarter).

## People's own wallets

| Chain | No service named there | A service named there (wrong) | Of the first: taken for a service, without a name | Not decided |
|---|---|---|---|---|
| Bitcoin | 49 | 0 | 0 | 2 |
| Tron | 13 | 0 | 1 | 27 |

## Every wrong name

- `stated-002` (Bitcoin, `3JrvBjXrachwbHM8zs33TQHQQ8n3Pp9Tm9`): the app names Huobi (0.7%), Bybit (0.1%); the document says Coinbase. No label names the deposit address. The main part ends, unnamed, at a wallet that pays many people in batches (ADR-0156). The names hold under 1% of the money: people paid in the deposit's own first payment, whose change goes to another address type, so the rule begins one payment later.
- `stated-008` (Bitcoin, `34h67hqnsxKH6LiLUgka26qiw26XwX22uh`): the app names Paxos (0.2%), Coinbase (0.1%); the document says Coinbase. No label names the deposit address. The main part ends, unnamed, at a wallet that pays many people in batches (ADR-0156). The names hold 0.3% of the money: people paid in the deposit's own first payment, whose change goes to another address type, so the rule begins one payment later.
- `stated-010` (Bitcoin, `3PXnvqFD7VehoeG1qa4xuQ89bL49kWVA3g`): the app names Kraken (100.0%); the document says Nexo. The coins did go to Kraken: the address passed them on to an address of Kraken's in one step. The complaint says the customer's account was at Nexo; most likely Nexo passed the deposit on to an account of its own at Kraken. Nothing the app reads shows Nexo.
- `ordered-014` (Bitcoin, `38r6qe12gLJJy2N1UTjUVrkn7rneQKjwAN`): the app names Huobi (42.1%), THORChain (0.7%); the document says OKX. No label names the deposit address or the wallet it was emptied into, so the trace goes on through it, and two fifths of the money reach a wallet of Huobi's five payments after the address. Open: ROADMAP, Accuracy control.
- `ordered-022` (Bitcoin, `bc1qa4w7tr5vfhd5c67jufrgwequ8s7cetfk5t82cf`): the app names CoinCola (0.9%), CoinsPaid (0.1%), Coins.co.th (0.0%); the document says Cash App. The address is itself a wallet that pays out to about 200 addresses at a time, and the app says so: a service, without a name. The names hold 1% of the money, on side branches.
- `ordered-038` (Ethereum, `0xd5e5bcd233582a6558dd163130c5e1f3eb45ca50`): the app names Bitcasino (100.0%); the document says Yolo. Two names of one company: the document names the company (Yolo Group), the label its casino (Bitcasino), whose wallet the deposit address paid the money on to in one step. The judge's fixed list of names does not hold the pair, and it is not changed after a case was seen.

## Why no name was given, and why some cases decide nothing

| Group | Reason | Cases |
|---|---|---|
| Deposit addresses a court paper states from the exchange's records | no name: stopped at the address, not named | 10 |
| Deposit addresses a court paper states from the exchange's records | no name: the right name on less than half of it | 1 |
| Deposit addresses a court paper states from the exchange's records | no name: went past, to an unnamed service | 2 |
| Deposit addresses a court paper states from the exchange's records | not decided: its history is too long to find the oldest payment | 1 |
| Deposit addresses a court paper states from the exchange's records | not decided: no payment into it that a trace can start before | 1 |
| Deposit addresses a court paper states from the exchange's records | not decided: none of the 5 payments tried is followed as far as the address | 1 |
| Deposit addresses in court orders, the ledger agreeing | no name: stopped at the address, not named | 7 |
| Deposit addresses in court orders, the ledger agreeing | no name: the right name on less than half of it | 1 |
| Deposit addresses in court orders, the ledger agreeing | not decided: its history is too long to find the oldest payment | 7 |
| Deposit addresses in court orders, the ledger agreeing | not decided: needs reading again (ethereum own_signature) | 1 |
| Deposit addresses in court orders, the ledger agreeing | not decided: needs reading again (tron fee_page) | 3 |
| Deposit addresses in court orders, the ledger agreeing | not decided: no payment into it that a trace can start before | 3 |
| Deposit addresses in court orders, the ledger agreeing | not decided: none of the 4 payments tried is followed as far as the address | 2 |
| Deposit addresses in court orders, the ledger agreeing | not decided: none of the 5 payments tried is followed as far as the address | 2 |
| Deposit addresses in court orders, the ledger agreeing | not decided: the money never moved on from the address | 1 |
| Deposit addresses in court orders, not confirmed | no name: stopped at the address, not named | 14 |
| Deposit addresses in court orders, not confirmed | no name: the right name on less than half of it | 1 |
| Deposit addresses in court orders, not confirmed | no name: went past, to an unnamed service | 1 |
| Deposit addresses in court orders, not confirmed | not decided: its history is too long to find the oldest payment | 3 |
| Deposit addresses in court orders, not confirmed | not decided: no payment into it that a trace can start before | 2 |
| People's own wallets | not decided: no payment into it that a trace can start before | 28 |
| People's own wallets | not decided: none of the 5 payments tried is followed as far as the address | 1 |
