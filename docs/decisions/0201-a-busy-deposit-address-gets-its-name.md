# 0201: A busy deposit address gets its name

**Status:** Accepted (the owner said yes on 2027-01-01). Rules: TRACING.md §3.3a; builds on ADR-0159 and ADR-0195.

## Context
Of 55 fresh Bitcoin cases (ADR-0195) 5 ended without a name. In four the trace reached a deposit address that is as busy as a company's wallet, said "Likely service (busy wallet)" and stopped there, although
the exchange empties that address together with its other customers' (the fifth has a name through its own label). For a quieter address the deposit rule asks exactly this; the busy-address rule came first and never let it.

## Decision
1. **Where a trace ends at a busy address, the newest page of its history is read** and asked whose addresses are spent with it. One request, counted like every address check.
2. **The payments out must look like sweeps:** at least 3, none paying anything back to the address, 80% of them with two or more other addresses.
3. **The name** is the company's whose labelled addresses, at least 3, are spent with it in at least half of the payments; any second company's name, and nobody is named. Where nothing beside it has a label, it is the company
   whose own wallet, by a High label, at least two of the payments went to. Medium at most, as "Likely ‹company›: deposit address".
4. **Without a name the end stays what it was.** Being busy is still shown.

## Measured
Rule and marks were written down, with checksums, before 28 spans of three days between 2014 and 2026 were drawn: at least 100 judged, at most 5% wrong with 95% certainty. Twelve of the spans were added before any result was read,
because the first draw had left out most of 2021 to 2026. The address's own name was hidden from the rule.

| Judged on | Right | Wrong |
|---|---|---|
| All, 177 companies | 20,693 | 4 |
| Without Binance | 16,048 | 4 |
| By names from outside the ledger alone | 10,664 | 1 |
| The form in the app (no change back, 80% with others), 153 companies | 17,088 | 0 |
| The same, by names from outside alone | 7,673 | 0 |

- The form tested would also name an address that gets change back or is mostly spent alone. Three of its 4 wrong are two spellings of one company or a pool and its old name; all four were mostly spent with fewer than two others, so the app names none of them.
- 25,791 busy wallets that get their own change back were asked: the tested form named one address, in five spans; the app's form cannot name any.
- Point 3's second way was seldom needed (5 of the right ones); by itself, asked of all, it was right 3,326 times and wrong never, 8 companies.

**The cases.** Of the 55 the app gets 44 right with this rule and ADR-0198, 40 before; they shaped both rules, so that is no score. The 41 stated cases of the names test stay right, and none of its people's wallets gets a name. One of its weaker
cases (*ordered-032*) had no name and now has another one: the trace passes the deposit address as before, and the busy address it ends at later now says "Binance".

**29 new cases,** sealed before the first was read, scored once: 23 right, 5 wrong, 1 not read. Nine are from papers not seen before (3 right, 5 wrong), 20 from two long lists the first set drew from too (all right, so likely easy ones).
The 5 are one event: a swap service held a victim's coins for eight months and then handed them over to an account at Coinbase, which is what the app names. One of the 29 has its name from this rule.

## What it cannot do
- It reads the page as it is today: an address used by one company years ago and by nobody since keeps the name, but one page does not show an earlier owner.
- Names beside it mostly rest on shared spends themselves. The names from outside the ledger are the independent check.
- The cases it was found on prove nothing about it.
