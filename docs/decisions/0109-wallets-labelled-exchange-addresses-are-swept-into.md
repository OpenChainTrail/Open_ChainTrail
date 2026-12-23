# 0109: The wallet an exchange's labelled addresses are swept into

**Status:** Accepted (2026-12-22), built in as `data/labels/swept-into-wallets.toml` under the
owner's standing directions of 2026-12-19 (the more labels the better, each with its confidence
shown) and 2026-12-22 (link wallets by how they move money). The owner has not yet read this pack;
it is one pack file and one tool, removed by deleting them.

## Context
- An exchange gathers its customers' deposit addresses into a collecting wallet: transactions that
  spend many deposit addresses and pay one address, with no change. ADR-0102 and ADR-0105 name the
  addresses spent together. The address paid is the exchange's too, and nothing named it.
- ADR-0100 measured "swept into it" as a rule at trace time and did not build it: its truth came
  from the same list as its names. A label pack can be measured apart from the trace, in every run.
- Measured before the tool was written (2026-12-22, 849 addresses whose holder is known, one page
  each): 25 of 26 addresses found this way that already carried a label named the same exchange.

## Decision
1. **Anchors.** Bitcoin addresses a built-in pack lists as an exchange's, at Medium or High. Address
   sets are not read. At most 150 of an exchange, drawn at random with a fixed seed.
2. **What is read.** The first history page of each anchor from mempool.space, one request at a
   time, 3 seconds apart (1,329 requests on 2026-12-22). A cut answer is asked for again once after
   30 seconds and once after two minutes; then the run stops and can be started again.
3. **A sweep** is a confirmed transaction that spends an anchor and has exactly one output with a
   value, to an address that is not among its inputs. A sweep with an input another owner's label
   names is refused.
4. **An address is taken** when 3 or more sweeps (`MIN_SWEEPS`) pay it, those sweeps together spend
   2 or more labelled addresses of one exchange (`MIN_ANCHORS`), and no sweep of another exchange
   pays it. An address a pack already labels is not written; it is counted.
5. **An exchange is left out whole** when any address found for it carries another owner's label.
6. **What is written.** Category exchange, basis `derived` ("Our match" in the app), Medium, with
   the caution: "Inferred: addresses labelled as this exchange's were emptied into this address in
   several transactions that paid nobody else. The exchange has not confirmed this address; an
   account holder who is paid whole coins without change would look the same." Each group's note
   says how many sweeps paid it and which packs labelled the addresses spent.
7. **Medium, so it ends a trace**, like the other packs that rest on addresses spent together.
8. **The measurement is part of every run** and written into the pack's description: of the
   addresses found that already carried a label, how many named the same exchange, how many of those
   by a pack that labels none of the addresses spent, and how many named another owner.

## Measured (2026-12-22)
- 1,329 anchors of 106 exchange names read. 14 new addresses of 12 exchanges (Kraken 2, HitBTC 2,
  796, BTCC, Bitcurex, Bitfinex, BtcTrade, Bybit, Coinbase, Exmo, Luno, MaiCoin 1 each).
- Of 36 addresses found that already carried a label, 35 named the same exchange, 8 of them by a
  pack that labels none of the addresses spent. The one other: sweeps of an address WalletExplorer
  names CoinChimp pay an address it names BitLaunder; CoinChimp is left out (point 5).
- No address was paid by sweeps of two exchanges.
- This is a small sample: 35 of 36 does not rule out an error of several in a hundred. It is said
  as measured, and the pack is small enough to be read in one sitting.
- Named ends of the sampled short-trace payments (`cargo run --release -p ct-verify --example
  named_ends`): 30 of 58 before, 31 of 58 after; with same-wallet names counted 37 of 64 before, 38 of
  64 after. The one more is a Bitcoin payment that ends at the Exmo address above.

## What stops a wrong name
- One payment proves nothing: three sweeps, two labelled addresses.
- A sweep that pays two outputs is a payment with change, or a payout, and is not used.
- Another owner's label on an input refuses the sweep; on a found address it leaves the exchange out.
- The caution is shown beside the name everywhere; the basis is "Our match", never the exchange's
  statement.

## Not done
- A second page of an anchor's history, and more than 150 anchors of an exchange (Coinbase's 69
  anchors gave one address: its sweeps pay many addresses once each).
- The same on Ethereum and Tron, where exchanges' forwarding is already rule 15.
- Not in the weekly refresh (ADR-0106): 1,329 paced requests, before a release.

## Addendum of 2026-12-23: a second run, and two steps measured and not built
- **Second run.** After ADR-0110 and ADR-0111 added exchange addresses, the tool was run again with
  `--limit 400`: 1,949 more labelled addresses read (3,278 in all). The pack has 16 addresses of 13
  exchanges (one more of Bybit; Pionex, anchored on the addresses DefiLlama lists for it, a third
  party's). Of 41 addresses found that already carried a label, 40 name the same exchange, 9 of them
  by a pack that labels none of the addresses spent. The saved pages are kept outside the repository;
  `--from` makes the pack again from them.
- **Not built: the page of an address too few sweeps were seen to pay.** Read for the 165 such
  addresses of the first run: none reached three sweeps of labelled addresses. 124 are paid whole
  once only; the 20 paid whole three times or more are paid by sweeps of addresses no pack labels,
  which this rule cannot count. More labelled addresses find more wallets; deeper pages do not.
- **Not built: ShapeShift's deposit addresses (ADR-0111) as anchors here.** Of 400 read, one is
  spent by a transaction with a single output: that service spends its deposits in payments with
  several outputs, so this rule has nothing to say. Naming the addresses spent together with them
  is ADR-0102's rule with a third party's anchors, and needs its own measurement.
