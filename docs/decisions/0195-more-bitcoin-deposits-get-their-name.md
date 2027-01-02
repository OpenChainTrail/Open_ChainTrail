# 0195: More Bitcoin deposits get their name

**Status:** Accepted (the owner said yes on 2027-01-01). Rules: TRACING.md §3.3a and §3.4c; builds on ADR-0159 and ADR-0181.

## Context
Of the 41 Bitcoin *stated* cases of the names test (ADR-0154), 13 had no name or another one. Each was followed back from its known answer to the step where the
trace lost it. Three causes stand for all of them:
- **Binance, five cases.** It gathers customers' deposits into more than one wallet. One carries a sure label, the other none, and ADR-0159 asked for a label on every payment out.
- **Coinbase, six.** It spends a deposit alone on customers and goes on with the change (ADR-0181). In four the run is longer than the 60 answers and 8 payments allowed; in one the deposit is
  first moved whole into a new address; in one it is spent beside the change of another such payment.
- **Nexo and Garantex, one each.** Each company had its customers' deposits emptied into an account of its own at another exchange, so our labels said Kraken and Binance. Garantex's deposit
  address is also as busy as a wallet, and the trace ended there without a name.

The cases only showed where to look. What counts is below: days and wallets none of the cases is on.

## Decision
1. **A wallet only some of the payments out went to names the deposit address,** when its label is High, at least two payments paid it, and no payment paid an address that a
   label of any level gives to anybody else. Wallets without a name do not hinder. A Medium label is not enough: on trial days two companies' accounts at Binance, labelled as the companies', gave wrong names.
   Where the newest page of the address's history names nobody, one page more is read for this: one of the five cases was swept into the named wallet until August 2025 and into another since.
2. **The change is followed for up to 12 payments and 120 answers** (8 and 60 before), and the rule may read three times a trace's own budget of payments in one trace (once
   before): in two cases a larger branch had used it all up.
3. **The run may begin one payment later or beside it:** where the deposit is moved whole into one new bc1 address that is then spent alone on five or more; and where the deposit is spent on few, together
   with the change of a payment that spent another such address alone on five or more. All of it put together alike, as before.
4. **A company's account at another exchange goes by the company.** That is the label's work ("Nexo's account at Kraken", entity Nexo), made from addresses that were emptied both into the account and into the
   company's own wallets; the two cases' own addresses are left out of that evidence. The rule beside it: a busy address whose newest payments out each go on whole and alone to one company's
   labelled addresses, two or more of them to such an account, is that company's deposit address. One page is read, and only where its counts fit.
5. **Who spends from such an account is the other exchange.** It holds the keys and spends the account's coins together with its other customers'. So a label "Garantex's account at
   Binance" names Garantex for money paid in, and Binance for addresses spent together with it (TRACING §2). Without this one case (*agreed-086*) went from Binance to Garantex when the labels came in.
6. **The names test counts "Nexo's account at Kraken" as Nexo** (ADR-0196), since 2027-01-01. That is a change to its judge, made after the cases were seen: without it those two answers would be "another name".

## Measured
Rule and pass marks were written down, with checksums, before the days were drawn: at least 100 judged, at most 5% wrong with 95% certainty.

| Part | Judged on | Right | Wrong | |
|---|---|---|---|---|
| 1, two wallets | 24 random weeks, 2019 to 2026 | 300,789 | 16 | passed; without the largest company 120,949 and 16 |
| 2, the longer run | 120 random spans of 3 days | 1,642 | 1 | passed |
| 3, moved first | the same | 13,472 | 6 | passed; of companies other than Coinbase only 46 judged, all right |
| 3, spent beside | the same | 144 | 0 | passed; 80 spans were the first limit, had 83 of the 100 asked, and 40 more were read under the same marks |
| 4, the busy address | 18 weeks of 2021 and 2023 | 992 | 0 | passed; all of them Garantex's, none of Nexo's could be judged |

- Of 3,650 payments out of people's own wallets that the longer run and the two new starts could be asked about, none got a name (at most 0.1% with 95% certainty: passed).
- Without Coinbase: the longer run 41 right, 1 wrong; moved first 46 and 0; spent beside 44 and 0.
- Part 4's first test did **not** pass: 275 wrong on its seventh week. All went on to three wallets whose Medium labels give the exchange, and which the same addresses fill: more accounts of the same two companies.
  The second test lets only High labels judge, on weeks not read before.
- The names test: all 41 stated Bitcoin cases right (28 before), 12 of 28 others (9 before), no answer worse, no person's wallet named. The 41 were used to find the causes, so they no longer say how the app does on other cases.
- **55 fresh cases,** sealed before the first was traced, none used for any rule. 21 from a company's records or said outright: 15 right, 6 wrong. 34 from a party's own tracing: 25 right, 3 with a name two
  companies share, 5 without a name, 1 not read. Without these rules and the longer trace: two more without a name, one wrong name fewer.
  All 6 wrong have one cause: the company spends a customer's deposit alone on one other customer (Coinbase in 2017, SideShift), which looks like a person paying. No rule here helps; it stays open.

## What it cannot do
- Say whose account it was: only the company can.
- The rules were shaped by the cases, so those prove nothing about it; most labels on both sides rest on shared spends.
- *stated-010* and *stated-070* come right only through the labels of the two companies' accounts, which came in on 2027-01-01.
- Payments handed on whole are mostly people paying into their own deposit address. With any sure label in place of an account's the last rule was right 4 times and wrong 20 on four trial weeks; it was dropped.
