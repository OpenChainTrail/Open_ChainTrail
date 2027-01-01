# How ChainTrail traces, in two pages

This is a plain summary of [TRACING.md](TRACING.md), which holds the exact rules, thresholds and
measured error rates. Where the two differ, TRACING.md is right and this page is out of date.

## What a trace is

You give a starting point (an address, a transaction, or one payment in it) and a direction.
**Forward** asks where the money went. **Backward** asks where it came from. The engine follows the
money one transaction at a time until each part of it reaches an **ending**, and it accounts for every
unit: what reached the endings, plus fees, plus branches too small to follow, equals the amount you
started with.

A trace gives you:
- **Leads:** the endings, each with how much reached it, its share, when, the path, and a confidence.
- **Funds at rest:** money still sitting in an unidentified wallet, which may be worth watching or
  freezing.
- **Dead ends with reasons:** "step limit reached", "below the minimum amount", "entered a mixer".
- **The graph** of every step, and a record of which data it was made with.

## Where a trace stops

A trace stops at a **service**: an exchange, a payment processor, a mixer, a bridge, a sanctioned
address, a gambling site. It recognises one in two ways.

1. **A label** says so. A label is an attribution, never a fact: the app shows how sure it is and what is not confirmed, and the
   project keeps where each one comes from (ADR-0170).
2. **Behaviour** suggests it. A transaction that sweeps coins from dozens of addresses at once, a batch
   payout to dozens of people, or an address that forwards every deposit to the same busy wallet looks
   like a service. The ending then reads "Likely service" with medium or low confidence and the
   evidence, never a name it cannot support. An address with thousands of transactions and no other
   sign is only "Busy wallet, owner unknown": a business or a person can have one.

A trace does **not** stop at a wallet labelled as a criminal's or as property named in a court case:
it follows the money through them, because the point is to find where the funds went next.

## Bitcoin

Bitcoin moves in coins, and a transaction spends whole coins and makes new ones. The main judgements:

- **Change.** A payment usually returns change to the sender. The engine picks the change output only
  when signals agree (for example the same address type, or an amount that is not round), and checks a payment with two
  outputs against how each was spent later and whether its address was new. Following
  change keeps the trace with the same owner. A peel chain, many payments each returning change, is
  followed as one flow.
- **Common ownership.** Coins spent together in one transaction usually belong to one owner, except in
  a CoinJoin, where many people mix on purpose.
- **CoinJoins** are recognised by their shape (many equal outputs, known coordinators' patterns) and end
  the branch at a mixer: what comes out cannot be linked to what went in.
- **Exceptions to "a sweep is a service":** an owner gathering coins that sat unspent for months, or
  gathering coins straight after mixing, or regathering coins they had spread out, is followed, not
  called a service.

## Ethereum, the rollups and Tron

These chains move amounts between accounts, not coins. An address's history is replayed in time order,
and each payment out is split into a traced part and an untraced part under an **allocation rule**:
pro rata by default, or first-in-first-out, last-in-first-out, lowest balance, or "poison" (everything
counts as traced). Once traced money mixes with other money, amounts are **allocations**, not facts,
and the app says so. Swaps continue in the asset received. Bridge deposits are read from the bridge's
own records, and a deposit into Arbitrum, OP Mainnet or Base is followed to its arrival there.

## How sure it is

| Level | Meaning |
|---|---|
| Certain | Read from the blockchain |
| High | A protocol's own record, or several strong signals agree |
| Medium | One strong signal, or several weak ones agree |
| Low | A weak signal: shown, never followed automatically |

A path is only as sure as its weakest step. Amounts after mixing are allocations. The app draws facts
with solid lines and inferences dashed, and every verdict has "Why am I seeing this?", which names the
rule and its thresholds.

## How we know it works

- Every fact a trace used can be re-read from a second, independent source with **Check secondary source**.
- Before a release, every fact in the recorded public cases and in a set of sampled short traces is
  re-read live; one wrong fact blocks the release.
- A second implementation must agree with the engine. Its first version was written from TRACING.md alone. The rules
  added since were written for both by the same session, so there their agreement shows no slip, but would not show
  a shared misreading: deposit forwarding, several collecting wallets and the fee payer's label, coins spent
  together, a swap network's vault, wallets that pay in batches and change that comes home (listed as "Not blind" in each `DISAGREEMENTS.md`).
- How the inferences fare is **measured** on cases where a court or the owner says who controls the
  addresses, and published in [ERROR_RATES.md](tracing/ERROR_RATES.md) and on the app's Accuracy page, including the misses.

## What it cannot do

Monero and shielded Zcash cannot be traced. Inside an exchange or an instant swapper, the link between
a deposit and a withdrawal is not on the chain. Clusters are built from what the trace touched, so they
can be smaller than the real wallet. Address activity counts and labels are as of today, not as of the
traced transfer. The full list is TRACING.md §8.
