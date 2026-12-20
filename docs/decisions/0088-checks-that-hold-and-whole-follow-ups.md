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

## B. Saved results that follow from their facts

### Context

The review changed one lead's amount in an exported case file (63.69 to 73.69 BTC). The file imported, opened
and printed a trace adding up to 113% of its seed under "Every satoshi is accounted for"; the case PDF printed it
without a warning, and the trace's part of it did not carry the imported mark. The import check
(`cases/integrity.rs`) checked the graph's structure, not its sums. "Verify facts" checked only that the facts kept
with a saved trace hold the transaction it starts at, and a pass then turned the mark into "its facts were checked
here; its result is the file's". Separately, a check run on a trace of this app run was lost to its exports once
the page was reloaded: the page kept it in its own state only.

### Decision

1. **Every saved trace's sums are checked on saving, importing and opening** (`ct_trace::sums`, called by
   `cases::summarize` and `CaseStore::read_trace`), in exact integers:
   - Bitcoin: leads + fees + small branches equal the amount traced (summed in `u128`); no lead's part that is
     traced funds whatever the rule is above its amount; the small branches listed come to no more than the
     total counted under the minimum; the seed outputs' traced parts add up to the amount traced (where a report
     states them).
   - Account chains: the amount traced is no more than the transfer it starts from; leads + fees + small branches
     equal it plus what the accounting could not take back (`over_allocated`), except under Poison, whose
     amounts are upper bounds; no lead's or transfer's certain part above its amount, no transfer's traced part
     above the transfer; the small branches listed come to no more than their total. Sums stop at the largest
     number, as the engine's own do.
   - The graph: its builder derives every amount from the report alone, so the saved graph is compared with the
     graph the saved report gives: each point's traced value in and out and the total of its leads (the per-lead
     totals the board, the River's bands and the reports draw), and each link's amount per transaction and pair
     (account chains: per asset, in the seed asset and the certain part too). Graphs drawn before 2026-12-18,
     which read a seed output's traced 0 as the whole output, are accepted when they match the same report drawn
     that way. Every recorded trace of `app/ui/fixtures` passes, including those saved on 2026-11-28.
   - Shares and percentages are worked out from these amounts where they are shown, so they hold when the
     amounts do.
   A trace whose sums fail is refused in plain words, as a damaged one is. Importing: "This case file is damaged
   or was changed after it was exported, so nothing was imported: its trace t1: its amounts do not add up: its
   leads, fees and small branches come to 84.99998307 BTC, while it traced 74.99998307 BTC." Opening: "The saved
   trace t1 cannot be opened: its file is damaged or was changed outside ChainTrail (its amounts do not add up:
   …). Run it again from the case page …". The engine tests, the golden recordings and the short-trace set
   assert that every result the engine makes passes.
