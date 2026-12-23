# 0093: "Verify facts" on a busy Tron trace: each history listed once, a quick check of the answer's facts, a time left that moves

Status: Accepted (2026-12-20)

## Context

An outside review timed "Verify facts" on a Tron trace of 4,404 facts at about 85 minutes. For about 25 of
them the estimate said "about 40 seconds left" while the check counted busy addresses' activity.

Measured on a real trace of a busy USDT address (seed `2df9daa8…bdc9`, 2,000 USDT to a collection address; 4
whole transactions, 2,153 transactions read only in address histories, 16 addresses, 12 USDT histories,
2,181 facts), with both optional Tron keys, the check before this record took **1,996 s** and sent
6,689 requests: 4,486 to TronGrid and 2,203 to Tronscan.
- **Transactions, 1,730 s.** Every transaction the trace read in a history was asked of TronGrid's node
  (`gettransactionbyid` and `gettransactioninfobyid`, two requests) and of Tronscan (`transaction-info`,
  one). TronGrid's pause, 400 ms between requests with a key and 500 ms without, makes that about 0.8 s a
  transaction, whatever the other host does.
- **Addresses, 222 s.** A busy address's count reads TronGrid's `/v1` lists, 200 rows a page, up to 10,000
  rows: up to 50 pages for each list. Progress counted one fact per address, so the estimate (time per fact
  times facts left) stood still while a count read its pages.
- **Histories, 45 s.** The histories were listed afterwards from Tronscan, 50 rows a page, to judge whether
  each one is whole. Those lists already hold every row the transactions step asked for one at a time.

ADR-0015 and ADR-0023 ask that every fact is checked against a source other than the one the trace read
it from. They do not ask for one request per fact. TronGrid's JSON-RPC batches were tried. Without a key,
TronGrid refused a batch of two calls ("request credit rate exceeded"), so batching was dropped.

## Decision

1. **Each history is listed once, before the transactions.** The lists the history check reads from a
   source other than the trace's (Tronscan for a Tron trace read from TronGrid) are read first. The same
   lists then judge whether each history is whole (`judge_history`, unchanged) and confirm the transactions
   below. Bitcoin is unchanged. Ethereum and the rollups list as before.
2. **A transaction is confirmed by the lists** (`settle_by_lists` in `ct-verify/src/account/check.rs`) only
   when every one of these holds:
   - the trace read it only in address histories: never whole, and nothing in it moved through something
     that is not an address (`unaddressed`);
   - every history the trace read was listed whole by a source. A transaction's other movements touching a
     read history are then checked by that history's list, as checking the transaction alone would check
     them. If any history could not be listed whole, no transaction is confirmed this way;
   - every transfer the trace read in it is in one source's list of one of those histories as often as the
     trace has it, with the same transaction, kind (native, token, internal), ends, token, amount, block and
     block time;
   - every fee of it is listed by the same source as its payer's, with the same amount, block and time;
   - every block it is in is dated by another source from that chain's block headers, at the time the list
     gives (point 3). Tronscan gave some of the trace's block heights itself (`with_tronscan_heights`), so its
     own list cannot confirm them. TronGrid's node API dates them; it is a different service from the `/v1`
     lists the trace read from (DATA_SOURCES.md).

   A confirmed transaction counts as agreed. The result says how many were confirmed this way, by which
   lists and with blocks dated by which source (`Verification::notes`). Every other transaction is checked
   one at a time as before, against every source. That includes one whose row a list holds differently, or
   does not hold: a wrong amount, block or time is never confirmed. It is asked of each source and found
   wrong there (tests in `tests/account_lists.rs`). The node's own copy of a confirmed row is no longer read.
   For a history row it compared one TronGrid service with another. The independent fact, Tronscan's, is
   still compared, and the height a row carries is still checked against the node's block headers.
