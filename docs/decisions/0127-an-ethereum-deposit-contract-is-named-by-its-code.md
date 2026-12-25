# 0127: An Ethereum deposit contract is named by its code

**Status:** Accepted (2026-12-24).

## Context
Many services give each customer a small contract on Ethereum as their deposit address, and make all of them with one code. A trace that reached one ended at
"Sent to a contract (not identified)": the contracts are too many to list, and the labels knew 12 of them. The second round of the project's linking study counted every contract
on Ethereum by its code on the [open copy of the ledger](https://registry.opendata.aws/aws-public-blockchain/) and asked whom contracts with the same code pay. Its rules and
pass marks were written down before the data it was judged on was opened.

## Decision
1. **A list of codes, not of addresses.** A label pack may hold `[[code]]` rows: a code's hash, the wallet that most contracts with it pay, how many contracts have it and how
   many of those were seen paying. `deposit-contracts.toml` has 154. They need no address set: 5.7 million contracts are known by 38 rows.
2. **The list names nobody.** A contract is named by the label of the wallet its kind pays. A new label for that wallet names all of its contracts, and a label withdrawn
   takes the name away. 116 codes pay a wallet no label names yet; a trace that ends there says "Likely service: deposit address", as it does for any other sweep.
3. **Which codes.** At least 5 contracts seen paying (USDT, USDC, DAI or WETH, on one day of each month of 2023 to 2025), 95% or more of those one company, and 99% of those that paid any
   labelled address. For a wallet no label names: 20 seen paying, 95% or more one wallet. Protocols' own contracts are left out by name. A code that several companies use
   (BitGo's forwarders) can name none of them, and the tool refuses it.
4. **How sure.** The lower of two levels: Medium where 20 or more contracts were seen paying, Low below, and the level of that wallet's own label. Never High: nobody but the service can
   confirm it, and **anyone can make a contract with the same code**. The page, the rule and TRACING.md say so. Today that is Medium for 17 of the 23 companies and Low for six.
5. **In a trace** (rule 14a, `account.deposit_code`): at Medium the trace ends there, "Likely Bitso (exchange): deposit address". At Low the end stays an unidentified contract and the
   name is said as a possibility in what it rests on. The label must be one of a service that collects deposits, or a bridge that gives each customer an address to pay into.
6. **On the address page**, in the results and in the reports the same, marked as inferred, with what was counted and what it does not show.
7. **Ethereum only.** The same code on Arbitrum One, OP Mainnet and Base was not counted.

The code's hash comes with the address's facts, which a trace reads anyway. Only for a wallet no label names is one more thing read, that wallet's summary.

## Checked
On data not opened before the rules were fixed (the tenth of each month from January to November 2026), contracts made in 2026: 3,743 were seen paying, 3,342 of them the company their code names, **0 another
labelled company**, 401 only wallets without a label (399 of these are CoinEx's, into two wallets). Eleven companies. All contracts not seen before: 7,683, 7,086 the company, 0 another, 18 companies.

Before and after, on one real payment into a contract of each of 33 codes, live:

| | Before | After |
|---|---|---|
| Ends at the named company, "Likely", Medium | 0 | 27 |
| A contract nobody names, with the company as a possibility | 0 | 6 |
| "Sent to a contract (not identified)" and no more | 33 | 0 |

The 27: Bittrex, Bitso, Kraken (2), Gemini, Bitpanda (2), CoinEx (3), SideShift, Nobitex, Coinhako, VALR (3), Zero Hash (3), Coinbase (4), WhiteBIT, HitBTC, CoinMetro, Chainflip. The 6 are codes
with fewer than 20 contracts seen paying (Mercatox, Kraken, TradeOgre, Bitcoin Suisse, Bitget) or a Low label on the wallet they pay (Tip.cc). For five more codes no payment was found to try.
The stored short traces hold no such contract, so their reports do not change.

## Addendum of 2026-12-25: a code that came after the count
SideShift gives its customers a new contract now, whose code the count of 2023 to 2025 could not hold: traces ended there at "Sent to a contract (not identified)" again. It was
found while ADR-0134 was tried on real swaps. Of the 1,220 addresses that sent USDT or USDC to SideShift's wallet in the 14 days to 2026-12-22, 1,195 held this one code (4 the old one,
11 none), and the code names that wallet itself as the only one it pays. Such rows are kept in `tools/fixtures/deposit_contracts/seen-since.json` and given to the tool beside the count's
files; their `contracts` are those seen. The pack has 155 codes now. All 24 real deposits into such contracts that were tried end at SideShift, "Likely", Medium.

## Not decided here
- The rollups, and codes with a part that differs from contract to contract: only codes that are the same byte for byte are one kind.
- Naming a contract before it exists: some services' deposit addresses can be computed in advance (BitGo publishes how).
