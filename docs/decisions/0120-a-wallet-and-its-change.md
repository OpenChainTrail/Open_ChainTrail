# 0120: On the page that compares wallets, a payer is linked to the address that took its change

**Status:** Accepted (2026-12-24) for "Are these wallets connected?" ([0115](0115-are-these-wallets-connected.md)). The traces keep
their own change rule ([0038](0038-change-detection-signals.md)); whether they take this one is open (below).

## Context
The page joined few wallets of one owner: 2 of the 12 sets an outside reader argued to have one. Most people's wallets are not spent
together often, but nearly every payment leaves change at a new address of the payer's. The page did not follow it, because the change
rule of the traces is wrong too often to call two wallets one owner's.

A separate study looked for signs that hold. It wrote its rules and pass marks down before it read the test data, fitted a score card on payments of
April and May 2025 whose change is known because later spending joined it to the payer, and tested it unchanged on 2019, 2021, 2023, 2024 and 2026.

## Decision
1. **The card** (TRACING.md §3.5, `ct_heuristics::btc::change_card`): ten facts about each of a payment's two outputs, with the study's
   points. The one that leads by 46 points (99 to 1), at an address never used before, is the change. 150 made-up payments scored
   by the study's own script are the test of our code.
2. **Medium, never High.** The study's mark for High was at most 1% wrong among all payments, and its estimate came out at up to 2.3% at wallets of up to
   20 addresses. At larger wallets one estimate was 11%, so a change link never makes a group of more than 200 addresses.
3. **Chances multiply** along a way through several wallets: 0.98 for a change link, 0.995 for any other step. Under 0.95 the group is Low and
   said with "possibly": two change links in a row are Medium, three are not.
4. **Not where a service is.** The change is never at an address a label, its activity or the way it is emptied shows to be a service's,
   and no payment of a labelled service's wallet is looked at. The study's card has no such rule; it can only take answers away.
5. **What it reads.** Both addresses paid, one history each, within the limit the person set for the search. Eight payments of a
   wallet are looked at before the search moves on to others.
6. **The answer says how it can be wrong:** a payment to two other people can look the same.
7. **The kind of an input's first signature is kept** with each transaction (`TxInput::signature`), as the card compares it. Cached transactions from
   before are read once more.

## What it changed
Read live on 2026-12-24 with the usual limits (60 extra wallets, 3 steps), against the version before:

| Sets | Before | Now |
|---|---|---|
| 12 sets an outside reader argued to have one owner: joined | 2 | 8 |
| 47 sets with owners known by label, labels off: pairs of one owner joined | 17 of 208 | 19 of 208 |
| The same 47: groups that hold two owners | 0 | 0 |
| The reader's sets of strangers: newly joined | | 0 |

The sets of strangers that were joined before still are, at Medium and with the warning: PayJoins, a Lightning channel two people paid into, and the victims of one thief. The gain is at
ordinary people's wallets, whose payments leave change at new addresses; the labelled sets are mostly wallets of services, thieves and companies, which keep their addresses. The reader's
sets were known when this was built, so they are no error rate. Following change also uses up part of the limit: with 300 wallets and 10 steps the version before joined one three-address
set that the usual limits do not reach.

## Not decided here
- The traces (decided since: [0123](0123-the-change-card-in-the-traces.md)). The study found that where the card is silent, today's Medium answers are right 75% of the time at small wallets and 92% at payments to
  services. A trace follows Medium by itself, so this would change where traces stop. It needs its own measurement on our change data and the golden and short traces.
- Money both ways, one payer of both, one receiver of both, signing habits alone and a second sign for "emptied together": the study measured them, and none tells
  one owner from two people who deal with each other.
