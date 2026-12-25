# 0142: The page that compares wallets says when one Tron account has full control over another

**Status:** Accepted (2026-12-25), approved by the owner. Adds to [0121](0121-one-key-behind-two-tron-accounts.md).

## Context
A Tron account can hand its owner permission to another key, which can then move everything and change who may. 0121 finds one key only where it
has signed for both accounts. An outside reader compared an account with the one that holds its owner permission alone and got "No link found between these
wallets". Someone whose rights were taken, and not used yet, would be told the same.

## Decision
1. **It is stated where the key of one wallet asked about alone reaches the threshold of another's owner permission**, read from the account
   (one more request a wallet, never cached, since any transaction can change it).
2. **It is a fact and joins nobody.** It has no level, forms no group, and the words are control, never one owner: people give this right to a second key of
   their own, and a thief takes it. Where no key joins the wallets it is the headline, in place of "No link found".
3. **Whether the account's own key still has the right alone is said too.** Losing it does not mean it can no longer pay: an active permission
   can still let it, so the page says "may still be able to pay".

## Checked
- On a real account (threshold 3, its own key 1, the other's 3; the other was never used as an account itself), one with five signers of whom three are needed, and one that never changed its rights.

## Not covered
- Rights shared by several keys, as two accounts with four of five signers the same; active permissions, which can also be enough to move funds; and
  a holder nobody pasted. The page says so.
- Ethereum and its rollups, where such rights sit in each contract wallet's own code.

## Consequences
- A Tron comparison takes one more request for each wallet.
