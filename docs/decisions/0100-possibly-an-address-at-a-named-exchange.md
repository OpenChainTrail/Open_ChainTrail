# 0100: Possibly an address at a named exchange: a busy wallet's own payments out, a note and never a stop; naming a busy wallet by everything it moves is rejected

**Status:** Accepted (2026-12-22) for the note on Tron (points 1 to 5). The rule first proposed
is rejected (see "The rule that was measured first").

## Context
Traces on Tron above all end at "Likely service (busy wallet)": a wallet with a thousand
movements or more that no label names. The free label sources are searched
(docs/LABEL_SOURCES.md), and what is left is what the ledger itself shows about such a
wallet. The proposal (issue 105): look at the counterparties of the busy wallet; where most
of what it moves goes to or comes from wallets that one label entity names, say "possibly"
that entity, Low, beside the trace, as ADR-0098 says a payout chain.

A name beside an end is read as the end's name whatever the word in front of it, so it was
measured before anything was built, on wallets whose holder a source states.

## The rule that was measured first
**Sample** (drawn and split in two halves by a hash of the address before anything was read):
every Tron address of the exchanges' own lists (`ex-binance`, `ex-bybit`, `ex-htx`,
`ex-bitstamp`, `ex-swissborg`, the GraphSense reserve packs, 80 drawn from `ex-okx`, the
Kraken payout wallet of `court-exchange-wallets`) and, as other parties' wallets, up to 12
addresses per entity from the sanctions packs, the court packs of defendant property and
case captions, the forfeiture notices, the public theft notes and the bridges' own wallets:
455 addresses. Each was read through the app's Tron reader (`examples/name_eval.rs`, a cache,
one client): its facts, and for a wallet that is no contract and has 1,000 movements or more
(the busy level, rule 14) the first page of its USDT history and its newest page. 312 were
not busy, 4 contracts, 3 not read; 136 busy wallets remain, 69 that an exchange lists and 67
of other parties. The wallet's own label was never looked at; every label of each
counterparty was.

**Rule** ("everything moved"): the one exchange whose labelled addresses (Medium or above,
deposit addresses included) hold half or more of everything on the first page, received and
paid out together.

| Half | Wallets exchanges list: named right / wrong / not named | Other parties' wallets: named / not named |
|---|---|---|
| Design | 22 / 0 / 17 | 0 / 38 |
| Held out | 12 / 0 / 18 | 4 / 25 |

The four named in the held-out half are wallets a sanctions list gives for a person, named
as Binance (2), OKX and Bybit. Two of them only *received* from the exchange's wallets: a
customer's withdrawals. In the design half the same picture stood just under the threshold
(a sanctioned fundraiser's wallet with 99% of what it received from six Binance wallets, at
49.7% of everything moved) and passed it on the newest page (three more named wrongly
there). Variants asked for two or more labelled counterparties, or used the newest page:
each named between 1 and 5 of the 29.

**Circularity.** The "right" names are weaker than they look: a reserve list's wallets fund
each other, so the label that is hidden and the label that names are rows of one file. The
rule finds that a listed wallet is listed; whether it would find an unlisted one is not
shown.

**Decision: rejected.** Who pays a wallet does not say whose it is on an account chain:
exchanges pay their customers from the wallets they list. No threshold separates the two
on this sample.

## What the sample did show
Seven of the 67 other-party wallets, and five of the 69 listed ones, paid out nine tenths or
more of everything on the page to wallets one exchange lists as its own (not to deposit
addresses: to its reserve and collecting wallets). That is the deposit-address pattern of
§4.1 from the other side, at addresses too busy for rule 15 to be reached (rule 14 ends the
key first). A second rule was fixed from it, and a second sample read that the first had
not touched.

## Decision
1. **The rule** (`ct_heuristics::pays_into`, exact text in TRACING.md §4.7): of the first
   page of the wallet's history of the asset, only payments out count; at least 3 went to
   wallets one exchange lists as its own (labels of category exchange at Medium or above,
   one entity, no role calling the address a deposit address), and what went elsewhere is at
   most a tenth of what was paid out. Payments received are not read.
2. **A note, never the end's name, never above Low.** `ct_service::pays_into` gives
   `AccountTraceView::pays_into`; the engine, the lead, its title "Likely service (busy
   wallet)", every amount and the headline's counts are unchanged. The words are "possibly an
   address at *E*" (a deposit address *E* gave a customer, or a wallet of its own), with the
   counts, the other reading (a person forwarding everything to their own account at *E*) and
   what to do: ask *E* first, since in every reading the money went there next.
