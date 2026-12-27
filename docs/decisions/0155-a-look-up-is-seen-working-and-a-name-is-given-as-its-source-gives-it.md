# 0155: A look-up is seen working, and names, amounts and files say whose they are

**Status:** Accepted (2026-12-27). Adds to 0014, 0061, 0068, 0080, 0116, 0118 and 0146.

## Context
Read as a newcomer, the program had faults that were not wrong numbers but wrong signals. "Look it up" on the start page left the
page as it was until an answer came, and with TronGrid's day used up that took over a minute. The route could offer the sender's own
change wallet as the address paid. Headlines carried a court's whole sentence. A contract can call itself anything, hidden characters
included. The short report left out a note its form had offered to print.

## Decision
1. **A look-up says what it does**: at once which chains are asked, after some seconds which source is slow, and the button waits.
2. **One question about a transaction goes to the next source after five seconds** (`race.rs`, `AccountProvider::tx_soon`), as on
   Bitcoin. A trace does not use it: its answer must not hang on which source was quicker. A source whose day is used up
   (`ProviderError::DayUsedUp`) is known by its words and left alone; an id Tron could not be asked about is never called a Bitcoin one.
3. **The sender's side is never offered as the receiver's**: an address that spent into the traced payment, or that a label names, is not
   the suggested deposit address or "your own wallet". Where the payer is a swap service or an exchange, the Story says what that means.
4. **Headlines take a short name and the year**; what a document calls an address is quoted as the document's; the whole wording is one
   press away. A crime on the way is said before the property of a person.
5. **What a contract calls itself is cleaned once, where it is read** (`ct_core::text::given_name`): hidden characters are written out,
   long names cut. Symbols of right-to-left scripts keep to their own place, and a saved cell never begins a formula.
6. **Where a trace stops at its limit it says "we stopped here; the money may have moved on"**. How steps are counted is in a fold. The
   term "step limit" stays at Advanced.
7. **One control for how much is drawn**: Main route, Every route or Every point, in place of two boxes and two differently worded
   buttons. A point clicked in the graph no longer moves it when its route is in view; the first arrow key goes to the start.
8. **Reports**: the short one prints a ticked note; services past a possible payout chain are asked last; the small print is 8 to 8.5 pt
   where it fits; the leads sheet holds twelve columns and the last sheet every one; files are named OpenChainTrail.
9. **Sums of amounts read from a source stop at the largest number** instead of ending the program.

## Consequences
- The two-page report lays itself out in the old sizes first and takes the larger ones only where nothing falls off.
- The browser checks and tests of each point are named after it; `ct-providers` and `ct-service` hold those of the look-up.
