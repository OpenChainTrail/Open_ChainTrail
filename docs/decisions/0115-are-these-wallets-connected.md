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
2. **Three signs join wallets into a group:** spent together (High; since the addendum on two traders Medium when seen once), emptied together (Medium; since the third addendum Low alone), handed back in the same
   block (Medium). A group is as sure as the weakest sign it needs.
3. **Two signs are listed and join nobody:** one paid the other, and both paid the same quiet address (Low).
4. **One payer of both is no sign at all.** It was as common between strangers as between addresses of one owner. It is
   listed among the things left out, so nobody counts it by hand.
5. **CoinJoins and purchases are left out of every sign** (`joint`). The rule for purchases also drops some of an owner's
   own transfers: a missed link is the smaller mistake.
6. **The answer names nobody** and is worded "probably". No link found is said as "no link found", with the
   sentence that this does not mean the wallets are unconnected. Where a member looks like a service's wallet, the page
   says that the one owner can be the service.
7. **The other wallets of a wave are counted.** Where wallets were emptied into one address in one go, the page says how many.
   (It listed them as probably one owner's until the third addendum: they can be strangers.)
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

## Addendum (2026-12-24): two traders were joined, and one shared transaction is Medium
A second reader compared 16 sets with an answer known from the ledger. The sales, CoinJoins, swept deposits and searches further
out were right. Six of six Bisq trades and the PayJoin the Bitcoin Wiki documents were called one owner, High.
- **Bisq.** Both traders' coins go into one 2-of-2 script. The trades reported (2020 and 2021) carry the contract's hash
  beside it. Bisq stopped writing that hash in 2022, and its trades went on, so a rule on the hash would miss every newer one. What both
  have in common is how Bisq builds the transaction: version 1, no lock time, final sequence numbers. Of 33 such
  transactions drawn from five days of 2022 to 2026, 31 were trades (a 2-of-2 later paid out to two, or its fallback). On 14 whole days
  read, the older form was the only one that puts a 32-byte note behind a script beside two input addresses.
- **One shared transaction is Medium.** A PayJoin cannot be told from one owner's payment, and there may be other such shapes. High
  now needs a second transaction that says the same of the two addresses.
- **Strangers in the same hour.** Nobody had tried it, so it was measured on the payments into 691 quiet addresses that the
  label packs give to scams, ransoms and one forfeiture case, whose payers are mostly different people: at 17 of them 36 waves
  would have joined 85 pairs. At 16 of the 17 the payments of the waves were less than a third of all that others made to the
  address; at the last they were half (10 of 20, eight of them in one block). So wallets emptied together count only where they
  are at least half of all the payments others made to the address. That last address still passes, and whether one hand is
  behind its payments is not known. The limit was chosen on these same addresses, so this is no independent error rate. Two
  strangers who empty into an address few others ever paid would still be joined, at Medium.
- **Also left out:** a CoinJoin of two people with several coins each, and the sale of a coin above 10,000 sats signed for the whole
  transaction. Neither had been reported.
- **The answer says how it can be wrong**, in the card itself, and one transaction is one entry, however many wallets it links.
- **The start page** opens it from a line in its introduction; its card had pushed the documented cases off the first screen.
- **The sets with known owners** were read again with the new rules, no labels, up to 300 wallets and 10 steps:
  47 sets (35 of two owners, 12 of strangers), 11 groups, none joining two owners, 19 of 208 pairs with one owner. On the 23 of
  them also read with the old rules at the same limits, one true group of two was lost to the limit on waves and two went from High to Medium.

## Addendum (2026-12-24): emptied together joins nobody alone, and a possible service is said
A third reader made 79 comparisons with an answer argued from the ledger. No trade, sale or CoinJoin was joined any more. Wrong were
two strangers who paid one scam address within the hour, four sets of customers of one service, victims of a key thief, and two shapes known to look
like one owner (a PayJoin, a Lightning channel both sides pay into). The page also named wallets nobody had pasted without a confidence or a warning.
- **Emptied together is Low alone.** Two victims of one thief do exactly that, also at an address with three payments in all, where
  no limit on their share of the payments can tell. It is Medium, and joins, where a second sign says it of the same two:
  spent together, one paid the other, handed back, or emptied together into a second address. That both paid another address
  too does not count: victims of one thief do that as well. The search further out no longer follows it.
- **Possibly a service.** Where one transaction spends members together into one output at a busy address, the page says "one
  holder, possibly a service such as an exchange", names the address and says that the customers can be different people.
  It may be a person paying everything they hold into an exchange, so it is no more than "possibly".
- **Wallets nobody pasted** carry the answer's own mark, confidence and warning; those of a wave are counted and not named.
- **The warning** names every known way to be wrong: trades, PayJoin, a shared Lightning channel, a service that signs for its
  customers, a thief who holds several people's keys. The last three leave the same transaction as one owner's, so nothing on the chain tells
  them apart, and such wallets are still joined.
- **What it cost and gained.** The reader's strangers and customers are now answered right. Of the 12 sets the reader argues have one owner, 2 are
  joined, against 4 before: the two lost rested on emptied together alone. On the 47 sets with known owners, no labels, up to 300 wallets and
  10 steps nothing changed: 11 groups, none joining two owners, 19 of 208 pairs. Those sets hold no victims and no customers, so they show
  neither the gain nor the loss.

## Addendum (2026-12-24): Ethereum, its rollups and Tron, dealings only
The page and `eth|tron|arb|op|base connect` take addresses of these chains too: they list who paid whom and which quiet address
several of them paid, and join nobody. An account is one key, so there is no shared spend, and the signs others use (a shared
first payer, a shared deposit address) are not measured here yet. A sign joins wallets there only once it has its own
measurement, on wallets of strangers as well as of one owner. Only the chain's coin and USDT and USDC by contract are counted: a
made-up token can name a payer who never paid.

## Addendum (2026-12-24): many wallets emptied in one go
The reader's fourth look passed the page and left two points of wording. Two wallets emptied together on two days, beside 35 and 85 others, still had
"one owner", under a warning that named neither a service's customers nor a thief's victims.
- Where a go of 20 wallets or more joins members, the page says "one holder, possibly a service such as an exchange" and how
  many wallets there were. The number is chosen, not measured; the grouping and its confidence do not change.
- The warning on wallets emptied together names a service's customers and a thief's victims, and "Why am I seeing this?" says which
  second sign was found.
- "Further out" says "the same holder, who can be a service" of wallets nobody pasted.

## Not done
- Ethereum and Tron: a measured sign that joins wallets.
- The traces' own uses of shared spending do not leave out purchases yet; both are on the ROADMAP.
- No measured error rate: the pairs above are mostly exchanges' wallets, which are not the wallets people ask about.

## Consequences
- Most real links leave no such sign, so "no link found" will be a common answer. That is the price of not joining strangers.

## Addendum of 2026-12-25: an order-book trade that looked like one owner
An outside reader compared 36 sets of wallets against the ledger. One kind of trade joined strangers: a seller locks an order in a
one-time address with 330 sats, a buyer spends that coin beside their own, and the price goes to a third address. All of it is signed
normally, so two sellers with one buyer read "probably one owner". Each such transaction carries a data output that begins with `SHORD`.
- **Now** a transaction of two or more input addresses with such an output is a trade and links nobody, here and in the traces (TRACING.md §3.5).
- **Counted on 20 of them** (blocks 970,895 to 981,510): of 11 purchases 9 were missed, now none. The 7 where a seller seems to take an order
  back were left out before as well, by the coin handed on at its own value. The other 2 place an order, with one input address.
- **Not built:** treating any coin of a few hundred sats beside larger ones as a stranger's. Of 110 stored transactions since block 767,430
  with several input addresses, 7 have an address that puts in 1,000 sats or less. Some are plain gatherings of a wallet's own coins, one of
  58 and one of 80 addresses, and telling them apart takes the history of each small coin.
- **Still open:** another trade signed this way with no mark of its own would join strangers again. One shared transaction stays Medium for that.
