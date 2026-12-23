# 0117: USDC moved by Circle's CCTP is followed to the chain where it was minted, from the two chains' own records

**Status:** Accepted (2026-12-23) for forward traces of native USDC between Ethereum, Arbitrum One, OP Mainnet and
Base. Asked for by the owner on 2026-12-23. The points under "Not decided here" are open.

## Context
Circle's CCTP is the commonest way USDC changes chains. A TokenMessenger contract burns it on one chain, Circle signs
the burn's message off the chain, and a MessageTransmitter on the other chain mints it for the recipient the message
names. Most of it is not paid to Circle's contracts by the person: they pay an app's contract (a swap or bridge app),
which burns it in the same transaction. Until now such a trace ended at that contract.

Circle has a lookup service for messages (iris-api.circle.com). It answers without a key, but its terms allow business
purposes only, and its answer would be one more statement to trust. Both ends are in the chains' own records, so it is
not used: no new host, no key, and every fact can be checked.

## Decision
1. **What is read.** The `DepositForBurn` record of Circle's listed contracts, versions 1 and 2, in every transaction
   read on the four chains. It names the depositor, recipient, amount, token and the chain by Circle's own number
   (its "domain"; the names are Circle's documentation's, an attribution). Only Circle's USDC is followed.
2. **The other end.** The mints of USDC to the recipient on the chain named, from the burn's time on, are read with
   their receipts. A mint is this burn's only when the message it carries says the same as the burn's record: chain,
   token, depositor, recipient, amount, largest fee and the bytes carried for a contract there.
   - Version 1 numbers its messages on the burn's chain and the mint names the number: that settles it.
   - Version 2 numbers them off the chain. Then the depositor's burns of that amount on the burn's own chain, from a
     day before it to the mint, are read too. If another one says the same, or not all could be read, the arrival is
     "not known", with the reason. Nothing is matched by amount and time alone.
3. **Through another contract** (`ct_trace::account::read_passed_on`, after the trace and beside it). At a lead that
   ends at a contract, a swap contract or a bridge, the burn is taken as the payment's only when the paying
   transaction shows it: exactly one CCTP burn, of the traced token and no larger than the payment; the payer made one
   transfer of the token, this one, and received none; no other address gave up more of the token than it received.
   All of the token that moved then came from this payment. Where less was burned than was paid, the traced part is
   scaled down to it, and the app says the rest is not followed.
4. **The trace is not changed.** Leads, amounts, stops and accounting stay as they were, so the stored short traces and
   the blind reference implementations stand. The burn is one of the lead's bridge exits and is made again when a saved
   trace is remade from its facts.
5. **Carrying on.** A delivered burn is a delivered bridge deposit: a trace that has just finished starts the one on
   the other chain by itself (ADR-0104 addendum), with the traced part of what arrived, less its part of the fee kept.
   The answer says which share went that way.
6. **The independent check** (`ct-verify/src/account/eth/cctp.rs`, its own decoder, on Infura): the burn from the
   receipt; the mint's record, message, fee, recipient and amount; that a burn the trace read says what the message
   says; and for version 2, by `eth_getLogs` on the burn's chain, that only one such burn exists.
7. **Labels.** `circle-cctp.toml` names the contracts from Circle's documentation; the minter and transmitter of each
   were read from its messenger on the chain. L2BEAT's two entries for them were removed.

## Checked on
Four real transfers on 2026-12-23, one from each chain, through LI.FI, an unnamed contract, Socket and CCTP itself: each
read to its arrival and passed by "Verify facts" with nothing left unchecked. A fifth goes to Arc, a chain the app does
not read: "arrival not known", with that reason. Saved answers keep the burn, the mint, a version 1 pair, and two burns
on Base that say the same in full.

## Consequences
- A sender who burns the same amount for the same recipient with the same largest fee twice within a day gets
  "arrival not known" for version 2 burns. This is the honest answer.
- Each arrival costs about 20 more requests (20 in the saved example) on the user's own key, and a few seconds.
- Cached transactions that move USDC are read again once (store migration 18).

## Not decided here
- Backward traces through a mint.
- Chains the app does not read (Solana, Avalanche, Polygon, Arc and others): said, with the chain's name.
- A payment in another asset that was swapped to USDC before the burn, and a transaction with a second source of USDC.
- Where a contract receives the USDC on the other chain: the new trace ends there as any trace does.
- The arrival of a deposit that Hop's own CCTP bridge recorded.
