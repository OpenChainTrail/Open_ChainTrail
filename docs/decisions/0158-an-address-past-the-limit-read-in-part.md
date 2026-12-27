# 0158: An address past the history limit is followed where the money had left again

**Status:** Accepted (2026-12-27). Replaces point 1 of [0114](0114-reading-past-a-busy-address-paid-is-asked-for.md) for the addresses it names; the
limit itself and the button of points 2 and 3 stay. Adds to 0066 and 0118.

## Context
- An account trace reads at most 2,000 movements of one address. One paid that has a few more ended the whole trace: "it has more
  movements than this trace reads". The money may have been at that address for an hour, years before the later movements.
- Reading everything, or raising the limit, is not the answer (0114): it moves the edge and costs every trace more.
- Histories are read oldest first. So when the limit is reached the trace already holds every movement from the address's first day up
  to some block, whole. Nothing after that block can change where money went before it.

Measured on a real payment of 2,000 USDT on Tron (2026-12-27) to an address of 2,634 transfers, the payment being the 404th:

| Movements replayed | Of the payment still there |
|---|---|
| 500 | 0.065% |
| 600 | 0.00004% |
| 2,188 (what one trace reads) | 0.000001 USDT |

## Decision
1. **At an address the trace follows whatever its activity** (the address paid, and one a label calls a perpetrator's), a token history past
   the limit is replayed as far as it was read, without the last block, if the traced money arrived within that part and what the
   allocation rule leaves there at its end is less than the smallest branch the trace follows (EXACT_RULES_ACCOUNTS.md rule 4c).
2. **What is left there is counted with the small branches**, never shown as "still held": where it went later was not read. The accounting
   adds up as before, and the report names the address, how many movements were read, up to when, and what was left.
3. **Otherwise the trace stops there as before**: the money may still be there, or arrived later than what was read.
4. **Any other address past the limit stays an end**, a busy wallet. A service's shared wallet is where following ends (TRACING.md 4).
5. **Tokens only.** Ether that contracts move is not listed by every source, and that is found out only by reading to the end.
6. **An address whose token transfers count more than five times the limit is not read in part** where a source can say in one request that
   it is too long (0118): the payment is hardly among its first movements, and the wait would buy nothing.
7. **Below that, the source is asked first whether the payment can be in the part at all.** One request to Tronscan asks for the transfer
   after the 2,100 newest of those before the last traced payment (its list, ended a millisecond before that payment's block). If there is
   one, the first 2,000 movements end before the payment: the trace stops at once, with the answer that reading them would have given. No such
   transfer, an error, or a source without such a list (Ethereum's): the history is read. What the source said is kept in the recording
   with the block it was asked for (`TransfersPast::before`), and "Verify facts" counts the transfers up to that block at TronGrid.

## What it costs
The same payment, in the app, one or two runs each:

| | Before: stops at the address | Now |
|---|---|---|
| With Tron's two free keys | 3 s | 136 and 154 s |
| Without keys | not timed; the same stop took 11 s (below) | 326 and 330 s |
| The answer | the address paid | 11 ends with 91% of the money, 9% at the step limit |

A payment that reached the same address after its first 2,000 movements, on the command line with an empty cache: 3.4 s with the keys, 11 s
without, the same stop as before. Without point 7 it would read those movements first, for nothing.

The minutes are what any trace through a wallet just under the limit takes. The amounts past a shared wallet are proportional shares, said so
as everywhere; the advice to report the address paid first stays above them.

## Error rates
One row of ERROR_RATES.md changes: `deposit-court-accounts-eth`: 4 of 17 (before: 3 of 16). No rule about deposit addresses changed and no
address is judged differently. One address of that row (1:25-cv-01907 ¶182) had never been reached, because the trace stopped at the
wallet before it, past the limit; it is reached now, and the deposit rule misses it. The miss was there and unseen.

## How it stays true
- `crates/ct-trace/tests/account_trace.rs`: followed; still there; arrived later (read, and said in one request); money that comes back later; counts too large; native coin.
- The second implementation (`crates/ct-verify/tests/reference_account`) has the rule from its text, with three planted faults it must catch.
- `app/ui/src/lib/readInPart.test.ts` on the real trace, `app/ui/fixtures/tron_trace_in_part.json`.
