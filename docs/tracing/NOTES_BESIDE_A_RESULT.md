# Notes beside a result, exactly

> **Part of [TRACING.md](../TRACING.md)**, which has the short version. This wording is the one the code follows. None of these changes a lead, an amount or an end of the trace.

### 4.6 Look-alike addresses (address poisoning)

Address poisoning puts a copy of an address a wallet uses into that wallet's history: an address
made to begin and end with the same characters sends it a tiny amount or a worthless token, and
the owner, copying "the address I paid last time" from the history, picks the copy. The check
(`ct_heuristics::lookalike`, ADR-0059) names such pairs. It changes no trace: no amount, lead or
stop depends on it.

- **What is compared.** Addresses of one form, after the part every address starts with: the 40
  hex digits of an Ethereum or rollup address after `0x`, without regard to capitals (they are
  only a checksum); a Tron address after its `T`, exactly. Bitcoin addresses are not compared.
- **Look-alikes.** Two different addresses that share at least their last `LOOKALIKE_MIN_END`
  (4) characters and, start and end together, at least `LOOKALIKE_MIN_SHARED_EVM` (7) on
  Ethereum and the rollups or `LOOKALIKE_MIN_SHARED_TRON` (4) on Tron. The numbers of shared
  characters are reported as counted. This is a **fact**: anyone can read the two addresses.
  Hex digits are cheap to match and four of them agree by chance about once in 65,000 pairs, so
  Ethereum asks for seven; a Tron address has 58 values a character and ends in a checksum, so
  copies there match the end and little else.
- **The page the Tron numbers were set on.** The address a 2025 seizure affidavit calls Target
  Property 36 (golden case, §7; the UI's recorded page) paid two addresses in USDT and within
  minutes received a few sun or a worthless token from eleven others. Three are named: the two
  that sent a worthless "USDT" of the payment's own digits share the first character and the
  last six with the address just paid, one more the last four. Six share only the last three
  and two fewer: they are not named, since three characters agree by chance about once in
  195,000 pairs and a busy wallet's page holds tens of thousands of pairs.
- **Among one wallet's movements.** The transfers read for a wallet are put in chain order
  (block, position of the transaction, position of the transfer) and each counterparty takes the
  place of its first movement. A counterparty that looks like the wallet itself is reported
  against the wallet; otherwise one that looks like a counterparty with an earlier place is
  reported against the earliest such one. Each later address is reported once. With it come, as
  facts read from the chain: the first movement of each of the two (transaction, time,
  direction, asset, amount) and how many transfers the history shows from the wallet to the later
  address, with the first.
- **The reading.** "Possibly address poisoning: the later address may be a copy made to be
  mistaken for the earlier one, so a payment to it may have been meant for the earlier one" is an
  **inference** (`address.lookalike`) and always Low, the level the app words as "possibly". Its
  evidence is the shared characters and the two dates. No confidence is added for dust amounts,
  for unofficial tokens or for the direction of the first movement: a token contract can write a
  transfer "from" a wallet that never signed it, so direction does not tell bait from payment.
- **Where it is shown.** On an address's page, for the movements listed on that page only. On an
  account trace that does not continue an earlier one, for the address the trace starts at: when
  one address paid it in the starting transaction, up to `SEED_LOOKALIKE_PAGES` (2) pages of that
  payer's most recent activity are read (not past the block the trace is taken as of) and the
  start is reported if it is the later address of a pair. The transactions the report names are
  read through the trace's recorder, so they are kept with the facts the trace read and checked
  by "Check secondary source" like every other transaction. If any of these reads fails nothing is shown.
- **What it does not establish.** Which of the two is the copy (the order is the order among the
  movements read: with only the later part of a history read, the copy can come first), who made
  it, or that a payment was a mistake; one owner can hold two similar addresses. Nothing shown
  never means no look-alike exists: a busy payer's two pages may not reach back far enough, and
  transfers that move nothing (a common bait on Ethereum) are not listed by the reader at all.

### 4.7 Possibly an address at a named exchange (a note, never a stop)
A trace that ends at a busy wallet (§4.5 rules 2 and 14; the engine's title "Likely service (busy
wallet)", shown as "Busy wallet, owner unknown", ADR-0138) says that many use it and not whose it is. Where an exchange publishes its wallets, one kind of busy wallet shows
where it belongs by its own payments: a deposit address the exchange gave a customer forwards
what it receives to the exchange's collecting wallets (§4.1; a much-used one passes the
busy-wallet level before the deposit check of rule 15 is reached), and a wallet of the
exchange's own that only moves funds among its wallets pays them too. A person who forwards
everything to their own account at the exchange gives the same picture, and the ledger does
not say whose account an address is. So the reading is **never a stop, never above Low and
never the end's name** (ADR-0100): the end stays a busy wallet, owner unknown, no lead,
amount or count changes, and the note is said beside the result with what was seen and the
other reading. What every reading has in common is what to do: the money went to that
exchange next, and its records say for whom.

