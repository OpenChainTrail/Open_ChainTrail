# 0102: Exchange wallets on Bitcoin, grown from the addresses each exchange publishes

**Status:** Accepted (2026-12-22), built in as `data/labels/cospend-published-wallets.toml` under the
owner's standing direction of 2026-12-22 (work out wallet groups from the ledger and name a group
from a confirmed address) and the rule already accepted for Kraken and Gemini (ADR-0052). The owner
has not yet read this pack; it is one file and one tool, removed by deleting both.

## Context
ADR-0101's addendum looked at the unnamed Bitcoin ends and found that a group worked out from the
ledger has no name unless one of its addresses is confirmed. The other direction starts where a
confirmed address exists. Sixteen exchanges publish Bitcoin wallets of their own (the
`entity_published` exchange packs: 7,899 addresses, 6,721 of them OKX's). Those lists hold the
wallets that keep reserves. They do not hold the addresses customers pay into, which is where a
trace of a payment to an exchange arrives. An exchange gathers its deposit addresses by spending
many of them in one transaction, and such a transaction often spends one of its published wallets
too.

ADR-0052 uses common-input ownership (TRACING.md §3.1) with two anchors from two unrelated court
filings, because neither filing is the exchange's own word. A published address is the exchange's
own word, so one anchor is enough here.

## Decision
1. **Anchors.** Every Bitcoin address of a built-in pack whose basis is `entity_published` and whose
   category is exchange. Of a pack with more than 150 addresses a fixed sample of 150 is read (OKX).
2. **What is read.** The first history page of each anchor from mempool.space, one request at a
   time. Only the transactions on it that spend the anchor are looked at.
3. **A transaction is used** only when every published address it spends is one exchange's, it
   does not look like a CoinJoin (one output value repeated three times or more and across a third
   of its outputs), and no input carries a built-in label of another owner, in a list or in an
   address set. This is stricter than ADR-0052, which exempts sanctions-list labels of persons.
4. **What is labelled.** An input of a used transaction that no built-in pack or set labels gets the
   exchange's name: role "input address of a transaction that spends a wallet the exchange
   publishes (inferred)", basis `derived` ("Our match" in the app), Medium, with the caution
   "Inferred: spent in one transaction together with an address this exchange publishes as its own
   (common-input ownership). The exchange has not confirmed this address, and a transaction that
   several owners sign together would join their addresses." No output is labelled.
5. **Left out:** an address reached for two exchanges; and every new address of an exchange for
   which a transaction was refused over another owner's label while fewer than 100 labelled inputs
   agreed (`MIN_AGREEING`).
6. **The measurement is part of every run.** The inputs of the transactions looked at that already
   carry a label, or that the exchange publishes itself (other than the anchor the page was read
   for), were not used to grow anything. The tool counts how many of them name the same exchange
   and how many another owner, per exchange, and writes the totals into the pack's description.
7. `tools/import_cospend_published.py` writes the pack (`--fetch DIR` reads and saves, `--from DIR`
   makes it again without a request); `tools/test_import_cospend_published.py` tests it on three
   real pages.

## Measurement (2026-12-22)
630 published addresses read (all of fourteen exchanges, 150 of Bitstamp's 794 and 104 of OKX's
6,721), 2,999 transactions used.

| Exchange | Published read | Transactions used | New addresses | Labelled inputs: same | another owner |
|---|---|---|---|---|---|
| OKX | 104 | 1,440 | 17,057 | 26,162 | 4 |
| Bybit | 28 | 212 | 7,284 | 51 | 0 |
| SwissBorg | 11 | 138 | 1,035 | 7 | 0 |
| Deribit | 7 | 41 | 455 | 2 | 0 |
| Bitstamp | 150 | 109 | 347 | 114 | 0 |
| Crypto.com | 6 | 62 | 54 | 0 | 0 |
| KuCoin | 4 | 67 | 42 | 8 | 0 |
| BitMEX | 3 | 75 | 36 | 0 | 0 |
| Binance | 109 | 271 | 18 | 112 | 0 |
| Bitfinex | 4 | 45 | 17 | 0 | 0 |
| Huobi (HTX) | 19 | 178 | 15 | 5,148 | 0 |
| Bitget, Cash App (Block), Coinbase, Kraken, River | 186 | 361 | 0 | 0 | 0 |

- **31,604 of 31,608 labelled inputs name the same exchange.** HTX's 5,148 are held out in the
  full sense: WalletExplorer named those addresses Huobi's from its own test payments, years
  before HTX published the wallets they were spent with. OKX's are its own published addresses.
- **The four others** are two addresses that the OFAC list gives for two listed persons, each
  spent in two OKX gathering transactions of 121 to 269 inputs. A deposit address at an exchange
  can be listed for the customer who used it, which is why ADR-0052 exempts such labels. Here the
  four transactions were refused all the same, and nothing was grown from them.
- 28 transactions were left out as CoinJoin-like (23 Binance, 5 OKX): batches of equal payouts.
- The exchanges with no new address spend their published wallets alone or with each other.
- **Not measured:** the exchanges with few or no labelled inputs (Bybit 51, KuCoin 8, SwissBorg 7,
  Deribit 2, Crypto.com, BitMEX and Bitfinex none) rest on the rule's record at the others and on
  the anchor being their own publication. No error rate is stated for them one by one.
- `named_ends` is unchanged (27 of 59): the unnamed Bitcoin ends of the short-trace set are other
  services (ADR-0101 addendum).

## Consequences
- 26,360 Bitcoin addresses of 11 exchanges end a trace at a name, said as "Our match" with the
  caution, where before the trace ended at "Likely service" or went on.
- The run reads a sample of OKX and Bitstamp and one history page per address. A full run (every
  published address, about 8,000 requests) would reach many times more; a list that long belongs
  in an address set (ADR-0062), not a pack file. That is an open ROADMAP item.
- An exchange that publishes a wallet held for it by a custodian together with other clients' coins
  would lead this rule to name the other clients' addresses. No such case showed in the
  measurement; the caution says the exchange has not confirmed the address.
- The pack states the day it was read. Run the tool again before a release at most.
- The short-trace set and the measured error rates replay with the labels recorded in them and do
  not change.
