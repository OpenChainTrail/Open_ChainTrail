# 0078: Exchanges' earlier reserve files, and an exchange's own word in a court record

**Status:** Accepted (2026-12-20)

## Context
Traces of real cases end at busy exchange wallets that the app names only at Low confidence (from
Etherscan's tags as GraphSense crawled them in 2021, ADR-0063) or not at all. A Low label never ends a
trace, so the Story says at best "possibly Kraken". The exchanges that publish reserve lists are read
already (ADR-0044 point 3); the rest publish nothing. Two allowed sources had not been used:

1. **The exchanges' own earlier files.** `ex-*` packs started on 2026-12-12 and keep history only
   from then. HTX keeps every monthly snapshot since 2022-12 as a tag of its MIT repository; Bybit's
   store still serves every monthly file since 2025-06. A wallet an exchange listed in 2023 and retired
   is still the place a 2023 transfer went to (ADR-0044 point 2).
2. **An exchange's statement in a court record.** When a party subpoenas an exchange about addresses
   the party calls the exchange's, the exchange's written answer sometimes says what they are, and the
   answer is filed as an exhibit. That is the entity's own word, of a date.

## Decision
1. `tools/import_exchanges.py --replay DIR` reads an exchange's earlier files, saved as
   `<YYYY-MM-DD>.<file>`, oldest first, each as a run on its date. The pack is built aside and moved
   in only when every file was read; a file dated on or before the pack's `as_of` is refused, so a
   history is rebuilt from an empty pack and never mixed into a newer one. The tool's first lines say
   how each folder was made. Run on 2026-12-19 for HTX (48 tags) and Bybit (19 months).
2. Bybit's store answers a month without a file with 403 and an `AccessDenied` document; that, like a
   404, means "no file" and the month before is read. Any other refusal still stops the source.
3. `tools/import_address_sets.py --prune` applies ADR-0062's rule again after a pack grows: an address
   a pack lists leaves every set that held it (file, count, hash, sample and the pack's stated total
   rewritten by the tool). An address is in a set or a list, never both. (Since 2026-12-27 it may be in
   both under one name until the next release: ADR-0062, addendum.)
4. **An exchange's statement in a court record** is labelled with `basis = "entity_published"` (the
   words are the exchange's), at **Medium** (one statement of a past date, not a list the exchange
   keeps current), with `as_of` the statement's date and a caution that says so. The pack is written by
   hand from the filing (`data/labels/court-exchange-statements.toml`), cites the document, exhibit and
   page, takes only addresses the statement covers, passes each through its checksum, and is read by
   the owner before release, like every court-derived pack (ADR-0044 point 4).
5. What such a search finds and does not take is recorded in `docs/LABEL_SOURCES.md`: a party's or a
   victim's word alone, a filing that contradicts itself, and an explorer's tags filed as an exhibit
   (the tags at second hand) give no label.

## Consequences
- `ex-htx` grows from 27 to 98 addresses (70 ended, Medium), among them `0xab5c6675…`, before only
  Low; `ex-bybit` from 265 to 280. Six HTX Bitcoin addresses leave WalletExplorer's Huobi set (same
  name, now HTX's own dated listing).
- 14 Kraken Ethereum hot wallets are Medium, worded as Kraken's statement of July 2023; 12 were Low.
- The short-trace and scenario sets replay unchanged: their reports carry the labels recorded with
  them. Live traces that end at these wallets now end at a named exchange.
- Not closed by any allowed source and left as gaps: ProBit `0xf71afe21…`, Coinbase `0x71660c40…`,
  Bitfinex `0x1151314c…` and its older cold wallet `3D2oet…`, FTX `0x2faf487a…`, Bittrex
  `385cR5…`, ShapeShift on Bitcoin. Explorer pages that tag them are not read (ADR-0008).

## Addendum (2026-12-20): the gaps looked at again
- **KuCoin** `0x2b5634c4…` and `0x689c56ae…` are no longer gaps: KuCoin's own notice of its 2020 theft, read
  with the ledger, names them at Medium as our match, until 2020-09-26 (ADR-0091).
- **ProBit** `0xf71afe21…` stays a gap. Its reserves page still redirects to the home page; CourtListener's
  search feed ("ProBit Global", "probit.com") and govinfo's full text print no wallet of ProBit's. The Lazarus
  complaint (D.D.C. 1:20-cv-02396, ¶59) traces funds onward to "another virtual asset service provider" it does
  not name; a label saying only that would be ours, so none is built.
- **Coinbase and Gemini**: no statement of either exchange's own in a court record was found (searches in
  `docs/LABEL_SOURCES.md`, section 3); their hot wallets stay where they were.
- **Bitstamp**'s list grew from one page to about 30 (653 wallets on our chains, the first Bitcoin ones among
  them); the importer reads up to 100 pages. **OKX**'s download page lists only a file it does not serve (404);
  the importer tries each listed version of the newest month and never falls back to an older month, so the
  pack keeps its file of 2026-12-03 until OKX serves the new one.