3. **Block times from Tron's block headers** (`TronNode::block_times`, `/wallet/getblock?id_or_num=N&detail=false`).
   Tron makes a block every 3 seconds, and a slot can be missed (no block), never shared. Two headers read
   whose times are exactly 3 s per block apart therefore have every block between them in its own slot, so
   those blocks' times follow without a request. Any other pair is split at the claimed block in the middle
   and read. A header whose time is off the 3-second grid, or a pair closer than one slot a block, is an
   error, never a guess, and every row in those blocks is then checked on its own. On the measured trace,
   the 2,109 blocks of its histories needed 592 headers.
4. **The time left moves with the work.** `Progress` carries `work_done` and `work_total`: units of about
   one request (a history page of 50 rows, a transaction checked alone: 3, a busy count: one unit per 200
   rows it may read up to 10,000, balances: 2). A count is asked in steps of 1,000 rows (`COUNT_STEP`), and
   each step moves the work done. Work found beyond the first estimate is added to the total as it is done,
   so the work left only shrinks. The service turns this into `TraceProgress::seconds_left`: the time the
   work done took, times the work left. The UI says that (`verifyLeftText`) and falls back to the old
   reckoning only for a check that gives none.
5. **A quick check of the answer's facts.** `VerifyRequest::scope = "answer"` (`CheckScope::Answer`) checks
   only the facts the answer rests on: the seed transaction, every transfer the result shows and every
   lead's route (`verify::answer_facts`), and the addresses on them (contract flags, activity bands). It
   checks them against the same sources, by the same rules. Histories are not listed and balances are not
   read. A trace of this run keeps its answer's facts in the evidence store (`EvidenceStore::answer`). A saved
   trace takes them from its saved report. A Bitcoin check is always whole (the scope is ignored there).
   A quick check is never said as the full one:
   - `Verification::passed()` is false for it; `answer_passed()` says it found nothing wrong.
   - Its verdict reads "The facts behind the answer: checked, none wrong", with "Only the facts behind the
     answer were checked: not the whole address histories its shares were worked out from, nor the other
     facts the trace read. "Verify facts" checks every fact."
   - Reports say "Answer's facts checked" (never "Checked") with the same sentence.
   - A case's activity log records `scope` and `answer_passed`; the case report says the quick check by
     name.
   - An imported trace's mark is cleared only by a full pass (`lib/imported.ts`).
   - In the UI, a quick result never takes the place of a full check already shown (`useFactCheck`'s
     `startQuick`), and it runs as its own task.

## Measured

On the same trace, with the same keys, both debug builds, on 2026-12-20:

| | Before | After (two runs) |
|---|---|---|
| Whole check | 1,996 s | 464 s and 508 s |
| Requests | 6,689 (TronGrid 4,486, Tronscan 2,203) | 826 and 827 (TronGrid 772–773, Tronscan 54) |
| Lists, block headers and transactions | 1,730 s for the transactions alone | 273 s: 51 Tronscan list pages, 592 headers at TronGrid's 400 ms pace; 2,149 of 2,153 transactions confirmed by the lists, 4 read whole checked alone |
| Activity counts of 16 addresses | 222 s | 187–231 s (172 TronGrid pages of about 100 KB, about 1.1 s each) |
| Verdict | passed, nothing wrong | the same: passed, nothing wrong, the same tallies |

The quick check of the same trace's answer (19 transactions, 16 addresses, 12 leads) took 271 s: 16 s
for the transactions and the rest for the 16 addresses' activity counts, which the busy-wallet ends rest
on. 232 requests; "the facts behind the answer: checked, none wrong".

What is left is TronGrid's: block headers at its pace, and count pages slowed by their size. Running the
counts beside the lists (another host's work) or several counts at once would bring a check like this one
towards TronGrid's floor (about 310 s for 772 requests). That needs the address step to run apart from the
rest of the run's state, and is left for later.

Wrong facts are still found the same way (`tests/account_lists.rs`: a wrong amount, a wrong block or time, a
block the node dates otherwise, a history no source lists whole, no source that dates blocks;
`tests/tron_trc10.rs`: a wrong amount through an exchange). The short-trace set, the reference
implementations and every fact-checker test pass unchanged.

## Consequences

- A busy Tron trace's check is bounded by its history lists (50 rows a request at Tronscan's pause) and
  its counts. It is no longer bounded by one TronGrid round trip per transaction.
