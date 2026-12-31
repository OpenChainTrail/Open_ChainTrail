# 0179: Tron is read and checked without Tronscan

Status: Accepted (2026-12-31). Replaces the parts of ADR-0020, 0039, 0093, 0118 and 0155 that name Tronscan.

## Context

Tronscan gave a Tron trace four things: the block of a TRC-20 row, how busy an address is, whether a history is longer than a
trace reads, and a second opinion for "Verify facts". It wanted a key of its own to be quick, refused people in some countries,
and its terms do not allow a program like this one without consent. The owner asked for one key less, and for a full
replacement. No other free index of Tron offers all four. Each was replaced by what suits it.

## Decision

1. **Blocks from a built-in calendar.** Tron makes a block every 3 seconds except where a slot is missed. The irregular gaps,
   217,951 up to the day it was made, are in `ct-providers/data/tron-blocks.bin` (`tools/tron_blocks.py`). It gave the right
   block for 30,165 of 30,165 recorded pairs of time and block. Past its end, `slots.rs` works from the node's headers as before.
2. **Counts from TronGrid's own lists**, read only as far as the bands need (1,000 and 10,000).
3. **A second company's node.** With an Alchemy key, Alchemy's Tron node (the key goes in a header, never in the address). Without
   one, ZAN's public node, about one request a second. It is asked when TronGrid does not answer, and "Verify facts" asks it for
   every transaction. ZAN's node keeps no internal transfers and no past balances (it answers 0), so it is never asked for them.
4. **Every transaction is checked on its own.** Settling many at once by a second list (ADR-0093) went with the list. One the
   trace read only in TronGrid's lists is asked of the other company's node, whose copy must hash to its id; TronGrid's own node is asked
   too only where that answer leaves something open (a contract's payment ZAN does not keep, a difference, no answer). A payment of
   tokens alone takes one question instead of two, where the trace read no history of TRX: its events are in the answer on its outcome.
5. **A token history is proved by the wallet's whole life.** All of a token's movements TronGrid lists for the address, in less out,
   must be what the token contract at the other company's node says it holds now; and every row of them in the stretch
   the trace read must be in the trace. Up to 10,000 rows. That holds as long as only listed transfers changed the balance: missing rows could hide
   where they add up to nothing, or to what the token charged or changed by itself. The result says so, and for TRX likewise.
   Longer lives are a stated gap: their payments are still checked one by one.
6. **A TRX history is proved by the balance at both ends of it**, which only Alchemy's node keeps. Without the key it is a stated gap.
7. **What rests on TronGrid alone is said.** Counts are counted again from its lists; for a busy wallet five of the listed
   transactions, spread evenly over the list's ids, are looked up at the other node. That a wallet is quiet rests on TronGrid alone, and the
   result has a note for it. A wrong count can make a rule more or less sure; it changes no payment and no amount.

A saved key for Tronscan is ignored, and dropped from the keychain at the next change of a key. Results saved earlier that name
Tronscan open and check as before. The link to an address's page at tronscan.org stays: the person opens it, the app reads nothing.

## Not used

- 3xpl's test service: right in 247 of 247 rows, but fails for busy wallets and promises nothing.
- Tatum's public gateway (5 requests a minute) and publicnode.com (the last month only): too little for a check.
- Any service that asks for a key of its own.

## Consequences

- One key less. The Alchemy key a person has for Ethereum now also serves Tron, once Tron is switched on in their Alchemy app.
- Measured on 2026-12-31: a check of a trace with a busy wallet's 416 transactions took 97 s with both keys (227 s while TronGrid's node was
  asked for each too). Without keys the open node is waited for: 18 token payments took 92 s, and the 416 were not done after 25 minutes.
  The time is said before a check starts.
- The calendar is made again before each release; an old one costs a few more requests and is never wrong.
