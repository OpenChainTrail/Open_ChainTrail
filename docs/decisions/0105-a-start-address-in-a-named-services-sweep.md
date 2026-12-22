# 0105: A payment into an address that a named service sweeps ends at that service

**Status:** Accepted (2026-12-22), under the owner's direction of 2026-12-22 to link wallets by how
they move money and to judge which links are worth building. One engine rule, measured before it
was built; removed by deleting `start_wallet_named` in `crates/ct-trace/src/btc.rs`.

## Context
The owner's example was a company paying from 80 addresses at once. That link, addresses spent
together belong to one wallet (TRACING.md §3.1), is the strongest there is and is already used: for
label packs (ADR-0052, ADR-0102) and, in a trace, to name a service's sweep from a label on any
address swept with the traced coin (`label.same_wallet`). Groups are not what is missing. A name
for a group is, so the links worth building are the ones that carry a name from a wallet a label
names to one no label names.

One place did not use the link. A forward trace never treats its start address's own sweep as a
service stop, because a scammer gathering victims' payments looks the same as an exchange gathering
deposits (TRACING.md §2). Many payments people trace are payments *into* a deposit address at an
exchange: a scammer often gives a victim their own deposit address. There the trace followed the
exchange's sweep into its main wallet and answered "Likely service (busy wallet)", unnamed, although
every other address in that sweep carried the exchange's label. On the sampled Bitcoin payments of
the short-trace set this was 2 of the 13 unnamed ends listed (75 of 75 swept addresses labelled
Mercado Bitcoin; 69 of 69 Luno).

## Decision
1. **The rule.** Forward, a transaction that spends a start address is judged like any other
   transaction when at least `START_WALLET_LABELLED_MIN` (3) of the *other* addresses spent with it
   carry a label the trace stops at, and every such label on the transaction's inputs names one
   service. Where the transaction's shape is then a service's (a sweep, a batch payout), the trace
   ends there: "Likely ‹service›: deposit swept together with N other addresses", at the start
   address, `label.same_wallet`, at the lower of the shape's and the label's level. Its evidence
   says that the trace starts at the address and why it ends there.
2. **What does not end it.** A label on the start address alone (the user chose to trace from it,
   and scam collection addresses are labelled too). One or two labelled addresses among the
   others: they could be another party's inputs in a transaction two parties build together.
   Labels of two services. A CoinJoin, which is handled before this rule and never links its
   participants. A label the trace does not stop at (Low, a person's, a perpetrator's).
3. **Wording.** The name is an inference from a label, shown as "Likely", with the label's source
   and caution as for every `label.same_wallet` lead. Nothing new is said about the wallet the
   sweep pays: the lead is at the address the payment went to.
4. **Backward traces** are unchanged.

## What stops a wrong name
- **Labels that disagree.** One stopping label of another service anywhere among the inputs, the
  start address included, and nothing is named: the sweep is followed as before.
- **A CoinJoin** is recognised before this rule and ends as a mixer; its inputs are never linked.
- **A transaction two parties build together** (a payjoin) has one or two inputs of the other
  party. Three labelled addresses of one service among the others rule that reading out.
- **A custodian sweeping for several clients at once.** Where labels name two of the clients, the
  rule says nothing (first point). Where only one client is labelled, the name would be that
  client's while the wallet is the custodian's. The lead is therefore worded "Likely", it is an
  inference never above Medium for a sweep of fewer than the shape rule's High threshold, and its
  evidence quotes the label it rests on with that label's source and caution.
- **Weak labels do not count.** Only labels the trace stops at: a service category, at or above
  the trace's stop level (Medium unless the user chose otherwise), never a person's or a
  perpetrator's. A label on the start address itself never counts toward the three.
- **A wrong label** is the remaining risk: the rule is as good as the labels it reads, which is
  why the lead names them.

