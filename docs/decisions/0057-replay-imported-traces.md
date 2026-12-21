# 0057: Replaying an imported trace to check its result, not only its facts

**Status:** Accepted (2026-12-18). Built as part B of ADR-0088: "Verify facts" makes a saved trace's result again from its facts (`ct-service/src/remake.rs`) and the mark is cleared only when the result is the same.

## Context
A case file can be imported from another computer (ADR-0013). Its traces come with their result
(leads, amounts, ends) and the facts each trace read (the evidence, ADR-0016), and carry the mark
"imported" until "Verify facts" passes here. The audit (LA-6, with ST-2 and ST-11) found that the
mark said more than the check does: "Verify facts" checks the facts in the evidence against
second sources, and since the audit's first fixes also that the evidence holds the trace's own
starting transaction (`evidence_fits`, verify.rs), but nothing ties the result shown to those
facts. A file whose result was edited, or made by another version of the engine, keeps a correct
set of facts and passes. So a passed check means "the facts were checked here", not "this result
is what these facts give".

## Now (in force)
The mark after a passed check reads "its facts were checked here; its result is the file's"
(`lib/imported.ts`, and the activity log line), so nothing claims the result was made or checked
on this computer. "Run it again here" stays the way to get a result of this computer's own.

## Proposal
Before the mark is cleared, replay the evidence offline through this computer's engine, as the
short-trace set does (ADR-0035 A.13: a recording replays to its report), with the request saved
in the file, and require the replayed report to equal the saved one, field by field as the
short-trace comparison does. Then:

- equal and the facts check passed: the mark goes ("checked on this computer");
- not equal: the mark stays, with "this computer's engine gives another result from the same
  facts (it may be another ChainTrail version)" and the offer to run the trace again here;
- a recording that cannot be replayed (an older format, facts missing): the mark stays, said so.

The options weighed by the audit: (a) replay and compare, as above; (b) keep the mark for ever on
imported traces, so only a re-run clears it; (c) word the mark for what is true today (taken as
"Now"). (a) makes the check say what a reader takes it to say; its cost is that a case saved by
another ChainTrail version whose engine gives a different report keeps its mark for good, which
the wording above names.

## Consequences
- `ct-service` gains a replay step after "Verify facts" for imported traces (the replay provider
  the short-trace tests use), and a comparison that leaves out only the record of what the
  report was made with (app version, data source, time: TRACING.md §1 point 5).
- The mark's wordings and the activity log line change; the UI's `lib/imported.ts` and its
  tests with them.
- No stored report, recording or corpus changes.
