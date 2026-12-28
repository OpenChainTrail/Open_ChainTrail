# 0165: A listed person's deposit address at a service ends a trace

Date: 2026-12-28. Status: accepted (the owner's yes of the same day).

## Context

An address the sanctions list gives for a person is followed through (TRACING.md §2): it is that person's wallet, and
where they sent the money is the question. But 72 of the 444 such addresses of the United States' list (39 of 77 persons)
are not wallets of their own. They are deposit addresses at an exchange or another service: the Bitcoin ones were spent
in one transaction together with up to 8,213 addresses the built-in packs name as that service's, the others pay out to
the service's own wallet only. The trace asked for the address's first label alone, which is the listing, and went on into
the service's payments to other customers.

## Decision

1. Those addresses carry a second label, "deposit address of one customer at the service" (`matched-company-wallets`):
   Medium, five of them Low because few payments were read.
2. `LabelIndex::lookup`, the one place a trace asks for a name, gives the service's label where the first label is a
   sanctions list's entry for a person and another label of the address, above Low, calls it a deposit address at a service.
   Every rule that reads a label then stops there as at any other address of the service. The engines, the reference
   implementations and recorded traces are unchanged: a recording keeps the label it was told.
3. The listing is said first wherever the answer is given: `LabelIndex::listed_customer` gives both labels to the notes
   beside a trace, and the Story and every report (PDF, HTML, the workbook) say, before the headline, who is listed, since
   when, at which address, and why the trace stops there. The name of such an end opens with "On a sanctions list" in the
   lists, the Route, the details and the tables; so do the words to copy, the spoken summary, a saved trace's title and
   what the command line prints. A test holds that order (`labelNotes.test.ts`). The address's own page and every search for
   it keep the listing first (`LabelIndex::all`).
4. A trace follows its own start whatever its label, as before: where the payment traced went straight to such an address, the
   listing is said first too, with the warning that what follows may be the service's payments to other customers.
5. A Low label, a listed company and a service's label that says anything else than a deposit address change nothing.

## Consequences

- A person who is listed and pays an exchange is traced to that exchange, which has the record of the account.
- What the person did with the money inside the exchange is not followed: it is not on the ledger.
- The list is the study's count of 2026-12-28. An address added to the sanctions list later is followed until it has its
  second label.
