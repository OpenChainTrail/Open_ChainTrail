# 0135: Services' wallets named from the whole ledger, built in as short lists

**Status:** Accepted (2026-12-24). The owner approved the build on 2026-12-24 ("labels can go in on
their own once they are deemed suitable and good"). The label data of this record is built in; the
wider same-wallet rule it leans on (point 7) changes what a trace says and is a decision of its own,
ADR-0138, which waits for the owner.

## Context
- The owner's goal for labels (2026-12-23): commercial grade, and the theory that one known wallet
  of a company leads to the company's other wallets by how they move money.
- Until now a Bitcoin service was named by lists others made (WalletExplorer.com's wallets, exchanges'
  own reserve files, court records) and by four packs of our own that each read a few thousand
  transactions (ADR-0102, ADR-0107, ADR-0109, ADR-0112). The measure `named_ends` stood at 39 of 64
  sampled payments ending at a named service.
- A public copy of the whole Bitcoin ledger is free to read (the Registry of Open Data's bucket
  `aws-public-blockchain`, one Parquet file a day; no key, no cost). It allows what no single-address
  read does: every shared spend of the ledger at once, 236.4 million of them to 2026-12-22.
- The study of 2026-12-23 and 2026-12-24 (its files and scripts are kept with the project, outside the
  repository: about 12 GB of working data) grouped every address by shared spending, tested the
  groups against the labels the app has, named groups one by one, and measured how much of a wallet
  must be shipped.

## Decision
1. **The grouping.** Every transaction to 2026-12-22 with two or more inputs joins its input
   addresses, except those TRACING.md 3.5's `joint` flags as built by several parties (19.8 million)
   and those with five or more equal outputs. `joint` is too strict for a service's own sweeps ("an
   input gets back more than it put in" is also a company sweeping deposits into a wallet that is
   among the inputs), so two kinds are put back: before block 767,430 the flagged payments with one or
   two outputs (2,194,768), and later ones only where three or more of the addresses are already in
   one group and none in another (573,839). This is for naming whole wallets; "Are these wallets
   connected?" (ADR-0115) keeps the strict rule. Result: 158,460,349 groups.
2. **What gives a group its name.** One of, each stated in the label's note:
   - an address the service publishes itself, or an official list names, inside the group;
   - labels the built-in packs already hold inside the group, where they agree;
   - the name a third party's public page gives for the group's main address, opened one at a time
     by a person (Arkham Intelligence; nothing was read by a program), then tested on the ledger;
   - a customer's public post with a transaction id, a licensed seller's published sales, or a dated
     public event (a theft notice, a closing), read against the paying addresses;
   - the group empties 90% or more of its gathering payments into a wallet already named (the sister
     rule; Medium at most: 166 right, 0 wrong on independent labels, but three services carry it).
3. **Confidence follows our own evidence, and a third party's name is said as that party's.** Medium
   where a test on the ledger backs the name (who it pays and is paid by, a second source, a published
   address, a dated event). A name read on Arkham Intelligence's public page is Medium on the measured
   agreement of such names with our own (below), and it is never worded as ours or the service's: it
   stands in packs of its own with the basis `third_party` and `named_by`, so every answer that uses
   the name says whose it is and asks the service to confirm. Low where our own test of a name showed
   nothing either way, or one weak row carries it: these never end a trace (ADR-0063). Darknet markets
   and other crime names are Low until a published address or an official document names them. Never
   High: the wallet's other addresses follow by shared spending, which is an inference.
4. **Refused.** A group that holds two services' names (Mt. Gox's two groups, AnxPro with
   LocalBitcoins) is named by nobody. A name resting on one weak row needs a second source (a single
   Codatta row called a Gate wallet BKEX and a CoinEx wallet ZB.com). A name that rests only on a
   source whose terms forbid copying is not built. Mining pools and mixers are left out: a pool's
   wallet holds its miners' own addresses.
5. **Only services.** A label names a company's wallet. No person, no customer and no trading
   partner is named; a customer's post is cited by its page, never by who wrote it.
