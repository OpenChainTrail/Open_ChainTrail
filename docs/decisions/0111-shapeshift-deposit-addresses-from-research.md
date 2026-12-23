# ADR-0111: ShapeShift's Bitcoin deposit addresses of 2019 and 2020, from a research data set

- Status: accepted (2026-12-23); the owner decided the same day to keep the pack with its confidence said honestly
- Follows: ADR-0044 (label bases), ADR-0063 (weak sources and the owner's rule for them), ADR-0110

## Context

Review 13's first finding: old swap services are nowhere in the Bitcoin label data. "ShapeShift" was named
only on Ethereum. ShapeShift never published its Bitcoin addresses, and no free list of them was known.

A paper at The Web Conference 2021, "Towards Understanding and Demystifying Bitcoin Mixing Services" (Wu, Hu,
Zhou, Wang, Luo, Wang, Zhang, Ren), published its data at `blocksecteam/bitcoinmixing`. One file holds the
swaps ShapeShift's own public interface listed between 2019-11-07 and 2020-03-18, each Bitcoin one matched by
the authors to its payment on the ledger: a transaction, the address paid (`serviceAddr`) and the amount.
That address is the one ShapeShift gave the customer to pay into. 6,311 rows, 6,306 addresses.

## Decision

1. The addresses are built in as `shapeshift-deposits-2019`, written by
   `tools/import_shapeshift_deposits.py` from a clone, read as data. One group, entity "ShapeShift",
   category swap service (exchange until 2026-12-23: corrected to what the service was and what the other
   packs call it).
2. Basis `third_party`: the match is the authors', not ShapeShift's statement. Confidence Medium, under
   the rule agreed with the owner on 2026-12-22 (Medium only after the ledger or a second source confirms),
   because the ledger confirms what it can (point 3). The caution says who named it, that the address
   served one customer for one swap, that what was paid in left as another coin, and that ShapeShift
   stopped holding customers' funds in 2021.
3. The ledger check is part of the tool (`--check DIR [--fetch N]`): addresses drawn by a fixed seed, one
   request each to mempool.space with a pause. It counts whether the transaction named pays the address
   exactly the amount recorded, whether the address was paid once and spent once, and how many of the other
   addresses spent with it are in the data set. The counts are kept in
   `tools/fixtures/shapeshift_deposits/ledger-sample.json` and printed in the pack's description.
4. An address another pack or address set labels is left out and the names compared (none today).
5. Not in the weekly refresh: the file is fixed since 2021.
6. The repository states no licence. Only addresses are taken, each a fact of the ledger, credited to the
   paper in the pack, the app and the notices file. Noted in `docs/LEGAL_REVIEW.md` for the owner.

## Measured (2026-12-23)

- Ledger sample of 120 addresses: 120 paid exactly the recorded amount by the transaction named; 119 paid
  once and spent once; 94 spent together with other addresses, and of those 512 other addresses 255 are in
  the data set too. The data set holds only the swaps the authors could match, so half of a wallet's other
  inputs being in it says the addresses are one wallet's. They are spent within hours to two days, as
  inputs of payments to many different addresses: a service paying customers from what others paid in.
- What the ledger cannot say is whose wallet it is. That rests on the authors' record of ShapeShift's
  interface: an amount to eight decimals at the recorded time, for every sampled row.
- No address of the data set carried a label before.
- Named ends on the sampled short traces: unchanged (the samples are not of that period's swaps).

## Consequences

- A trace of 2019 or 2020 that pays into one of these addresses ends at "ShapeShift", with the caution.
  It does not name ShapeShift's wallets of 2017 (the WannaCry case of the review): those were other
  addresses, and no source for them is known.
- The 255 and more addresses spent with these ones are not taken here. They could be named by the rule of
  ADR-0102, whose anchors today are only addresses an exchange publishes itself; widening that is its own
  decision.
- Removing the source is deleting the pack, the tool, its test and fixture.
