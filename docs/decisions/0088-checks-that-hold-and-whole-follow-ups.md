# 0088: Checks that hold: histories to the height they were read at, saved results to their own sums, follow-ups of the whole lead

Status: Accepted (2026-12-20)

An outside review found two defects that cost trust, both confirmed in the code, and a follow-up that quietly
narrows to one transfer. This record covers all three: part A the height a history is checked to, part B
saved results that must follow from their facts, part C follow-ups of a lead with several transfers.

## A. A history checked to the height it was read at

### Context

The review found that "Verify facts" called a correct Tron trace wrong. The victim's trace read the
history of the scammer's busy collection address in its first half-minute; the trace took two and a half
minutes; a payment reached that address in the meantime. The app read the chain tip after the trace ended,
stored it as the recording's `tip_height` and treated every history read to its end as complete up to it. The
second source listed the later payment, the history did not have it, and the check said "1 fact the trace used
is wrong … Do not rely on this trace". Scam collection addresses are usually busy, so victims meet this after
the longest wait in the app, and tracing again meets it again.

Three things make the tip read as a trace ends the wrong height:
- **Time.** A history read at minute one cannot hold a payment of minute two.
- **The cache.** The last page of a history is kept for 10 minutes. A trace run again, or a trace taken on
  from an earlier one, can use a page read minutes before it started.
- **What a list holds.** TronGrid's lists hold solidified blocks only (`only_confirmed=true`), about 19 blocks
  (a minute) behind the latest block its `getblock` gives. A list's index can trail its own chain too: TronGrid's
  event index was seen one block behind its solidified block.

Bitcoin had the same pattern (the tip read after the trace), softened by a three-block margin on spends, so it
could call a spend wrong only after a trace of three blocks or more.

### Decision

1. **Each history page says how far it is complete.** `HistoryPage::complete_to` is the block up to which its
   source had listed every movement when the page was read, from a height read before the request, less about
   a minute of blocks (`ct_providers::listing_margin`: Ethereum 5, Arbitrum 240, OP Mainnet and Base 30, Tron
   20):
   - Alchemy reads the tip for every page and asks its query up to it (`toBlock`): that block, less the margin.
   - TronGrid, when built with `with_listed_heights` (as `tron_provider` builds it), reads the solidified block
     (`/walletsolidity/getblock?detail=false`) before the page's lists, at most once every 30 seconds (an older
     height claims less, never more), less the margin. When the read fails the page says nothing.
   - A cache that serves a page later serves it as read: the page's own height, never the time it is served.
   - `UpTo` (a trace as of a block) says the block when its source listed past it, else the smaller of the two.
2. **A history read to its end is complete up to the last page's height**, or up to the last movement it
   holds, if that is later (its source had listed that far when it was read). "Verify facts" lists the second
   source up to the tip the trace recorded as it ended, as before, and then:
   - a movement or fee the history lacks at or below that height is wrong when a source confirms it in its
     transaction (unchanged);
   - one after it arrived after the trace read the address: a note in plain words ("A movement arrived after
     the trace read this address … not part of what the trace used, so not a wrong fact; a new trace would
     include it"), counted as agreed. The verdict stays a pass and says that some movements came later;
   - a balance or nonce is compared at that height, not at the tip.
   The same height bounds the checks from the other side: a transaction the trace read whose move or fee a
   history lacks is wrong only at or below it.
3. **Recordings made before** (no `complete_to`, their tip read after the trace) still load and check. A
   history read to its end is known complete only up to the last movement it holds; a movement after that and
   up to the stored tip cannot be placed before or after the read: **not verified**, never wrong, and never a
   pass. A row missing before the last movement it holds is still wrong. Their balance checks keep the stored
   tip (a difference there was and stays "not verified").
4. **Bitcoin keeps the tip read before its first request** (`Recording::start_height`; the service and the CLI
   read it before the trace, the as-of block when there is one). A spend or confirmation in a block more than
   three blocks before it is wrong when the trace's data lacks it; within three blocks before it is not verified
   (answers the app reused are up to 10 minutes old); in a block after it, it may have happened after the trace
   read the output: a note, not a wrong fact. A history page's newer transactions in blocks after it are a note;
   before it they stay not verified, as before. Recordings without it are judged against the tip they recorded,
   exactly as before.
5. **The tip read as the trace ends stays** in the recording and the trace's record: no history holds a
   movement after it, the second source is listed up to it, and activity counts are counted up to it.

### Consequences

- A busy address's later payments are said as later, so a correct trace passes; a row genuinely missing below
  the height a history was read to is still wrong; an older recording is never passed on a payment it cannot
  place.
- About a minute of each history is not claimed: a movement in that minute is said as "arrived after", never
  checked as missing. A source whose index trails by more than a minute would still be called wrong there; the
  margin is the place to widen it.
- One more TronGrid request every 30 seconds while a Tron trace reads histories; none on Alchemy.
- A Bitcoin spend in a block mined while a trace ran passes with a note instead of "not verified": the trace may
  have read the output before it, and nothing says it did not. Spends are not stamped one by one (Bitcoin traces
  take seconds to a minute; a block takes ten).
- The live accuracy gate reads its stored recordings, made before, under point 3: a later payment it cannot
  place is "not verified", which still fails the gate, as a wrong fact did.
