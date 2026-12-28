# 0166: One rule for the name an answer gives and the route a report prints

Date: 2026-12-28. Status: proposed, for the owner's yes with its pull request. Amends ADR-0041, ADR-0061, ADR-0064.

## Context

The same trace said two things in two places. A payment with several services at its end was saved under the name of the
largest single end, while the headline spoke of "services a label names" and named none. The short report pictured the
route the Story opens on, the full report the route to the largest single lead. The words to copy named one address of a
company where the money had reached several, so whoever was asked saw a part of it. A saved picture of the graph gave,
beside a deposit address, the hour of the later sweep that showed whose it is; the reports gave the payment's.

## Decision

1. **The name** (`answerName` in `lib/story.ts`). An exchange or a service is named where every named end of the answer's
   first part is at it, or at least half of that part is. The headline then says what is at it and what is at others; the
   title a trace is saved under gives the same name. Where no one holds half, neither names one; the title says "several
   exchanges" where that is what they are.
2. **The route** (`mainRouteLead` in `lib/reportSections.ts`). The main route of both reports is the one the board opens on.
   Where the answer is money still at the address paid there is no way to tell: then it is the largest service's.
   The full report adds the route to the largest service that can be asked for records, where that is another.
3. **The words to copy** (`endsAtSame` in `lib/nextSteps.ts`). A letter to a company lists every address of the trace at that
   company, each with its payments, and their total first; a sanctions listing of any of them opens the letter with its address (ADR-0165). For a token its issuer can freeze, it also says so, with the
   balance and the freeze state where the screen has read them, and that they were not read where it has not.
4. **The time of an end** (`leadPayment` in `lib/routeTable.ts`) is that of the payment into it, in the lists, the sort by
   date, "years later" and the saved picture as in the reports.
5. **A saved trace** is read back by one list of the parts of the board's state (`READ` in `components/board/viewState.ts`),
   which the compiler asks to be complete: marks, pins, hidden points, the picture chosen and the followed traces were
   written and not read.

Beside these: a trace back from a whole transaction names the labelled addresses that paid it (`label_notes::bitcoin`), a
fact the engine leaves out because they are its start. A swap whose other coin went elsewhere says the traced money's own
part before the whole payment. In a PDF an id is cut into even lines, and a number wider than its column takes the room from the columns of ids.

## Consequences

No lead, amount, share or confidence changes. Over the 46 stored demo traces no title and no headline changed; one full
report prints another main route. `lib/oneAnswer.test.ts` holds title and headline together on every stored trace.
Steps keep the numbers of ADR-0163; a range such as "10–11" now has a mark wide enough for it.