2. **"Verify facts" makes a saved trace's result again from its facts** (`ct-service/src/remake.rs`), as the
   short-trace set replays its recordings: the engine of this version, every read answered from the kept record,
   every label as the trace saw it. Bitcoin records now keep their label lookups (`Recording::labels`), as account
   records already did. The outcome is `Verification::remade`:
   - `same`: the pass says the result was made again and is the same;
   - `differs { at }`: the check does not pass, whatever the facts. The verdict is "Its result is not the one
     its facts give … do not rely on it", naming where it first differs; the activity log says it and keeps
     `result_differs`, and the case's check, key figures and reports say "Result differs". An imported trace
     keeps its mark;
   - `not_remade { why }`: not made again where it could not be the same, and why, in a sentence under the
     verdict: another version made it (`data.app_version`; the engine's rules change between versions), its
     record keeps no labels and the label data here is not the one it used, the trace was stopped, the record
     does not hold every answer (a read that failed while the trace ran is not kept), or the replay ends in an
     error. The check then passes on its facts alone, and an imported trace's mark keeps saying its result is
     the file's.
   Where bridged funds arrived is read after the engine, on other chains, and is not made again: each arrival a
   result names must be one its record keeps (which "Verify facts" checks there), or it differs. A trace of this
   app run is not made again: its result was made here and is held in memory.
3. **The imported mark is in every report**: a trace that came in with an imported case file says so first in
   the full and short PDF, the HTML file and the Excel report sheet ("not checked on this computer", or "its
   facts were checked here; its result is the file's"), from its own page's Export menu and in case reports
   (`TraceContext.imported`, `importedBlocks`).
4. **A check stays with the trace it checked.** The service keeps the latest check of a trace of this app run in
   full beside its facts (`EvidenceStore::verification`, command `verify_recall`); a page opened again shows it,
   and every export from it says it. A saved trace's reports read its case's activity log, as before.

### Consequences

- A hand-changed amount is refused before any page or report shows it. A change made to add up again (the
  amount, its fees, the graph redrawn) is found by "Verify facts" on the version that made the trace.
- Not found: such a change checked by another version (said: not made again, made by ChainTrail X), and a
  record of facts rewritten to match. The file is not signed; facts rewritten away from the chain fail "Verify
  facts" as wrong facts, and facts left true make again the result they give.
- One replay per "Verify facts" of a saved trace, in memory, from the record already read.
- Saved traces and case files made before load as before.

## C. Follow-ups of the whole lead

### Context

A lead's "Trace onward from here" or "Trace further back" starts a new trace from one transfer: a transaction,
its recipient and the asset, with what this trace followed there as its share. A lead can be made of several
transfers (one per transaction into the address, or, backward, one per transaction the address made on the
way). The outside review traced the largest open lead of the SDNY trace further back, 8,963,326.12 USDT in 7
transfers: the button followed one of them, 20,587.73 USDT (0.23% of the lead), and the new trace headlined
that small part with nothing on the page saying the other six were left out. The forward button said "the first
route here" in its tooltip; the backward one said nothing.

The same review was offered "Trace onward through this service" at a busy wallet that counted at least 10,000
token transfers, more than the 2,000 movements a trace reads per address. The new trace stopped at once, and
its lead read "Not followed: data error (the address has more than 2000 movements of USDT; raise the history
limit)".

### Decision

1. **One transfer per trace, said plainly.** The engine starts from one transfer, and the board's "Follow from
   here" joins one trace at one point; a trace of several seeds with one accounting would change both. So a lead
   or point made of several transfers continues from the largest, and the button says so: "Trace further back
   (1 of 7 transfers)". Beside it: "Follows 1 of 7 transfers: 5,939,240.67 USDT of the 8,963,326.12 USDT here
   (66.26%), the largest, in transaction …. The other 6 are not in that trace; each can be traced on its own."
   The other transfers are listed under it, each a link to its own trace with its amount and share (in the
   lead's card and in the Story, `OtherTransfers` in `components/DetailsPanel.tsx`). Together the routes are
   the whole lead, each transaction once; a unit test holds them to its amount. The same holds forward, at a
   point on the way and for a service's deposits ("1 of 2 deposits"). Bitcoin leads are one output each and
   keep their own wording.
2. **A follow-up keeps the trace's history limit** (`maxHistory`, when not the default), as it keeps the rule
   and the share, so an address found busy is found busy again and nothing else changes.
3. **No follow-up the history limit stops at once** (`tooBusyToFollow`). None is offered where the trace
   stopped at the address for its history limit, or found it a busy wallet by that limit, at the limit the
   follow-up would use: "Too busy to follow: this address has more than 2,000 movements of USDT, more than this
   trace reads (its history limit, 2,000 movements per address). A trace on from here would stop at once, so
   none is offered." Where the source's own counts of the address (every asset) are past the limit, the
   same with "Most likely", since those counts include other assets. Instead of the button, "Open the trace
   form" opens that trace filled in and not run, to raise the limit first. The busy wallet stays an end, its
   words in "What you can do now" unchanged.
4. **"Too busy to follow", never "data error".** The app shows such a lead as "Not followed: too busy to follow
   (more than 2000 movements of USDT)" in every view and report (`leadTitle` in `lib/meaning.ts`). The engine's
   own words stay in the saved record, where the verifier, the short-trace set and the blind reference read
   them.

### Consequences

- The person sees how much of a lead a follow-up takes before running it, and can trace each other transfer.
  Seven transfers still need seven traces; a trace from several seeds at once stays open (it needs the engine
  and the board's join to take a set of seeds with one accounting).
- The followed trace's own page says it follows only its share of that transfer, as before; it does not repeat
  "1 of 7".
- Nothing is offered where it is known to fail; where it is only likely, the form is one click away.
