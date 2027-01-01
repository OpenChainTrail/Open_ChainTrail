# 0187: Two more Bitcoin sources share a trace's questions

**Status:** Accepted (2027-01-01). Adds to 0113 and 0185.

## Context
Bitcoin rested on two hosts, and on 2026-12-31 both failed one person at once: one did not answer, the other refused. Every free source found was
looked at. To count, one has to offer its service to others, answer as the two we have do, and belong to somebody else than they do: a second
address of mempool.space would only get round its limit.

Eight traces timed the same day took as long as their requests to mempool.space at four a second, and nothing else counted: 9 to 86 requests,
2.4 to 22.3 seconds. A quarter of the traces of the step-limit study need over 146.

## Decision
1. **btcscan.org** (Blockstream's software; its operator publishes the address as a public API) and **mempool.emzy.de** (a volunteer's explorer, offered as a
   free service) are added. Neither says how much it allows: each
   gets at most two requests a second, half the pace of the others.
2. **They share the questions of a trace** (`FallbackBitcoin::sharing`). A question goes to the source whose turn comes first, each host at its
   own pace; to mempool.space unless another is half a second ahead, so a look-up's single question stays there. **blockstream.info does not
   share**: it allows 700 requests an hour. It stands in as before.
3. **The answers stay the same.** All four gave the same on 60 questions, but for the order of transactions within a block. So:
   - histories are shared only with mempool.emzy.de, which runs mempool.space's own program and gives its pages; btcscan.org gets single
     transactions, spends and counts;
   - a source shares only once it has reached the newest tip mempool.space gave, so an answer is at least as new as the tip a trace began at
     (ADR-0088);
   - its "not found" is not believed: the next source is asked.
4. "Verify facts" still proves a trace with mempool.space and blockstream.info.
5. **A history may change source between two pages.** Sources list the transactions of one block in different orders. "The page after this transaction" at another
   source could so leave out a payment of the same block, or give one twice; this was possible with the two hosts already. Now the source that gave
   a page is asked first for the next, and another one goes on from the block before, without what was already given (`PageEnd`).
   A page saved by an earlier run carries no such note, and the page after it is asked as before.
6. **A trace names every source that answered it**, from its own list of requests. It named the first one even where another had answered. The
   check never relied on that name: what it cannot prove needs both of its sources to agree.

## Not used
- mempool.ninja, memepool.space: mempool.space's own machines under another name.
- mempool.bitmixlist.org: its rules keep programs out. mempool.bitaroo.net: old software, nothing says others may use it.
- The servers behind wallets (Alby, Atomic, Trezor, Zelcore): not offered to others.
- blockchain.com: its licence does not allow this use. Blockchair refuses shared addresses. BlockCypher: 100 requests an hour. dRPC: no Bitcoin on the free plan.
- PublicNode allows this use and has single transactions, but no addresses and no spends. Kept for when single look-ups still fail.

## Consequences
- btcscan.org does not name its operator. Like the others it sees what is asked and the internet address asking, but
  only while there is a line at mempool.space or it fails. The privacy list names both hosts.
