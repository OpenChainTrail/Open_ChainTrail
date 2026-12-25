# 0137: Wallets named by how they work

**Status:** Accepted (2026-12-24, by the owner's decision of that day: labels that pass the checks go in on their own).

## Context
The project's linking study measured four signs that tie a wallet to a service on Tron and Ethereum
without any shared key: who pays its fees, which program's settings its payments carry, whose treasury
fills it, and what the service's own pages and the ledger say together. Each sign was written down with
its pass mark before the days it was judged on were read. This record builds in the wallets those signs
name. The rules themselves are not in the app: it holds the names, not the method (an engine rule for
the first sign is ready and waits for the owner).

## Decision
1. **Tron deposit addresses by who pays their fees.** A deposit address on Tron holds no TRX: the
   service that gave it out lends it the energy for its payments or sends it the TRX for the fee. An
   address is listed where every wallet that did so serves one service only and it paid no other
   service's wallet. 1,084,874 addresses of 38 services, seen on 10 to 12 and 20 to 22 December 2026,
   as address sets of 8-byte keys (ADR-0062), written by `tools/import_tron_deposits.py`.
2. **Company wallets**, kept by hand in `matched-company-wallets.toml` (1,785 addresses of 75 services),
   each group with its sign in its note:
   - the lenders, fee payers and collecting wallets the first rule finds;
   - wallets whose payments carry fee settings that, among wallets with a name, only one service uses,
     and deposit addresses with that mark that pay mainly that service;
   - paying wallets that get half or more of their money from a labelled wallet of the service that
     itself pays 60 addresses or fewer: Medium when seen in two or more periods, Low in one. HTX
     uses such a wallet for a few hours; those carry the day they were seen;
   - contracts and wallets of bridges, swap routers and trading firms with two signs each.
3. **Contracts a service lists on its own page**, where the ledger agrees, go into
   `service-published-wallets.toml` (45 more).
4. **Whose name it is.** Where the wallets a match follows from are named by a third party's page only, the
   address stands in `tron-deposit-addresses-reported` or `matched-company-wallets-reported`, basis
   `third_party` with `named_by`, as in ADR-0135 point 3.
   The same update adds 14 names the owner read on Arkham Intelligence's pages on 2026-12-24 to
   `named-wallets-reported`, for Ethereum and Tron wallets the study had found and could not name.
5. **Medium at most, and never the whole truth.** A deposit address is whichever customer's was given
   it. For payment processors and wallet software (AlphaPo, Cobo, Cryptomus, Heleket) the name is the
   processor's, and the note says a business behind it may be the one that gave the address out.
6. **What is left out.** An address another pack labels stays with that pack. A wallet two signs name
   differently, or a pack names otherwise, is held back. So are settings learned from one or two
   wallets only, wallets of a program shared by sister brands, wallets of a custody firm's unknown
   customer, and any wallet that could be a private person's.

## Measured
- Fee payers, on three days not used to make the rule: 299,472 right, 38 wrong. Of the addresses named
  here that another pack already labels, 76,020 carry the same service's name and 3 another's (both
  are a sanctioned person's deposit address at the service named, so the two labels agree).
- Fee settings, on days not used: 45 of 45 wallets on Tron. On Ethereum the study's hidden-name test
  passed its mark; its deposit addresses also pay the service they are named for.
- Treasury: 104 right and 1 wrong on Ethereum, 9 and 0 on Tron.
- **`named_ends`** (sampled payments, no error rate): 45 of 66 before, 46 of 66 with these packs. The measured
  error rates are unchanged.

## Consequences
- The installer grows by about 6 MB.
- The list is a photograph of six days: an address used at other times is not in it, and the study has
  to be run again to add more. `tools/refresh_labels.py` leaves it out for that reason.
