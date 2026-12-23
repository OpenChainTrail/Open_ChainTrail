# 0066: A busy wallet at the start is said first; the look past is offered only where it can work

**Status:** Accepted (2026-12-19: the owner left the fixes for independent review 5 to the overnight
work; suggestions 2 and 3 of that review are these points).

## Context
A forward Ethereum or Tron trace follows the address it starts at whatever that address looks like
(TRACING.md §4, rule 4): the investigator chose it, and it may be a perpetrator's wallet. Every
other address is checked, and a busy one ends the trace as "Likely service (busy wallet)".

Independent review 5 (2026-12-19) found what this does to the person the app is for:

- **A victim who paid straight into a service's busy wallet.** A 2,000 USDT payment on Tron went to
  an address with about 2,000 transactions that turns over tens of thousands of USDT an hour. The
  trace split the payment into 18 leads by proportional share, the headline said "87.60% reached
  services that are not known exchanges", and the full report had 21 pages. Nothing said the one
  thing that mattered: the address paid is itself such a wallet. The reader worked it out only by
  opening the address page.
- **"Look one step past the sweep"** was offered at an end the trace had just classified as a busy
  wallet with over 10,000 transfers. The short trace starts at that wallet, has to read its whole
  history, and stops at the history limit before taking a step. The result read "INCOMPLETE: 1 branch
  … could not be followed because of data errors; trace again to retry them", which is wrong twice:
  nothing failed to load, and a retry gives the same result.

## Decision
1. **The engine does not change.** The start address stays exempt from the busy-wallet test and from
   ending at its label; no lead, amount, stored report or reference implementation is touched.
2. **A note beside the trace** (`AccountTraceView::busy_start`, `ct-service/src/busy_start.rs`):
   after a forward account trace, the summary the trace already read for its start address is put to
   the trace's own busy-wallet rule (TRACING.md §4 rule 14: activity counts, Medium from 1,000, High from 10,000).
   If it meets the rule, the view carries the address, the two counts as the source gave them, and
   the reading as an inference under the existing rule id `service.busy_wallet`. It costs no request.
   Nothing is said for a contract (it has its own end), backward (the seed's sender is checked like
   any address there), or when address checks were off.
3. **Said first, in plain words** (`lib/busyStart.ts`, `components/BusyStart.tsx`): the Story opens
   with "The address this payment went to behaves like a service's busy wallet (inferred): it has
   N transactions and M token transfers to date", then what that means for the amounts below
   (proportional shares, not the payment followed coin by coin; or, where the trace stopped at the
   history limit, that it could not be followed past it) and what to report: this address and this
   payment. The full report prints the same before its answer, with the basis line; the short
   report prints it without the basis line. "Behaves like", "inferred" and the confidence are
   always there; it never says who owns the address.
4. **A history past the trace's limit is a limit** (`historyLimit` in `lib/meaning.ts`): the stop
   reads "too busy to follow: the address has more than N movements …", the incomplete note says the
   funds were not followed through it and that tracing again with the same settings gives the same
   result, and the advice at that end says what to hand over. The engine's stop reason and text are
   unchanged; the UI reads the engine's own sentence.
5. **The look past is not offered at a busy wallet on Ethereum and Tron** (`offersLookPast`). It
   stays at a deposit address's sweep (a short history) and on Bitcoin, where a coin is followed by
   its own spend however busy the wallet. If such a short trace still stops at the limit (an older
   link), its box says the wallet is too busy for it, never "no labelled exchange was reached".

## Not done
- Running the look past automatically and folding its result into the answer (review 5 suggested
  considering it). It would add requests and waiting to every trace that ends at an unnamed service,
  and its result is a lead about a pooled wallet; it stays a button the reader presses.
- Reading only the transfers just after the deposit at a busy wallet. Which of a busy wallet's later
  payments carry a given deposit is an allocation over its whole history; a window after the deposit
  would present a guess about pooled funds as the next step.
- Ending the trace at a busy start address. The investigator may have chosen a perpetrator's busy
  wallet on purpose; the trace must still follow it.

## Consequences
- A view field, `busy_start`, optional and absent from traces made before; a saved trace opened
  later shows no note, never a wrong one.
- The note rests on counts over the address's whole history to date, as the rule's evidence says.

## Addendum (2026-12-21)

Where the trace is of a token its issuer can freeze, the Story leads with the freeze route and says the busy
wallet in a sentence of the answer, the whole note in a fold: ADR-0084's addendum of the same day. Still an
inference in both forms; the reports are unchanged.

## Addendum (2026-12-23): both readings, one sentence, one button

A trace whose payment went to a wallet of 2,000 movements opened with "It looks like the wallet of an exchange or
another service", said three times that nothing was followed, and left the way on in a form field.

- **Below the rule's high band (10,000 movements) both readings are said:** a service's shared wallet, or a collecting
  wallet of whoever was paid. Someone who cheats many people has a wallet as busy as that. At the high band the
  service reading stands alone, as before (`BusyStartNote.large`, `busyHeadline` in `lib/busyStart.ts`).
- **Where nothing was followed past the address paid** (`stoppedAtStart`) the Story leads with what to report and says
  once that where the money went from there is not known (`busyStoppedText`).
- **"Read all of its movements and go on"** (`readOn` in `lib/goOn.ts`) starts the same trace with a history limit that
  takes the whole address by the source's own counts, up to 20,000 movements. It says beside it that this takes longer
  and that the amounts past the address are shares. It is not offered where the counts are only "at least" or too many.
  The trace's rules and the default limit are unchanged.

The button also says its wait (ADR-0114).

**Addendum (2026-12-23): one main button.** The headline said to report the address paid, and the main button copied an
exchange's details from past it. Now the one main button stands beside that address and copies the payment and the address
(`busyReportLines`); what is copied for an end past it is a plain button. The report's answer box opens with the same advice,
except where the answer has no room to stay on page one: it is then said once, right above.
