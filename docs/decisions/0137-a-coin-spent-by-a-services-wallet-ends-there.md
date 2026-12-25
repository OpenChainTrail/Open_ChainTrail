# 0137: A coin spent by a service's wallet ends there, not at whoever that wallet pays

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
5. An address that could not be read is said, and the coin is not followed as if it were quiet.

## Checked
- On labelled addresses read from the ledger, each one's own label hidden and the rule asked whose the wallet is: **361 of 361 right**, 142 of 142 without the packs
  this project derived itself. A stricter-looking rule, any labelled address among the inputs, was wrong in at least 20 cases and is not used.
- The ransom payment: HitBTC falls from 79.63% to 22.18%, and 57.48% ends at the busy wallet's own address. Poloniex keeps 19.97%: there the coin was pooled
  with four other addresses and nothing went back to any of them, which this rule does not take as proof.
- The measured error rates do not move (no wrong stop at the 44 owners' own wallets). Of the 150 stored Bitcoin traces three reports change; the number whose largest service
  has a name stays the same. The second implementation, written from TRACING.md, agrees on 3,200 generated traces, in which each part of the rule is reached at least five times.

## Limits
Both implementations were written in the same session, so their agreement shows that the text is exact, not that the rule is right. The measurement is what speaks
for the rule, and its addresses are ones somebody had already labelled.
