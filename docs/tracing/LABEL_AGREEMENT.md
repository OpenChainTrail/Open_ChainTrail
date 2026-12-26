# How far the labels can be checked

A label says who a source believes controls an address. Only the owner knows, so no test gives one error rate for all labels. What can be
measured is how often two sources that name **the same address** agree. This page keeps those counts together; each comes from the decision
record named, on the date there.

**Read them as an upper limit.** An address that two sources name is usually a big, old, well-known wallet, and lists copy one another. The
addresses that only one source names are the ones nobody could check, and they are most of the labels.

## Other parties' names against another source

| Labels checked | Checked against | Same name | Date | Record |
|---|---|---:|---|---|
| Tronscan's public tags | the exchange's own list | 39 of 39 | 2026-12-22 | [ADR-0101](../decisions/0101-names-from-confirmed-addresses-and-wallet-groups.md) |
| Etherscan's wallet tags, the copy of 2026 | the exchange's own list | 79 of 79 | 2026-12-22 | ADR-0101 |
| Etherscan's exchange tags, the copy of 2022 | the exchange's own list | 64 of 64 | 2026-12-22 | ADR-0101 |
| Etherscan's label cloud of 2021 (Low, ends no trace) | the exchange's own list | 39 of 41 | 2026-12-22 | ADR-0101 |
| Etherscan's "Binance Dep" tags | where the address pays, on the ledger | 37 of 37 that had paid | 2026-12-22 | ADR-0101 |
| DefiLlama's exchange wallets | any other pack of Medium or High | 929 of 933 | 2026-12-22 | [ADR-0110](../decisions/0110-defillama-exchange-wallet-lists.md) |

## The project's own matches against labels they did not use

| Rule | Same name | Date | Record |
|---|---:|---|---|
| Spent together with an address the exchange publishes | 31,604 of 31,608 | 2026-12-22 | ADR-0102 |
| A wallet that an exchange's addresses are emptied into | 40 of 41 | 2026-12-22 | ADR-0109 |
| Emptied together with labelled addresses of one exchange | 84,034 of 84,045; none of the 11 another exchange | 2026-12-23 | ADR-0112 |
| Groups of the whole Bitcoin ledger, pairs of labelled addresses | 6,911 of 6,911 | 2026-12-24 | ADR-0135 |
| Deposit addresses on Tron, by who pays their fees | 299,472 of 299,510 | 2026-12-24 | ADR-0137 |

## What this does not show
- **The names nothing else gives.** DefiLlama's other 2,559 addresses, for one, are by construction those no other pack names.
- **Services that publish nothing.** The checks above lean on the exchanges that publish their wallets: large ones.
- **Age.** A label can have been right once. `listed_from` and `listed_to` say when a source listed an address, where it says so.
- **Who the customer is.** A label at a deposit address names the exchange, never the person.

What would settle it is a dated set of payments whose receiver is known from the sender's side, such as a person's own withdrawals from
several exchanges. "Label an exchange from your own withdrawal" (ADR-0050) records exactly that, on the person's own computer.

## Count it again
`cargo run --release -p ct-labels --example label_agreement [-- --list]` compares, with no request, the names other packs give to addresses the
services publish themselves, as the packs are built today. The import tools leave an address to the service's own pack, so only the packs
kept whole can be compared: 109 of 112 on 2026-12-26. Two of the three others are wrong (Etherscan's cloud of 2021 calls two Binance
wallets "Matic", whose tokens they held), and the third is no contradiction: a court calls an address a defendant's property, and HTX lists it.