**Only payments out are read.** Payments a wallet *received* from an exchange's wallets are
what every customer who withdraws from it shows; a rule that counted them named other
parties' wallets as the exchange (ADR-0100 has the numbers).

**Exact rule** (`ct_heuristics::pays_into`). Of one page of the wallet's history of one asset,
the *payments out* are the transfers from the wallet to another address of more than 0, in a
block at or before the as-of block. An address is **a listed wallet of exchange *E*** when,
of its labels of category exchange at Medium or above, there is at least one, all name the
same entity *E*, and none has a role that
contains "deposit address" in any letter case. An entity's name is compared without the
wallet number some sources put after it (`without_wallet_number`: white space around the
name left out, then every closing group of white space followed by digits, as long as
something is left; "Binance 14" and "Binance" are *Binance*, "Bit2C" and "365" stay as they
are), and it must not be empty; labels of other categories and Low labels are
not looked at. The wallet **pays into *E*** when at least `PAYS_INTO_MIN_PAYMENTS` (3)
payments out went to listed wallets of *E*, and the amount paid out less the amount paid to
them is at most the amount paid out ÷ `PAYS_INTO_ELSEWHERE_DIVISOR` (10), rounded down (so
payments to another exchange's wallets count as paid elsewhere, and at most one exchange can
be found). Amounts whose sum does not fit 128 bits name nothing.

**When it is said** (`ct_service::pays_into`): on a forward Tron or Ethereum trace (the
chains it was measured on; Bitcoin: below; no other chain is read), for the leads whose claim is `service.busy_wallet`,
taken together per address: the addresses whose leads hold at least
`PAYS_INTO_MIN_SHARE_PERCENT` (5%) of the traced amount (seed equivalents), the largest
first (ADR-0178: every one of them, not the three largest). For each, the first page of its history of the
asset of its largest lead is read through the trace's reader, as rule 2 reads a history's
first page (the oldest movements). On Ethereum the page is read only where that asset is a
token other than WETH: a page of a busy wallet's ether history asks the node about every
transaction on it (§8), minutes of requests, and a note that decides nothing does not hold
up a result for them. The page is not kept in the trace's record and "Verify
facts" does not check it; a page that cannot be read gives no note. The claim is an
inference (`service.pays_into`, Low) whose evidence gives the counts, both readings and that
nothing in the result was changed.

**Measured:** no rate is printed, because one exchange's practice dominates each set. The counts are in [MEASURED.md](MEASURED.md#47-on-tron-and-ethereum).

**On Bitcoin** (ADR-0100, addendum of 2026-12-22) the note is said by the payments *out* only, with two
differences. The page is the newest one of the address's history, the page the sources give first. A payment
out is an output of a confirmed transaction that spends from the address (in a block at or before the as-of
block), to an address that transaction does not spend from: what returns to the transaction's own inputs is
change. And an address paid is a listed wallet of exchange *E* only by labels of packs whose basis is
`entity_published`, the exchange's own list: the third-party wallet sets hold customers' deposit addresses
without calling them so, and counted, they gave two addresses another exchange's name. It is looked for at the
leads whose claim is `service.busy_address`, chosen as above by their amounts.

**Measured:** 70 of 568 services named, all as their source says. The counts are in [MEASURED.md](MEASURED.md#47-on-bitcoin).

Payments *into* a Bitcoin address name nothing (ADR-0100, "Bitcoin: measured, not built"): who pays an address
named 2 of 9 wrongly, after the exchange its holder withdrew from; sweeps into it named 19 rightly and none
wrongly, 18 of them by the same list that states their holder, which measures the list and not the rule.

### 4.8 A payment into THORChain: the network's record, and what the other chain shows (a note, never a step)

Bitcoin, Ethereum, Base and Tron, forward traces (ADR-0104). The trace ends at the network as
before. After it, for at most 4 payments of the trace into an address at which one of its leads
ends, largest traced part first, where the label data names the address as THORChain's or (on
Bitcoin) the paying transaction's `OP_RETURN` holds a swap instruction:

1. The network's own record of the payment is read from one of its nodes by the payment's
   transaction id. It is kept only if it is of that id, of the trace's coin, of the whole
   payment's amount (the network counts every coin in hundred-millionths) and, on Bitcoin, of
   the address paid. Found by its memo alone and unknown to the network: nothing is said.
