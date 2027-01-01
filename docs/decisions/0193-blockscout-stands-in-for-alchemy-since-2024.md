# 0193: Blockscout stands in for Alchemy, for payments since January 2024

Status: Accepted (2027-01-01). Limits what ADR-0019 dropped: its faults are older than the line drawn here.

## Context

Everything on Ethereum hangs on Alchemy (ADR-0023). When it does not answer, or a month's allowance is used up, Ethereum stops.
Blockscout's own service (`api.blockscout.com`) gives the same lists with a free key. Its lists once had silent faults, so they
were compared again, against Alchemy, with Infura deciding where the two differed (2026-12-31):

| Blocks | What was missing or wrong, without a word |
|---|---|
| before 2021 | USDT payments between blocks 8,612,937 and 10,346,865 (758 of 3,847); fees of 11 in 75 transactions |
| 2021 to 2023 | 52 of 5,106 payments by contracts, the last on 2023-12-12; 3 USDT payments; 92 failed transactions shown as good; 17 of 106 fees |
| from 19,000,000 (2024-01-13) | nothing in 5,246 ether, 7,323 contract and 3,243 USDT payments and 64 fees; nothing in 31,796 and 9,678 more, drawn after the line was |

One block since then, 23,397,594 (September 2025), was never read for payments by contracts. The service says so for that block,
and says nothing of the older holes.

## Decision

1. **A backup, never the source.** With a Blockscout key in Settings (optional), Ethereum is read there only while Alchemy does not
   answer. Without one nothing changes and nothing is sent. The rollups have no backup.
2. **Only from block 19,000,000.** An address in use before (its nonce, its ether or token balance then, or any listed payment) is
   refused with one sentence that says why. It is not read from 2024 on with a silent start: what came before decides whose money a
   later payment is.
3. **The known block is in the program.** Its 51 payments by contracts, as Alchemy lists them, are in
   `ct-providers/src/blockscout/block_23397594.json`. Where the service says that it has not read some other block, the
   question fails. The newest 30 blocks are always so and are left out.
4. **Alchemy's reader, over other answers.** `blockscout.rs` makes Alchemy's one list out of Blockscout's, and everything else is the
   same node calls. So every check stays: sent transactions against the nonce, fees and success from receipts.
5. **The receipt decides.** A call inside a failed transaction can be listed as good, and a token row names no log and can be there
   twice: both are looked up in the receipt. `eth_getLogs` is not used: with an empty topic it answers another question.
6. **A page is kept only as its own source's.** The cache does not keep what stood in. A history Alchemy began goes on there, from
   the next whole block. A trace's record names Blockscout where it answered. Where Alchemy refuses the key, that is what is said.

## Consequences

- Most wallets opened since 2024 can be followed while Alchemy is away; older ones wait, and the app says so.
- It is slower: five requests a second, five calls in each. 100,000 credits a day are about 5,000 requests.
- "Check secondary source" goes on as if Alchemy had been read: it checks with Infura, never with Alchemy, which loses a check and repeats none.
- Token balances, and what came over a bridge, are not read from it.
- Terms (version 1.1, read to the end) allow this use; a key may not be shared, so each person uses their own.
