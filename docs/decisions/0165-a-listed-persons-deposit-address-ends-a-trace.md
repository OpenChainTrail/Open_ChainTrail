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
   implementations and recorded traces are unchanged: a recording keeps the label it was told. The label's note says that
   a sanctions list gives the address for the person paying in, so the engine still reads a sweep of 20 to 49 addresses with
   one of them as a service's, as it did from the listing itself (TRACING.md §3.3a).
3. The listing is said first wherever the answer is given: `LabelIndex::listed_customer` gives both labels to the notes
   beside a trace, and the Story and every report (PDF, HTML, the workbook) say, before the headline, who is listed, since
   when, at which address, and why the trace stops there. The name of such an end opens with "On a sanctions list" in the
   lists, the Route, the details and the tables; so do the words to copy, the spoken summary, a saved trace's title and
   what the command line prints, and every picture (Graph, Route map, River, 3D, the reports' graph) draws the point in the
   colour and with the words of a listing. A test holds that order (`labelNotes.test.ts`). The address's own page and every search for
   it keep the listing first (`LabelIndex::all`).
4. A payment that goes **straight** to such an address starts the trace there, and a trace looks past its own start:
   - **Bitcoin** ends there where the coin's spend shows the service's wallet: three or more *other* addresses spent with it
     carry the service's label, in a sweep (ADR-0162). The listing no longer hinders that, nor does another spelling of the
     service's name on the start.
   - **Ethereum and Tron** follow the money one step further whatever the start's label, as at every deposit address: it ends
     at the service's own wallet, which is the next payment.
   - Where the trace goes on, the listing is said first too, with the warning that what follows may be the service's payments
     to other customers.
5. A Low label, a listed company and a service's label that says anything else than a deposit address change nothing.

## Consequences

- A person who is listed and pays an exchange is traced to that exchange, which has the record of the account.
- What the person did with the money inside the exchange is not followed: it is not on the ledger.
- Measured on 2026-12-28 on one payment straight to each of the 50 Bitcoin addresses, 46 of which had one to trace, with the
  build before this change and after it: 31 end at the address in both, none that ended there goes on, and two of the other 15
  now stop at a second listed person's deposit address further along. Those 15 go on as before: too few labelled addresses were
  spent with the coin, or the service paid its customers out of the deposit itself, a payment no rule here reads as a sweep.
- One payment on Ethereum (Bitfinex) and one on Tron (Bybit) end at the service's own wallet one step on, in both builds.
- Open: ending a trace at its own start by the address's label alone, for every deposit address at a service and on every
  chain (ROADMAP, Phase 2). It is a wider rule than this one.
- The list is the study's count of 2026-12-28. An address added to the sanctions list later is followed until it has its
  second label.
