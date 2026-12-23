# 0112: Addresses emptied together with an exchange's labelled addresses

**Status:** Accepted (2026-12-23), built in as `data/labels/swept-together-deposits.toml` and its
address sets under the owner's standing directions of 2026-12-19 (the more labels the better, each
with its confidence shown) and 2026-12-22 (link wallets by how they move money). The owner has not
yet read this pack; it is one pack file, its sets and one tool, removed by deleting them.

## Context
- ADR-0109 read the first history page of 3,278 labelled exchange addresses and kept, of each, the
  transactions that spend it and have one output. It names the address those transactions pay. It
  did nothing with the other addresses they spend.
- Those other addresses are the larger find. An exchange empties hundreds of its customers' deposit
  addresses in one transaction. All inputs of a transaction are signed for by one owner
  (TRACING.md 3.1), and a transaction with a single output cannot be a CoinJoin, the case where
  that reading fails.
- ADR-0102 already names addresses spent with an address an exchange publishes itself. It does not
  use the other exchange labels: the deposit addresses that court orders name and the ledger
  confirms (ADR-0044), the wallets exchanges state in court records (ADR-0078), DefiLlama's lists
  (ADR-0110). Binance, KuCoin, Coinbase and Crypto.com have few or no published Bitcoin deposit
  addresses, so a payment into one of their deposit addresses mostly ended at an unnamed address.
- Measured from the saved reads before the tool was written (2026-12-23, no request): of 6,369
  single-output transactions that spend a labelled exchange address, none spends labelled addresses
  of two exchanges, and 82 spend an address a built-in label gives to another owner. In the largest groups those
  labels are sanctioned persons' deposit addresses at the exchange (OKX, KuCoin, Binance), a mining
  pool's payout address in a Binance sweep, and WalletExplorer names that two packs spell two ways
  (Foxbit, Korbit, CoinSpot, Mercado Bitcoin, BX.in.th); not every one of the 82 was read.

## Decision
1. **What is read.** Nothing new. The tool takes the file `tools/import_swept_into.py --fetch`
   saved (ADR-0109 points 1 and 2: Bitcoin list addresses of category exchange at Medium or High,
   one history page each).
2. **A transaction is used** when it has one output with a value, every labelled exchange address
   it spends is one exchange's, and no input carries another owner's built-in label, in a list or
   in an address set.
3. **Two labels, not one.** The used transactions of one exchange that share an input form a
   group. A group names its other inputs only when it holds 2 or more addresses that already carry
   the exchange's label (`MIN_LABELLED`). One label alone, if wrong, would give its name to
   every address spent with it; two that meet in one owner's transactions confirm each other.
4. **An exchange is left out whole** when more than one in 50 (`REFUSED_ONE_IN`) of the
   transactions that spend its labelled addresses is refused under point 2.
5. **What is written.** Each input of a counted group that no pack or set labels, into an address
   set per exchange and address form (ADR-0062, whole records). Category exchange, basis `derived`
   ("Our match" in the app), Medium, with a caution that says it is inferred, that most such
   addresses are customers' deposit addresses, and that the name falls with the labels it rests on.
6. **Medium, not High:** it is the project's inference. Not Low: common-input ownership on
   single-output transactions is the firmest link the ledger gives, and the labels it rests on are
   Medium or High themselves.

## Measured (2026-12-23)
- 102,931 addresses of 10 exchanges: Binance 62,994, KuCoin 16,804, Coinbase 12,161, Crypto.com
  10,323, Bybit 354, MEXC 255, Bitstamp 28, Bitkub 9, Kraken 2, Deribit 1.
- Point 3 left out 15,485 addresses whose group rests on one label (Binance 36 groups, Coinbase 8).
- No exchange was left out by point 4: the most refused is OKX with 45 of 1,153 (it has nothing
  new: its deposit addresses are already built in).
- A held-out error rate was not measured on the day; see the addendum.
- The named-ends measure (`ct-verify --example named_ends`): the largest service end named, with
  same-wallet names counted (ADR-0105), goes from 38 to 39 of 64. Payment 019 of the Bitcoin set
  ends at a deposit address swept with 79 others; enough of those now carry Binance's name for
  ADR-0105's rule to say "Likely Binance". The plain column stays at 31 named (of 57 instead of 58:
  that end left it for the same-wallet column). One payment is not an error rate.

## Consequences
- A payment traced into a deposit address of these exchanges, emptied with others on the pages
  read, now ends at "Binance (exchange)" as our match, Medium, with the caution beside it.
- The tool reads its file again after `import_swept_into.py --fetch` has added pages; it is not in
  the weekly refresh (`tools/refresh_labels.py` `LEFT_OUT`) because that read is not.
- About 2 MB of set files. A later run replaces them.
- A wrong label among two that meet in one group would still spread. The labels used are the
  built-in Medium and High exchange lists; a correction to one of them corrects this pack at its
  next run.

## Not done
- Low labels and address sets as anchors (the sets hold millions; their addresses are counted as
  labels in point 3 but no page of theirs is read).
- Following a counted group past the pages read (the next page of each address spent).

## Addendum of 2026-12-23: the rule measured on labels kept from it
The coordinator asked for a held-out error rate before more addresses are added by this rule.
`tools/import_swept_together.py data/labels --from DIR --held-out` measures it, with no request:

- **How.** Half of all labelled addresses, drawn by a hash of the address, are read as unlabelled:
  as anchors, as the second label of a group and as another owner's label that would refuse a
  transaction. The rule runs on the other half. Each hidden address it names is counted by what its
  hidden label says. Four different halves are run.
- **Result.** Over the four halves the rule named 347,386 hidden addresses with the exchange their
  label states and 11 that carry another owner's label. The halves overlap, so these are counts of
  namings, not of different addresses. Of the 347,386, 84,034 are labelled by a source that is not
  itself an inference of the project (18,688 to 24,340 a half); the rest by ADR-0052, ADR-0102 and
  ADR-0107, which rest on shared spends too and prove little here.
- **The 11.** None is another exchange's address. Nine are deposit addresses of sanctioned persons
  at the exchange named (OKX 5, KuCoin 3) and of a sanctioned company at BTC-e (1): the sanctions
  list names the customer, the rule names the exchange that holds the address, and both are true.
  Two are one address counted in two halves: a mining pool's payout address (Luxor, read from
  coinbase tags) in a Binance sweep, most simply a pool that is paid out to its Binance deposit address
  (our reading, not checked further).
- **Stated as a rate:** 11 of 84,045 where only sources that are not inferred count (0.013%), and
  none of the 11 a wrong exchange. With every label hidden in turn the rule had no label to refuse
  them by; in the pack as built such a transaction is refused.
- **Where the measure is thin.** The exchanges that give this pack its size have few labels to
  hide: Binance 135 namings confirmed by a source that is not inferred, KuCoin 30, Crypto.com 12,
  Coinbase 6, over the four halves. Their groups rest on the deposit addresses court orders name.
  The large counts are Kraken, OKX, Huobi and older exchanges, where the rule adds nothing new.
  So the rule is measured; its use on these four exchanges is measured on few addresses.
- **What follows.** More pages may be read for this rule. The measurement is run again after each
  read, and an exchange whose hidden labels disagree is left out.