6. **A short list is built in, not the wallets.** The newly named groups hold about 95 million addresses
   (about 600 MB installed with the known companies' unlabelled ones). Built in is the smallest part of
   each wallet, picked greedily, that puts at least one listed address into every shared spend the
   wallet ever made: about 2.05 million addresses, each kept as its first 8 bytes (ADR-0062 point 9;
   never fewer: with 6 bytes a look-alike of a listed address is found in seconds). An address another
   built-in pack labels is left to that pack. Two packs, by whose the name is: `ledger-wallets`
   (basis `derived`: 1,188,745 addresses of 82 services) and `ledger-wallets-reported` (`third_party`,
   `named_by`: 864,368 addresses of 71 services), both written by `tools/import_ledger_wallets.py`
   from the study's export. A service more than one in 50 of whose listed addresses carry another
   service's label is left out whole by the tool. The full address of each listed key was read back
   from the same ledger copy (a set states its address form and three sample addresses).
7. **How the rest of a wallet gets its name.** By ADR-0105's reading, widened in ADR-0138: an address
   spent together with a listed address of one service, in a payment `joint` does not flag, is that
   service's. Until ADR-0138 is accepted the listed addresses name themselves and the sweeps and
   payouts the engine already reads (`label.same_wallet`).
8. **Wallets named one by one** (hot wallets that never spend with another address, Ethereum and
   Tron wallets, deposit addresses) are ordinary groups, each with what its name rests on in its note:
   `named-wallets.toml` (basis `derived`, 738 addresses of 61 services), `named-wallets-reported.toml`
   (`third_party`, `named_by`: 78 addresses of 33 services whose name, or the name of the deposit
   addresses emptied into them, is the third party's) and `service-published-wallets.toml`
   (`entity_published`: 142 addresses that 15 services print in their own documentation). The three
   are kept by hand; the script that first wrote them is with the study. The rules behind them, each
   tested before use:
   - the wallet a named collecting wallet empties into is the same company's, unless the payee only
     forwards (then it is a customer's deposit address at another service): 37 of 37;
   - an Ethereum and a Tron account with the same 20 bytes are run by one key (plain accounts only):
     46 of 46;
   - exchanges that keep one wallet per coin (Kraken, Upbit, Bithumb);
   - a sum in and the same sum less a fixed fee out minutes later (the linking study): 56 of 57;
   - a Bitcoin address that never spends with another, takes 95% or more of its gathering payments
     from one named company and pays 50 or more recipients: that company's hot wallet (13 of 13).
   Tried and not used: the list of coins a wallet deals in (82 of 89 names wrong), "fed by one company
   only" (often an account at another exchange), a withdrawal fee alone.
9. **Age.** A short list names new deposit addresses only while the wallet still spends them with
   listed ones: 93% of the spending addresses within six months, 80 to 85% after one to two years.
   The list is made again with each regrouping; it is not part of the weekly refresh (ADR-0106).

## Measured
- **The grouping against labels it did not use:** 6,911 pairs of independently labelled addresses in
  one group carry the same name, 0 another.
- **Is "spent together means one service" wrong?** Every shared spend of the ledger with two or more
  addresses named by sources that do not rest on shared spending, mining pools left out, not flagged
  by `joint`, fewer than five equal outputs: 182,326 payments of 28 services, 0 with two names (OKX
  makes 69% of them, BitMEX 14%).
- **Reach, out of time** (list made only from payments before the date, tried on every address of
  these wallets that spent on whole later days): made before 2026-07-01, the whole member list names
  68% and the short list with point 7's rule 93%; made before 2025-01-01, 58% and 85%. It measures
  reach against our own grouping, not error. About 2% of addresses are only ever spent alone.
- **A name read on a third party's page:** of 16 Bitcoin names we already had, 14 agree, one showed
  our own mistake and one shows a customer's name instead of the operator's; on Tron 242 of 242
  deposit addresses agree with the name where the money goes.
- **This build against the labels already built in:** of the listed addresses another pack already
  labels (left to that pack), 33 carry the same service's name and 0 another's. Among the wallets
  named one by one, the same check found one wrong name before it was built: an Ethereum address one
  account called an exchange's wallet is a contract its operator lists in its own documentation.
- **`named_ends`** (sampled payments, no error rate): 39 of 64 before, 45 of 66 with these packs.
  The measured error rates (`tests/error_rates`) are unchanged.

## Consequences
- The installer grows by about 16 MB: the address sets of the two `ledger-wallets` packs.
- A wrong name on one listed address reaches every address spent with it once ADR-0138 is in. The
  guards are points 3 and 4, the caution on every label, and Medium at most.
- The study's working data is not in the repository. Making the lists again means reading the ledger
  copy again (about 2.5 hours for the shared spends); a repeatable tool for that is an open item.

## Not adopted
- Shipping every member address (size; and it names fewer future addresses than the short list).
- A short list of two or three known addresses per payment (30 to 45 MB for one more point of reach).
- Naming a group by where its sweeps go (275 right, 926 wrong when widened).

## Addendum of 2026-12-25: 92 more wallets, and one name tested again
- **More names read by a person.** The owner opened the main addresses of the largest unnamed wallets on
  Arkham Intelligence's public pages. The names went into `ledger-wallets-reported` under points 2 and 3:
  now 1,430,309 addresses of 126 services, standing for wallets of 85,631,903 (before:
  864,368 of 71, wallets of 54,414,064), as 92 more groups of the ledger. The set files grow by about 5 MB. Pages the site showed without a name after its daily limit count as not read.
- **Blind agreement.** Six of these wallets already had a name from our own ledger reading, given before
  the page was opened (CoinExchange, EXMO, Foxbit, CoinEx, Livecoin, Bitkub): all six agree. With the
  16 above, 20 of 22.
- **Shakepay goes from Low to Medium.** The earlier test had too few payments to say anything. The new
  one asks which services pay a wallet, on every fourth day from July 2021 (501 days), and compares that
  profile between 82 services' wallets. The one most like this wallet's is that of Newton, Wealthsimple,
  NDAX and Bitbuy together (0.86; the next, a single service, 0.75). The test is a weak one: two of the 81
  others also have the Canadian profile as their nearest (Bitpanda, Indodax), and of the four Canadian
  exchanges, each compared with the other three, only two do (NDAX, Bitbuy; not Newton, Wealthsimple). It backs a name
  a third party gives and could never give one.
- **Crime names stay Low** (point 3), scams as well as darknet markets.
