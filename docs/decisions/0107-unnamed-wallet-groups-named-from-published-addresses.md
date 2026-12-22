# 0107: WalletExplorer's wallets without a name, named from the addresses an exchange publishes

**Status:** Accepted (2026-12-22), built in as `data/labels/walletexplorer-published-groups.toml`
under the owner's standing directions of 2026-12-19 (the more labels the better, each with its
confidence shown) and 2026-12-22 (work out wallet groups and name a group from a confirmed address;
names built into the app from sources we find). The owner has not yet read this pack; it is one
pack file, its address sets and one mode of a tool, removed by deleting them.

## Context
- WalletExplorer.com joins Bitcoin addresses into one wallet when they are spent together, over the
  whole ledger. It names a few hundred wallets from its author's own test payments; those are built
  in (`walletexplorer-wallets`, ADR-0063 addenda). Most of its wallets have no name.
- ADR-0102 grows an exchange's wallet from the addresses it publishes by reading one history page of
  each from a ledger host. It reached 17,057 OKX addresses from 104 published ones; a full run was
  an open ROADMAP item of about 8,000 requests, and still only one step deep.
- The site answers which wallet an address is in (`/api/1/address-lookup`), and exports every
  address of a wallet, named or not, as CSV. So the grouping over the whole ledger is already done
  and can be read, and the name can come from the exchange's own list, as in ADR-0102.
- Measured before anything was built (2026-12-22): of 57 published addresses of 12 exchanges looked
  up, none shared a wallet with another exchange's published address; OKX's sat in one unnamed
  wallet of 1,441,941 addresses.
- The other direction was tried first and gave nothing: the 13 unnamed Bitcoin ends of the
  short-trace set sit in unnamed wallets that hold no address any built-in pack labels.

## Decision
1. **Anchors.** Every Bitcoin address of a built-in pack whose basis is `entity_published` and whose
   category is exchange (7,899 addresses of 16 exchanges on 2026-12-22). The exchange's own word,
   so no second source is asked for, as in ADR-0102.
2. **What is read.** For each anchor the site's answer to "which wallet is this address in", one
   request at a time, 6 seconds apart. An anchor inside an export already saved is not asked. The
   CSV export of each wallet that has no name and holds 3 or more anchors of one exchange, 15
   seconds apart. Nothing else is read from the site, and no page is scraped.
