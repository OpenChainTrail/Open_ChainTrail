# 0132: A shared-signature Bitcoin address is named by a company's key

**Status:** Accepted (2026-12-24).

## Context
Some services give each customer a Bitcoin address that several keys share, and put a key of their own into every one. The addresses are too many to list
and new ones are made each day, but the first payment out of one shows its script, and the service's key in it. The second round of the project's linking
study counted the keys that stand in many such scripts, on days of 2022 to 2026 of the
[open copy of the ledger](https://registry.opendata.aws/aws-public-blockchain/), and asked whose addresses hold them. Its pass marks were written down
before the data it was judged on was opened.

## Decision
1. **A list of keys, not of addresses.** A label pack may hold `[[key]]` rows: the keys that all of a service's addresses share, how many keys such an address
   has and how many must sign, the wallet whose label names them, and what was counted. `company-keys.toml` has 9 keys of 6 companies (Roobet, BitMEX, bitFlyer, SuperSlots,
   MoonBit.co.in, Bit-x), seen in 60,526 addresses.
2. **The list names nobody**, as with the contract codes of [0127](0127-an-ethereum-deposit-contract-is-named-by-its-code.md): the name is the label of the wallet
   the row points at. Today BitMEX, MoonBit.co.in and Bit-x have such a label. Roobet's, bitFlyer's and SuperSlots' rows say nothing until one is built in.
3. **An address is of the family only with all of it**: the same number of keys, the same number that must sign, and every listed key among them.
4. **The address proves the key.** A transaction's id does not cover the witness, so a source could show any key there unnoticed. The script made again from the
   keys must give the address itself; else the keys say nothing. The fact checker reads the keys from the raw transaction by code of its own and refuses a script or
   key that does not hash to what the spent output names.
5. **How sure.** Medium at most. The study's instructions said Medium for every row. This record says less for one: where the other keys are enough to sign
   without the company's (bitFlyer's 2 of 3 with one fixed key), anybody could put that public key into an address of their own to look like the company,
   so the name is **Low** and never ends a trace. Where they are not enough, a payment out of the address shows that the company signed it. Never surer than
   the label of the wallet the row points at.
6. **In a trace** (`label.company_key`, TRACING.md §3.6) the name counts wherever a label does, and comes after the address's own label. Nothing more is read: the keys stand in
   the transactions the trace has read. The money ends one step earlier than before, at the customer's own address, before it is mixed with other people's.
7. **On the address page**, in the results, in the reports and on the command line it is marked as inferred, with what it rests on and what it does not show.

The cache keeps whole transactions, so rows saved before this change are read once more where the spend's keys are missing.

## Checked
On eleven days not opened before the rules were fixed (April 2022 to December 2026), 16,418 addresses under a listed key had a name already: **all 16,418 the company its key names**.
Only three companies could be judged so (Roobet, bitFlyer, BitMEX); the other three rest on the count of the first pass alone (4,365 named addresses, none another company's).

Before and after, on real payments saved from the chain: a payment to one of Roobet's customers' addresses, which Roobet emptied with 30 others in one transaction.

| | Before | After |
|---|---|---|
| Ends at | Roobet's wallet, one step later | the customer's address, "Likely Roobet (gambling)", Medium |
| The amount | shared out after mixing with the other 30 | the whole payment, before any mixing |
| Without a label on Roobet's wallet | no name | no name |

Of the real spends tried, all inputs of the two BitMEX payments and the Bit-x payment are named with today's labels. The stored Bitcoin short traces are read without
labels, so their reports do not change, and no error-rate row moves.

## Not decided here
- An address that has paid nobody yet: its script is not on the chain, so no key can be read.
- Taproot addresses, which show one key made of several.
- More companies: a key that stands in many addresses none of which has a name is worth looking up. The count can be made again by hand.