2. Each payment out the record names on a chain this app reads is read from that chain: the
   transaction must have succeeded and pay the recorded address the recorded amount of the
   recorded coin. Then "the chain shows that payment" is a fact of that chain; on Bitcoin,
   whether its memo names the payment in is said too. Otherwise the note says the record alone,
   and why the chain was not read or how it differs.
3. What the record states is always worded as the network's statement. A payment out is what
   the network paid for the payment in, from pooled funds and in another coin: never the same
   coins, and no amount is added across chains.
4. "Continue on <chain>" starts a new forward trace at a payment out the chain shows, with the
   traced part of the payment in as the same part of the payment out, rounded down. A trace that
   has just finished starts up to two such traces by itself (and those of delivered bridge
   deposits, §4.4), largest lead first, each a trace of its own with its own accounting and facts
   check; a trace started this way starts none by itself.

The note is not in the trace's record and is not checked by "Check secondary source".

### 4.9 A payment into NEAR Intents: the ledger it settles on, and what the other chain shows (a note, never a step)

Bitcoin, Ethereum, the rollups and Tron, forward traces (ADR-0125). As in §4.8 the trace is not changed; the rule for
Bitcoin payouts that spend other customers' deposits is the engine's own (`label.change_address`, §2). For at most 4
payments of the trace, largest traced part first:

1. **Which payments.** One to an address whose coin went on into the service's wallet, or at which the trace names the
   service as the end. On Bitcoin also a coin at rest: at most 14 days old, at a `bc1q` address of 42 characters, and
   listed by the bridge's contract as held at an address made for a payment (up to 20 coins asked about, in one request).
2. **The credit.** NEAR's ledger is searched for credits of exactly that amount and coin to the service, from a minute
   before the payment (Bitcoin: ten minutes, and if nothing is found two hours, since a block may state a time ahead of
   the clock) to 24 hours after it. The credit whose own record names the payment's transaction, on Bitcoin its output,
   is the payment's. None: "does not show this payment credited". Two credits of one amount from one transaction, or more
   credits than are looked through: not known.
3. **What left for it.** The movements of the account credited are followed from the credit, over the coins it was given
   for, to the withdrawals. They are this payment's only while the account holds nothing but this payment in each of
   those coins, up to a thousandth of it. Otherwise "mixed with other money": no payout is named. A part given to another
   account inside the service for nothing is said, unless it is at most 5% and the rest left, which is a fee.
4. **The payment on the other chain.**
   - Bitcoin: the ledger names the transaction, which is read; what it pays the stated address is a fact of Bitcoin.
   - Ethereum, the rollups, Tron: the payments from the service's published wallet to the stated address, in the stated
     coin, in the 2 hours after the withdrawal. One fits if it is not above the stated amount and short of it by at most a
     tenth. The first that fits is taken, as an **inference** ("shows a payment that fits"), and only if the list is whole
     and no other fitting payment is as large or came within 10 minutes of it. Otherwise it is not known which.
   - An older Bitcoin bridge has no named transaction: the same search on the address's newest page, within 6 hours, if
     that page reaches back to the withdrawal.
5. **Words.** What the ledger states is "NEAR's public ledger says", the inference is never worded as "that payment", and a
   coin at rest that the service holds is said to be the service's, never as money that could be frozen there.
6. "Continue on <chain>" and carrying on by itself: as in §4.8, for a payment out that was read or that fits.

The note is not in the trace's record and is not checked by "Check secondary source".

### 4.10 A payment into FixedFloat or SideShift: the payment out possibly made for it (a note, never a step)

Bitcoin, Ethereum and Tron, forward traces (ADR-0134). These two services take one coin and pay out another,
often on another chain, and no ledger joins the two payments. The trace ends at the service as before. After
it, for at most `PAYOUT_MATCH_MAX_READS` (3) payments of the trace into the service, largest traced part first,
the service's own payments out are read and one is named where arithmetic singles it out. What is said is an
inference (`service.payout_match`, never above Medium), always "possibly" and with its chance; no lead, amount
or end changes, and the trace goes on there only when the person asks for it.

**The payment into the service** is the trace's start or a transfer it followed, in one of six coins (USDT on
Tron and Ethereum, USDC, ether, bitcoin, TRX), to an address *A* that then paid the same coin on to a wallet of
the service (seen in what the trace read), or that a label names as a deposit address of it, or whose
contract has the code of the service's deposit contracts (`account.deposit_code`, §4.1a; the note then says "likely
went into", because that end is itself an inference). A wallet of the service is the one it pays its customers from (`SwapService::pays_from`, a constant and not a label) or one a
label names. Its time is the block's; its amount the whole transfer's, not the traced part's.