3. **A wallet is taken** when all of these hold (fixed on 2026-12-22 after the first wallet was
   seen and before any other was exported; `WG_MIN_PUBLISHED`, `WG_MIN_SIZE`):
   - the site gives it no name (a named wallet is `walletexplorer-wallets`' business);
   - it holds at least 3 addresses that one exchange publishes itself;
   - it holds no address that another exchange publishes itself;
   - it holds no address that any built-in pack or address set gives to another service
     (exchange, swap service, gambling, mixer, darknet market, payment processor, wallet service,
     bridge, DeFi, unknown service). Labels of persons and of coins, such as a sanctions listing,
     a theft note or a mining-pool payout, do not refuse a wallet: an exchange's customers and
     its mining pool hold addresses in its wallet. They are counted and printed;
   - it has at least 100 addresses. A smaller one adds nothing that ADR-0102 does not reach.
4. **What is labelled.** Every address of a taken wallet that no built-in pack or set labels gets
   the exchange's name: basis `derived` ("Our match" in the app), Medium, category exchange, with
   the caution "ChainTrail's own match, not the exchange's statement and not WalletExplorer.com's
   name: the site groups this address into one wallet with addresses the exchange publishes as its
   own (spent together with one of them, directly or through other addresses, at any time), and
   gives that wallet no name. Most addresses of such a wallet are deposit addresses the exchange
   gave its customers: the exchange holds the coins, the customer is whoever was given the
   address. A grouping rule can join another owner's addresses to a wallet." The source shown is
   the wallet's page on the site.
5. **Stored** as address sets (ADR-0062), one per exchange and address form, each address as its
   first 8 bytes (ADR-0062 point 9), written into the data file with the others (ADR-0087,
   ADR-0092).
6. **Medium, so it ends a trace**, like `walletexplorer-wallets` and `cospend-published-wallets`:
   the same grouping the first rests on, with a stronger name than the first has (the exchange's
   own list in place of one person's test payment).
7. **The measurement is part of every run.** The tool prints, and writes into the pack's
   description, for each taken wallet: its size, how many of the exchange's published addresses
   it holds, how many addresses another pack gives to the same exchange, and that none is another
   service's; and every wallet left out with the reason.
8. `tools/import_address_sets.py data/labels --walletexplorer-groups DIR [--fetch]` writes the pack
   (`--fetch` asks and saves; without it the pack is made again from DIR with no request);
   `tools/test_import_address_sets.py` tests it on 130 real rows of one export and three real
   answers.

## Measurement (2026-12-22)
The run looked up 1,182 published addresses (every one that was not inside an export already
saved) and saved 22 exports, to block 981,102.

- **Where the published addresses are.** 20 are in no wallet (never spent). 10 are in a wallet
  the site names, each time after the same exchange (Huobi.com-2 for eight of HTX's,
  Binance.com and Binance.com-old for two of Binance's). The others are in 1,055 wallets without a
  name, and **no wallet holds published addresses of two exchanges**. 1,004 of those wallets
  hold one published address and 29 hold two; 22 hold three or more.
- **Of the 22, none was refused for another owner's address**: no address another exchange
  publishes and no address a built-in pack or set gives to another service is in any of them
  (the built-in data labels about 40 million Bitcoin addresses). 15 were left out for size (3
  to 83 addresses). 7 are taken:

| Wallet | Addresses | Exchange | Its published addresses inside | Labelled elsewhere as the same exchange | As another service |
|---|---|---|---|---|---|
| `000002996ce830a7` | 2,019,613 | Bybit | 3 of 28 | 7,069 | 0 |
| `000000392b6db0d3` | 1,441,941 | OKX | 6,556 of 6,728 | 17,004 | 0 |
| `00029416c6e8d7af` | 25,031 | Bitstamp | 25 of 794 | 311 | 0 |
| `000ac23293c8f6f5` | 7,681 | Bitstamp | 31 of 794 | 2 | 0 |
| `000a9fe7aacaaa68` | 4,650 | OKX | 5 of 6,728 | 0 | 0 |
| `0006db18bf99abc7` | 1,919 | OKX | 48 of 6,728 | 9 | 0 |
| `002159fb2e8c00ef` | 117 | Binance | 54 of 109 | 16 | 0 |

  3,469,804 addresses are new: 2,012,550 Bybit, 1,424,864 OKX, 32,343 Bitstamp, 47 Binance.
- **Sources the rule never read.** "Labelled elsewhere as the same exchange" is mostly
  `cospend-published-wallets`, which grows from the same published addresses and so confirms
  little. Two sources are independent of them:
  - **Court orders and filings** that call a Bitcoin address a customer's deposit address at an
    exchange (`court-order-deposits`, `court-order-deposits-unconfirmed`): Bybit's 14 of 14 are
    in the wallet named Bybit, OKX's 6 of 7 in the wallet named OKX, and none of the addresses
    such documents give to another exchange is in any taken wallet. **20 of 21, none against.**
  - **Codatta's sample** (Low, no source per name): the 9 Bitcoin addresses it gives to Bybit
    are all in the wallet named Bybit (and so are left to this pack), and none of its 347 other Bitcoin addresses (Coinbase
    168, mixers, other exchanges) is in any taken wallet.
- **Labels of persons and coins beside** (not a reason to refuse, point 3): in OKX's largest
  wallet 16 addresses a mining-pool pack lists as payout addresses (okpool.top 4, BTC.com 10,
  NovaBlock 2: a miner can be paid straight into a deposit address) and 9 that a sanctions list
  gives for persons, as ADR-0102 found for the same
  exchange: a deposit address is listed for the customer who used it.
- **The thinnest case is the largest.** Bybit's wallet rests on three published addresses, the
  rule's minimum. What carries it is the 14 court-named deposit addresses and that two million
  addresses hold no address of another service.

**What these numbers do not carry.**
- "None of another service" is the rule itself for a taken wallet, so it is no error rate. The
  numbers that test the rule are the wallets it refused (how often the site's grouping joins two
  services at these anchors), the addresses a source that the rule never read gives to the same
  exchange, and ADR-0102's count for the same kind of evidence one step deep (31,604 of 31,608).
- An address in the set whose owner no source states cannot be checked. The site's grouping is
  common-input ownership over the whole ledger: one transaction that two owners signed together
  joins their wallets for good. The rule refuses a wallet where that shows by a label, and cannot
  see it where no label is.
- One exchange fills most of the pack, so no rate is stated per exchange (ADR-0035 B.3) and no row
  is added to "Measured error rates".

## Consequences
- A trace that reaches one of these addresses ends at the exchange's name, said as "Our match"
  with the caution, where before it ended at "Likely service" or went on.
- `named_ends` (the largest service end of each sampled short trace): 28 of 59 named before, 31 of 62
  with this pack. Three Bitcoin traces that went on through one of these addresses now end there, at
  OKX or Bybit; no end that had a name lost it.
- ADR-0102's open item, the full run over every published address on a ledger host, is closed by
  this: the site has already grouped further than one history page reaches. `cospend-published-
  wallets` stays as it is; an address it labels is left out of these sets.
- The pack adds about 28 MB to the repository and to the data file. Each refresh rewrites the
  sets, so run it before a release at most.
- The site updates its grouping as blocks come and a wallet can later merge with another. A refresh
  applies the rule again to what the site says then; a wallet that then holds another service's
  address is dropped with its addresses.
- The short-trace set and the measured error rates replay with the labels recorded in them and do
  not change.

## Not done
- Other chains: the site covers Bitcoin only.
- Wallets with one or two published addresses, and smaller ones: left to ADR-0102's rule.
- Naming an unnamed wallet from a third party's tag or a court record instead of the exchange's
  own list: a weaker name on the same grouping, not measured.
