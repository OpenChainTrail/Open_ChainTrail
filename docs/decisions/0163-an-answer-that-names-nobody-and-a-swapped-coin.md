# ADR-0163: An answer that names nobody, a swapped coin, and reports that say a thing once

Date: 2026-12-28 · Status: accepted

## Why
Outside readers of the app found that
- a payment to a busy wallet nobody has named filled two screens with shares of wallets further on, though the one thing known is the wallet paid;
- a coin a swap service had credited, and paid out for on another chain, was "Still held where it arrived": true of the coin, wrong about the money;
- a report of a trace with many coins printed one row and one detail block a coin (23 pages for a trace with one source);
- "Checked" on screen could be read as covering the name beside it;
- a backward trace from ransom coins opened with the exchange where they had been bought.

## Decision
1. **Nobody named.** Where the address paid is a busy wallet, no end has a name, however small its share, and no note bears on the answer, the Story says that, whom to tell and the words
   to copy. Shares further on are estimates of where any customer's money goes, so they are behind one line that says so. Nothing is removed. The letter asks who
   runs the address; it is not addressed to "whoever runs this address".
2. **Swapped.** Where a swap network's own record pairs the payment with a payout, the end is "Swapped through X, paid out on Y", a statement of that record,
   with no word of confidence of ours. The lead, its amount and the facts are unchanged. Going on to the other chain is the main button.
3. **Reports.** Leads with one title at one address are a row with their count and sum. In a trace of more than 60 transfers, so are transfers of one kind
   between the same two addresses. Every single one is in the Excel file and the evidence file. A rule tried once, with no row in the measured table, has its
   one result told with what it leaves open (`TRIED` in `lib/accuracy.ts`), never as a rate. A name taken from another address's label counts that label's list as used.
4. **Checks.** Beside a check that passed stands that the answer's name is a label or an inference, not a fact it covers. A stop at a labelled address counts as a name.
5. **Backward.** The answer always names the source. A source that is itself a crime's or on a sanctions list stays first. Where the source is an exchange or a service and the
   money passed through a crime's address, the crime is said first and the source right after it. (ADR-0161 had the source first in every case.)
6. **Step numbers.** The Story numbers a step as the Route table and the reports do: both halves of a swap are one transaction, one number.

## Limits
Text being typed is kept, but not where it has what looks like a wallet's recovery phrase or key in it (`holdsWalletSecret`): twelve words in a row that could all be on
the wallets' English list, or a key as one word. A phrase in another language, or one broken up by other words, is not recognised.
The short answer rests on no label being known. A name found later (by the person, or in the weekly label file) brings the full answer back.