3. **Where it is read and said.** A forward Tron trace only; the three largest busy ends that
   hold 5% or more; one page each through the trace's reader and cache. The page is not kept
   in the trace's record and "Verify facts" does not check it: it decides nothing in the
   result. Said under the Story's answer, at the end's details and in the reports beside the
   records request; the rule under `service.pays_into` in `ct_trace::rules` and the glossary.
4. **Only exchanges are named.** A sanctioned party, a bridge or any other category is never
   named this way: "ask them first" is advice about a business that keeps customer records.
5. **Measured** on a sample the rule was fixed before (2026-12-22; `tests/named_service.rs`
   recomputes every number here offline):

   | Wallets (Tron, USDT) | Read | Named as the source says | Named otherwise | Not named |
   |---|---|---|---|---|
   | Deposit addresses at Binance, OKX, KuCoin or Kraken that court orders and filings name | 27 | 26 | 0 | 1 |
   | A party's own wallets (defendant property in court records, public theft notes) | 40, 12 of them with three payments out or more | n/a | 0 | 40 |

   And on the first sample, which the rule was shaped on (seen, not held out): of 69 busy
   wallets exchanges list, 5 named, all rightly; of 67 other parties' busy wallets, 7 named.

**What these numbers do not carry.**
- 23 of the 27 deposit addresses are in `court-order-deposits`, which admits an address only
  where every payment of its newest page goes to the exchange's published wallets (ADR-0044,
  addendum of 2026-12-14). For them the row shows the oldest page agreeing with the newest;
  it is not an independent confirmation. The four that were not admitted that way: 3 named,
  1 not (two payments out).
- The 7 named among other parties' wallets are sanctioned persons' addresses with all of
  their 22 to 95 payments on the page (one: 81 of 84) going to one exchange's listed wallets.
  A sanctions list says whose funds an address holds, not where it is held, and lists do
  name deposit addresses at exchanges. They are counted neither right nor wrong. The note's
  words are true of them in either case; a name in place of "Likely service" would not be.
- `ex-okx` lists every OKX address that held 10,000 USDT or more, large customers' deposit
  addresses among them, so for OKX "a listed wallet" is weaker than for an exchange that
  lists its reserve wallets only. The rule asks for no number of distinct wallets, because
  Binance's deposit addresses forward to one.
- One exchange's practice fills each row, so no rate is stated (ADR-0035 B.3), and no row is
  added to "Measured error rates": the format there asks for an independent truth per case,
  which 4 of the 27 have.
- Ethereum and the rollups were not read for this rule. It is said on Tron only. Bitcoin was measured
  afterwards and nothing was built there: see "Bitcoin: measured, not built" below.