## Measured
- **Error on held-out labels** (`cargo run --release -p ct-verify --example same_wallet_eval --
  --spends <file>`): leave one out over 5,560 stored transactions that are no CoinJoin: 884 from
  the short-trace recordings, the spends of exchanges' published addresses read for ADR-0102, and
  the spends on the newest page of 164 addresses read from mempool.space on 2026-12-22 for this
  measurement (addresses that an exchange's own list, a court record, GraphSense or a block's
  coinbase names, of 13 services WalletExplorer also names). An input address's own labels are
  hidden and the rule is asked of the other inputs; the answer counts only where no pack names
  both sides, so no list is checked against itself.

  | Labels used | Addresses asked | Same service | Another | A sanctions list's person |
  |---|---|---|---|---|
  | Without the packs this project made from shared spends | 137 | 130 (Huobi 102, AntPool 14, 50BTC 5, Binance 3, BitMinter 3, EclipseMC 3) | 1 | 6 |
  | Every pack (with those of ADR-0107, on main since) | 286 | 279 (Huobi 103, OKX 87, SwissBorg 17, AntPool 14, Crypto.com 9, Deribit 8, ten more) | 1 | 6 |

  The first row is the independent one: an exchange's own list, a court record or a block's
  coinbase on one side, WalletExplorer's wallets on the other. Huobi carries most of it, because
  the published lists are recent and WalletExplorer's wallets are old; without Huobi it is 28 of
  28 over five services. The second row adds the packs of ADR-0052 and ADR-0102, which were
  themselves made from shared spends with a published address, so for those addresses a shared
  spend confirms a shared spend: it shows the packs are consistent, not that the rule is right.
  The one "another" is an address a block's coinbase gives to Huobi's mining pool, spent with
  addresses WalletExplorer gives to Huobi the exchange: one company, two names. The 6 are
  addresses a sanctions list gives to a person, swept by OKX, Bittrex or Huobi: that person's
  deposit address at the exchange, which the engine follows and reports as such (ADR-0052 found
  the same four at OKX). The two spends files are kept with the project's measurement files, not
  in the repository; without `--spends` the example runs on the recordings alone.
- **Named ends** (`--example named_ends`, the sampled forward payments; the largest service end of
  a trace is named in):

  | | Bitcoin, listed half | Bitcoin, other half | All chains |
  |---|---|---|---|
  | Before, the measure's own count | 12 of 25 | 8 of 14 | 28 of 59 |
  | Before, same-wallet names counted too | 13 of 26 | 9 of 14 | 30 of 60 |
  | After, the measure's own count | 11 of 22 | 8 of 13 | 27 of 55 |
  | After, same-wallet names counted too | 16 of 27 | 11 of 15 | 35 of 62 |

  The measure's own count never took an end the engine names from a label on the same wallet
  ("Likely ‹service›: …") as named or as a service end. It is kept as it was, so the third row
  falls: traces that ended at an unnamed busy wallet now end at such a name and leave that
  count. `named_ends` prints the same-wallet ends in columns of their own, and the second and
  fourth rows are the comparison. The rule was found on the listed half only; the other half,
  whose traces are never listed, gained 2 as well. The share of the traced amount at an unnamed
  service fell from 22.26% to 17.44% and from 15.20% to 11.75%.
- The sampled payments were drawn from the chain by a fixed rule, so many are deposits at a
  service. On a person's own case the gain is where the address they paid is itself a service's.

## Measured and not built
- **Tron, who first paid an address:** the first payer of 139 labelled exchange wallets carries
  another exchange's label about as often as the same one (11 against 16 in the first 85 read): a
  new wallet's first coins are usually a withdrawal from somewhere else. No name from it.
- **Tron, who lends an address energy:** 30 of the 139 wallets have lenders, 31 of the 33 lenders
  carry no label, and two lend to several exchanges at once (rental desks). No name from it.
- **Same key on Ethereum and Tron** (the two chains derive an address from the same 20 bytes of a
  key's hash): 30 addresses are labelled on both chains, 30 name the same service. Sound, but none
  of the unnamed ends has a labelled twin; carrying labels across is a label-pack step (as
  ADR-0103 does between EVM chains, only for an account that has signed on the target chain) and
  is left as a ROADMAP item.
- **Bitcoin change of a named service's payment:** on the stored transactions the output the
  change rule picks carries the payer's own label in 15 of 15 cases where it carries any, and 3
  unlabelled outputs would gain a name. Too few to measure an error; it needs live reads.
- **Sweeps into a wallet no label names** (the service's next main wallet): the sweep's own end is
  now named by this rule. Naming the receiving wallet for later traces is a label-pack step that
  needs live reads of labelled addresses' spends, and a sample whose truth is not the naming list
  (ADR-0100, "Bitcoin: measured, not built").

## Consequences
- More traces that start at a deposit address end at a name. A trace that used to run on through
  the service's main wallet stops one step earlier, at the address paid.
- Reports of the short-trace set are unchanged (it runs without labels); the blind reference
  implementation has no labels and is untouched.
- `ct_trace::rules` prints the threshold under "Named from the same wallet".
