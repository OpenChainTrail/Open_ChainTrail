# 0099: The ends past a possible payout chain are counted apart in the answer

**Status:** Accepted (2026-12-21)

## Context
ADR-0098 says, under a forward Bitcoin trace's answer, that part of the money possibly went
through a service's payout chain, and that the ends after it are then that service's payments
to other people. The answer above it still added those ends to its first figure. On the
WannaCry cash-out of 3 August 2017 "85.43% reached addresses labelled or detected as
exchanges", of which 7.59% lies past the run the note doubts. A reader who takes one number
away takes the one the page itself puts in doubt.

ADR-0098 left the figures alone because the shape cannot tell a service from one holder's
script. That stays true. But leaving the ends in the figure is also a choice between the two
readings, and it is the one that overstates.

## Decision
1. **A group of its own.** In the Story's answer, its bars, the results panel and the reports,
   the leads a `TraceView::payout_chains` note names are one group, "Went on through what is
   possibly a service's payout chain (inferred)", whatever each of them ended at. Its share is
   the note's own share, so the two never differ.
2. **The figure for exchanges** (and for any other kind of end) counts only the ends reached
   another way.
3. **Nothing is hidden.** The group's sentence says how much of it ended at addresses labelled
   or detected as exchanges, its bar names the ends, and where everything went through the
   chain that sentence is the headline (ADR-0064: the largest group first). A holder's own
   script (the other reading) therefore still shows where it paid.
4. **No lead, amount, end or route changes**, in the engine, the exports or the records request;
   there each such end carries "Past a possible payout chain: may be another person's payment".
5. The minimum share and the shape stay those of ADR-0098. The group is display only:
   `MLead::pastChain` in `lib/model.ts`, set from the note, read by `storyAnswer`.

## Not adopted
- Leaving out ends whose certain amount is a small part of their share: under a proportional
  rule that is every end after the first mixing, and the Story says beside the headline that
  amounts are shares.
- A stop at the chain: as in ADR-0098, it needs a measured row first.

## Consequences
- The WannaCry answer reads 77.84% at exchanges, and 20.25% through the possible chain, 7.59%
  of it to exchanges.
- Tests: `lib/payoutChain.test.ts` (the split, the sum unchanged, the case where every end is
  past the chain).
