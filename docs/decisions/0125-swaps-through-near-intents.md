# 0125: A payment into NEAR Intents is followed to the payment out, from NEAR's own public ledger and the chain paid out on

**Status:** Accepted (2026-12-24) for forward traces of Bitcoin, Ethereum, the rollups and Tron. Extends
ADR-0104 to a second swap service, and adds one rule to the Bitcoin engine (point 7).

## Context
NEAR Intents swaps a coin on one chain for a coin on another without an account. Its collecting wallet was the busiest on
Ethereum that ChainTrail could not name: 742,285 deposit addresses emptied into it in the year read on 2026-12-23. More
than half of its payouts go to chains ChainTrail reads, most of them to Tron. A trace that reaches it ended there.

On Bitcoin the result was worse than an end. A coin paid to a deposit address stays there until the service's bridge spends
it to pay *another* customer. Until then the trace said the money was at rest; afterwards it followed the coin and named that
stranger as the holder of the money.

## Why not the service's own lookup
The service answers questions about a deposit address without a key (its "1Click" interface). Its terms (last updated
2026-12-09) allow use "wholly or mainly for purposes relating to its trade, business, craft or profession" only, forbid
keeping answers for more than 24 hours, and ask users to cover the company's losses. ADR-0117 left Circle's lookup out for
the first of these. It is also one company's statement, and it has nothing from before the summer of 2025.

It is not needed. NEAR Intents settles on NEAR, a public ledger, and that ledger states the whole way:
- **The payment in, by its own transaction id.** The bridge credits each deposit with a record that names the paying
  transaction on Ethereum, the rollups or Tron, or the output (`txid@vout`) on Bitcoin, where NEAR also checks a Merkle proof.
- **The swap.** The credit goes to a NEAR account made for that deposit address; what it gives and receives is listed.
- **The payment out.** The withdrawal states the coin, the amount and the address to pay on the other chain. For Bitcoin a
  later step of the same ledger names the paying transaction itself.

## Decision
1. **A note beside the trace, as for THORChain** (ADR-0104 points 1, 5, 6 and its addendum). No lead, amount or end of the
   trace changes, nothing is added across chains, and "Verify facts" does not check the note. "Continue on <chain>" and
   carrying on by itself work the same way.
2. **Which payments are asked about.** Of a forward trace, at most `MAX_SWAP_READS` (4), the largest first:
   - a payment to an address that passed its coin on to the service's wallet, where the trace ends at that wallet or names
     the service as the end (by the label data, or by the wallet addresses the service publishes);
   - on Bitcoin also a coin **at rest**: a coin of the last 14 days at a `bc1q…` address of 42 characters, the one form the
     bridge makes. Whether the bridge holds it is asked of the bridge's own contract, up to 20 coins in one request. Only a
     coin the contract lists, at an address made for a payment, gets a note.
3. **The record must be this payment's.** `ct_providers::near` looks for a credit of exactly the payment's amount and coin in
   the day after it, and takes only the one whose record names the payment's own id. A record counts only from the
   contract whose record it is, in a step that succeeded: anybody can write such a text into a transaction of their own.
4. **What left for it** is decided by `ct_core::follow_intents` on the movements of the account credited. The withdrawals are
   this payment's only while the account held nothing else in the coins the payment passed through (up to a thousandth, for
   rounding). An account that held other money, or was paid again before the payment had left, gives "which payment out
   was for this one is not known". No amount is allocated and none is guessed.
5. **The payment on the other chain.** Three kinds of knowledge, each said as what it is:
   - on Bitcoin the ledger names the transaction: the app reads it and says what it pays that address;
   - elsewhere the ledger names the address, coin and amount, not the transaction. The app reads the payments from the
     service's published wallet to that address in the two hours after (six on Bitcoin's older bridge) and takes one that is
     not above the amount and short of it by at most a tenth, because the cost of paying is taken off. It is said as "a
     payment that fits", an **inference**, with the seconds between. Where a second one fits as well or was paid within ten
     minutes of the first, or the list is not whole, it is "not known which";
   - a chain this app does not read, or another bridge's payout, is said by the record alone.
6. **A coin the service still holds is not "money at rest".** The answer says the coin went into the service, which still
   holds it, and the advice no longer says a freeze there may help: the money left through the swap. This is said only when
   the bridge's contract lists the coin and the ledger shows the credit.
