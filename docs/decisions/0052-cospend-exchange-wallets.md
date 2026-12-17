# 0052: Exchange wallets from co-spending with two unrelated court filings

**Status:** Accepted (2026-12-16: the owner approved the Kraken and Gemini labels). Proposed 2026-12-14 as a
dry run; the pack is built in as `data/labels/cospend-exchange-wallets.toml`.

## Context
Traces rarely end at Coinbase, Kraken, Gemini or Cash App, because none of them publishes its
wallets and no openly licensed list exists (docs/LABEL_SOURCES.md, round of 2026-12-14: more than
50 exchanges, swappers and processors searched, nothing new to import). Court filings do name
addresses at these exchanges, in two kinds that come from unrelated parties:

- **Government filings** (forfeiture complaints, affidavits): a withdrawal from the exchange is
  named by hash, and the address that paid it is read from the ledger. These are in
  `court-exchange-wallets.toml` (Kraken 35 and Gemini 14 Bitcoin addresses, among others).
- **A private plaintiff's tracing tables**: S.D. Fla. 9:16-cv-80060, documents 191-1, 198-1,
  213-1, 213-2 and 217-3, columns "Owner Name" and "Address To". These name Kraken, Coinbase,
  Gemini and Cash App beside hundreds of addresses. The tables do not say how each owner was
  found. ADR-0044's ledger test cannot confirm them, because these exchanges publish no wallet.

On its own, neither kind of filing is enough to label more of an exchange's addresses. But when
one Bitcoin transaction spends an address of each kind, both attributed to the same exchange,
the two filings agree with each other through the ledger. The other inputs of that
transaction then belong to the same wallet by common-input ownership (TRACING.md §3.1), which
the app already uses for "Label an exchange from your own withdrawal" (ADR-0050).

## Proposed rule
1. **Anchors.** Use one address that a government filing ties to exchange X, and one address
   that a second, unrelated filing names as X's. Each address must be printed in full and pass
   its checksum. A misprinted address is never guessed.
2. **The transaction.** It must spend at least one anchor of each kind for X, and no input may
   carry a label that names another owner. Sanctions-list labels of persons are exempt, because
   an exchange's deposit address can be listed for its customer. Refuse a transaction that
   looks like a CoinJoin: the app's own classifier, as in ADR-0050. The dry run used a cruder
   test, refusing when one output value repeats across a third of the outputs.
3. **What is labelled.** Every other input address of that transaction gets the label "input
   address of an X consolidation or payout transaction (inferred)". An address that already has
   a label keeps it. Each label is Medium, with a caution saying it is inferred and that the
   exchange has not confirmed it. Its note names the transaction and both anchors' documents.
4. **No input limit.** ADR-0050's limit of 60 inputs does not apply: exchange consolidations
   spend hundreds of inputs, and the two anchors stand in for the user's own knowledge.
5. **No outputs.** A batch payout's outputs are mostly customers, and which output is change is
   only a guess (§3.2), so no output is labelled.

## Dry run (2026-12-14)
- **Seeds:** 165 addresses in the tables stand beside Kraken, Coinbase, Gemini or Cash App. 90
  pass their checksum (Coinbase 43, Kraken 38, Gemini 8, Cash App 1). The other 75 are
  misprinted and were dropped.
- **Ledger read:** the first history page of each seed on blockstream.info, 90 requests 2.5 s
  apart. This found 708 transactions that spend a seed.
- **Anchored transactions:**
  - Kraken: 74, which spend 9 distinct government-filing Kraken addresses.
  - Gemini: 67.
  - Coinbase and Cash App: none, because no government-filing address of theirs is spent with
    a seed. Nothing is inferred for them.
- **Disagreement:**
  - No anchored transaction spends an address labelled for another exchange.
  - Across all 708 transactions, one Coinbase-seed transaction also spends an address that the
    mining-pool pack names. That transaction is not anchored.
  - Several Kraken transactions spend an address on OFAC's list of a person, which fits a
    customer's deposit address.
- **Result:** 6,606 new addresses in 108 transactions (Kraken 6,504, Gemini 102), in
  `data/label-candidates/cospend-exchange-wallets.toml`.

## Open points for the owner
- Is the plaintiff's table independent enough? Its attributions may come from a commercial
  tool. The agreement with the government filings is what the rule rests on, and it held in
  every anchored transaction read.
- Should the rule also run on more pages per seed (more transactions), and on other cases'
  tables once their exchange's addresses can be anchored?
- Most of these addresses were used once, in 2021–2022. They name old trails well and later ones
  rarely, the same limit ADR-0050 states.

## Decision (2026-12-16)
The owner approved the Kraken and Gemini labels, and the candidate pack moved to `data/labels`
unchanged: 6,606 addresses, Medium, `basis = "derived"`, so the app words every one as this
project's match ("Our match") with the pack's caution, never as the exchange's own list.

Before it moved, the 108 transactions were read again with the app's own reader and classifier
(`ct-cli btc tx`, 3 s apart), as point 2 asks:
- None is a CoinJoin by the app's classifier: 80 ordinary transactions, 17 consolidations and 11
  that spend many addresses to a few recipients.
- No input of any of them carries another exchange's label, and no transaction mixes Kraken and
  Gemini inputs. One input is on OFAC's list of a person (exempt, as point 2 says).
- None of the 6,606 addresses has a label in another built-in pack.

The offline short-trace replays (labels off) pass, and the measured error rates, whose court rows
read the built-in labels, are unchanged against their baseline.

Left for later: the reader as `tools/import_cospend.py`, so the rule can be rerun as new filings are
found; more history pages per seed; other cases' tables once their exchange can be anchored.

## Consequences
The candidate pack moves to `data/labels` under its caution, `THIRD_PARTY_NOTICES.md` is
regenerated, and the reader becomes a tool (`tools/import_cospend.py`) that can be rerun as new
filings are found. The ledger read is paced like every other Bitcoin read (one client of a host at
a time).
