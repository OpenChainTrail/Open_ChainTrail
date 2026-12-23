# 0084: The freeze route, said where it can help

Status: Accepted (2026-12-20)

## Context

For a victim of a USDT scam, a quick freeze by Tether, asked for officially, is often the only way back
to their money. The app already reads what it needs: an address page lists the address's token balances
and asks the official contracts whether the issuer has frozen the address (ADR-0051). In an outside test,
the address a victim paid held 21,836 USDT and was "Not on Tether's USDT freeze list", yet neither that
page nor the trace's Story said what to do with it. The only sentence about a freeze sat in a fold, tied
to the traced share still held ("<0.01% still held"), not to what the address holds now.

## Decision

1. **One line on the address page.** Where an address holds an official token its issuer can freeze (USDT
   on Ethereum and Tron, Circle's USDC on Ethereum and the three rollups; `KNOWN_TOKENS`), the page says first: "This address holds 21,836.00 USDT now,
   and it is not on Tether's freeze list. Tether can freeze USDT at an address on an official request: report
   it quickly, with this address. It may be a service's wallet that holds other people's funds too."
   A frozen address is said as frozen, with nothing asked. Where the two sources disagree, or the list was
   not read, the line says so and states no freeze. A look-alike token (another contract with the same
   symbol) never counts. A fold says what a freeze does, and that it says nothing about who holds the
   address (`lib/freezeRoute.ts`, `components/FreezeRoute.tsx`).
2. **The same line in the Story** of a forward trace of such a token, for the address the traced payment
   went to. The Story reads that address's page once while the app runs (the host the trace read), and
   shows the line only when the read succeeds. Not on a trace taken on past a service (ADR-0077), whose
   start is the service's own payment.
3. **Reports say the route, not a balance.** A report reads nothing, so it says that the issuer can freeze
   the token on an official request, names the address the payment went to, and says that the address page
   reads the balance and the freeze list when it is opened; ask quickly.

The balance and the freeze list are facts read now; the advice is the issuer's power, which the app does
not exercise. Nothing here is a label or changes a trace.

## Consequences

- The one action that can still return a victim's USDT is said where they look first.
- A forward USDT trace's Story makes one more read of the address paid (once per session).
- "It may be a service's wallet" keeps the line from presenting the holder as the scammer.

## Addendum (2026-12-21): the reading in the reports

The Story reads the address paid (its balance of the token and whether the issuer's list holds it); the reports
printed only the general sentence. A report of a forward trace of a freezable token now prints that reading
with its time and its source: "ChainTrail read the address … on <date and time, UTC>: it held … and it was not
on Tether's freeze list. A reading at that time …: a fact then, not now" (`freezeReading`, `freezeReadingText`
in `lib/freezeRoute.ts`). The read is shared with the Story's (`lib/freezeRead.ts`: one request per address in
a session); a report waits at most 8 seconds for it and otherwise says that the address was not read. The
reading is a fact from the token's contract; it says nothing about who holds the address.

## Addendum (2026-12-21): first in the Story, its place kept

An outside reader of a Tron result met a box about a busy wallet first, then the answer, and the one line
that asks for action today (the token is still there and can be frozen) arrived a moment later under both,
pushing the page down.

1. In the Story of a forward trace of a token its issuer can freeze, the freeze route is the first thing,
   before the answer (`storyFreezeAddress` says from the trace alone whether there is an address to read).
2. Its place is kept while the address is read ("Reading what the address paid holds now…", the height of
   the line and its fold), so the headline does not move when the line arrives. Where the address holds
   none of the token, the place closes.
3. Where the address paid is also a busy wallet (ADR-0066), that note no longer stands above it: the answer
   says it in a sentence, "These amounts are shares, because the address you paid behaves like a busy wallet
   (inferred)", with the whole note (counts, what it means, what to report, the rule) in a fold beside it,
   `busyClause` in `lib/busyStart.ts`. A trace of any other asset keeps ADR-0066's box before the answer, and
   the reports are unchanged.

Tests: `lib/busyStart.test.ts`, `e2e/story.e2e.mjs` (the freeze route before the headline, the headline's
place kept, the sentence and its fold).

Addendum (2026-12-23): in every report the freeze notice stands on page one, before the answer. Its box opens with what
to do; "Read then from the token's contract as … answered: both can change at any time, and neither says who holds the
address" follows in small print (`freezeReadingParts`).
