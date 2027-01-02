# 0154: Names are measured over whole traces

**Status:** Accepted (2026-12-26); the owner approved the plan the same day. The case list, the labels switched off and the way an answer is
judged (points 1 to 5) were committed before the first case was read. Two things changed once the first had been read, for its size (14 MB) and time
(a minute and a half), not for what it gave: a fifth of the largest group is read instead of all of it, and large readings stay out of the
repository (point 8).

## Context
What a person takes from a trace is a name: "ask Binance". The error rates of ADR-0035 measure the rules one at a time with the labels switched
off, and `named_ends` counts how often a name is given, not whether it is right. ADR-0015 asks for the error rates of "the label data shipped" and
no such rate existed. Nothing measured the answer itself.

Some payments have an answer that does not come from this program: court papers that name the exchange whose customer an address belongs to, and
papers that describe a wallet as a person's own.

## Decision
1. **The cases** are listed in `crates/ct-service/tests/names/cases.json`, 288 of them, in four groups that are never added up:
   - *stated* (30): deposit addresses at 7 exchanges as a complaint or warrant states them, mostly from the exchange's own records;
   - *in court orders, not confirmed* (39): as a plaintiff's tracing firm gave them to the court;
   - *in court orders, the ledger agreeing* (128: all 67 on Ethereum and Tron, and every fifth of the 299 on Bitcoin, by its number): the same, but kept in our label pack because every payment out goes to wallets the exchange
     publishes. A trace looks for much the same, so this group flatters and says so;
   - *people's own wallets* (91: 51 Bitcoin addresses, 40 on Tron): no service is there.
2. **One payment before.** The trace starts one payment before the address: on Bitcoin at the largest coin the payment into it spends, on Ethereum and
   Tron at the last transfer of the same coin into the payer. The payment into it is the one the document gives, else the oldest whose trace gets as
   far as the address, of the first five. Only what happens before the address decides which one is taken.
3. **The app itself runs,** with its normal settings and labels and the notes it says beside a trace. Everything it reads is saved, so a case runs again
   with no request. Left out: the swap networks' own records and arrivals on other chains.
4. **Off:** every case's address in every pack; the three court packs and the one made from them; every group or set of a project-made pack whose note
   says it rests on a court document or on those packs, also where it names other sources beside them. The lists here carry no such notes (ADR-0171):
   `data/labels/names-test-off.json` says which those are. It is made from the full records and arrives with them.
5. **Judged by the money that went through the address.** *Wrong*: another service's name holds more of it than the right one, however little.
   *Right*: the right name holds at least half. *No name*: the rest. *Not decided*: the money never moved on, no trace gets there, or a source failed;
   listed, not counted. At a person's own wallet a service's name there is wrong. "Possibly" is counted apart, never as a name.
6. **No percentage** where ADR-0035's rule forbids one: at least 35 decided cases, at least 5 services, none over a quarter.
7. **Results are published as they come,** in `docs/tracing/NAMES.md`. A wrong name is fixed, or explained there, before a release. A missing name does not hold a
   release up. A case that led to a better rule stays in the list, and is named here from then on as no longer independent.
8. **CI runs every case whose reading is in the repository on every change** (those of up to 150 kB: a trace through an exchange's wallets holds far
   more; the others are run where they were read, and the page keeps what they gave with its day). It fails on a wrong name nobody has explained and on a right name that is lost. A name lost because its label was
   taken back is accepted by writing the results again, which shows in the change. A case whose trace now asks for something not saved is "not decided: needs
   reading again" and fails nothing, because the weekly labels can send a trace another way; more than a fifth of them do. `cargo run --release -p ct-service --example names -- read <chain> <ids>` reads them.

## Consequences
- The list is small, from the United States, about crime, and three quarters of it is one exchange's. It finds wrong names; it does not say how often a stranger's
  trace is named.
- Labels made by hand from "labels the built-in packs hold" cannot be told apart by their notes. If one of them began with a court address, it still counts.
- The documents can be wrong. An allegation is not a finding, and the second and third groups rest on a plaintiff's own tracing.

- **The list grew once** (2026-12-27): 36 *stated* cases from filings read that day, *stated-031* to *071*, listed before the first was read. Five addresses
  that only a tracing tool gives to the exchange keep their numbers and are no cases. The 11 on Ethereum are read in January: they take about 2 million
  units of Alchemy's free monthly 30 million. The first run showed one label of ours to be wrong: *stated-038* is Binance US's, which its complaint
  calls "Binance" for short.
- **One case read again from another payment** (2026-12-28): *stated-054*. ADR-0162 ends the first trace at Paxful, whose wallet the money was paid into whole and
  which then paid 31 receivers in one payment, the address among them. That is where such a trace should end, so by point 2 a later payment into the address was taken; the
  answer is Binance as before. That payment too goes to many receivers at once: the case shows that the address is named, not that the money before it was the customer's.

- **Blind for two days** (2026-12-29 to 12-31). The test found the labels of point 4 by words in their notes. The notes left the lists on the 29th
  (ADR-0171), nothing failed, and labels that may rest on the cases' own documents were on. No result was published from it. With them on, 26 more Bitcoin
  cases seem to get their name; with them off again 5 do, all from newer labels. The test now fails where a list or a name that is to be off is not found.

## No longer independent
- *stated-031, 035, 039, 055, 065, 066, 071* (2026-12-27): their missing names led to ADR-0159. *ordered-006* and *ordered-009* got their names from it unasked.
- *stated-002, 003, 004, 005, 007, 008, 009* (2026-12-27): how these seven were paid on shaped the rule of ADR-0156: a service pays small
  groups of customers one payment after another, each out of the change of the one before, so their receivers are counted together. They say nothing
  for or against that rule; it was tested on other payments.
- *stated-001 to 009* (2026-12-31): how these Coinbase deposits were spent shaped the rule of ADR-0181; 001 and 006 are new to this list.
- **All 41 *stated* Bitcoin cases** (2027-01-01): the 13 without a right name were followed to the step where the trace lost them, and ADR-0195's rules came from
  that. All 41 come right now, which shows only that nothing was lost. How the app does is said by new cases, scored once (ADR-0195, ADR-0201; first in NAMES.md and the README).
