# 0053: Account deposit addresses: several collecting wallets, and the fee payer as a hint

**Status:** Accepted (2026-12-15, by the owner; proposed 2026-12-14).

## Context
The tracing firms' largest source of exchange labels is the deposit-address rule: a customer's
deposit address forwards everything to the exchange's collecting wallet, so one labelled
collector names every deposit address that sweeps into it (research notes of 2026-12-12 and
2026-12-14 in the project's `labelling-research/`). ChainTrail has had this rule on Ethereum and
Tron since the account engine began (TRACING.md §4.1, §4.5 rule 15), but it was never measured
against a list of real deposit addresses, and two of the firms' refinements were missing:

- **Exchanges sweep into several wallets and move to new ones.** TRM described in May 2026 how
  exchanges retire collecting wallets and replace them (HTX after its UK designation), so a
  blocklist of wallets goes stale. Rule 15 stopped at the first sign of a second recipient: a
  deposit address that swept to two of OKX's own listed wallets was "not a deposit address", and
  the funds were followed on into OKX as if a person held them.
- **The exchange pays its deposit addresses' fees.** A token deposit address must first receive
  the chain's coin to pay for the sweep; the exchange sends it. Rule 15 already used this when
  the collector itself paid (High), and printed any other payer's address without saying who it is.

OKX's monthly proof-of-reserves file states every OKX address, signed "I am an OKX address",
including about 472,000 Tron and 16,000 Ethereum customer deposit addresses (the rows under
10,000 USDT or USDC that `tools/import_exchanges.py` leaves out of `ex-okx`). That is a list of
real deposit addresses from the exchange itself, to measure the rule against.

## Decision
1. **Several collecting wallets** (rule 15 step 1b). With labels on, a deposit address may sweep
   to more than one wallet when every recipient whose label stops collects deposits, every such
   label names the same entity, and at most one recipient (`DEPOSIT_MAX_UNLABELLED_COLLECTORS`)
   has no stopping label. That unlabelled wallet counts only with two ties that do not depend on
   each other: it was paid wholly after (or wholly before) every labelled collector, never in
   between (a move, not a mix), and the deposit address's first native coin for fees came from
   one of the labelled collectors or from a wallet labelled the same entity. Its facts must show
   a busy service wallet. Then the lead is at most Medium, named from the first labelled
   collector, and its evidence says the unlabelled wallet is likely the service's newer (or
   earlier) collecting wallet. A native-coin key has no fee payer, so an unlabelled collector
   never counts there. Labels off: two recipients are still not a deposit address.
2. **The fee payer is a hint, never the name** (rule 15 step 5b). When the collector has no
   label of its own and the fee payer's label stops, the evidence names it; when that label is a
   custodial service, it adds "possibly a deposit address of X: not named, since a customer's
   own withdrawal from X pays a new wallet's first fee the same way". The title stays "Likely
   service: deposit address". A person who withdraws TRX from an exchange to start a wallet, and
   then pays everything to one busy wallet, looks exactly like this; a name would be a guess.
   The fee payer's label is looked up only then (a labelled collector already names the lead),
   so stored recordings that never asked for it still replay.
3. **No new heuristic id.** Both stay `account.deposit_address`; `ct_trace::rules` and the
   glossary describe them under it.
4. **Measured, held out** (below): `crates/ct-verify/examples/deposit_eval.rs` runs rule 15 alone
   (`ct_trace::account::deposit_probe`) through the app's own readers on a sample of OKX's
   deposit addresses and on perpetrators' addresses from the built-in packs; the sample lists
   and results stay in the project files, not the repository (ADR-0045's reason).
5. **The blind reference is not blind here**: the session that wrote the rule wrote its part of
   `tests/reference_account` (DISAGREEMENTS.md round 8). Six fixed cases and five mutations pin
   it; a second reader should redo steps 1b and 5b from the text.

## Measurements (2026-12-14)
Sample drawn once (fixed seed) from OKX's snapshot of 2026-11-01 before any result was seen;
read through the app's readers on 2026-12-14; "before" is rule 15 as it was, "after" with this
decision. A row is one address and asset (a key). Nothing was tuned on these sets: the rule has
no threshold of its own.

**OKX's own deposit addresses** (rows under 10,000 of the token; truth: OKX's signed list):

| Set | Sampled | Never paid out | History over the limit | Paid out | Deposit address, labels on: before | after | Labels off (both) |
|---|---|---|---|---|---|---|---|
| Tron, USDT | 150 | 27 | 1 | 122 | 113, all named OKX | 120, all named OKX | 113 |
| Ethereum, USDC | 100 | 87 | 0 | 13 | 12, all named OKX | 12 | 2 |

Tron: the 7 gained swept to two to six wallets, every one in OKX's own list (`ex-okx`); none
needed the unlabelled-collector clause. The 2 still missed: one made a payment that left more
than 1% behind, one swept 11 times to a listed OKX wallet but also made a partial payment. An
address that never paid out cannot be judged by any forwarding rule (most Ethereum USDC deposit
addresses in the list have not been swept yet). Labels off on Ethereum: OKX's USDC collectors
are mostly below the busy threshold by their counts, so the label is what decides there.
A further 24 OKX ether rows under 1 ETH were read and dropped from the measurement: they are
OKX's operating wallets (several with thousands of movements), not customers' deposit addresses.

**Perpetrators' addresses** (built-in packs, up to 40 addresses a pack and chain, each in the
chain's coin and in USDT; truth: the source ties the address to a perpetrator, not to a service):

| Set | Keys | Deposit address, before | after |
|---|---|---|---|
| Tron: court property, theft notes | 110 (55 addresses) | 0 | 0 |
| Ethereum: FBI notices, theft notes | 160 (80 addresses) | 0 | 0 |
| Ethereum: court property | 20 (10 addresses) | 3 keys (2 addresses) | 3 |
| Ethereum: attackers (DeFiHackLabs) | 80 (40 addresses) | 1 | 1 |

This decision changed no negative row. The four stops are rule 15 as it was. Two keys are one
court-property address whose every payment (3 of ether, 11 of USDT, from 9 senders) went to a
wallet in Binance's own reserve list: an account at Binance that the complaint names as
property, so the rule is right about what it is. One court-property address swept ether 3 times
to an unlabelled busy wallet, and one attacker's address paid USDT once, whole, to an unlabelled
busy wallet (its first ether came from Tornado Cash): "Likely service: deposit address" at High
and Medium, unresolved, since nothing says who holds the busy wallet. In the app these labelled
addresses are followed through by their label before rule 15 names them (rule 20). 5 Ethereum
addresses could not be read (the reader refused an incomplete or inconsistent history) and 5
histories were over the limit; they count in no column.

The unlabelled-collector clause and the fee-payer hint did not fire once on these samples: they
are pinned by tests and the reference only, not measured. That is why the first is capped at
Medium behind two ties and the second never names.

## Consequences
- With labels on, forward traces stop at more deposit addresses of labelled exchanges instead of
  following customers' funds into the exchange's wallets; the lead is named from the exchange's
  own label.
- One more label lookup per token deposit address whose collector has no label; nothing else is
  read that rule 15 did not read before, except the facts of an unlabelled second collector.
- The stored short traces and scenarios replay unchanged (no report differs).
- Open: naming from the fee payer stays a hint until a measured negative set exists (people who
  funded a wallet from an exchange and then paid one busy wallet); exchanges' gas wallets that no
  list names (scenario `021-deposit-token-forward`'s Binance deposit address was funded by an
  unlabelled wallet) would make the hint useful more often.