7. **A rule for the Bitcoin engine** (`label.change_address`, TRACING.md "Labels during a trace"). The bridge returns the
   change of every payout to one address, published as its "stable identifier". A transaction with an output there is the
   service's own, so a coin spent in it was already the service's: forward the trace ends at the deposit address, backward
   at the payout. The rule needs a label whose note says `change address`; no address is written into the engine. High where a
   coin of the change address was spent too, else at most Medium, since anybody can pay an address.
8. **An optional free key.** FastNEAR, whose index of the ledger is read, answers about ten requests of one internet address
   and host without a key and then refuses for minutes. Such a refusal ends the lookup at once, the host is left alone for ten
   minutes, and the note says why. A free key (Settings, or `CT_FASTNEAR_KEY`) lifts it: up to 1,000 requests a minute, from
   500,000 credits given once. Nothing depends on the key, and the project pays nothing.
9. **Privacy.** Three new hosts, asked only when a trace pays into the service, and for coins at rest as in point 2. They are
   told the coin, the amount, the time and, for coins at rest, the coins' ids. This is the one lookup that can tell a
   host about coins that have nothing to do with the service, which is why it is held to 14 days, one address form and 20
   coins. Listed in Settings' "Who sees your lookups", PRIVACY.md and the README.

## Measured
Read on 2026-12-24 and 25 with the app's own code (`intents/measure.rs`): 52 payments into the service's deposit addresses,
taken in order from a fixed time on Bitcoin, Ethereum, Arbitrum One, Base and Tron.

| What the ledger states | Payments |
|---|---|
| Paid out on a chain this app reads: Tron 12, Ethereum 5, Arbitrum One 2, Base 1, Bitcoin 2 | 22 |
| Paid out elsewhere (Solana, BNB Chain, Litecoin, others): said by the record alone | 11 |
| Credited and kept inside the service | 1 |
| Credited, nothing paid out yet | 5 |
| The account held other money too: said as not known | 6 |
| Dust (a few cents at most): not credited 4, too many others beside it 3 | 7 |

- **The 22 on the other chain.** For 20 the app shows a payment, for two "not known which" (the service paid that address
  several times within two hours). No payment shown was a wrong one: the two on Bitcoin are named by the ledger itself, and
  each of the other 18 is the first payment from the service's wallet to that address, 4 to 28 seconds after the record, and
  short of it by the flat cost of paying (0.48 to 0.90 USDT on Tron, 0.30 on Ethereum, 0.005 on Arbitrum One).
- **The change address** (point 7). Of its 1,550 newest transactions (22 to 24 December) every one is built in the same way
  and spends only coins of the bridge's address form; 1,522 return change to it, always as the last output, and 28 only
  spend from it. No stranger paid it. 489 of the 1,522 spend no coin of the change address; ADR-0139's rule cannot see those, and here they are Medium.
- **Before and after.** 0.0022 BTC paid in on 2026-12-16 (`0e81a89e…`, output 0), with the same labels. Before: 89.94% "still
  held where it arrived", at the address of another customer, with the advice that a freeze there may help. After: all of it
  at NEAR Intents, and 96.26 USDT paid out on Tron, where the trace carries on.
- The label's words are written by hand in a pack, and a full stop after them once kept the rule from its label.
  `ct-verify/tests/built_in_change_address.rs` runs that payment with the built-in labels.

## Not decided here
- Backward traces: a payout of the service's wallet followed back to the payment in.
- Payouts by the second bridge (HOT) read from their own chains; swaps the service marks as confidential.
- A check of the note by "Verify facts".
- Other swap services with public records.

## Consequences
- `ct-core/src/intents.rs` (types, names of coins and chains, `follow_intents`), `ct-providers/src/near.rs`,
  `ct-service/src/swaps/intents.rs` (its live measurement in `intents/measure.rs`), `views.rs` (`SwapStatus`, `SwapSeen`),
  `HttpConfig::refused_rests`, UI `lib/swaps.ts` (`heldAfterSwap`, `heldMeaning`), `components/Swaps.tsx`.
- In the engine `change_to_service` in `ct-trace/src/btc.rs`, tests `ct-trace/tests/btc_change_address.rs`.
- Demo traces `app/ui/fixtures/synthetic-{btc,eth}_trace_near_intents.json`, written by
  `CT_WRITE_UI_FIXTURES=1 cargo test -p ct-service swaps`; `e2e/swaps.e2e.mjs`.
- The names of the service's wallets, its change address among them, are label data (`service-published-wallets.toml`). Without
  them the note is still found by the published wallets; the engine's rule needs the label.
