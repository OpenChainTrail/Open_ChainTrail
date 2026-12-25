# 0141: The answer opens with the labelled address most of the money went through

**Status:** Accepted (2026-12-25). Adds to 0064, 0080 and 0089.

## Context
A forward trace of the Colonial Pipeline ransom used to stop at the address the seizure affidavit names. Since the change card (ADR-0123) it can tell the change of
the next payment, so it goes one step further and stops after it. That step is right: it reads more of what happened. The answer, though, was built from the trace's
ends alone. It said where the money stopped one step later and lost the one thing a reader came for: that 85% of the ransom reached the address in the affidavit.

Making the trace stop there again would hide what the ledger shows. The fault was in the answer.

## Decision
1. In a forward trace, a labelled address that **at least half of the traced money reached** before it went on opens the Story's answer, where the largest group of
   ends names nobody: "63.7 BTC (85%) reached …",
   with the share, the label and its confidence, and then where the trace stopped. The full and the short report open with the same sentence.
2. Where several qualify, the address a documented case's own document names comes first, else the last one reached.
3. A label of low confidence never opens an answer (ADR-0063), and neither does the start.
4. What reached the address is counted once: a payment from a place that address's own money can have got to is left out.
5. The ends keep their shares and order. No amount, lead or stop of a trace changes.

Half is a rule of the page, not a finding: below it, the ends say more about the money than one address on its way.

**With it:**
- The recordings behind the demo are made again by one command, `tools/record_demo.py`, which also says whose ends
  changed. The recordings of before stay in `app/ui/fixtures/earlier/` for tests of the older shapes.
- A Low name says "(Low)" wherever a view draws it, not only in lists.
- Steps are counted 1, 2, 3 at the Standard level; the engine's own step numbers and the reason one is missing stay at Advanced.
- A saved trace offers "Follow it further" and "Read all of its movements", as the trace's own page does.
- A case report reads what is still at each address that was paid a freezable token, and the token's freeze list, as a single trace's report does (ADR-0084).

## Consequences
- The Colonial answer names the seizure address and its 85% again, and the four payments after it.
- An answer can now name an address that is not an end. Its sentence says "reached" and "then went on", never "ended".
- A trace whose route passes a labelled wallet by change detection says so with that label's confidence; the inferences behind the route stay one click away, as before.

## Addendum (2026-12-25): the rest of the page says the same
A comparison of the two builds found the headline right and what stood under it not: the chosen bar, the line said aloud and the report's key figure still opened on where the
trace stopped.

- The address has the first bar, with its share and label; pressed, it tells the largest route through it. The bars of the ends stand under "Where the trace stopped:",
  since the two do not add up. The line said aloud and the report's key figure begin with it too.
- What came back to the address and stopped there is part of "not followed": a second, smaller share under the same name read as a contradiction. The lists still name that end.
- A step of likely change to an address with a label names it, "(likely change)" after the name, so the next step starts where this one ended.
- A saved trace's suggested title says how much reached the end it names ("60.00% reached an address labelled …"), and names nobody at an end that has no name.
- The short report puts "How to read this" before the route where only that makes room for the graph.
- The label that opens the answer says where it comes from the same court document as the case, as one at an end does; the results panel has the address's row above the ends too.
- Over the Route tab's numbered rows the count says what a higher row is: the payment traced, a side route or another chain. The Story says why more steps are told than the limit.

## Addendum (2026-12-25): the example and who to ask
- The Colonial example on the start page follows 2 steps, not 3. Steps where only change moved on are not counted, so 3 went one payment past the address its card promises;
  with 2 the trace stops there, with 84.92%. The demo has both recordings: `btc_trace_colonial.json` for the card and `btc_trace_colonial_further.json`, one step further, for
  the answer this record is about.
- A coin a swap service holds after crediting it (ADR-0104, ADR-0125) is an end with someone to ask: the reports name the service, and what that is known from, under who to
  ask, as the Story already did. Before, they said the trace had reached no service.
- A main route too long for the short report leaves out its middle: down to one payment, it keeps the last one, into the end.
