# 0121: On the page that compares wallets, one key that signed for two Tron accounts joins them, and a first ether is listed

**Status:** Accepted (2026-12-24) for "Are these wallets connected?" ([0115](0115-are-these-wallets-connected.md)).

## Context
On Ethereum, its rollups and Tron the page listed dealings and joined nobody. The separate study behind [0120](0120-a-wallet-and-its-change.md) looked for signs
there too, with its rules and pass marks written down before the test data was read. On Tron it found one that is proof rather than a likelihood. On Ethereum it found
one worth listing, and none that may join wallets.

## Decision
1. **Tron: one key that signed for two accounts joins them** (`connect.one_key`). An account can hand its signing rights to another key, so
   the key is recovered from the signature over the transaction's id, and the id is made again from the signed bytes first (`ct_providers`, `trongrid/signer.rs`).
2. **What counts.** Only a transaction with exactly one signature that pays, calls a contract, or was signed with the owner's right. A right used only
   to lend energy or bandwidth is what a rental service is given. The right is read from the signed bytes, put back there where the
   account lists leave it out and kept only when the transaction's id then fits.
3. **The words are control, never one owner.** "One key signed for both wallets." A service holds the keys of many customers, and a thief can take an owner's
   rights; the page says so beside the answer. The level is High, for control at the time of those transactions.
4. **What it reads.** The newest 200 transactions each account sent, one request each. The page says that older ones were not checked.
5. **Ethereum: who gave a wallet its first ether is listed** (`connect.first_ether`), Low, joining nobody and without a number: right about nine times in ten where both owners
   are known, but the study's estimates for other wallets do not agree. Not where the giver is a labelled service, has more than 1,000 transactions or token
   transfers, or makes more than 8 a day; not where ether left the wallet before any was seen to come in; and not on the rollups, where it was not measured.
6. **A new dependency:** `k256` (Apache-2.0 or MIT, [0007](0007-dependency-licences.md)), for recovering the key. No code of our own does curve arithmetic.

## Checked
On real transactions of the recorded histories the recovered key is the sender's own for every one.
Live, two pairs taken from a sample of blocks, not from this program, are joined: one key had signed payments for both accounts of each, once with the owner's right and once with a right
handed out. The second pair first came back as "no link found": TronGrid's lists leave the right out of the signed bytes too, so their id did not fit and the row was dropped. The right is
now put back and the id says whether those are the bytes that were signed; nothing is taken on trust.

## Not decided here
- The same moments: that two wallets acted within minutes of each other on many days is exact arithmetic and shows a connection, not one owner. The study gives its rule; the page
  does not show it yet.
- Never a link: the same payer, the same signing habits, a one-way payment.
