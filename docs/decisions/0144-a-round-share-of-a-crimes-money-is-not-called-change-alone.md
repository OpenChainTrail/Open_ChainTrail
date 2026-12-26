# 0144: A round share of a crime's money is not called change alone

**Status:** Accepted (2026-12-26). Adds to 0038, 0120 and 0123.

## Context
The first payment on from the Colonial Pipeline ransom spent 74.99998307 BTC and paid 63.74997121 to one address and the rest,
less the fee, to another: 85% to 15%. DarkSide shared its ransoms with the partner who broke in, and 85% is such a share. The change
rule (TRACING.md §3.2) gives the larger output to the sender, at Medium. Its signals are real, but the route then said that most of
the ransom "went back to the sender", and nothing on the page told a reader about the other reading.

## Decision
1. **The sign** (`ct_heuristics::btc::split::round_split`): exactly two outputs, neither a multiple of 0.001 BTC, and one of them a
   multiple of 5% of the coins spent to within a millionth of them. The last two conditions leave out a person who sends a round sum:
   its share of a round balance is round too, and says nothing.
2. **Where it is said** (`ct-service/src/splits.rs`): only on a step the change rule calls change, and only where a label says that
   one of the coins' addresses is a crime's: ransomware, theft, scam, darknet market or terrorist financing. Elsewhere a round share is
   too weak a sign to speak of.
3. **What is said:** both readings, in the Story, the Route table, the details and the reports: the money was divided 85% to 15%, and both
   parts may be shares paid to two parties; or it is the sender's change, at the change rule's own confidence.
4. **What does not change:** the output is followed as before, and every amount, lead, share and end is the same. The note is no evidence
   for or against the change rule's score.

## Measured
Of 481 payments with two outputs and known inputs in the stored test sets, none passes the sign by chance (one is within ten
millionths of a 5% step, outside the rule). The Colonial payment is within 0.2 millionths of 85%.

## Not built
Changing the change rule's guess where the sign is seen: one known case is no measurement.
