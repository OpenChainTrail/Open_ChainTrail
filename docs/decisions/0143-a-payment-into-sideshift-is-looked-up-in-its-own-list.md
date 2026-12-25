# 0143: A payment into SideShift is looked up in the service's own public list of swaps by its exact amount

**Status:** Accepted (2026-12-25) for forward traces on Bitcoin, Ethereum, Arbitrum One, OP Mainnet, Base and Tron. The
points under "Not decided here" are open.

## Context
ADR-0134 names the payment SideShift possibly made for a deposit by arithmetic, for one deposit in five, and only where the
payment out is on a chain this app reads. SideShift publishes more than arithmetic can find: every finished swap with both
amounts to the last digit. ADR-0128 saves that list on a branch of this repository and left its use to this decision.

The list holds no address and no transaction. So the question is how surely an amount and a time tell one swap from
another, and that was measured first (2026-12-25, 1,193 rows of about 18 hours).

- **Amounts.** Of 492 swaps paid in with a coin this app reads, 437 have an amount no other swap of the same coin and chain
  has within a day either way, and 458 within an hour. The rest are the same sums again and again, mostly small ones.
- **Times.** A deposit's block is mostly within three minutes after the swap was ordered, up to 41 minutes after and 6
  before, and in bitcoin up to an hour after.
- **What came out.** All 248 swaps the list says were paid in ether, USDT, USDC or TRX on Ethereum and Tron in 14 hours have
  a payment of exactly that amount from SideShift's wallet, all within two hours, and so have the 43 in ether and
  USDC on Base and Arbitrum. On those two it is the wallet's Ethereum address again.

## Decision
1. **The list is asked first, the arithmetic after.** The rule is TRACING.md §4.11 (`ct_heuristics::listed_swap`): the one
   swap of exactly the deposit's amount, ordered from 2 hours before its block to 15 minutes after, and only where the
   list was held without a hole for the hour after the deposit. Two that fit, or none, are no answer.
2. **What came out is said in the list's words,** also where this app does not read that chain ("0.55 LTC on Litecoin").
   Where it does, the payment itself is named if SideShift's wallet made exactly one of that amount in the time.
3. **Still "possibly", Medium, beside the trace.** The row is SideShift's statement and names nobody. It is not a chance in
   per cent, because none was measured: what is said is that the amount is exact and on whose word. No lead, amount or end
   changes, and only "Follow it" goes on, as in ADR-0134.
4. **The list corrects the arithmetic.** A payment out that the list gives another payment in is not named.
5. **The app reads the day's file, nothing else.** `raw.githubusercontent.com` serves the saved table of the payment's day
   and the list of stretches: a new host, which learns that somebody looked at that day, never the transaction, the address
   or the amount. SideShift itself is not asked, so it never learns of a trace. Settings, PRIVACY.md and the README say so.
   Where the file does not answer within ten seconds, or has a hole at that time, the arithmetic goes on as before, and
   the note says that the list did not tell, and why. One failure stands for all of a trace's payments.

## Measured on real payments, live (25 December 2026)
54 payments into SideShift's deposit addresses were drawn from the ledgers, not from the list, so that a swap the list lacks
counts too (24 on Ethereum, 10 on Base, 6 on Arbitrum One, 14 on Tron), and traced with this build. One was left out: a payment
of 0.001 TRX from 2023, drawn by mistake, whose trace was stopped after some minutes.

| Of the 53 | |
| --- | --- |
| Recognised as SideShift's, so looked up | 43 |
| Swap found in the list, coin, network and amount paid out said | 35 |
| … the payment out named as well | 10 |
| … several payments of that amount, said as such (15 and 20 USDT) | 4 |
| … paid out in bitcoin or on a chain this app does not read | 21 |
| No answer: the same amount came several times | 4 |
| No answer: the list has no such amount | 4 |
| Not recognised (8 of 16 on the rollups, 1 on Tron), or paid into a bridge (1) | 10 |

Of the ten payments named, seven were made on a chain where the payer's own address is valid too, and five of those went back to
that very address. That is the one check from outside the list, and it is a small one. A trace took 8 seconds in the
middle and 41 at most.

## Addendum, 25 December 2026: a Tron amount in the list may lie a unit or two above the payment
An independent check of this rule on 46 payments of the same day found 35 of them, all as the list states them, and missed nine on
Tron that are in the list with an amount one or two millionths higher. The match by amount and time had named the
payout of five of these before; it was dropped by point 4, because the list seemed to give it another payment in.

**Why.** On Tron the list states what the address given to the customer holds, not what the customer paid. SideShift uses these
addresses again and leaves one base unit behind when it empties one: all 38 collections of 14 hours that have a row are exactly
one unit below it (three of them below two rows). Strangers send single units too, within seconds of a payment.

**Rule.** A Tron row counts when it lies at most `PAYOUT_LISTED_TRON_OVER` (2) base units above the payment, never below it. The
exact row and the near one count alike: the exact one can be a stranger's round sum while this payment's lies one unit
higher, so where both are there, the note names none. Point 4 uses the same measure. The note says the difference.

**Can it join strangers?** Of the 77 Tron rows in the list, no two ordered within the time looked at lie nearer than 0.1 of a
coin to each other, other than those that are equal. On the other chains nothing changes: their amounts agree to the last
digit, and bitcoin rows do lie within two units of each other (29 pairs).

**After it**, live on the 30 Tron payments of that check: 29 are found, the nine missed ones among them, and all 29 agree with the
swap they were drawn from. The last is 100 USDT, of which the list has several near that time.

## Considered and not taken
- **High confidence.** An amount to the last digit is close to proof, but the join is still made by us, and a customer can
  send a round amount another one sent too.
- **Naming the most likely of several swaps of one amount.** They are mostly one person's series of equal swaps; which is
  which is a guess.
- **GitHub's interface instead of the plain file.** It allows 60 requests an hour without an account, for all programs behind
  one internet address.
- **Building the list into the program.** It would be old on the day it matters most.

## Not decided here
- The payment itself where SideShift pays out bitcoin: it spends the coins its customers paid in, from no fixed address. In
  three hours looked at, each of eight listed bitcoin payouts was in a block near that time by its exact amount, one of
  them beside a stranger's payment of the same amount, so that needs a rule and a measurement of its own.
- Deposits this app does not recognise as SideShift's: bitcoin without a label, and the service's deposit contracts on the
  rollups, whose code is known on Ethereum only (ADR-0127).
- Backward: which payment in a payout was made for.

## Consequences
- What can be looked up grows from 24 December 2026 on, as far as the stretches in `periods.csv` reach. Before, and in the
  holes, ADR-0134 stands alone.
- A swap can be found about an hour and a half after the payment, when the saved list has caught up; the note says when to
  look again.
- If SideShift changes the names of its coins, its swaps are no longer found; none is found wrongly.