**What is read**, by this app's readers of the three chains, at a time and never a history: the prices of the
deposit's minute from the ledgers themselves (ether and bitcoin from two Uniswap V3 pools against USDT, TRX from
SunSwap's; a dollar token is 1 dollar), then the service's payments out from `PAYOUT_MATCH_BEFORE` (60 seconds)
before the deposit to `PAYOUT_MATCH_AFTER` (20 minutes) after it, in bitcoin `PAYOUT_MATCH_AFTER_BITCOIN` (60
minutes); and only for the coins whose count can still decide something (`coins_to_count`) those of
`PAYOUT_MATCH_AROUND` (6 hours) before and after. Nothing is said before `PAYOUT_MATCH_WAIT_SECS` (65 minutes)
have passed, for a deposit worth less than `PAYOUT_MATCH_MIN_DOLLARS` (100), or from before the service's rates
are known (FixedFloat 1 August 2025, SideShift 1 January 2026).

**The chance** (`ct_heuristics::payout_match`). For each payment out in the time looked at, not in the deposit's
own coin, *r* is its worth with the network's fee added, as a part of the deposit's. Its score is

  score = likely(coin) × fit(*r*) × time(minutes) ÷ by chance

- *likely(coin)*: 0.6 times the coin's part of the service's payments out in six days of December 2026.
- *fit(r)*: 97% normal curves around the service's rates, 3% even between 0.96 and 1.01; 0 outside 0.90 to 1.08.
  FixedFloat: 85% around 0.9945 (0.0011 wide) and 15% around 0.9893 (0.0014), between two dollar tokens 0.9950
  and 0.9900 (0.00018); SideShift 0.9785 (0.0022), between dollar tokens 0.9808 (0.0006).
- *time*: how many of the service's payments come in that minute after a deposit; in bitcoin a wait of 14
  minutes on average.
- *by chance*: how many payments per minute and per unit of *r* the service makes in that coin within 0.02 of
  *r* = 0.9925 (0.004 between dollar tokens) at the other times read, plus 0.3 in all.

The chance of one is its score ÷ (0.4 + *likely* of every coin not read + the sum of all scores). The payment is
named where that is `PAYOUT_MATCH_CHANCE` (95%) or more, and the chance is shown rounded down, never above 99%.
A payment to one of the service's own addresses is never named.