## Not decided here
- Ending a busy wallet as "Likely *E*: deposit address" (rule 15 with rule 21's name) by
  running the deposit check before the busy-wallet check. That is an engine change that
  moves ends and counts; it needs deposit addresses that are busy and whose holder a source
  states independently, in numbers.
- The busy wallets this does not reach: an exchange's hot wallet paying its customers, and
  every service that publishes nothing. They stay "Likely service (busy wallet)".

## Bitcoin: measured, not built

The same question on Bitcoin, where an address is paid by a transaction's inputs: can the labels of the
addresses that pay an unnamed busy address name its holder?

Sample: 570 addresses a label states the holder of, that label hidden: 311 wallets exchanges list themselves
and 259 addresses of other parties (sanctions lists, court records, theft notes). Each address's newest page
of 25 transactions was read once from mempool.space (570 requests); the 10,187 input addresses of the
transactions that pay them were looked up in the built-in labels (815 labelled). Split by hash into a design
half (275) and a held-out half (295); thresholds were set on the design half only.

| Rule | Half | Exchange wallets: right / wrong / not named | Other parties: named / not named |
|---|---|---|---|
| Who pays it: 10 or more distinct paying addresses one exchange's labels name, 9 in 10 of all named ones | design | 3 / 1 / 141 | 1 / 129 |
| | held-out | 4 / 0 / 162 | 0 / 129 |
| Swept into it: 3 or more transactions whose named inputs are all one exchange's and that pay 9/10 or more of their outputs to it, no such transaction from another exchange | design | 10 / 0 / 135 | 0 / 130 |
| | held-out | 9 / 0 / 157 | 0 / 129 |

- **Who pays it** is rejected for the reason the first Tron rule was: an address paid by many addresses of one
  exchange is, as often as not, that exchange's customer. Of 9 names 2 were wrong: another custodian's wallet
  named after the exchange it withdraws from (65 paying addresses), and a sanctioned company's address named
  after the exchange that paid it (97). Two more other-party addresses missed the threshold narrowly in the
  held-out half.
- **Swept into it** named 19 wallets, none wrongly, and none of 259 other parties' addresses. But 18 of the 19
  were named by the same exchange's own list that states their holder: one listed wallet paying another shows
  only that the list is consistent. One, in the held-out half, was named by a different source than its own
  list. That is no measurement of the case the note is for, an address no list names.

Nothing is said on Bitcoin from this. The engine already names a service where a trace's own sweep spends
into a labelled wallet (TRACING.md rule 21 and the deposit page rule, ADR-0045). A note from sweeps into an
unnamed busy address needs a sample whose truth does not come from the lists that do the naming (addresses
court records or the exchanges' own notices name, and that no list holds) before it is built.

The sample is `crates/ct-verify/tests/named_service/bitcoin.json.gz` (payer addresses as numbers, only their
labels kept); `tests/named_service.rs` recomputes both rules' counts from it.

## Consequences
- A Tron trace that ends at a much-used deposit address of an exchange that publishes its
  wallets now says, beside the end, which exchange to ask first, as a possibility.
- One request more per such end, three at most per trace, to the host the trace already
  reads.
- The note is not in a trace made before; tracing again gives it.
- The measurement used about 2,630 requests to TronGrid and Tronscan with the owner's keys,
  through the cache; the sample's pages are kept (`tests/named_service/tron.json.gz`, 158 kB)
  with every address no label names replaced by a number.

## Addendum (2026-12-22): Ethereum, and a wallet number after the name
The coordinator's go-ahead of 2026-12-22, after the owner asked for more names at the ends
of traces from sources we can build in. "Ethereum and the rollups were not read for this
rule" is replaced for Ethereum; the rollups are still not read.

**Sample**, drawn by a hash of the address before any was read: up to 40 addresses per
exchange whose Etherscan name tag has the word "deposit" (`etherscan-tags`: Binance 40,
Bitget 40, and 9 of seven more services, 8 of which turned out to be paying wallets with a
tag such as "Deposit Funder"; 89 read), and up to 12 per
entity of the sanctions packs, the court packs of defendant property and captions, the
notices and the public theft notes (78 read). Each was read through the app's Ethereum
reader (`examples/name_eval.rs`, which now takes `"chain": "ethereum"` and a `"token"`):
the first page of its ether history and the first page of its USDT history, busy or not.
After those, of 127 more addresses drawn (court-named deposit addresses, more other
parties, recipients of the short-trace set's sampled payments) only the busy ones were
read: 6. The rule and its numbers were those fixed on Tron. Labels are those built in on
2026-12-22, looked up again after the read; the address's own label was never looked at.

**Result** (`tests/named_service.rs` recomputes every number from
`tests/named_service/ethereum.json.gz`; the table is in TRACING.md §4.7):
- Tagged deposit addresses with three payments out or more: 62 pages (ether 52, USDT 10).
  Named as the tag says 30 (Bitget 22, Binance 8), named otherwise 0.
- Other parties' wallets with three payments out or more: 54 pages. Named 7: four addresses
  a sanctions list gives, every payment on the page to Binance's listed wallets. Counted
  neither right nor wrong, as on Tron.
- Busy recipients of sampled payments that no label names: 2 addresses, 1 named (Binance,
  every payment on both pages).
- No busy address whose holder a source states independently is a deposit address in this
  sample: the 8 busy tagged ones are exchanges' paying wallets, and none is named.

**Decisions.**
1. **A wallet number after the name is not part of the name**
   (`ct_heuristics::pays_into::without_wallet_number`). GraphSense's copy of Etherscan's
   exchange tags names wallets "Binance 14", "Binance 15"; the exchange's own list says
   "Binance". Compared letter for letter, a wallet with both labels counted as two
   exchanges' and so as nobody's, and none of the 8 Binance deposit addresses was named.
   Closing groups of white space and digits are left out before names are compared; a
   number inside a word stays. "Binance US" and "Binance" stay two. The Tron sample's counts
   are unchanged by this.
2. **The note is said on forward Ethereum traces too**, by the same rule, at the same busy
   ends, Low, never a stop, with the same words.
3. **On Ethereum only where a token other than WETH reached the end.** The app's reader
   takes a page of an ether history with every transaction's receipt and a check of the
   sent count by the nonce (ADR-0023). At a wallet that has sent 10,000 transactions one
   page took more than 3,500 requests in the measurement, minutes of waiting. A note that
   changes nothing in the result does not hold it up for that. A token page is two requests.
4. **No error rate is stated**, for the reason given above for Tron: two exchanges fill the
   named rows, and the busy ends where the note is said have no independent truth in the
   sample. What the sample carries is: no deposit address named as another exchange, and no
   address of another party named except those whose every payment goes to the exchange.

**What it adds.** Little, and that is said plainly: on Ethereum a deposit address is rarely
busy, and a trace goes on from a quiet one to the exchange's labelled wallet and ends at its
name anyway. The note speaks where a much-used address forwards tokens to one exchange: a
service or a person working through an account there.

**Cost of the measurement:** about 13,000 requests to Alchemy with the owner's key, through
a cache. The second part of the sample was cut to busy addresses, and then stopped, when
single ether pages turned out to cost thousands of requests each.

## Addendum of 2026-12-22: on Bitcoin, by the payments out

The Bitcoin section above measured the payments *into* an address and built nothing. The payments *out*,
the rule this record builds on Tron, had not been read on Bitcoin. They were now, because of what the
unnamed ends of the sampled short traces show: of the 11 busy Bitcoin addresses that payments of the listed
half end at without a name, one (99.6% of its payment) pays every output of its 11 latest spends, 39.7 of
39.8 BTC, into one wallet Binance publishes.

**Decision.** The note is said on a forward Bitcoin trace too, at the largest busy ends
(`service.busy_address`) as on Tron, with these differences (TRACING.md §4.7 has the exact rule):

- the newest page of the address's history is read, the one the sources give first, through the trace's
  provider; it is not among the trace's facts;
- a payment out is an output of a confirmed transaction that spends from the address, to an address the
  transaction does not spend from;
- only wallets of packs with the basis `entity_published` count as the exchange's listed wallets.

Low, "possibly", never the end's name, no lead or amount changed, both readings printed: as on Tron.

**Measured** on 849 addresses whose holder a built-in label states (568 an exchange's or a service's, from 9
packs; 281 other parties'), drawn per pack by SHA-256 of the address before any was read; one request each to
mempool.space, 3 seconds apart; no pack that names the address was counted among the labels of what it pays.

| Which wallets count | Exchange side: as the source says / otherwise / not named | Other parties named |
|---|---|---|
| Published by the exchange (built) | 70 / 0 / 498 | 4 of 281 |
| Every exchange label at Medium or above (not built) | 80 / 2 / 486 | 5 of 281 |

- The two named otherwise under the wider rule: a mining pool's address named after the exchange of the same
  company, and a court-named customer address at one lender named after another exchange it pays. Both came
  from third-party wallet sets, which hold customers' deposit addresses without saying so.
- What the 70 are worth: 39 are deposit addresses admitted to `court-order-deposits` by a ledger test of this
  kind, and 24 are in `cospend-published-wallets`, found by being spent together with a published wallet.
  Those 63 show the lists are consistent. Seven rest on neither: 4 of `court-exchange-wallets` and 3 of the
  court-named deposit addresses that were not admitted. That is a small independent sample, said as it is.
- The 4 other parties named are three addresses of sanctioned persons and one from a forfeiture record, each
  paying its page into Binance's or KuCoin's published wallets: accounts those persons held there, as far as
  the ledger shows. Not counted right or wrong; the note's second reading is theirs.

**What stops a wrong name.** A person cannot make an exchange's published wallet receive a sweep of their own
address except by paying it; paying the exchange's own collecting wallet directly, three times or more with
next to nothing going elsewhere, is what its deposit addresses and its own wallets do. The reading that
remains, a person's wallet forwarding to their account, is printed beside the note, and the thing to do is
the same: ask that exchange.

**Consequences.** One request more per busy end, three at most per trace, to a host the trace already reads.
The sample (99 kB) is `crates/ct-verify/tests/named_service/bitcoin-pays-into.json.gz`, paid addresses as
numbers. Tests: `ct-service/src/pays_into.rs` (`bitcoin_tests`), `ct-verify/tests/named_service.rs`.
