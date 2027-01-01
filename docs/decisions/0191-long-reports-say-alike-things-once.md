# 0191: A long report says alike things once

**Status:** Accepted (2027-01-01). Changes ADR-0167 and ADR-0188's full report.

## Context
The owner asked how the full report looks on a complicated trace. The largest recorded one (355 addresses, 671 transfers) made 14
pages, 8 of them the single addresses one service gathered its money from, and even so listed only 430 of the transfers. "Who to
ask" had twelve rows of one address, and 44 places without a name took three pages.

## Decision
1. **Transfers:** from `GATHERED` (4) senders on, the payments of one transaction to one address are one row: their number and their sum.
   Each sender stays in the Excel workbook's Transfers sheet and the CSV export.
2. **Places:** one without a name, like the place before it in outcome, basis, confidence and "allocated", takes one line: its number,
   address (or how it was told), time and amount. The place above the lines says the rest. A named place, or one with a note or picture, never.
3. **Who to ask:** the payments of one unnamed service at one address are one row: the largest, and what all come to.
4. **Possibly a service on the way:** both readings and what to ask in three sentences. The first page has the amounts.
5. A caution about a wallet put together by shared spending is one sentence. The long form is in the CSV export.

## Consequences
No amount, share, name or confidence changes; tests on every stored trace hold the sums and the lines to the trace. That trace makes 9 pages and
lists all 671 transfers. A trace whose payments all go to different addresses gets little shorter.
