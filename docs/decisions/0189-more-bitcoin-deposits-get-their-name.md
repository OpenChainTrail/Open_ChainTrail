# 0189: More Bitcoin deposits get their name

**Status:** Proposed (waits for the owner's yes). Rules: TRACING.md §3.3a and §3.4c; builds on ADR-0159 and ADR-0181.

## Context
Of the 41 Bitcoin *stated* cases of the names test (ADR-0154), 13 had no name or another one. Each was followed back from its known answer to the step where the
trace lost it. Two causes stand for eleven of them:
- **Binance, five cases.** It gathers customers' deposits into more than one wallet. One carries a sure label, the other none, and ADR-0159 asked for a label on every payment out.
- **Coinbase, six.** It spends a deposit alone on customers and goes on with the change (ADR-0181). In four the run is longer than the 60 answers and 8 payments allowed; in one the deposit is
  first moved whole into a new address; in one it is spent beside the change of another such payment.

The cases only showed where to look. What counts is below: days and wallets none of the cases is on.

## Decision
1. **A wallet only some of the payments out went to names the deposit address,** when its label is High, at least two payments paid it, and no payment paid an address that a
   label of any level gives to anybody else. Wallets without a name do not hinder. A Medium label is not enough: on trial days two companies' accounts at Binance, labelled as the companies', gave wrong names.
   Where the newest page of the address's history names nobody, one page more is read for this: one of the five cases was swept into the named wallet until August 2025 and into another since.
2. **The change is followed for up to 12 payments and 120 answers** (8 and 60 before), and the rule may read three times a trace's own budget of payments in one trace (once
   before): in two cases a larger branch had used it all up.
3. **The run may begin one payment later or beside it:** where the deposit is moved whole into one new bc1 address that is then spent alone on five or more; and where the deposit is spent on few, together
   with the change of a payment that spent another such address alone on five or more. All of it put together alike, as before.

## Measured
Rule and pass marks were written down, with checksums, before the days were drawn: at least 100 judged, at most 5% wrong with 95% certainty.

RESULTS

## What it cannot do
- Say whose account it was: only the company can.
- The rules were shaped by the cases, so those prove nothing about it; most labels on both sides rest on shared spends.
- Two cases are no rule's fault. *stated-010* was emptied into an account its company held at another exchange: a label on that account is needed. *stated-070* GARANTEX
