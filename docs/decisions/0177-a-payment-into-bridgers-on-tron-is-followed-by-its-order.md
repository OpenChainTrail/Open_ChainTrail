# 0177: A payment into Bridgers on Tron is followed by the order it writes

**Status:** Accepted (2026-12-30); the owner saw the tests first and said yes to building it.

## Context
ADR-0147 follows Bridgers from Bitcoin by the note a payment carries. On Tron, traces of stolen money meet the same service, and ended there. Its
contract writes an event for every swap paid in, `Swap` or `SwapEth`: the coin wanted, the address to pay it to, what was paid in and the
least amount promised. So the ledger itself says where the money was to go.

## Decision
1. **The rule is TRACING.md §4.12** (`ct_core::bridgers::order` reads the event, `ct_heuristics::bridgers` holds the lines,
   `ct_service::swaps::bridgers::orders` reads the other chain).
2. **It is a note beside a forward Tron trace,** as in ADR-0147: no lead, amount or end changes. The order is a fact of the ledger, what it asks for its
   writer's word, and that a payment out belongs to it an inference.
3. **Exactly one payment that fits, or none is named.** The amount is compared with the order's own least amount: no price is needed.
4. **Only what was tested is looked for:** USDT, USDC and ether on Ethereum, USDT on Tron. For any other coin the order is said and nothing is searched.
5. **Three paying wallets are known.** On Ethereum one contract paid until 6 August 2026 and handed its money to the next. On Tron the contract itself pays.

No new host, no key, no cost.

## Measured
Both tests had their rule and pass line written down before their days were read.
- **The first did not pass:** 69 of 2,026 payouts found on eight days from October 2024 to August 2026. It knew only the wallet of today, which paid on the last of those days.
  The other seven days then showed the older one.
- **The second, on eight new days, one in each quarter from October 2024 to September 2026, passed.** A payment out that fits came for 2,042 of 2,051 orders on Ethereum
  (99.6%) and 1,838 of 1,875 on Tron (98.0%). In the window from 4 to 7 hours after, 1 and 0 orders had one by chance.
- More than one fitted for 125 and 30 of them, nearly always the same person's next equal swap. There the app names none, so it names one for 1,917 (93.5%) and
  1,808 (96.4%).
- **The app itself, live on 30 December,** on 60 orders drawn from those days (32 for Ethereum, 28 for Tron): it named the payment out for 59 and
  none for the one, each time what the test had found. About 3 seconds an order.

## Not decided here
- The contract has taken no swap since 22 October 2026, so the rule serves older payments. A later contract was looked for on one day and not found.
- About two in three orders ask for TRX, or for coins on chains this app does not read. How TRX is paid out was not tested.
- Backward, from a payment out to the order.
- ADR-0147's rule for bitcoin knows today's wallet on Ethereum only, so it may miss payouts there before 6 August 2026.
