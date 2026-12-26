# 0148: A swap network's vault is told by the notes in its own payments

**Status:** Accepted (2026-12-26); the owner said yes, with the tested line of 10 payments.

## Context
THORChain and Maya Protocol keep their bitcoin at vaults they change every 3 to 30 days. The app knew them from a list read once a
week, so an installed copy was always behind, and vaults that open and close between two readings were never listed. In the
study's 3,006 fresh Bitcoin payments 44 (1.46%) ended at a vault nobody named.

Each payment these networks make says in its note which payment in it answers. The study fixed a rule before it read December 2026 and
judged it once: of 18 vaults on the networks' own lists 14 were found, each with the right network, none wrong; four had closed.

## Decision
1. **The rule is TRACING.md §3.8** (`ct_heuristics::btc::swap_vault`, `service.swap_vault`): ten payments out with such a note on one page of
   history, each spending from this address alone. The line of ten is the one tested; it is not lowered to name younger vaults.
2. **An inference, Medium, never a label.** Anyone could write such notes on purpose. A label on the address always comes first.
3. **The network is named only where its payments say it:** by coins passed to or from a listed vault, or by the orders received. Where that is
   silent or in conflict, "Likely a swap network's vault, built like THORChain".
4. **No request more.** It reads the page the deposit rule reads. At a busy address the engine reads no page, so its end stays "busy wallet" in the
   record, and the service says the vault beside the trace from the page read for §4.7. The app then shows the vault as the end's name, in every
   view and report, with the words that "Verify facts" does not check it. An alternative was a request in the engine at every busy
   end; it would have changed every stored recording for one end in seventy.
5. **At a vault nothing is said of an exchange its payments went to** (ADR-0100): it pays strangers.

## Tried live
On 26 December 2026 the app traced nine payments made to vaults of November and December that the built-in labels do not name. Six ended at the
vault with the right network. The other three, all Maya's, had 6 to 8 noted payments among their newest 25 transactions, so the rule kept silent and the trace went on
as before it. Nothing was given a wrong network; one vault met further on was told without its network.

## Consequences
- About one vault in five stays unnamed on a page of 25 transactions, and so does one opened a short time ago.
- The reference implementation has the rule too, with six mutations, all caught. It was written by the session that wrote the rule, so it is not blind.
- What was paid out for a payment into a vault is still ADR-0104's note, which asks the network by the payment's own id.

## Not decided here
- A vault's key also runs its addresses on Ethereum, Base, Tron or Arbitrum. The study found this right for 17 of 17; using it is a decision of its own.
