# 0051: Issuer freezes shown as facts read from the token contract

**Status:** Accepted (2026-12-14, the owner's choice "Build it as a fact, not a label").

## Context
Tether and Circle can freeze an address in their token contracts: USDT's contracts keep a list
read by `isBlackListed(address)` (Ethereum and Tron), USDC's by `isBlacklisted(address)`
(Ethereum and Circle's native USDC on Arbitrum, OP Mainnet and Base). An investigator at the end
of a trace needs to know whether the funds there can still be frozen, or already are.

ADR-0008 keeps freezes out of the labels: a freeze says nothing about who holds the address.
Frozen addresses include victims', exchanges' and bridges' as well as thieves'. A freeze list
imported as labels would show all of them as one kind of actor, and would be out of date within
days (issuers freeze and release addresses every week). The register held the source "until a
decision" (docs/LABEL_SOURCES.md).

## Decision
1. **A fact about the contract, never a label.** For each official token of ADR-0003 on the
   address's chain (`ct_core::Asset::freeze_lists`), the address page and the "For a freeze
   request" block read the issuer's own list from the token contract: "On Tether's USDT freeze
   list at block N". It has no category, never stops a trace, is not stored in traces or reports,
   and the words never say why or by whom the address is held.
2. **Read live, when shown.** The answer is read when the page is opened (one contract call per
   token), never cached, and printed with the block (Ethereum, rollups) or the time (Tron) it was
   read at. The freeze-request summary that can be copied says the same.
3. **When it was listed (Ethereum and the rollups).** For a listed address the block where the
   list changed from "not listed" to "listed" is found by bisecting historic calls (about 25, as
   ADR-0027 does for finalizations), and that block's own event naming the address
   (`AddedBlackList(address)`, `Blacklisted(address)`; one block of `eth_getLogs`) gives the
   transaction and its time. An address can be listed, released and listed again, so the change
   found is a listing, not necessarily the latest: the words are "put on the list in transaction
   T on D", never "since". No event in that block: the block alone is given. Tron nodes answer
   no historic calls, so Tron gives the current state only. On OP Mainnet the first probes fall
   before Bedrock (block 105,235,063); Alchemy answers them from the legacy chain with a word, not
   an error (checked 2026-12-18 on a listed USDC address, kept as a fixture: `freezes-op`), so the
   bisection starts at block 0 there too.
4. **Checked by a second source with its own code.** `ct_verify::account::freeze` reads the same
   list again with its own requests and parsing: on Infura's node for the chain at the same block
   (the user's Infura key, ADR-0023/0026) and, for the listing transaction, the event in its
   receipt and the list one block before and at it; on Tron PublicNode's full node. Agreement
   shows "checked by a second source"; a disagreement shows both answers and no verdict; without a
   second source the page says it was not checked.
5. **Cost.** One contract call per official token on the chain at each page opening (one on
   Tron and the rollups, two on Ethereum), the bisection only for a listed address.

## Consequences
- The Tether and Circle freeze row of the source register is closed as "built as a fact".
- Traces, stored reports and the short-trace set do not change: nothing here enters a trace.
- Freezes of other tokens (with other list functions) need their function added to the list in
  `ct_core` and, independently, in the verifier.
