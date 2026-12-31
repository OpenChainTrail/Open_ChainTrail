# 0180: A payment through Relay is followed by the number both chains carry

**Status:** Accepted (2026-12-31); the owner saw the test first and said yes to building it.

## Context
Relay is one of the most used ways to move coins between Ethereum and the rollups. ADR-0104 left it out: its own record of a payment needs an API key.
The record is not needed. Its contract writes an event for every payment in, with a 32-byte number, and the transaction that pays out for it ends its
call data with the same number, on whichever chain.

## Decision
1. **The rule is TRACING.md §4.14** (`ct_core::relay` reads the event and the call data, `ct_heuristics::relay` holds the seconds looked through and whom a
   paying transaction paid, `alchemy/relay.rs` searches, `ct_service::swaps::relay` says it).
2. **It is a note beside a forward trace,** as in ADR-0104: no lead, amount or end changes, and the trace carries on on the other chain as a trace of its own.
3. **Which transaction pays out is a fact, not an inference:** the number stands on both ledgers. Amount and time decide nothing; the time only says which
   blocks are read. Who holds the address paid stays unknown.
4. **"Verify facts" checks it,** unlike the other swap notes: the number is read again on both chains from the second source, by its own code
   (`ct_verify::account::relayed`). The pair is kept with the trace's facts.
5. **Where it is looked for.** The payment in does not say on which chain it is paid out. So on each of the four chains first what reached the payer's own address
   is read, one short list, then every transaction of the seconds around the payment.

No new host, no key beyond the one Ethereum needs, no cost.

## Measured
The rule and its pass line were written down before three new days were read (27 June, 7 and 29 November 2026; Ethereum, Arbitrum One, Base).
- 17,345 payments had their number in a transaction on another of the three chains, and never in two.
- Where both sums have a known worth (10,439), they agree in 98.8%. The rest are swaps that pay several addresses.
- 11,561 went to the payer's own address and 4,781 to somebody else's, which no rule by address could have found.
- Half were paid out within 4 seconds.
- Of the payments in, only about a quarter are paid out on the chains this app reads. For the others the note says that no payment out was found.

**The app itself, live on 31 December:** see [MEASURED.md](../tracing/MEASURED.md#414-relay).

## Not decided here
- Backward: from a payout to the payment in, by the same number.
- Payouts later or earlier than the seconds looked through that go to somebody else's address (about one in fifteen of those from Ethereum).
- Payments that reach the contract through another contract in the same transaction, where the trace ends at that one.
- On Arbitrum One and OP Mainnet ether that a contract paid is not listed, so for a few payouts the transaction is named and not whom it paid.
