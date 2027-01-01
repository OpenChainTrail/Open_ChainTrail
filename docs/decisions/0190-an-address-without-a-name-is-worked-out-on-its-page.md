# 0190: An address without a name is worked out on its page, from its own payments

**Status:** Accepted (2026-12-31). The owner asked for it: any address typed into the app should be worked out on the spot; and said yes after the test below.

## Context
Built-in names know 2 of 300 random Ethereum receivers. A trace already concludes from an address's payments that it is a customer's deposit address (ADR-0045, ADR-0053); the
address page showed the same payments and drew no conclusion.

## Decision
1. **The rule is TRACING.md §4.16** (`ct_heuristics::whose`; `ct_service::whose` reads for it, command `account_whose`).
2. **Its own rule, not the trace's check.** That one replays whole histories to the last unit and asks about every ether transaction: minutes at a busy
   address. This one reads at most three pages of newest movements and answers in 1 to 7 seconds. What it gives up is paid for in the level: never more than "likely".
3. **An inference:** "likely" (Medium), "possibly" (Low) after a single payment on, else unknown. Nothing in a trace changes.
4. **A customer's address is not the service's.** People pay into their own deposit address at an exchange; only wallets labelled as the service's own name anybody.
5. **Only where nothing else names it,** asked once the payments are on screen. The screen shows the name and how sure, or that it is unknown, and no explanation.
6. **Ethereum only,** the one chain it was measured on. No new host; the reads use the key Ethereum needs anyway.

## What the test said
Rule and pass line were fixed before 890 addresses of 24 to 27 December 2026 were read: as "likely" 259 right and none wrong (at most 1.2% wrong at 95% certainty), 27 services;
none of 187 private wallets got a "likely" name. Of 300 random receivers 114 got an answer, where the built-in names know 2 in 300. More in `docs/tracing/MEASURED.md`.

## Second version (2027-01-01)
The owner asked for more of the 890 to be named. Three causes explained most of the 87 known deposit addresses left unknown:
1. **Contracts that can only hand on** were passed over with all other contracts. Four codes of that kind now count, by their hash.
2. **One service under several spellings or roles** in the labels looked like two. Names are compared without numbers, brackets and what follows a colon.
3. **One payment** was only "possibly". 145 wallets are paid by deposit addresses and practically nobody else: of 2,851 private wallets none paid one. Into those, one is enough. The list,
   `data/paid-by-deposit-addresses.toml`, was counted from public payments and holds no names; it gets old only towards silence.

A new test, fixed before 1,061 addresses of 28 to 30 December were read: 314 right as "likely", none wrong (at most 1.0%), 85% of the known deposit addresses instead of 69%, none of 300
private wallets.

## Arbitrum One and Base
The same rule on both, fixed before the addresses were read (20 to 24 December 2026): 137 right as "likely", none wrong (at most 2.2%), none of 200 private wallets. Point 6 holds for these
two as well. Tether's USDT on Arbitrum One is read here, though traces do not follow it.

## Third version (2027-01-01)
The owner asked for the missing 15% as well. The 99 known deposit addresses the tests had left unknown, by cause:
1. **The collecting wallet's own name is only Low** (38, of them 36 one closed swap service's): now "possibly".
2. **Other tokens** than ether, USDT and USDC (25): counted by payment, only those whose contract the address called itself. Anyone can make a coin that seems to leave an address.
3. **Busy addresses, and coins anyone made,** filled the three pages (15): ether, USDT and USDC alone are read, 1,000 payments each way.
4. **A coin came in that the service does not take** (7): allowed from three payments on.
5. 14 truly pay several people, or a wallet without a name: they stay unknown.

Trying the fixes named one private wallet after a swap service's contract, which people pay themselves. Such wallets count only where deposit addresses alone pay them, or collect deposits by their label.

A new test, fixed before its 1,580 addresses were read: 224 of 232 known deposit addresses named (97%), none wrong; none of 400 private wallets.

**Tron** is asked too, in USDT alone and 200 payments each way. Fixed before its 728 addresses were read: 206 of 247 known ones named (83%), none wrong; none of 269 private wallets. Whether the
address signs for itself is not asked there: services move coins out of such addresses with their own keys or contracts.

**"An address of X".** An address that pays more than seven wallets of its service, or got a tenth or more of its money from them, is as often the service's own wallet as a customer's address, so the page leaves open which.

## Not decided here
- The busy wallets of services themselves (ADR-0197), and wallets that pass everything to a wallet without a name.
- Tron, Bitcoin and Optimism.
