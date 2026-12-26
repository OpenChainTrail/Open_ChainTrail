# 0149: A company's payment is known by the address its change comes back to, as counted on the ledger

**Status:** Accepted (2026-12-26). Adds to 0125, 0139 and 0140.

## Context
The WannaCry payment of 3 August 2017 (`409803bb…`) was answered with "HitBTC". The coin was spent beside four other coins in
`131551e3…`, which paid 32.02 BTC to HitBTC's address and left 0.41 BTC at `1ArG3JwEbF4WrCiEnXQXUAgQumAVzqnQHD`, an address labelled as
Changelly's. So the money had been deposited at Changelly, which paid somebody else at HitBTC out of it. This is the fault of ADR-0125
again, a stranger's payment followed as the person's. **Why it came back:** ADR-0125's rule works only where a label's note says "change
address", which a service itself must have said; ADR-0140's needs the labelled address among the *inputs*, and Changelly's change address
is not one here. An earlier repair of another WannaCry payment (`35e5d5fe…`) fell under the second. Nobody had looked at which labelled
addresses take a wallet's change without saying so.

## Measured first
The open copy of the ledger (registry.opendata.aws/aws-public-blockchain), payments that spend the coins of two addresses or more and have
two outputs, neither to an address spent from. An address's payer is *known* where the spent addresses carry a label.

- **The simple rule fails.** "One output is at a labelled service, the other is not" names the payer wrongly nearly always: of the
  stored payments whose payer is known, 0 right and 167 wrong (`cargo run --release -p ct-verify --example change_to_service_eval`). People pay
  exchanges in just this form. Not built.
- **An address can be known, though.** Counted for each address: `paid`, how many such payments pay it; `left_over`, how many of them pay
  it less than each coin they spend; `paid_back`, how many payments of that form spend a coin of the address *and* pay it back. A
  change address has many of the last two; a deposit or a cold wallet has not.
- **The lines** were first set on 48 days (`left_over` at least 80% of `paid`) and tried on 790 others: 10,468 right, 0 wrong. That line left
  out Changelly's own address (73%), whose payer was right 33 times of 33. So a second, wider line was drawn on those 790 days, and
  tried on 395 days that neither had seen.

| | addresses | companies | payer known: right | wrong | payer not known |
|---|---|---|---|---|---|
| 790 days, on which the lines were drawn | 27 | 16 | 8,779 | 0 | 1,176 |
| 395 days never read before | 27 | 16 | 4,090 | 0 | 593 |

## Decision
1. **The list.** `data/labels/change-addresses.toml`, written by `tools/import_change_addresses.py` from the counts in
   `tools/fixtures/change_addresses/counts.json`: labelled addresses paid 20 times or more, at least half of them left over, paid back at least
   half as often as paid, and at least 10 left-over payments from a known payer, of whom at most one in 100 has another name. A
   `[[change]]` row holds the counts and no name: the address's own label names it.
2. **How a trace reads it.** The index adds "its wallet's change comes back here" to the label's note, so the words are kept with the trace's
   labels and its result can be made again. `label.change_address` then applies as in ADR-0125, but only to a payment of the counted form:
   exactly two outputs, coins of two addresses or more, less for that address than each coin spent, no sign of several parties, and no
   coin spent at an address whose label has another name. Never surer than Medium.
3. **What it says.** "Likely Changelly (swap service): deposit spent in one of its own payouts", with the count named among its evidence.

## Consequences
- The WannaCry payment's largest end is Changelly, not HitBTC, and nothing HitBTC received is called the person's
  (`ct-verify/tests/built_in_change_address.rs`, with the real transactions and the built-in labels).
- Changelly's own row on the days never read: 19 right of 19 known, 157 payers not known before.
- The counts do not say who the unknown payers are; the "right" ones are named by labels that rest partly on shared spending, the same kind
  of ledger fact. So Medium, and "likely".
- A name can only be as right as the address's label. Changelly's is a third party's.
- The list is a photograph: an address a company starts to use later is not on it. It is counted again by hand.
