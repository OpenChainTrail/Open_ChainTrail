# 0200: Advanced adds data and tools, not other words

**Status:** Accepted (2027-01-01). Replaces point 14 of 0188 and the parts of 0036 and 0041 it names.

## Context
The Advanced switch had grown to hold two kinds of things: tools and data that an investigator uses, and the same answer said again in the
trade's words or explained. The second kind made the switch look harder than it is and helped nobody decide anything.

## Decision
1. **Taken out:** "Why am I seeing this?" on every page; the raw fields of a lead, flow or point; and the trade's words ("leads",
   "hops", "endpoint", "pro-rata") where Standard says places, steps and shares. Both levels now use one set of words and the same step numbers.
2. **Kept at Advanced:** "Check secondary source"; the timeline, and a table or timeline under the graph; the choice of how mixed money is
   split; block and output numbers, amounts to the last digit and a transaction's signs; the record of what a trace was made with.
3. What a name or a guess rests on stays in a point's details at both levels, with its confidence. How each rule decides, its numbers
   and its limits stay in the glossary. Every field stays in the JSON export and the evidence bundle, which also keep the engine's exact words.

## Consequences
- No trace, amount, name or saved file changes.
- The signs by which a Bitcoin output was taken for change are read on the transaction's page, no longer on the line of the graph.
