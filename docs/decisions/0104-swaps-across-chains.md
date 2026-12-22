# 0104: A payment into THORChain is followed to what the network paid out on the other chain: the network's record beside the trace, the payment out read from the other chain itself

**Status:** Accepted (2026-12-22) for THORChain, forward traces, payouts on Bitcoin, Ethereum,
Base and Tron. Maya Protocol and the points under "Not decided here" are open.

## Context
A forward trace that reaches THORChain ends there: "THORChain (bridge)", by the label of the
vault or router paid (`thorchain.toml`). For a person following stolen money this is the
commonest dead end that is not an exchange: the network swaps a coin on one chain for another
coin on another chain without an account, and the money goes on at an address the sender chose.
The paid tools follow it; ChainTrail said only where it went in.

Unlike a mixer, the network states the link itself. A payment into it carries an instruction
(a memo: the coin wanted and the address to pay), every node records the payment under the id of
its transaction, and the record lists each payment out with its chain, address, coin, amount and
transaction id. On Bitcoin the paying transaction also carries `OUT:<id of the payment in>` in an
`OP_RETURN` output, so the link can be read from the paying chain's own ledger.

Two things are easy to get wrong:
- The record is the network's statement, not a fact of the ledger the trace reads. It is read
  from one node over HTTPS.
- A swap pays out of pooled funds, in another coin. The payment out is what the network paid
  *for* the payment in, never "the same coins".

## Decision
1. **A note beside the trace, never a step of it.** The trace still ends at the network, with
   the same lead, amount and name. The note (`TraceView::swaps`, `AccountTraceView::swaps`) is
   made after the trace, like the payout-chain note (ADR-0098) and "possibly an address at"
   (ADR-0100). It is not in the trace's record, not among the facts "Verify facts" checks, and a
   trace as of an earlier block or one the person stopped has none. No amounts are added across
   chains.
2. **Which payments are asked about.** Forward traces only. A flow of the trace into an address
   at which one of its leads ends, where
   - the label data names the address as THORChain's (any chain), or
   - on Bitcoin, the paying transaction's `OP_RETURN` holds a swap instruction (`=:`, `s:`,
     `swap:`). Vaults change every few days and the label pack keeps only those read when it was
     made, so most older payments are found this way.
   At most `MAX_SWAP_READS` (4) payments per trace, the largest traced part first.
3. **The record must be this payment's.** `ct_providers::thornode` asks
   `gateway.liquify.com/chain/thorchain_api/thorchain/tx/status/<id>` and keeps the answer only
   if it names the id asked for, one coin, whole-number amounts and bounded printable fields. The
   service keeps it only if the coin is the trace's and the amount is the whole payment's (the
   network counts every coin in hundred-millionths), and on Bitcoin only if the address paid is
   the one the record says. A memo anyone can write says nothing without the record: a payment
   found by its memo alone, of which the network has no record, gets no note. A labelled address
   without a record is said as "no record of this payment".
4. **Each payment out is read from the chain it is on**, by this app's reader of that chain:
   the transaction the record names must pay the recorded address the recorded amount of the
   recorded coin (to the unit after converting decimals; a token by its contract). Then it is
   said as "Ethereum shows that payment" with its time, and where the paying Bitcoin transaction's
   memo names the payment in, that is said too. Otherwise the note says what the record states and
   that the chain was not read (no key, a chain this app does not read, an error) or does not show
   it as recorded. A fee paid to an app on the network's own ledger is left out where a payment
   on another chain exists; a payment given back (a refund) is said as given back.
5. **"Continue on <chain>"** is offered only for a payment out the other chain shows. It starts a
   new forward trace at that transaction and recipient. Where the trace followed only a part of
   the payment in, the new trace's share is the same part of the payment out, rounded down
   (`SwapSeen::Paid::traced`), as bridge arrivals do (ADR-0026).
6. **Words.** Always "its record says" for the network's statement and "<chain> shows" for what
   was read there. The fold says that the payout is from pooled funds, that the address is the
   one the sender asked for and the ledgers do not say who holds it, and that the record is not
   checked by "Verify facts". Reports print the same sentences (full: all; short: the one
   sentence).
7. **Privacy.** A new host, asked only when a trace pays into the network, and told only the id
   of that payment. A Bitcoin trace can then ask the Ethereum, Base or Tron host for one
   transaction, and the other way round. Listed in Settings' "Who sees your lookups", PRIVACY.md
   and the README.

## Why not a step of the trace
An engine step would put an amount on another chain into the trace's accounting on the strength
of one node's answer, and the fact checker has no second source for the record. A note keeps
"leads + fees + below-threshold = traced amount" on one chain and lets the person carry on in a
trace whose every fact is checked on its own chain. The joined board ("Follow from here",
ADR-0074) can show both.

## What it was tested on
Real payments of 2026-12-22, saved as the node, mempool.space and this app's readers gave them
(`crates/ct-providers/tests/fixtures/thornode`, `crates/ct-service/tests/fixtures/swaps`):
- bitcoin into a labelled vault, paid out as ether: found by the label, the Ethereum transaction
  pays the recorded address the recorded amount;
- USDC into the Ethereum router, paid out as bitcoin: the Bitcoin transaction pays the amount and
  its memo names the Ethereum payment;
- bitcoin paid out as USDT on Tron: the token transfer equals the record;
- a payment partly swapped to Zcash and partly given back: the refund is said as one, Zcash as a
  chain this app does not read;
- a vault no label names: found by the payment's own memo; without the node's record nothing is
  said;
- a record of another amount, coin or address is not this payment's; a paying transaction of
  another amount, to another address, failed, or in another token is said as "differs".

This is no measured error rate: the rule infers nothing. The link is the network's statement, and
the part this app adds (the payment out exists as recorded) is read from the ledger.

## Not decided here
- Maya Protocol (same record format, its own node), and swaps whose payout is on a chain this app
  does not read.
- A swap instruction in a Tron or Ethereum payment to a vault no label names (the memo is in the
  transaction's data or the router's event).
- Reading `OUT:` from an Ethereum payout (the router's event) as Bitcoin's is read.
- A check of the record by "Verify facts" (a second node of the network).
- Relay, whose depositories and routers are labelled on all six chains: its record of a deposit
  (`api.relay.link/requests/v3?depositTxHash=`) would fit this pattern, but the request is refused
  without an API key (checked 2026-12-22: "headers must have required property 'x-api-key'"). A key
  means an account with the service for every person who uses the app; the owner's decision.
- Carrying on by itself: starting the other chain's trace on the same board without a press.
- Old vaults as labels: the records name the vault of every past payment, which could date the
  label pack's earlier vaults.

## Consequences
- `ct-core/src/swap.rs` (types, memos, asset names), `ct-providers/src/thornode.rs`,
  `ct-service/src/swaps.rs`, `views.rs` (`SwapView`, `SwapStatus`, `SwapOutView`, `SwapSeen`),
  UI `lib/swaps.ts`, `components/Swaps.tsx`, `swapBlocks` in `lib/report.ts`.
- The demo trace `app/ui/fixtures/synthetic-btc_trace_swap.json` is written by the service's own
  test (`CT_WRITE_UI_FIXTURES=1 cargo test -p ct-service swaps`), which fails when the file and
  the code differ.
