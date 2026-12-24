# 0125: A payment into NEAR Intents is followed to the payment out, from NEAR's own public ledger and the chain paid out on

**Status:** Draft (2026-12-24), in progress. Extends ADR-0104 to a second swap service.

## Context
NEAR Intents swaps a coin on one chain for a coin on another without an account. Its collecting wallet was the busiest on
Ethereum that ChainTrail could not name: 742,285 deposit addresses emptied into it in the year read on 2026-12-23. More
than half of its payouts go to chains ChainTrail reads, most of them to Tron. A trace that reaches it ends there.

On Bitcoin today's result is worse than an end. A coin paid to a deposit address stays there until the service spends it to
pay *another* customer. A trace that follows the coin names that stranger as the holder of the money.

## Why not the service's own lookup
The service answers questions about a deposit address without a key (its "1Click" interface). Its terms (last updated
2026-12-09) allow use "wholly or mainly for purposes relating to its trade, business, craft or profession" only, forbid
keeping answers for more than 24 hours, and ask users to cover the company's losses. ADR-0117 left Circle's lookup out for
the first of these. It is also one company's statement, and it has nothing from before the summer of 2025.

It is not needed. NEAR Intents settles on NEAR, a public ledger, and that ledger states the whole way:
- **The payment in, by its own transaction id.** The bridge credits each deposit with a record that names the paying
  transaction on Ethereum, the rollups or Tron, or the output (`txid@vout`) on Bitcoin, where NEAR also checks a Merkle proof.
- **The swap.** The credit goes to a NEAR account made for that deposit address; what it gives and receives is listed.
- **The payment out.** The withdrawal states the coin, the amount and the address to pay on the other chain. For Bitcoin a
  later step of the same ledger names the paying transaction itself.
