# 0167: The answer and the next step first, and reports that say each thing once

Date: 2026-12-28. Status: proposed, for the owner's yes with its pull request; the owner chose both designs from drawn samples.
Amends ADR-0041, ADR-0047, ADR-0055, ADR-0058, ADR-0061, ADR-0064, ADR-0089.

## Context

The page that shows a trace's answer had 430 to 650 words in sight, in up to eight boxes of one weight: a first-time reader
had to work out which was the answer and which was to be done. The full report of a trace with many ends had 28 pages, 11 of
them the same transaction ids printed again under each place. The two-page report opened with four figures, bars and a table
that said the same shares three ways. A case with several payments had no page that said what they come to.

## Decision

1. **The answer page** (`components/StoryView.tsx`, `components/story/`; its words in `lib/shortAnswer.ts`). Left: the answer in
   one sentence, one figure with how it is known, a bar, one row a place. Right: "What to do now", at most three lines, one main button,
   the rest under "More you can do". Then "Good to know": one line a caution, which opens its whole words. Then the route, a line a step.
   At an answer that names nobody, what to report is still the answer (ADR-0163).
2. **What may never be folded away**: that a name is a label, inferred or a grouping's; that amounts are shares; that money may have moved
   on past a limit; a possible payout chain; a sanctions listing; whether the facts were checked. The line says it, the fold explains it.
3. **The full report** is one file. Each transaction stands in full once, in a numbered list (T1, T2, …); places name it by
   number. Every place is one entry in one list, with its basis, amount and transfers (`lib/reportPlaces.ts`).
4. **The two-page report** (`lib/reportShort.ts`, laid out by `shortPdf`). Page one is complete by itself: the payment, the
   answer, who to ask with every address in full, what to know before relying on it. Page two is how the money got there and
   the graph. As many places as page one holds whole are printed, the company that got the most always with all its
   addresses; the rest are counted and said to be in the full report. Only a person's own long details may move the parts over the page.
5. **A case with several payments** opens with "The payments at a glance" (`lib/reportCase.ts`): each payment's answer, each
   company once, the cautions with the payment they are of. A total in dollars only where every payment was followed forward and has a price, and
   no two of them can hold the same money; else it says why there is none. A saved trace that cannot be read is said to be missing. Up to
   four payments then have a page of their own, before the case's records.
6. Two block kinds, `answer` and `points`, in all three writers (PDF, HTML, Excel) and the PDF's tags.

## Consequences

No lead, amount, share, name or confidence changes: every sentence comes from the functions the long forms use, and tests on every
stored trace hold the two together (`reportShort.test.ts`, `reportPlaces.test.ts`, `reportCase.test.ts`, `shortAnswer.test.ts`).
Full reports, pages before and after: 28 to 18, 20 to 18, 19 to 15, 15 to 10, 9 to 7, 8 to 6, 8 to 6; one with little repeated stays at 24.
The main bundle's limit goes from 1360 to 1370 kB.
