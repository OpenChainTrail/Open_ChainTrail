# 0138: A wallet known only by its activity is "busy wallet, owner unknown"

**Status:** Accepted (2026-12-25).

## Context
A trace stops at an address with 1,000 transactions or more, since the money of many people may be mixed there. That is a good reason to stop. It is thin evidence
for what the app then said: "Likely service", counted in the answer's services bar as "a service (an exchange or similar)". A trading program, a company or one
very active person has as many.

Every such address among the stored test traces and the error-rate cases (163, contracts left out), asked of the built-in labels:

| Chain | 1,000 to 9,999 | 10,000 or more |
|---|---|---|
| Bitcoin | 28 of 64 have a name | 32 of 63 |
| Ethereum and rollups | 1 of 9 | 23 of 24 |
| Tron | none met | 4 of 4 |

No name is not proof of no service. It does mean that nobody the project reads can confirm one.

## Decision
1. An end whose only evidence is activity (`service.busy_address`, `service.busy_wallet`, `service.same_wallet`) and whose address has no label is called **"Busy
   wallet, owner unknown"**, at every level of activity: in the Story, the lists, the graph, the reports and the exports.
2. It has **a bar of its own** in the answer and is never added to the services.
3. A label the trace did not stop on is still said, with its caveat: "Busy wallet; one low-confidence source calls it …".
4. Nothing else changes: the trace stops where it did, amounts, confidence and rule are the same, and the advice still offers to ask for records, since a service may run it.
5. Ends found by how money is handled (a sweep of deposits, a payout to many) stay "Likely service": that is evidence of a service's work, not of activity alone.

The engine's own title in saved files keeps its old words, so that a saved trace reads the same in any version; the app and the command line name it when they show it.

**With it:** the panel's "Mixed money: amounts are estimated shares" is left out where no amount is a share, and where 99% or more of what the ends got is certain
whatever the rule (ADR-0046), that is said before the shares.
