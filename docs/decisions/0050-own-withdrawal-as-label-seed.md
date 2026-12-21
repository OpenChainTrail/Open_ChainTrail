# 0050: A user's own exchange withdrawal as a label seed

**Status:** Accepted (2026-12-13).

## Context
Both independent reviews of 2026-12-13 scored labels lowest: a trace rarely ends at a named
exchange, because the exchanges most people use (Coinbase, Kraken, Gemini, Cash App) publish no
reserve list, and court filings name only a handful of their wallets (ADR-0044). Commercial tools
close that gap with accounts of their own at each exchange: a deposit or withdrawal they made
shows which wallet the exchange used. A free app without servers cannot do that for its users,
but each user can: anyone who once withdrew from an exchange to their own wallet holds a
transaction whose paying wallet is that exchange's.

## Decision
1. The Labels page and the CLI (`labels from-withdrawal <chain> <hash> --to ADDR --exchange NAME
   [--save]`) take a transaction, the user's receiving address and the exchange's name
   (`AppService::label_from_withdrawal`, rules in `ct_service::withdrawal`).
2. **What is read is a fact; who the payer is stays the user's statement.** The app reads the
   transaction from the chain's usual provider and states who paid the address. That the
   transaction was a withdrawal from the named exchange is not checked and cannot be: the label
   goes to the user's own pack (`basis = "user"`, ADR-0044), category exchange, with a note that
   says so in words ("That the withdrawal came from X is your statement; the exchange has not
   confirmed the address") and the transaction as its source. Nothing is shared or uploaded.
3. **Account chains** (Ethereum, the rollups, Tron): the payers are the senders of the transfers
   that arrive at the address in that transaction (ether, internal transfers and tokens alike), so
   a batched payout names the paying contract, not the address that submitted it. A failed
   transaction, or one with no transfer to the address, is refused. The zero address is never a
   payer: a transfer from it is newly created tokens (a mint), and when nothing else paid the
   address the transaction is refused as such.
4. **Bitcoin**: the payers are the addresses whose coins the transaction spent, by the
   common-input rule of TRACING.md (an inference, said so on the page). Refused: a transaction
   that pays nothing to the address, a coinbase, a CoinJoin or Whirlpool Tx0 by the app's own
   classifier (inputs of different owners), the address itself among the inputs, and more than
   60 input addresses. US exchanges mostly pay Bitcoin withdrawals from addresses used once, so a
   Bitcoin seed often labels little that a later trace meets; the page does not promise more.
5. **Confidence Medium**, the lowest that stops a trace at a service: the user knows their own
   withdrawal, the app cannot. Medium is what the user would have to choose by hand for the label
   to act at all; the page says that later traces stop there, marked as the user's own label.
6. **A source's label is never overridden.** A payer with no label is `new`; one whose labels
   all name the same exchange is `known` (nothing written); one that any label names differently
   is `conflict` and is not written, with the existing label shown. The manual form stays for a
   user who has read the conflict and still disagrees.
7. **Preview before saving.** The first call writes nothing and lists the payers and their
   state; saving is a second, explicit step.

## Not done
- No collection of users' seeds. A shared, reviewed set would need a way to check that a
  contributor made the withdrawal (and would touch contributors' own addresses): a decision of
  its own, with the label update channel of ADR-0044 point 6.
- Deposits are not taken: a deposit address belongs to the user's account alone, and following
  it to the exchange's wallet is the deposit-forwarding rule's job (ADR-0045).

## Consequences
- A user's first trace that reaches their exchange's paying wallet ends there by name, where
  no published source covers it; the report prints the label as the user's own, with its note.
- A wrong statement by the user (a withdrawal from a different service, or a transfer from a
  private wallet) produces a wrong label in that user's pack only, visible as their own and
  removable from their labels folder.
- No new host: the transaction is read from the hosts a transaction page already uses.
