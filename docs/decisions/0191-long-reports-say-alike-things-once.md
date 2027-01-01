# 0191: Reports give facts, without explanations, and say alike things once

**Status:** Accepted (2027-01-01). Changes ADR-0061, ADR-0167 and ADR-0188's reports.

## Context
The owner asked how the full report looks on a complicated trace. The largest recorded one (355 addresses, 671 transfers) made 14
pages, 8 of them the single addresses one service gathered its money from, and even so listed only 430 of the transfers. "Who to
ask" had twelve rows of one address, and 44 places without a name took three pages.

Shown the result, the owner said: cut out the explanations altogether, and no list of transfers; simple, even for complex cases.

## Decision
1. **Transfers:** from `GATHERED` (4) senders on, the payments of one transaction to one address are one row: their number and their sum.
   Each sender stays in the Excel workbook's Transfers sheet and the CSV export.
2. **Places:** one without a name, like the place before it in outcome, basis, confidence and "allocated", takes one line: its number,
   address (or how it was told), time and amount. The place above the lines says the rest. A named place, or one with a note or picture, never.
3. **Who to ask:** the payments of one unnamed service at one address are one row: the largest, and what all come to.
4. **No explanations**, in the full and the short report. What a word means, why a place is taken for what it is, how a swap or a payout chain
   was found: out. Kept, in one sentence each, is what changes how far a reader may rely on the answer: "likely", "possibly", "inferred" and
   the confidence beside every guess; a name its company has not confirmed; money that may be other people's; a look-alike address;
   amounts that are shares; what a second source said; a listing's dates.
5. **The list of transfers** is in no report on one trace (`ONE_TRACE`): "Details" counts them and says where each is. The PDF and HTML of a case have it, and the
   reasons and cautions under each place, when ticked. The Excel report's Transfers sheet, the CSV export and the evidence bundle keep everything.
6. A labelled address the trace stopped at is not listed a second time under "Labelled addresses the trace met".

## Consequences
No amount, share, name or confidence changes; tests on every stored trace hold the sums and the lines to the trace. The full report of that trace goes from 14 pages to 4, of a
payment to WannaCry's wallets from 14 to 5.