**Measured:** at 95%, 172 of 174 known payments out of FixedFloat right. The counts are in [MEASURED.md](MEASURED.md#410-fixedfloat-and-sideshift).

### 4.11 A payment into SideShift in the service's own list of swaps (a note, never a step)

Bitcoin, Ethereum, its three rollups and Tron, forward traces (ADR-0143). SideShift publishes every swap it finishes with
both exact amounts and the time it was ordered, without an address or a transaction, for an hour or two. This project has
saved that list several times an hour since 2026-12-24 (ADR-0128). For a payment into SideShift (found as in §4.10; here
also in DAI on Ethereum and in ether and USDC on Arbitrum One, OP Mainnet and Base) the list is asked before the arithmetic
of §4.10:

1. **Only where nothing is missing.** The list must have been held without a hole from the payment's block to
   `PAYOUT_LISTED_DONE` (60 minutes) after it. Where it is not, or could not be read within ten seconds, §4.10 goes on;
   where it is still being saved and nothing is named, the note says when to look again.
2. **One swap of exactly the amount.** Of the swaps ordered from `PAYOUT_LISTED_BEFORE` (2 hours) before the block to
   `PAYOUT_LISTED_AFTER` (15 minutes) after it, those with the same coin on the same chain and the same amount to the last
   digit. On Tron a row may lie up to `PAYOUT_LISTED_TRON_OVER` (2 base units, 0.000002) above the payment: there the list
   counts what the address holds, SideShift leaves one unit behind whenever it empties one, and strangers send others. The
   note says the difference. Every row within it counts, the exact one too. Exactly one is taken. With two or more, or none, §4.10 goes on, and the note says which of these reasons kept
   the list from telling (also for a coin §4.10 does not know, where nothing else can be said).
3. **What came out** is what that row says: coin, network and amount. Where SideShift's wallet on that chain is known
   (Ethereum, the rollups, Tron), its payments of that coin are read from `PAYOUT_LISTED_CLOCKS` (60 seconds) before the
   deposit to `PAYOUT_LISTED_PAID_WITHIN` (2 hours) after it or after the order, and the payment is named where exactly one
   has exactly the listed amount. Otherwise the note says how many there were, or that it was not looked for.
4. **The list also corrects §4.10.** A payment out that arithmetic singles out is not named where the list gives it another
   payment in.

The row is SideShift's statement and the payment out a fact of its chain; that they belong to this payment is an inference
(`service.payout_listed`, Medium, "possibly"), never a lead, an amount or an end, and followed only when the person asks.

### 4.12 A payment into Bridgers, or out of it: the payment's own note, and what the other chain shows (a note, never a step)

Bitcoin traces, forward and backward (ADR-0147). Bridgers, a swap service, takes bitcoin at two addresses and pays it from
a third (`ct_core::bridgers`). Each payment in says in its `OP_RETURN` output `‹id›:to:‹coin›:‹address›`, what to pay and to whom; each payment
out says `from:‹amount›‹coin›:‹address›`, what was paid in for it and by whom. The id comes again and again and is never used.

1. **Which payments.** Forward, the trace's start or a transfer it followed, to one of the two addresses; backward, a payment out of the
   third, not its change. Only with a note of that direction whose address can be one on its chain, at most four, the largest first. Without such a note nothing is said.
2. **Which coins.** USDT on Tron and USDT, USDC and ether on Ethereum: only those were tested. For any other the note is
   shown with the reason why nothing was looked for.
3. **Forward.** The payments of that coin from Bridgers' wallet on that chain to the note's address, from `BRIDGERS_BEFORE` (1 hour) before the time of
   the Bitcoin payment's block to `BRIDGERS_AFTER` (3 hours) after it, are read. One fits where it is worth at most 10% less
   (`BRIDGERS_LESS_PER_MILLE`) and 2.5% more (`BRIDGERS_MORE_PER_MILLE`) than the bitcoin was in that block's minute. The
   price is the one of §4.10; USDT and USDC count as one dollar. Until the three hours are over, a single one from before the block is not taken: it may be an earlier swap's.
4. **Backward.** The payments of that coin **from** the note's address, from `BRIDGERS_BACK_BEFORE` (6 hours) before that time to `BRIDGERS_BACK_AFTER` (10 minutes) after
   it. One fits where it is the note's amount to one part in `BRIDGERS_BACK_PART` (10,000).
5. **Exactly one that fits is named**, and its transaction read to confirm it. With none, several, or a list that could not be read whole, the note says so and names none.

That the payment carries the note is a fact of the Bitcoin ledger, what the note says its writer's word, the payment on the other chain a
fact there. That it is the one meant is an inference and said as one. No lead, amount or end changes. A forward trace that has
just finished goes on there by itself (ADR-0104); the way back starts only when it is pressed.

**Measured:** 113 of 115 payments out right backward. The counts are in [MEASURED.md](MEASURED.md#412-bridgers).

**Since the evening of 24 December 2026** all three addresses are silent, and for the eleven payments tried from 15:43 UTC that day on, no payout by the known wallets exists.

**On Tron** (ADR-0177), forward only. A payment into Bridgers' contract `TPwezUWp…` writes an event, `Swap` (a token) or `SwapEth` (TRX):
the coin wanted, the address, the amount paid in and the least to be paid out.

1. **Which payments.** The trace's start or a transfer it followed, to that contract, at most four, the largest first. The order is the one event of the
   transaction with this coin and exactly this amount; with none, or two alike, the note says that no order was found.
2. **Which coins.** As above: USDT on Tron and USDT, USDC and ether on Ethereum. Any other is shown with the reason why nothing was looked for.
3. **The payment out.** Payments of that coin to the order's address from the service's known wallets (`bridgers_order_payers`; on Tron the contract itself is
   one), from the time of the payment's block to `BRIDGERS_ORDER_AFTER` (3 hours) after it. One fits where it is at most 10% under
   (`BRIDGERS_ORDER_UNDER_PER_MILLE`) and 3% over (`BRIDGERS_ORDER_OVER_PER_MILLE`) the least amount the order states. No price is used.
4. **Exactly one that fits is named**, as in step 5 above, and one payment out is never named for two orders of a trace.

The event is a fact of Tron's ledger. The rest is said as above. The contract has taken no swap since 22 October 2026.

### 4.13 Possibly a deposit address, by who pays its fees (a note, never a stop)

A new account on Tron holds no TRX and cannot pay for a transaction. A company that gives its
customers deposit addresses therefore lends them energy, from a wallet of its own. Where that
wallet lends to one company's addresses and to nobody else's, an address it lent to is possibly
that company's too, **even before the money on it is moved on** (ADR-0150). Until then rule 15
sees nothing: it needs the sweep.

**The list** (`data/labels/list-035.toml`). A lender is
on it when, over all periods of blocks read together (39 periods, June 2023 to December 2026),
at least 95% of the addresses it lent to that pay USDT paid that company's wallets and nobody
else's. A row holds the wallet, its first and last day, the periods and the addresses, and **no
name**: the company is the one the lender's own labels name, all of them at Medium or above
naming one company (a wallet number after the name left out, §4.7). A lender without such a
label says nothing, so a name taken back by a later label takes the note along. Wallets that
send TRX for the fee instead are not on the list: an exchange's paying wallet sends TRX to
strangers too, and that looks the same on one page.

**Exact rule** (`ct_heuristics::fee_payer`). Of the newest page of the address's transactions
(at most 200, blocks after the as-of block left out), the *loans* are the
`DelegateResourceContract` transactions that succeeded, name the address as receiver and come
from a listed lender, not more than `FEE_LENDER_GRACE_DAYS` (180) days before its first or after
its last day. The *payees* are the addresses it paid USDT by a plain transfer of more than 0
that succeeded. The note is given when there is a loan, and

- all loans are by lenders of one company;
- no payee has a label that names another company;
- there are at most `FEE_PAYER_MAX_PAYEES` (10) payees: more is a paying wallet.

The confidence is High where the lender was seen in at least `FEE_LENDER_HIGH_PERIODS` (2)
periods, else Medium, and never above the lender's own label; of several loans the surest
counts. A loan by a wallet that is not on the list (a market) neither helps nor harms.

**When it is said** (`ct_service::fee_payer`): on a forward Tron trace, for the leads at an
address without any label whose category is none or "unknown service", that are not burned and
not at another start, taken together per address: those that hold at least
`FEE_PAYER_MIN_SHARE_PERCENT` (5%) of the traced amount, the largest first, one request
each (ADR-0178). Where rule 15 or a label names the end, that name
stands and nothing is read. Where §4.7 names another exchange for the same address, this note is
dropped; where it names the same one, this note stands alone. A page that cannot be read gives
no note, and **silence is no finding**: the lender may only be missing from the list.

The claim is an inference (`service.fee_payer`), worded "possibly a deposit address of …". Where
the lender's label is a payment processor's or a wallet service's, it is "possibly a payment
address run with …": the shop behind it is not known. No lead, amount or end changes. The loan is
kept with the trace's facts (`AccountRecording::fee_loans`), and "Check secondary source" reads the
transaction again: the lender, the receiver (both against the raw bytes) and that it took effect.
"Same lender" is no sign that two addresses have one owner, and "Are these wallets connected?"
does not use it.

**Measured:** 299,472 addresses named right, 38 otherwise. The counts are in [MEASURED.md](MEASURED.md#413-by-who-pays-the-fees).

### 4.14 A payment into Relay: the number both chains carry (a note, never a step)

Ethereum, Arbitrum One, OP Mainnet and Base, forward traces (ADR-0180). Relay takes payments at one contract, `0x4cd00e38…`, the same address on every chain
(`ct_core::RELAY_DEPOSITORY`).

1. **Which payments.** The trace's start or a transfer it followed, to that contract, at most four, the largest traced part first. The contract writes one of two events for
   each: who paid, the token (none for ether), the amount and a number of 32 bytes. The record is the one event of the transaction with this coin and exactly this amount;
   with none, or two alike, the note says so and names nothing. A number with fewer than nine different digits, or eight zeros in a row, is none.
2. **The payment out** is the transaction whose call data ends with that number, the payment in itself left out. It is looked for on all four chains at once, and the first
   that shows it is taken:
   - first among the transactions that paid the payer's own address, from `RELAY_OWN_BEFORE` (60 seconds) before the time of the payment's block to `RELAY_OWN_AFTER` (10 minutes) after it;
   - then among all transactions of the seconds around it: from `RELAY_BEFORE_ETHEREUM` (10) before a payment made on Ethereum, `RELAY_BEFORE_ROLLUP` (2) before one made
     on a rollup and 0 on the payment's own chain, to `RELAY_AFTER_ETHEREUM` (36) after it where Ethereum is on either side and `RELAY_AFTER_ROLLUP` (6) otherwise.
3. **Whom it paid** is the address that only gained in that transaction, its sender left out. Where several did (a pool's fee), it is the payer's own address if it is among
   them; otherwise the transaction is named and no recipient. Of a token and ether together, the token is said as what was paid out.
4. With no such transaction, two on one chain, or a chain that could not be read, the note says so and names none.

That the transaction answers this payment is a fact of both ledgers: no amount and no time decides it. What is paid out is Relay's own money, not the same coins, and who holds
the address paid is not known. No lead, amount or end changes; the trace carries on there by itself (ADR-0104). "Check secondary source" reads the event and the call data
again from the second source on each chain.

**Measured:** 17,345 payments with a payment out on another chain, never two for one. The counts are in [MEASURED.md](MEASURED.md#414-relay).

### 4.15 Likely moved on to the payer's own address on another chain (a note, never a step)

Payments out of Ethereum, Arbitrum One and Base, forward traces (ADR-0184). One key holds the same address on all of them and on OP Mainnet, so what it got is read on all
four. A payment that leaves OP Mainnet is not followed: that direction is not measured. BNB Chain, Polygon, Avalanche, Linea, Unichain and Scroll are read for this one question only: no trace
starts or goes on there.

1. **Which ends.** An endpoint without a label, or labelled as a bridge, exchange contract (DEX), DeFi contract, swap service, payment processor or unknown service; not where
   the bridge's own record was decoded, nor where another note already shows the payment out. At most four, the largest first, each by its largest payment in.
2. **The payment** is what the sender of that transaction gave away for good: one coin of known worth, at most 2% of it back, and nothing else gained. Ether beside a token is
   the fee. It must be the coin the trace followed and worth `OWN_ADDRESS_MIN_DOLLARS` ($50) or more. Coins of known worth are ether, bitcoin and dollar coins, each by its
   contract on a fixed list (`ct_heuristics::own_address`; `own_address/further.rs` for the last six).
3. **The receipts** are what the sender's own address got in those coins on the other chains, `OWN_ADDRESS_AROUND` (3,660 seconds) either side, where the
   worth is `OWN_ADDRESS_LEAST` to `OWN_ADDRESS_MOST` (80% to 110%) of the payment's: in coins where both are the same kind, else at the prices of that time. One brought by the
   address's own transaction is left out. With more than 12 on a chain, nothing is said.
   Ether paid by a contract is in no list on Arbitrum One, OP Mainnet, Linea, Unichain and Scroll: for a payment in ether that the lists of all chains leave unanswered, the address's balance there is read at 15 moments from
   16 seconds before to 30 minutes after it. Where it rises by that much, the one transaction of the block whose events name the address is the receipt.
4. **The chance.** Each receipt from `OWN_ADDRESS_BEFORE` (30 seconds) before to `OWN_ADDRESS_AFTER` (one hour) after the payment has odds from a built-in table, by whether it is the same kind
   of coin, the part that arrived, the time, the sum, and how many other such receipts there are. The chance of the best is its odds over one plus the odds of all.
5. **What is said.** From `OWN_ADDRESS_LIKELY` (95%) "likely" (Medium), from `OWN_ADDRESS_POSSIBLY` (80%) "possibly" (Low), with the chance; below it nothing. A receipt
   that answers two payments of the trace is named for neither. A chain that could not be read is said in the note.

No lead, amount or end changes. A "likely" one carries on there by itself as a trace of its own (ADR-0104), a "possibly" only when asked. It is not among the facts
"Check secondary source" checks.

**Measured:** "likely" 9,224 right and 18 wrong on four unseen days. The counts are in [MEASURED.md](MEASURED.md#415-the-payers-own-address).

### 4.16 Whose customer's deposit address an account likely is (on its page)
Asked by the address page for an account on Ethereum, Arbitrum One, Base or Tron that has no label, no name by its code (§4.1a) and none by its key (§3.7). A label of the address itself is
never looked at. Nothing is asked on Optimism: it was not measured there.

1. **Read:** its newest `WHOSE_PAYMENTS_READ` (1,000) payments each way, of ether and the official USDT and USDC only (on Arbitrum One Tether's USDT, which traces there do not
   follow): coins anyone made can't fill the list. Ether paid by contracts is among them where the source lists it. Where one way holds more, both are looked at from the block after the
   one the shorter list ends in. What came in a block came before what left in it. A payment to itself is left out.
2. **A service's own wallet** is an address whose labels of Medium or more are all of an exchange, swap service, payment processor, wallet service or gambling
   site, all name that one, and none of which calls it a deposit address or a bridge ("wallet that empties ..." and "treasury ..." are the service's). Names are compared without
   what lists add: a wallet number, a part in brackets, a part after a colon, ".com", ".io", ".net" or ".org" at the end. A wallet with only Low labels counts beside a sure one of the same name.
   A swap service's wallet, or one that is one of two companies' ("X or Y"), is paid by people from their own wallets too: it counts only where deposit addresses alone pay it (point 6) or its
   label says that it collects customers' deposits.
3. **The service** is that of the first payment out to such a wallet; where none is, that of the first to a wallet with only Low labels (point 9). Something must have come in from somebody else.
4. **Of each coin paid out,** at least `WHOSE_TO_SERVICE_PERCENT` (99%) went to the service's wallets. What was paid out is at least `WHOSE_PASSED_ON_PERCENT` (90%)
   of what came in before the coin's last payment out; of ether `SWEEP_RESERVE_MOST` (0.05) may stay instead, and ether the service itself sent is left out: it is for fees.
5. **A coin that came in before the last payment of any coin and was never paid out** is at most `WHOSE_LEFT_DOLLARS` ($100), or `SWEEP_RESERVE_MOST` of ether; or any
   sum, once `WHOSE_PAYMENTS_DESPITE_STUCK` (3) payments went to the service: a coin it does not take stays where it is.
6. **Said:** "Likely" (Medium) from `WHOSE_LIKELY_PAYMENTS` (2) payments to the service, or with one into a wallet only deposit addresses pay
   (`data/paid-by-deposit-addresses.toml`: in one week 100 payers or more, 99% or more of which paid nobody else); "Possibly" (Low) with any other one.
7. **A contract** gets a name only where its code is one of `WHOSE_FORWARDERS`: it can only hand on to the wallet it was made for, and one payment is enough. Any other
   address that never signed a transaction itself gets none.
8. **Other tokens,** where points 3 to 5 name no service surely: the newest 1,000 payments of tokens whose contract the address called itself (of its newest 1,000 transactions, `WHOSE_TOKENS_ASKED` (50)
   contracts at most). They have no known worth and are counted. "Likely" where `WHOSE_TOKEN_PAYMENTS` (2) or more and 99% of all went to one service's wallets; or
   `WHOSE_TOKEN_PAYMENTS_MANY` (10) or more, `WHOSE_TOKEN_MANY_PERCENT` (40%) of all, and none to another named service. Of ether and dollars no more than point 5's small sums may have gone elsewhere.
9. **Wallets with only Low labels** give at most "Possibly", by points 3 to 5 without the 3 payments, and only after point 8.
10. **An address that pays more than `WHOSE_WALLETS_PAID_MOST` (7) wallets** of the service, or got `WHOSE_FROM_SERVICE_PERCENT` (10%) or more of its dollars and ether from them, may be the service's own as well: "Likely an address of X".
11. **On Tron** USDT alone is read, `WHOSE_PAYMENTS_READ_TRON` (200) payments each way; points 7 and 8 are not asked. Deposit addresses there get TRX or energy from others for their fees, and
    a service may move their coins with a contract of its own.

It is not the deposit check of a trace (§4.1): that replays whole histories to the last unit, which takes minutes at a busy address. What was measured is in
[MEASURED.md](MEASURED.md).

### 4.17 Whose own wallet an account likely is (on its page)
Asked where §4.16 gives no answer, on the same page, on Ethereum, Arbitrum One and Base only. A label of the address itself is never looked at. "A company's own wallet" is §4.16's point 2, by
a label of Medium or more. Left out are swap services' wallets, which trade at exchanges and which people pay from their own wallets, and wallets labelled as one of two companies' ("X or Y").

1. **Read:** the newest `OWN_PAYMENTS_READ` (1,000) payments to it and as many from it, of ether and the official USDT and USDC. Ether paid by a contract is not listed.
   An address that paid nobody, or never signed a transaction itself (a contract), gets no answer.
2. **Payers:** the addresses that paid it `OWN_LEAST_DOLLARS` ($10) or `OWN_LEAST_WEI` (0.003 ETH) or more. From `OWN_PAYERS_LEAST` (10) on, `OWN_PAYERS_ASKED` (16) of them, spread over the
   list from the newest on, are asked what else they paid: `OWN_PAYER_PAYMENTS` (100) newest payments each. A payer that is a company's own wallet is left out.
3. **By its payers:** of those that paid `OWN_PAYER_PAYS_MOST` (3) addresses at most, as a deposit address does, `OWN_PAYERS_AGREE` (2) or more also paid own wallets of one
   company, and that company has `OWN_ONE_COMPANY_PERCENT` (90%) of all such payers, each counted once for every company it paid.
4. **By its own payments:** to one exchange's own wallets went `OWN_TO_EXCHANGE_DOLLARS` ($1,000) or more, `OWN_TO_EXCHANGE_PERCENT` (5%) or more of all it paid by worth, and 90% or more
   of what it paid to any company's. And either the same exchange pays it, with the same $1,000 and 90%, or two of the exchange's wallets are among `OWN_RECIPIENTS_LEAST` (20) addresses or
   more that it paid. Ether is weighed at `OWN_ETHER_DOLLARS` ($3,000), whatever the day.
5. **Said:** "Likely a wallet of X" (Medium), by either sign. Where only its own payments say it and they all go to one address, "Likely an address of X": a customer's deposit address
   that only X itself paid into looks the same. Where the signs name two companies nothing is said.

What was measured is in [MEASURED.md](MEASURED.md).
