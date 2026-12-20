# 0096: Change detection measured on payments the WBTC contract states; Tron deposit addresses on OKX's own list

**Status:** Proposed (2026-12-20)

## Context
TRACING.md's "Measured error rates" (ADR-0035 Part B) listed change detection (§3.2) as not
measured: the only independent truth considered then, change paid back to an address the sender
is known to control, is the address-reuse signal the rule itself uses. `change_eval` (ADR-0038)
counts the rules on stored transactions whose change is known by address reuse or co-spending;
both are the engine's own heuristics (§3.1, §3.2), so its counts are a tool's, not a measured
row. A guess of Medium or High names a "change" edge and can make a peel step (§3.4), so a wrong
one sends a trace after the payee as if it were the sender: it should be measured against a
truth the rule does not read.

Truth sources looked at, in the order tried:

1. **Wallets whose seed is published.** A wallet's change chain (`…/1/i`) states which output
   is its change. The four 12-word English test vectors of BIP-39 (trezor/python-mnemonic
   `vectors.json`: "abandon … about", "legal winner …", "letter advice …", "zoo … wrong") were
   derived under BIP-44, 49, 84 and 86, account 0, empty passphrase, and each change chain asked
   of mempool.space up to 20 unused addresses in a row (2026-12-20, one host, a look at
   feasibility only). The 16 change chains hold 18 used addresses with 24 receipts in all (12
   of the addresses in the first seed's BIP-44 wallet). Coins sent to a published seed are swept
   by whoever sees them first, so its wallets rarely pay anyone with change. Too few to measure;
   not built.
2. **A published extended public key.** Wasabi's source names a fallback coordinator key
   (`FallBackCoordinatorExtPubKey`, v1.1.11). Its first receiving and change addresses were
   never used (blockstream.info, 2026-12-20): the coordinator ran with a key from its
   configuration.
3. **Self-made transactions (a node in regtest).** The wallet says which output is change, but
   the amounts, the coins and the payees' address types would be ours: the round-payment,
   optimal-change and script-type signals would be measured on what we chose to send. Not used.
4. **The WBTC Factory contract on Ethereum.** A merchant that wants WBTC pays bitcoin to the
   deposit address the custodian set for it and files a mint request with that address and the
   Bitcoin transaction's id; the contract accepts the request only with that address, and the
   custodian approves it. A merchant that returns WBTC burns it; the custodian pays bitcoin to
   the address the merchant set on the contract and confirms the burn request with the Bitcoin
   transaction's id, which only the custodian can write. So for every approved request the
   ledger states which output of a Bitcoin transaction is the payment. On 2026-12-20 the
   contract held 829 mint and 512 burn requests. This is the source used.

## Decision
The rule below was fixed before any transaction was judged; the offline test applies it to
what is stored (`case` in `crates/ct-verify/tests/error_rates/wbtc_rows.rs`).

1. **Population.** Every request `getMintRequest(n)` and `getBurnRequest(n)` returns, for every
   n below `getMintRequestsLength()` / `getBurnRequestsLength()`, read at one block twelve below
   the tip from two keyless Ethereum nodes of different operators (ethereum-rpc.publicnode.com
   and cloudflare-eth.com), which must return the same bytes for every call. No sample is
   drawn: every request is a case or left out with its reason.
2. **A case** is a Bitcoin transaction named by an approved request (its text 64 hex digits,
   with or without `0x`; a transaction two requests name counts once, for the first) that both
   mempool.space and blockstream.info give the same and confirmed, that has exactly two outputs
   other than OP_RETURN, that pays the request's address in exactly one of them and that does
   not spend from that address. Left out, each with its reason and count: requests not approved,
   texts that are no transaction id, transactions not found or not agreed, transactions that
   do not pay the address, pay it twice or spend from it, and transactions of one output or of
   more than two (the ledger does not say which of the others the sender kept).
3. **Truth.** The payment is the output to the request's address: a fact of the ledger. The
   other output is taken as what the sender kept. That second part is a reading, not a
   statement: a sender who paid two parties and kept nothing would make a guess for the other
   output count as right. So **an error (the payment named as change) is certain; a right
   answer rests on that reading**, and the rows say so.
4. **Two rows**, each `detect_change` on the transaction as the engine applies it, labels off:
   - `change-wbtc-mints`: the sender is the merchant (or whoever pays for it);
   - `change-wbtc-burns`: the sender is the custodian.
   n is the guesses the engine uses (Medium or High); an error is one that names the payment.
   The Result gives every case by level (High, Medium, Low, no guess; right and wrong), each
   signal's votes for and against, and how many cases got a usable guess at all. A fall in n
   (fewer usable guesses) and a rise in errors both fail the baseline check (ADR-0035 B.5).
5. **Entities.** A mint's entity is the merchant whose request names the transaction (the
   contract's member address; it states no names); merchants whose cases spend from a common
   address count as one for the lower bound. Every burn is the custodian's: one entity, so the
   burn row prints no rate whatever its n (ADR-0035 B.3).
6. **No weight changes** (ADR-0035 B.6). The rows enter `baseline.json` at their first counts.

## Part B: deposit addresses on Tron, on OKX's own list
TRACING.md said deposit addresses on Tron were not measured: no complaint read prints a Tron
address as an account at an exchange. ADR-0053 measured rule 15 on a sample of OKX's own list of
its deposit addresses and kept that sample out of the repository, so that it stays held out
(ADR-0045's reason). That leaves the published section without a Tron row, and the Ethereum row
at 16 cases.

1. **A second draw, in the repository.** `deposit-okx-tron`: 150 addresses drawn in hash order
   (`draw_order("okx-tron", …)`) from the built-in set `okx-deposits.tron.bin` (ADR-0062: the
   rows of OKX's signed reserve files under 10,000 USDT). ADR-0053's sample is another draw and
   stays where it is: the held-out set is not given up, and the row in the repository is the
   one a later rule change is checked against (ADR-0035 B.5).
2. **What is asked**, fixed before the run: `deposit_probe` (rule 15 alone, as a forward trace
   that reached the address would run it) on the address's USDT history, the app's default
   settings, labels off, through the app's keyless reader up to one block, everything read
   recorded and checked by "Verify facts" against TronGrid's node and Tronscan. A deposit
   address at Medium or above is right; not a deposit address (or one at Low) is an error; an
   address that never paid USDT out, or whose history is past the trace's limit, is listed and
   not counted. One entity (OKX), so no rate is printed.
3. **Not done here: Ethereum and Bitcoin.** OKX's Ethereum deposit addresses need the user's
   Alchemy and Infura keys (about 13 of 100 had paid out in ADR-0053's sample, so a row of 35
   decided cases needs about 300 addresses read and checked); it is the same builder with the
   Ethereum reader. For Bitcoin no exchange's published list read so far states customers'
   deposit addresses (the reserve lists are the exchanges' own wallets; OKX's deposit rows are
   Tron and Ethereum), so the Bitcoin row of 37 court-documented accounts cannot be grown from
   them.

## Result (2026-12-20)
See TRACING.md's section, which the test writes; the first counts are recorded here once.

Read at Ethereum block 26,672,991; 1,264 Bitcoin transactions stored.

| Row | Cases | High right / wrong | Medium right / wrong | Low right / wrong (not used) | No guess | Errors of guesses used |
|---|---|---|---|---|---|---|
| `change-wbtc-mints` (33 to 34 merchants) | 507 | 207 / 0 | 270 / 7 | 8 / 10 | 5 | 7 of 484 (1.4%, 95% interval 0.7 to 3.0%) |
| `change-wbtc-burns` (one custodian) | 503 | 243 / 2 | 145 / 15 | 17 / 52 | 29 | 17 of 405 (no rate: one entity) |

`change-wbtc-mints`: 7 of 484. `change-wbtc-burns`: 17 of 405.

- **Every error rests on the script-type signal.** All 24 wrong guesses at Medium or High say
  "only output with the inputs' script type (P2sh)": the sender spends P2SH coins, pays a P2SH
  address and keeps the rest at an address of another type (a wallet that moved its change to a
  newer address type). The two wrong High guesses add optimal change to it. Over all cases the
  script-type signal voted 432 times for the kept output and 92 times for the payment; address
  reuse (240 to 0) and round payment (773 to 0) never voted for the payment; optimal change 378
  to 7.
- **Low is where the conflicts are**, as designed: 25 right, 62 wrong. Low guesses are not used.
- **Coverage is high here** (889 of 1,010 cases got a usable guess), unlike ADR-0038's stored
  transactions: these senders pay round amounts and reuse addresses.
- No weight is changed (point 6). The finding for a later decision: script type alone (0.70,
  Medium) is the weakest of the signals that reach the level the engine uses, and it is wrong
  in a pattern (a custodian's or exchange's wallet migrating its address type); whether it
  should stand alone at Medium needs a set held out from this one.
- Left out by the rule: mints 162 of one output, 87 of more than two, 2 paying the address
  twice, 1 named twice; burns 2 of one output, 1 without a transaction id, 1 named twice, 1 not
  paying the request's address.

**Part B, `deposit-okx-tron`** (read 2026-12-20, in three runs of the builder, each up to its
own block): `deposit-okx-tron`: 10 of 110. Of the 150 addresses drawn, 40 never paid USDT out
(not decided); of the 110 that did, 100 were called a deposit address with labels off (70 High,
30 Medium) and 10 were not: 8 paid two to six addresses (the rule asks for one collecting
wallet; with labels on, ADR-0053's clause counts sweeps to several listed wallets of one
exchange), 2 paid one address and failed another condition. ADR-0053's held-out sample gave 113
of 122 with labels off: the same picture. "Verify facts" checked 111 of the 150 recordings and
contradicted none; 39 hold more than 60 transactions and were not checked (a keyless Tron
source takes about a second a transaction), which the row states.

## Consequences
- Change detection is no longer "not measured" for institutions' two-output payments. For an
  ordinary wallet it still is, and the "Not measured" table says what was looked at.
- The corpus grows by `wbtc.json.gz` (1.6 MB) and `okx-tron.json.gz` (0.8 MB); `MAX_BYTES` is 26 MiB.
- Deposit addresses on Tron leave the "Not measured" table.
- The builder's Ethereum reads need no key. cloudflare-eth.com is asked only by the corpus
  builder, never by the app (it is not one of the app's hosts, `docs/DATA_SOURCES.md`).
- The rows are not held out for long: any later change to a change signal that looks at these
  transactions is tuned on them, and the row must then say so, as the Wasabi row does.

## Alternatives considered
- **One row for both directions.** The custodian's wallet is one operator's practice and would
  supply most cases; kept apart so the merchants' row can be judged on its own entities.
- **Counting every case in n** (a missing guess as an error). A missing guess states nothing
  wrong; it is reported as coverage instead.
- **Transactions of more than two outputs**, taking every output not named by a request as
  kept. A custodian's batch can pay parties the contract does not name; left out.
