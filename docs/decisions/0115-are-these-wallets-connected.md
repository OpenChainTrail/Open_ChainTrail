# 0115: "Are these wallets connected?": a handful of addresses compared

**Status:** Accepted (2026-12-23).

## Context
- A person who holds several addresses asks one question the app had no page for: are they connected? A trace
  answers where one payment went, not whether two wallets have one owner. The owner of this project asked for groups
  and links that ChainTrail works out itself, instead of names copied from others.
- Shared spending is the known sign. On Bitcoin since 2023 it is not safe alone: a sale of a collectible (an
  inscription) puts the seller's and the buyer's coins in one transaction, and the CoinJoin rules do not see it. In the
  days read, transactions of that shape were 17% of all shared spends in 2024, 13% in 2025 and 8% in 2026.

## What was measured
52 whole days of the chain (every 97th day from 2013-03-05, and 2026-11-02), read from a free public copy of the ledger,
on pairs of addresses that labels name. Labels this project derived itself were left out, since the same rules made them.
The table is in [TRACING.md §3.5](../TRACING.md#35-are-these-wallets-connected). In short: spent together 427 pairs of
one owner and 6 of two (the six are names of one service, or its customer, under two labels); emptied into one quiet
address within the hour 291 and 2; one-way payments 2,103 and 977; paid by the same quiet address 20,589 and 21,684.

Then 24 groups of addresses with a known answer were compared through the program: no two owners were joined in any,
and the owner's own addresses were joined in 5 of the 12 groups that had some.

## Decision
1. **A page and a command compare 2 to 20 Bitcoin addresses.** The exact rules are TRACING.md §3.5, the code
   `ct_heuristics::btc::connect`. It changes no trace.
2. **Three signs join wallets into a group:** spent together (High), emptied together (Medium), handed back in the same
   block (Medium). A group is as sure as the weakest sign it needs.
3. **Two signs are listed and join nobody:** one paid the other, and both paid the same quiet address (Low).
4. **One payer of both is no sign at all.** It was as common between strangers as between addresses of one owner. It is
   listed among the things left out, so nobody counts it by hand.
5. **CoinJoins and purchases are left out of every sign** (`joint`). The rule for purchases also drops some of an owner's
   own transfers: a missed link is the smaller mistake.
6. **The answer names nobody** and is worded "probably". No link found is said as "no link found", with the
   sentence that this does not mean the wallets are unconnected. Where a member looks like a service's wallet, the page
   says that the one owner can be the service.
7. **The other wallets of a wave are offered.** Where wallets were emptied into one address in one go, the page says how many,
   lists them, and compares again with them on one press.
8. **Nothing is looked up unasked.** A link opened from elsewhere fills the box and waits for the button.

## Addendum (2026-12-23): looking further out
The owner of this project asked whether pasted wallets are linked when what joins them is a wallet nobody pasted. Until
now only an address two of them had both dealt with was found.
- Where the wallets are not all joined, the search goes on from each of them through the wallets strong signs lead to
  (TRACING.md §3.5, "Looking further out"). It ends when all are joined, when nothing leads further, or at a limit.
- The two limits, extra wallets to check (60) and steps out (3), are the person's to set, up to 5,000 and 50, as a trace's
  are. The page says how long that can take, says which limit ended the search, and offers the next one up. A link found
  more than 3 steps out is Low: further than that there is little to test it on.
- Weak signs are never followed. One payment had two owners in a third of the pairs; three in a row would say nothing.
- A group that needs a wallet found this way is Medium at most.
- The other wallets each one leads to are listed also when they reach none of the others: that is what a person
  wants to paste next.
- Tried on 47 sets of wallets with a known answer, labels off: 4 of the 11 groups were found only this way, none joined two
  owners, and of the other wallets listed 479 carry a label of the same owner and 3 of another (TRACING.md §3.5).
- Not done: a lookup in groups made from the whole ledger, which would answer at once and further out for large wallets.

## Addendum (2026-12-23): a buyer and a seller were joined
A reader who tried the page found two real marketplace sales (9a8eb67d…, 34302e3b…) whose buyer and seller it called one owner,
High. The seller was paid at another address and the coin was not handed on at its exact value, so neither sign of a
purchase was there. The tests on known wallets had not shown it: their labels are of exchanges and thefts, which do not trade
collectibles.
- The readers now keep, for each input, whether a signature leaves the other inputs open (`TxInput::signed_alone`). A
  transaction with such an input joins nobody. Cached transactions of several addresses without it are read again.
- A CoinJoin of two (c38aac99…) was High too. A transaction with as many equal outputs as input addresses and each one's own
  change joins nobody either.
- The page says beside the sign, not behind a click, that two people can build one transaction together. A PayJoin cannot be told
  from one owner's payment by anything on the chain.
- Where a member looks like a service's, the headline says the holder is likely a service.

## Not done
- Ethereum and Tron: their signs are others (a shared first payer, a shared deposit address) and need their own measurement.
- The traces' own uses of shared spending do not leave out purchases yet; both are on the ROADMAP.
- No measured error rate: the pairs above are mostly exchanges' wallets, which are not the wallets people ask about.

## Consequences
- Most real links leave no such sign, so "no link found" will be a common answer. That is the price of not joining strangers.
