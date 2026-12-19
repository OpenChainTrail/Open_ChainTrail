# Label candidates

Packs in this folder are **not built into the app**: only `data/labels/*.toml` is. A set prepared for
review (ADR-0044) is put here as a valid label pack, so it can be tried by copying it into the app's user
label folder, and it moves to `data/labels` only after a person has read it against its sources. A test
keeps every pack here valid and free of conflicts with built-in labels of high confidence.

Nothing waits here now. `court-order-deposits-unconfirmed.toml` (39 addresses that orders of US district courts
in private civil cases list as deposit addresses at MEXC, Cash App, WazirX, Binance, OKX, HTX, KuCoin and
others, on the plaintiff's tracing; the ledger does not confirm them against wallets the exchange publishes,
so they are Low: ADR-0044, addendum of 2026-12-14) was built in on 2026-12-18 by the owner's decision
(ADR-0063), still Low and with its caution.

`cospend-exchange-wallets.toml` (6,606 Bitcoin addresses, Kraken 6,504 and Gemini 102, inferred by co-spending
with two unrelated court filings' addresses, ADR-0052) was built in on 2026-12-16 by the owner's approval, as
this project's match with a caution.

`court-redacted-addresses.toml` (the Colonial Pipeline ransom trail and the address
that received the coins seized in the Bitfinex case, matched from the ledger to documents that redact them)
was built in on 2026-12-13 by the owner's decision, with a caution that says how each address was matched.

The six sets that were here before (court records, FBI notices, DeFiHackLabs
attackers, one researcher's theft notes) were read and approved by the owner on 2026-12-13 and are
built in, each with a caution shown beside its labels. What they are and how to check each is in
`data/labels/SOURCES.md`, "Court records, FBI notices and research notes".
