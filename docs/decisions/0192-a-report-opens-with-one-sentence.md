# 0192: The report on one trace opens with its facts, a picture and who to ask

**Status:** Accepted (2027-01-01). Changes ADR-0061, ADR-0188 and ADR-0191 for the PDF and HTML report on one trace.

## Context
The owner gave the full report to testers. They found it correct and hard to use: the answer stood under a cover, three boxes and a table of
figures, and the same names came back on every page with different words for how sure they are. The owner: reports must be much better, or
they do not go in. A page was drawn anew on paper first, and the owner found it easier to read.

## Decision
`paperReport` (`lib/reportPaper.ts`) makes the PDF and the HTML report on one trace. `lib/reportAnswer.ts` works out what it says.
1. **Page one is the answer:** a plain title, then two or three facts side by side (`leadFacts`: the payment, a label of a crime on it, where the most
   went; an opening sentence was tried first, and the owner found it awkward in a report), a picture of where the money went in at most five rows
   (`SPLIT_ROWS`), who to ask, and the biggest route as a strip from the payment to the end. What changes how far a reader may rely on it
   stands there too, in one short box each: a swap, a possible payout chain, a labelled address on the way, a freeze.
2. **After it, only data:** the payment, each company's payments to ask about (largest first, times in UTC, whole addresses and transactions),
   the other places, the labelled addresses, and a few details.
3. **One name, one row, one word for how sure it is.** A company's places become one row. "Labelled", "likely", "possibly": the row takes the weakest
   its places have, and the facts, the list and who to ask say the same. A name whose label is Low is marked "unsure" wherever it is printed.
4. **Who to ask** is only a company with a name. A contract, a busy wallet without a name, and what lies past a possible payout chain are
   nobody to ask. Without one it says "Nobody to ask yet."
5. **Every step can be looked up:** a step of the biggest route, and a place among at most three (`OTHERS_WHOLE`), has its time, both addresses and its
   transaction; what is printed once is not printed again.
6. **What is asked, as a list:** whether the addresses are the company's, that it keeps the records, and whether the money is still there. Under each
   company's heading stands what its payments come to. The day of the report and a short reference stand at the top.
7. **Plain statements:** no "we" and no reasons why the app is right; past tense for what the money did, present tense for what something is.
8. **No blank form:** "Asked by" is printed only when the person filled in details; a picture they left out is not printed.

The Excel report, a case's report, a trace followed from another and the two pages to hand over keep their layout.

## Consequences
No amount, share, name or confidence of the trace changes. `lib/reportPaper.test.ts` holds over every stored trace that the facts are hedged as its
places are, that the shares come to no more than the whole, and that every listed payment and address is one of the trace. Most examples take two pages,
the largest three. A new kind of block needs its drawing in `pdf.ts`, `html.ts` and `workbook.ts`, as before.
