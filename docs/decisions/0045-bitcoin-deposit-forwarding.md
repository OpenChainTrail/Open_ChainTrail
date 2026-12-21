# 0045: Bitcoin deposit forwarding: stop at an exchange deposit address by its history

**Status:** Accepted (2026-12-13).

## Context
The measured error rates (TRACING.md, "Measured error rates") showed the Bitcoin trace missing
exchange accounts: of the 37 deposit addresses at exchanges that forfeiture complaint
1:20-cv-00606 and 1:20-cv-02396 describe, 27 were followed on as if the depositor still held
the coins (`service-stop-court-accounts`, 27 of 37). An exchange sweeps a customer's deposit
address together with a few other customers' deposits, which is too small a sweep for the shape
rules (§3.3a: a sweep is noted from 20 input addresses and stops from 50), and a deposit address
has too little activity for the busy-wallet rule (1,000 transactions). What the address does
over time is distinctive: payments from many different senders, each swept on soon and whole,
always with other addresses' coins, never with change back.

## Decision
1. **The rule** (TRACING.md §3.3a, "Deposit forwarding"; `ct_heuristics::btc::deposit`, its
   thresholds named constants beside their tests): forward only, at the address checked in
   forward step 3, where the busy-address rule did not stop, at stop levels Medium or lower, not
   as of a block, when the address's activity counts show at least 6 transactions. One page of
   the address's confirmed history (Esplora's newest 25) is read, once per address per trace,
   counted against the address-check budget; a full page's oldest block is left out (a page can
   end inside a block, and the two Esplora hosts cut one block differently). The rule holds with
   at least 3 receipts from at least 3 distinct sets of senders, no spend paying the address,
   spends × 4 ≥ receipts × 3, at most 3 of its coins per spend, at least 80% of the spends with 2
   or more other input addresses, and at least 80% of the timed coins swept within 14 days.
   The coin then ends at "Likely service: deposit address", Medium, with the counts, the page's
   dates and the other reading (one owner forwarding each payment with other addresses of their
   own) in its evidence. With labels on, a stopping label that every spend on the page paid names
   it ("Likely ‹label›: deposit address", at most the label's confidence).
2. **Medium only.** The other reading is a real launderer's pattern, so the rule never says High.
3. **Not as of a block.** The page is read today; what the address did after the as-of block
   would decide. So every short trace (all as of a block) and every golden case (address checks
   off) is unaffected: no stored report changed.
4. **Data kept and checked.** Recordings keep the pages read (`Recording::histories`); "Verify
   facts" proves each page transaction like any other and checks the page complete against each
   source (the same transactions between its oldest and newest blocks; a newer one by the trace's
   tip leaves it unchecked: the page may have been read before that block). The court error-rate
   corpus stores the pages its traces read, both Esplora hosts agreeing
   (`examples/error_rates.rs court-histories`); that is 283 pages and about 14.6 MB, so the
   corpus limit is raised from 10 MiB to 24 MiB.
5. **The blind reference** (`tests/reference_btc`) gains the rule from the TRACING.md paragraph,
   a boundary mode and four mutations. It is not blind for this rule: the same session wrote both
   (DISAGREEMENTS.md says so); a second reader should redo it.

## Measurements (2026-12-13)
**Tuned on** the 1:20-cv-00606 and 1:20-cv-02396 deposit addresses: `service-stop-court-accounts`:
7 of 37 (27 of 37 without the rule, measured by turning it off
and replaying the corpus); the defendants' own addresses stay 0 errors of 44
(`service-stop-court-own`). Not a held-out rate: the thresholds were chosen on these pages.

**Held out** (not looked at while tuning; labels off; first history page from mempool.space,
pacing above 1 s; Python port of the rule, `page_used` and thresholds as above):

| Set (truth) | Read | Busy wallet | Rule tried (≥ 6 txs) | Deposit stop |
|---|---|---|---|---|
| OKX proof-of-reserves BTC addresses, 100 sampled (OKX's own list) | 100 | 12 | 85 | 8 |
| Exchange deposit addresses in other complaints, `court-exchange-wallets` (Binance 2, Coinbase 9) | 11 | 0 | 2 | 1 |
| The same, `court2-findings` (Binance 5, MEXC 1, HTX 1) | 7 | 0 | 6 | 4 |
| Service deposit addresses in research notes (`tayvano-service-deposits`) | 3 | 0 | 3 | 1 |

Of the 18 deposit addresses from other complaints, 8 reach the rule and 5 stop; 10 have fewer
than 6 transactions (the 9 Coinbase addresses among them). Of the 85 OKX addresses reached, 77
do not stop, mostly because sweeps came later than 14 days or the same sender paid repeatedly
(fewer than 3 sets of senders). Recall at OKX is low; the rule was not loosened for it, since a
looser rule fits a launderer's own forwarding more easily.

Negatives (perpetrators' addresses as their sources list them):

| Set | Read | Rule tried | Deposit stop |
|---|---|---|---|
| Court property (`court-defendant-property`) | 188 | 46 | 0 |
| Theft notes (`tayvano-thefts`) | 19 | 8 | 0 |
| Ransomware (`gs-ransomwhere`, `gs-ransomware-2019`) | 200 | 5 | 0 |
| Plustoken, Twitter hack, Electrum phishing, Africrypt, Lazarus (FBI) | 23 | 7 | 0 |
| Al-Qaeda forfeiture (`gs-alqaeda-forfeiture`) | 155 | 28 | 3 |
| Binance hack 2019 (`gs-binance-hack-2019`) | 44 | 5 | 2 |
| Ponzi schemes (`gs-ponzi-schemes`) | 52 | 31 | 1 |

`gs-lazarus-ofac` (9 stops of 10 tried) is left out: those 10 are the 1:20-cv-00606 exchange
accounts the rule was tuned on. The six stops are at addresses the labels tie to a perpetrator
without saying who holds them, and the ledger says a service does for five: the three Al-Qaeda
addresses' every sweep paid `1NDyJtNTjmwk5xPNhjgAMu4HDHigtobu1s`, in Binance's own reserve list
(`ex-binance`); a Binance-hack address and the Ponzi address were swept into wallets with 42,008
and 133,870 transactions. The sixth (`3DoSXzGZFbUnw4dC5Cwj7GZ7aKPLwFcKSg`, Binance hack) is spent
in batches to many outputs, a service's spending, but nothing names it: unresolved. No stop was
found at an address shown to be its owner's own wallet. With labels on, these labelled addresses
are followed through before the rule is reached (§2), so in the app they would not stop.

The address lists and scripts are in the project files (`stage1-heldout/`), not in the
repository: a held-out set kept beside the code would be tuned on next time.

## Consequences
- Forward traces with address checks on read one more request per new address with 6 or more
  transactions, inside the existing address-check budget.
- The court row drops from 27 to 7 errors, but it is a regression check, not a held-out rate.
- Open: a held-out error-rate row built from the other complaints' deposit addresses (8 reached
  so far: too few for a rate); a second, independent reader of the rule for the reference.
