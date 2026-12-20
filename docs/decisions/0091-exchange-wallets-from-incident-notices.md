# 0091: Exchange wallets from the exchange's own notice of a theft

**Status:** Accepted (2026-12-20). The pack is built in under the owner's standing wish that every label the
project may ship is built in with its source and an honest confidence (ADR-0063); like every derived pack, it is
to be read by the owner before a release.

## Context
Traces end at busy exchange wallets that only the 2021 Etherscan crawl names, at Low, so they never end a trace
(ADR-0063). An outside review named KuCoin's best-known Ethereum hot wallet `0x2b5634c4…` among them. KuCoin
publishes no list of its hot wallets, and no court record found states one (ADR-0078).

When an exchange is robbed it usually says so on its own site, and often prints the transactions that took the
funds out of its wallets, or the address they went to, so that other services can block it. KuCoin's notice of
2020-09-26 ("KuCoin CEO Livestream Recap – Latest Updates About Security Incident", and the first notice the same
morning) says that "part of the Bitcoin, ERC-20 and other tokens in KuCoin's hot wallets were transferred out",
that the hot wallets' private keys had leaked, and that "the hot wallets have been re-deployed"; it prints the
first abnormal ETH transaction and six more, and the one address they all involve. That is the exchange's own
word that the funds left its wallets. It names no wallet: the ledger says which wallets paid the address.

## Decision
1. **Source.** A notice the exchange published on its own site, readable without a login or a browser check,
   that says funds left its own wallets and prints the transactions or the address they went to. Social-media
   posts, news articles and analysts' write-ups are not sources here. `tools/import_exchange_incidents.py` holds
   one entry per notice: its address, what it states, the addresses and transactions it prints, and the window of
   blocks it describes (from the first printed transaction, or the start of the day it names where it prints
   none, to the end of that day in the notice's own time zone). A named address that has code before the window
   (a swap or settlement contract the thief used) is not read: many wallets pay such a contract.
2. **A wallet is labelled only where all of these hold:**
   - it paid the addresses the notice names at least `MIN_TRANSFERS` (10) times inside the window, by the tokens'
     `Transfer` events, in transactions it sent itself, or it sent a transaction the notice prints. A wallet
     drained in a theft pays the thief one token after another; one payment from a busy wallet in the same hours
     may be another service's withdrawal to the thief, which this rule must never call the robbed exchange's.
     The event's sender must also be the transaction's: a token contract can write any sender into an event,
     and a market maker's tokens move in transactions others send;
   - it had sent at least `MIN_PRIOR_TXS` (1,000) transactions before the window began, and has no code there:
     a busy wallet before the theft, never one the thief made for it;
   - no built-in pack labels it as another entity's.
3. **The label** is the project's match: entity the exchange, category `exchange`, **Medium**, `basis =
   "derived"` (worded "Our match"), the role "hot wallet of <exchange> until <date> (matched: …)", `listed_to` the
   notice's date, a note with the notice, the printed transaction it sent (if any), the transfers and blocks read
   and its earlier transaction count, and a caution: the match is ours, not the exchange's list, and the exchange
   said it retired those wallets that day, so a transfer after it may not have reached the exchange.
4. **Never.** A printed hash that is not on the chain is not corrected (six of KuCoin's seven are not: only
   `0x4b738df5…` exists, sent by `0x2b5634c4…`). The thief's address is not labelled by this pack. A contract is
   not taken (its transaction count says nothing). Transfers outside the window do not count.
5. **Why Medium.** The exchange's notice covers the outflow and the ledger shows the sender, and the two
   thresholds rule out the two ways the match could be wrong that we know of. It stays below the exchange's own
   list (High) because the notice names no wallet, and it is time-bound: ADR-0044 point 2 applies (the engine
   does not compare a transfer's time with `listed_to` yet, so a trace that reaches the wallet after the date
   still ends there, and the caution says why that may be wrong).
6. **Re-run.** The tool reads the ledger from public Ethereum nodes that answer for old blocks, one request at a
   time with a pause, keeps every answer with `--save` and repeats a run offline with `--from`; its test reads
   the saved answers of every notice (`tools/fixtures/exchange_incidents/incidents.json`) and checks that the
   built-in pack is what the tool writes from them.

## The first run (2026-12-20)
KuCoin, Ethereum, blocks 10,933,501 to 10,939,175: 570 token transfers to the address KuCoin names, from 27
senders. Four sent 10 or more; two are kept (the other 23 sent 7 or fewer):

| Wallet | Transfers (tokens) | Sent before | Other labels |
|---|---:|---:|---|
| `0x2b5634c42055806a59e9107ed44d43c426e58258` (sent `0x4b738df5…`, 8,709 ETH) | 195 (126) | 2,342,994 | "KuCoin 1", Etherscan crawl, Low |
| `0x689c56aef474df92d44a1b70850f808488f9769c` | 184 (112) | 99,604 | "KuCoin 2", Etherscan crawl, Low |

Left out: `0x6e9c171a…` (109 transfers in the first hour, but 61 transactions before) and `0x28874318…` (52
transfers, 6 before): they may be wallets KuCoin used little, or the thief's; the rule cannot tell them apart,
so they are not labelled. The crawl's tags agree with both kept wallets; that is a check, not the basis.
`0x2b5634c4…` sent about 800 transactions after the notice and none since 2020: the wallet was retired.

CoinEx, Ethereum, blocks 18,116,544 to 18,123,677 (2023-09-12, UTC, the day its notice names; the notice prints
no transaction): the notice "Latest Progress of the Hacking Attack on Sep 12, 2023" lists 11 "suspicious
addresses" on Ethereum. One is CoW Protocol's settlement contract (`0x9008d19f…`), left out by its code. Three
wallets paid the others 10 or more times and are kept; 13 senders paid fewer. The page answers our client with a
browser check; the same article is read through the help centre's public interface (its robots.txt excludes
neither).

| Wallet | Transfers (tokens) | Sent before | Other labels |
|---|---:|---:|---|
| `0x33ddd548fe3a082d753e5fe721a26e1ab43e3598` | 66 (66) | 155,922 | "Coinex 2", Etherscan crawl, Low |
| `0x53eb3ea47643e87e8f25dd997a37b3b5260e7336` | 64 (61) | 44,287 | none |
| `0xd782e53a49d564f5fce4ba99555dd25d16d02a75` | 57 (54) | 25,009 | none |

Each paid one of the named addresses dozens of different tokens within minutes, as a drained wallet does.

## Next notices (not read yet)
Thefts where the exchange published its own notice: WazirX 2024 (it names the drained multisig wallet itself;
its blog's interface refused our client), HTX and Poloniex 2023, BingX 2024, Phemex 2025, CoinDCX
2025, BitMart and AscendEX 2021, Liquid 2021, Upbit 2019. Bybit's notice of 2025 names its cold wallet, which
Bybit's own list already holds (`ex-bybit`). Each is a new entry in the tool and the same rule.

## Consequences
- KuCoin's two hot wallets of 2020 and CoinEx's three of 2023 end a trace at the exchange, Medium, worded as our match, with the caution and the date;
  before, they were Low and never did.
- The short-trace and scenario sets replay with the labels recorded in them; live traces that reach these
  wallets end there.
- One more pack and tool; the tool's test runs offline in CI with the other importers' tests.
