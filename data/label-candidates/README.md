# Label candidates

Packs in this folder are **not built into the app**: only `data/labels/*.toml` is. They are sets
prepared for review (ADR-0043): each is a valid label pack, so it can be tried by copying it into
the app's user label folder, and moves to `data/labels` only after a person has read it against
its sources.

| File | What | State |
|---|---|---|
| `court-exchange-wallets.toml` | 81 addresses of exchanges that publish no wallet list (Coinbase 25, Kraken 35, Gemini 14, Strike 3, Nexo 2, Crypto.com 1, Robinhood 1), from seven US forfeiture complaints read with the ledger | for review |

## How to review `court-exchange-wallets.toml`

Each group names its document (`source`), the paragraph and what it says (`note`), and how the
addresses follow from it (`role`):

- **Deposit addresses** (Coinbase 9, Nexo 2) and **Strike's sending addresses** are printed in the
  complaint, which cites the exchange's own records. Check: open the document at the paragraph.
- **Sending wallets** (Coinbase 16, Kraken 35) are the inputs of a withdrawal the complaint names.
  Check: the transaction pays the address and amount the complaint states; its inputs are the list.
  That all inputs belong to the sender is the common-input inference, sound for an exchange's batch
  payout, and stated as an inference.
- **Matched by amount** (Gemini 14, Crypto.com 1, Robinhood 1) are low confidence: the complaint
  prints no transaction, so the payments were found by amount and date. A low label does not stop
  a trace; it is shown as a labelled address passed through.

A complaint is an allegation, not a finding. No victim's address and no person's name is stored;
the receiving addresses the complaints describe as the fraudsters' are not labelled here either.