- Ethereum and the rollups keep checking transactions one at a time. Their listings (Infura's logs,
  Alchemy's transfers) give no block time, and their node gives no slot rule to date blocks with. The
  quick check and the moving estimate apply to them as they are.
- The "Report to hand over" action (UX work) can start the quick check first (`startQuick`) and say its
  result as soon as it is in. The full check can follow.

## Addendum, 2026-12-20: the report to hand over starts with the quick check

The last consequence above is done. On an account trace "Report to hand over" (ADR-0089) starts the quick
check of the answer's facts, saves the short report with its result as soon as it is in, then starts the full
check and saves the report again when that ends (`HandoverReports.run` with `ReportCheck::quick`; the hook's
`runQuick`).
- One check at a time: the full check starts only when the quick one has ended, and no quick check starts
  while the full one runs. They ask the same hosts.
- The quick copy is said as what it is: "That copy prints a quick check: only the facts behind the answer were
  checked (…), not every fact the trace read." The words "The report prints the check of its facts" are kept
  for the full check's copy. The report itself says "Answer's facts checked", as point 5 has it.
- A quick check that does not finish leaves the full one as the check the report waits for. "Do not save it
  when the check ends" during the quick check starts no full one. Bitcoin's check is always whole: nothing
  changes there.
- The full check belongs to the page the report was asked on, also when it starts after that page was left;
  a page opened again joins whichever of the two is running (`useFactCheck`'s `join`).

## Addendum, 2026-12-21: a check whose length can be told, on every chain

An outside reader timed a Bitcoin check of 8,421 requests at 35 minutes while the page said "a minute or two",
and saw a Tron check's estimate multiply when one source stopped answering for a while.

1. **Work is counted before it starts, on every chain.** `ct_verify::btc::work` and `ct_verify::account::work`
   give the units (about one request each) a recording needs, with no request sent. A Bitcoin history of N
   transactions weighs its pages and transactions, not one fact, and progress moves inside it. The service turns the units into a
   band, from a quick to a slow run (`check_time::band`: Bitcoin 0.2 to 0.5 s a unit, Tron 0.4 to 1.2 s, Ethereum
   and the rollups 0.3 to 0.9 s). The command `verify_plan` gives it, and the page says it before the check
   starts. No text names a fixed time any more.
2. **The time left follows the recent pace** (`check_time::Pace`): the units of about the last minute count
   most, the chain's usual pace stands for the first ones, and one long gap counts only up to a limit. While
   nothing moves the estimate keeps its last value. After 10 s without movement, with a request as old under
   way, the progress names the source (`TraceProgress::waiting`, from the shared request log), and the page
   says "waiting for Tronscan to answer, 1 min" in place of a time left.
3. **The check of the answer's facts exists on Bitcoin too.** This replaces "the scope is ignored there" in
   point 5 and "Bitcoin's check is always whole" in the addendum above. It checks the seed, the transactions
   and spends on the routes shown, and the addresses on them, by the same rules; whole address histories are
   not checked. A backward trace names funding transactions it did not read (its leads): those are not facts it
   used, so they are left out. The page offers this check, and a report runs it first, only where it is at
   most half the work of the full one.
4. **One second try.** A fact left unverified while a source was refusing for the moment or gave no answer
   (`ProviderError::is_transient`) is checked once more at the end, by the same rules, after a pause of 30 s at the
   usual pace of requests (`ct-verify/src/second_try.rs`). After 5 such facts in a row that fail the same way the
   rest are left as they were. The history lists of an account trace get their second try before the
   transactions, since those rest on them. A wrong fact is never tried again, nor one a source answered that
   it does not hold (`ProviderError::NotHeld`). What is still unread is reported as before: nothing is called
   verified that a source did not confirm.
5. **Said once.** The page shows one line with a bar under the button (`components/CheckProgress.tsx`), with the
   reasons behind "Why does it take this long?"; the strip keeps its short entry, and the report's line no
   longer repeats the progress. Once a check has run for a minute, "Save it now, without the check" is the report
   line's main button. The words "quick check" are gone from the page and the reports: on the trace measured
   above it took 271 s. The texts say "only the facts behind the answer".

## Addendum, 2026-12-22: the time said without Tron's keys

The seconds a unit of work takes on Tron were measured with both optional keys set. Without them the hosts are
asked once or twice a second and refuse now and then, and the band said before a check was too short: on the
al-Qassam demo payment's trace (123 units) the app said 49 to 148 seconds and the check took 280 s (the answer's
facts) and 312 s (every fact). `seconds_a_unit` in `ct-service/src/check_time.rs` now takes whether both keys are
set: 0.4 to 1.2 seconds a unit with them, 1.0 to 2.8 without, for the band and for the pace a check starts from.
Not changed: the first half of that check went at about four seconds a unit and the second at well under one, so
the time left said in the middle was up to twice the real one. A better weight for a transaction checked alone
needs more than one measured trace.

## Addendum, 2026-12-22: why a Tron check without keys is slow, and what is said about it

Measured on a payment into a busy wallet (2,063 movements read, no keys): the check of every fact took 1,211 s.
Its request log held 587 requests to TronGrid, 435 of them single block headers (point 3), and 126 refusals,
each with a suspension of 5 seconds. Three things were tried or looked at:

1. **Fewer headers.** Splitting a pair that does not fit at its widest stretch of block numbers, in place of the
   middle one, needs a third of the headers on blocks that come in runs (a test showed it). On this payment it
   needed 456 against 435: the blocks of a busy wallet's history lie apart, a missed slot lies between most
   neighbours, and each block then needs its own header whatever the order. Not built. The rule of point 3 is
   unchanged: nothing is dated without the headers that prove it.
2. **A steady pace.** After a refusal the gap between requests doubled and then shrank back to nothing, into
   the next refusal a few answers later. `HostPace` in `ct-providers/src/http.rs` now keeps a gap for a host that
   suspends its callers (`floor`, raised a fifth by each suspension, at most five times the host's interval,
   given way slowly so a lifted limit is found again). The same check then met 26 refusals in place of 126 and
   ran at one request about every two seconds. It took 1,235 s: no shorter. Without a key TronGrid allows
   about one request in two seconds, however they are spaced. A host that only answers "too many requests"
   keeps no such gap, so no other chain's pace changes.
3. **The key.** With a free TronGrid key saved the same check took 328 s. So before a check that may take two
   minutes or more without Tron's two keys, the page says its time with them, from the same measured seconds a
   unit, and links to Settings (`CheckPlanView::with_keys`, `check_time::with_keys`, `beforeCheck`).

## Addendum (2026-12-22): a check that is stopped
1. **Stop** answers at once: the page says "Stopping…", and a request on its way is let go rather than waited for
   (`RequestLog::stop`, `unless_stopped` in `ct-providers`).
2. A check stopped half-way does not take the place of one that finished: the better of the two stands in the page,
   the case and the reports (`CheckTally::replaces` in `ct-service/src/evidence.rs`), and the log keeps both. A wrong
   fact always counts, from whichever check found it.

## Addendum (2026-12-23): a saved trace's check is kept and printed again
"Report to hand over" from a saved trace ran a check that had already passed, because only a line of it was kept in the
case's log. The latest check is now kept whole beside the trace, `traces/<id>.check.json` (`cases/kept_check.rs`).
1. It is bound to SHA-256 of the saved request and result and of the facts file, read before the check starts. It is
   handed out only while both still give these, and only by the version that made it. What was on screen is not part of it.
2. A check made before "Save to case" is kept too, only where the saved result equals the one the app made
   (`RecentTraces::made`) and the facts are the ones checked.
3. A check that confirmed nothing is not kept; one that says less never replaces one that says more (`CheckTally::replaces`).
4. It is never in an export and never read from an import: an imported trace has none until it is checked here.
5. The report prints it with its date, the line under the button says when it was made, and "Check again and save a new
   report" is the person's choice. It works after a restart. Someone who can write to the case folder can change it, as
   they can the activity log; the report claims no more than before.
