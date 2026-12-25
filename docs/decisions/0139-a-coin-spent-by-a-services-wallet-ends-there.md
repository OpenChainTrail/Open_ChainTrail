# 0139: A coin spent by a service's wallet ends there, not at whoever that wallet pays

**Status:** Accepted (2026-12-25).

## Context
A Bitcoin trace stopped at an address by its own label or activity, or at a transaction by its shape. A coin at an unnamed address that was spent in an
ordinary payment was followed to the payee. In the documented ransom payment of August 2017 (`35e5d5fe…b9d8a7`), 5.19 of 9.03 BTC sat at `14MuKrmk…`,
which was spent together with coins of `1ArG3J…`, a wallet of 99,711 transactions the app itself calls busy, and the change went back to `1ArG3J…`. The coin
was that wallet's before the payment. The app still named the payee, HitBTC, as where 79.63% of the money ended: a person would have asked the wrong company.

## Decision
1. Forward and backward, a trace ends at an ordinary transaction (no CoinJoin) spent from two or more addresses when an output **pays back to one of
   those addresses** and that address is one the trace would stop at: a label that ends a trace, or a busy wallet. The exact rule is TRACING.md §3.3b.
2. The end is an inference, **Medium at most**, whatever the label's or the activity's own level: `label.same_wallet` with the label's name, or the new
   `service.same_wallet`, which names nobody.
3. **Never on a spend together alone.** Without the payment back nothing stops: several people can fund one transaction.
4. Not at the start's own wallet, not where labels on the inputs name two services, and not where a wrongdoer's labelled addresses are half the inputs or more.
   **Nor where several people built the payment** (addendum below).
5. An address that could not be read is said, and the coin is not followed as if it were quiet.

## Checked
- On labelled addresses read from the ledger, each one's own label hidden and the rule asked whose the wallet is: **286 of 286 right** (the
  first count, 361, took two copies of one list as two sources; see the addendum). Any labelled address among the inputs, paid back to or not, is a wider
  rule that is not used here.
- The ransom payment: HitBTC falls from 79.63% to 22.18%, and 57.48% ends at the busy wallet's own address. Poloniex keeps 19.97%: there the coin was pooled
  with four other addresses and nothing went back to any of them, which this rule does not take as proof.
- The measured error rates do not move (no wrong stop at the 44 owners' own wallets). Of the 150 stored Bitcoin traces three reports change; the number whose largest service
  has a name stays the same. The second implementation, written from TRACING.md, agrees on 3,200 generated traces, in which each part of the rule is reached at least five times.

## Limits
Both implementations were written in the same session, so their agreement shows that the text is exact, not that the rule is right. The measurement is what speaks
for the rule, and its addresses are ones somebody had already labelled.

## Addendum (2026-12-25): sales, payees and sanctions lists
An independent check of the first build found three faults, and an outside reader of TRACING.md §3.3b the same first one.

1. **A sale is not one wallet.** The first text said that an address spent from and paid in one transaction is the wallet's own change. A buyer and a
   seller share one transaction, and one of them is nearly always paid back: in all of 231 saved marketplace sales, in 21 of them at a busy address.
   A buyer's coin was so put into a stranger's busy wallet (`0c5c9fcf…7fede`, output 0: the trace stopped before the labelled address that the coin really
   reached). Now nothing stops where a sign of ADR-0115 shows several parties. One of those signs is left out here, an input address that gets back more than it put in: a
   wallet that gathers coins does the same, and asking it would lose 155 of the 286 right cases (the outside reader, on other files: 40 of 132). The other signs lose 3.
   They remove all 21 sales. In one whole block (858,000), 98 payments of several addresses pay one back: 76 show a sign that is asked, 7 only the one that is not
   (what those 7 are is not known), 15 none. Not told apart: a PayJoin, a trading pool that signs for everything, a sale of a larger item signed whole.
2. **A payee is not the wallet.** A sweep without a labelled input was named from the best label among its outputs. One that paid six recipients, two at Binance and
   one at Bitso, was "Likely Binance" or "Likely Bitso" by the order of its outputs. Now every place the funds went, but for the wallet's own addresses, must carry one service's name.
3. **A sanctions list's label names no wallet here.** It can be the listed company's account at an exchange. It no longer cancels the exchange's name, nor gives its own.

**The count corrected.** Two packs that copy one list (WalletExplorer's) counted as two sources, and the packs of the whole-ledger grouping, which rest on shared
spends, as independent. Counted once, 289 cases remain, all right, 286 after point 1; without anything that rests on shared spends 69, all right. The earlier sentence that a label not paid back
to was "wrong in at least 20 cases" said too much: of 30 such differences none takes one exchange for another; most set a person or a mining pool against the exchange that held their account.

The two implementations agree again on the generated traces, each sign of several parties among them.
