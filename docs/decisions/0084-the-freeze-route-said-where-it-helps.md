# 0084: The freeze route, said where it can help

Status: Accepted (2026-12-20)

## Context

For a victim of a USDT scam, a quick freeze by Tether, asked for by the police, is often the only way back
to their money. The app already reads what it needs: an address page lists the address's token balances
and asks the official contracts whether the issuer has frozen the address (ADR-0051). In an outside test,
the address a victim paid held 21,836 USDT and was "Not on Tether's USDT freeze list", yet neither that
page nor the trace's Story said what to do with it. The only sentence about a freeze sat in a fold, tied
to the traced share still held ("<0.01% still held"), not to what the address holds now.

## Decision

1. **One line on the address page.** Where an address holds an official token its issuer can freeze (USDT
   on Ethereum and Tron, Circle's USDC on Ethereum and the three rollups; `KNOWN_TOKENS`), the page says first: "This address holds 21,836.00 USDT now,
   and it is not on Tether's freeze list. Tether can freeze USDT at an address when the police ask: tell
   them quickly, with this address. It may be a service's wallet that holds other people's funds too."
   A frozen address is said as frozen, with nothing asked. Where the two sources disagree, or the list was
   not read, the line says so and states no freeze. A look-alike token (another contract with the same
   symbol) never counts. A fold says what a freeze does, and that it says nothing about who holds the
   address (`lib/freezeRoute.ts`, `components/FreezeRoute.tsx`).
2. **The same line in the Story** of a forward trace of such a token, for the address the traced payment
   went to. The Story reads that address's page once while the app runs (the host the trace read), and
   shows the line only when the read succeeds. Not on a trace taken on past a service (ADR-0077), whose
   start is the service's own payment.
3. **Reports say the route, not a balance.** A report reads nothing, so it says that the issuer can freeze
   the token when the police ask, names the address the payment went to, and says that the address page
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
