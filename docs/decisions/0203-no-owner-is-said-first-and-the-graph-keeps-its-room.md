# 0203: No owner is said first, and the graph keeps its room

**Status:** Proposed (2027-01-02). Changes ADR-0082 (the open legend), ADR-0167 and ADR-0202 (the answer at a busy wallet nobody can
name, the picture of the route); adds to ADR-0118 and ADR-0188.

## Context
An outside reading of the app found statements that were stronger or weaker than what was known: a history count cut off at 1,000
printed as 1,000, a seized wallet without the word "seized", a confidence mark beside a wallet without a name, and an answer that
told a person to report something where they expected to read what had happened. On a small window names covered the graph's lines,
opening the legend made the graph smaller and took its amounts away, and a Tron trace said "1 address read" for a minute.

## Decision
**What is said**
1. A count that stopped at a limit is "at least" that many, in the app, the reports and the command line (`tx_count_at_least`,
   `token_transfer_count_at_least`).
2. A wallet a label calls seized says so wherever it is named, shortened names too (`fitSeized` in `lib/names.ts`).
3. Where the money went to a busy wallet without a name, the headline says that, then that its owner is not known; what to do comes
   after it. Who to ask lists companies only. Wallets without a name stand apart, "Still to identify".
4. A confidence belongs to a name. An unnamed wallet has none beside it; where the name and the route differ, each has its own word.
5. What a court document says about a trace stands in its reports as the document's claim, not as a finding.
6. Past what may be a service's payout chain the picture of the route names no place as one this money went to.
7. The results on the cases used to improve the naming rules and those on new cases stand in separate rows (NAMES.md).

**The graph**
8. A name drawn over a small view stands on none of the lines where there is any such place: beside its point, its words on one line
   or two, another name making room, or further off and tied to its point.
9. The open legend stands in an empty place on the graph, else over the results panel. Only with that panel folded and no empty
   place is it a strip under the graph. The graph does not move.

**While a trace runs**
10. An account trace says how many of the wallets it has reached are done (`WalletsDone`). Most are settled without a history being read, so the
    count of histories stood still.

## Consequences
- The legend may lie over the results while it is open.
- The number of wallets reached grows while the trace runs, so no bar and no percentage is drawn from it.
