# 0053: Account deposit addresses: several collecting wallets, and the fee payer as a hint

**Status:** Proposed (2026-12-14).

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
MEASUREMENTS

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
