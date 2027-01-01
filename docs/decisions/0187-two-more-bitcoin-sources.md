# 0187: Two more Bitcoin sources, and a history that may change source halfway

**Status:** Accepted (2027-01-01). Adds to 0113 and 0185.

## Context
Bitcoin rested on two hosts, and on 2026-12-31 both failed one person at once: one did not answer, the other refused. Every free source found was
looked at. To count, one has to offer its service to others, answer as the two we have do, and belong to somebody else than they do: a second
address of mempool.space would only get round its limit.

## Decision
1. **btcscan.org** (Blockstream's software; its operator publishes the address as a public API) and **mempool.emzy.de** (a volunteer's explorer, offered as a
   free service) are asked, in this order, when neither mempool.space nor blockstream.info answers. Neither says how much it allows: each
   gets at most two requests a second, half the pace of the others.
2. **They only stand in.** "Verify facts" still proves a trace with mempool.space and blockstream.info.
3. **A history may change source between two pages.** Sources list the transactions of one block in different orders. "The page after this transaction" at another
   source could so leave out a payment of the same block, or give one twice; this was possible with the two hosts already. Now the source that gave
   a page is asked first for the next, and another one goes on from the block before, without what was already given (`PageEnd`).
   A page saved by an earlier run carries no such note, and the page after it is asked as before.

## Not used
- mempool.ninja, memepool.space: mempool.space's own machines under another name.
- mempool.bitmixlist.org: its rules keep programs out. mempool.bitaroo.net: old software, nothing says others may use it.
- The servers behind wallets (Alby, Atomic, Trezor, Zelcore): not offered to others.
- blockchain.com: its licence does not allow this use. Blockchair refuses shared addresses. BlockCypher: 100 requests an hour. dRPC: no Bitcoin on the free plan.
- PublicNode allows this use and has single transactions, but no addresses and no spends. Kept for when single look-ups still fail.

## Consequences
- btcscan.org does not name its operator. Like the others it sees what is asked and the internet address asking, and only while the
  first two fail. The privacy list names both hosts.
