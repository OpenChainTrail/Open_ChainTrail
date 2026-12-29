# Ethereum and Tron rules, exactly

> **Part of [TRACING.md](../TRACING.md)**, which has the short version. This wording is the one the code follows. The step by step version is [EXACT_RULES_ACCOUNTS.md](EXACT_RULES_ACCOUNTS.md).

## 4. Ethereum and Tron (account) heuristics

Arbitrum One, OP Mainnet and Base (ADR-0026) are traced like Ethereum, with the limit in §8
on Arbitrum and OP Mainnet ether. On OP Stack chains a deposit from Ethereum credits its
sender with the ether it brings (shown as a transfer from the zero address, numbered before
the transaction's own); traced back, it ends as "Brought from Ethereum", a fact.

How account traces work is decided in ADR-0012; in short (implemented in
`crates/ct-trace/src/account`):

- **Timeline replay.** For every address and asset the trace reaches, the address's history
  of that asset is read oldest first (with the fees it paid, for the native coin) and
  replayed with the traced inflows marked. Each outgoing transfer and fee is split into a
  traced and an untraced part under the trace's allocation rule (§5). When more traced
  funds reach an address already replayed, it is replayed again and only the increase on
  each outflow is followed.
- **Facts and allocations.** An amount moved from an address that held only traced funds of
  that asset is an on-chain fact; once it also held other funds (or the history needed a
  credit it does not show, such as staking withdrawals), amounts are allocations (Medium)
  and the lead says where the mixing happened. Every lead, flow and graph edge also carries
  the part of its amount that is traced funds **whatever the rule** (`certain`, §5): when
  only dust was mixed in (address poisoning), that is the whole amount and the amount is a
  fact again. An amount is a fact only when all of it is `certain`: FIFO, say, may have paid
  fees with the other funds and so hold only traced funds when the address pays, but another
  rule would have kept other funds for that payment, so its amount is FIFO's allocation.
- **Endpoints.** Labels that stop (§2); contracts (funds sent to a contract are pooled:
  "Sent to a contract", named from labels or the verified contract name; one whose code a service
  makes its customers' deposit addresses with is that deposit address, §4.1a), except
  smart-contract wallets, which hold their owners' funds like a plain address and are
  followed through (Safe multisigs: on Ethereum by the hash of their code, identical for
  every proxy a Safe factory creates, `SAFE_PROXY_CODE_HASHES`, ADR-0024; a name alone
  from verified source is not enough, a v1.1.1 proxy's source calls it `Proxy`; on Tron by the
  explorer's contract name `GnosisSafeProxy` or `SafeProxy`, `CONTRACT_WALLET_NAMES`); busy addresses
  (1,000+ transactions or token transfers: Medium, 10,000+: High, `ACCOUNT_SERVICE_*`; or a
  history longer than the trace's history limit); deposit addresses (§4.1). Perpetrators'
  and persons' wallets are followed; one whose history is longer than the limit is "not
  followed" with that reason, like the start address, never a "likely service" (its label says
  whose it is). Backward, tokens issued by the zero address (Tron:
  its "black hole" address) end as "Newly issued", and credits the history does not show as
  "Credited without a transfer". Forward, funds sent to the zero address are "Destroyed"
  (burned; a fact). The address a trace starts at is followed whatever its label (it was
  chosen), unless it is a contract other than a contract wallet: then it ends there like any
  contract, as its label's endpoint when that label stops (a bridge: its record of the
  starting transfer is read, §4.4). The zero address is recognised before labels (a label on
  it would hide every mint and burn).
- **Same transfer, two sources.** A transfer is recognised by its transaction, block, index
  within it and the address on its other side, not by its position in the block: token
  transfer lists (TronGrid's, and Ethereum's token and WETH histories) do not say where a
  transaction sits in its block, while the transaction lookup does; and TronGrid's TRC-20 lists
  number each address's own transfers in a transaction, so two senders' payments to one address
  can both be index 0 in their senders' histories. Tron sources also number one transaction's
  transfers differently (TronGrid's lookups number event logs, its TRC-20 lists an address's own
  transfers; Tronscan uses its own order): a seed transfer (numbered by the lookup) and a
  transfer reached from a history are the same transfer also when their indexes differ, if
  their transaction, block, other side and amount agree. In a history, a transfer whose index
  differs is found by its transaction, other side and amount, and each is found once: two
  payments in one transaction are never taken for the same one (§4.5 rules 5 and 10, ADR-0175). The same transfer reached twice (by two routes, or as a seed
  transfer and again from a history) is one traced inflow forward and one traced outflow
  backward, and carries at most the transfer's amount; its seed equivalent can be more (a seed
  transaction that pays the same funds to the seed address twice counts them twice).
- **Order within a Tron block.** Tron sources do not give the order of transactions in a
  block, so within one block incoming transfers are taken to come first, then fees, then
  outgoing transfers (an address cannot spend what it has not received). Ethereum
  histories are in exact chain order: native histories carry each transaction's position in
  its block, and token and WETH histories number their rows by log index, which runs through
  the whole block (their transaction position is 0), so block and log index alone are chain
  order. Two transfers of different transactions can therefore share a position only on
  Tron, where every transaction of a block is at position 0: a transfer is always known by its
  transaction too.
- **Route order.** Traced funds reached an address after every transaction their route went
  through. Where a Tron block's order would let them pay for a transaction they already went
  through (A pays B, and B pays A back in the same block), the route's order wins: they are
  replayed after the address's own movements in that transaction (§4.5, "Route order"). On
  Ethereum the chain order already says so. Within one transaction this is not done (§8).
- **Swaps** (§4.3) continue in the asset received.
- **Accounting.** Every lead says how much of the seed amount it stands for
  (`seed_equivalent`, equal to its amount unless swapped, or the same funds reached it twice):
  leads + fees + small branches = the traced amount + `over_allocated`, exactly, except under
  Poison (its amounts are upper bounds, and its seed equivalents can add up to more than the
  traced amount too). `over_allocated` is what addresses sent on beyond what their traced
  inflows carry in the end: a replay correction that cannot be taken back (§4.5, rules 7 and
  9). It is 0 unless a later replay moved traced funds away from a payment already followed.
- **Limits.** Max hops (transfers from the seed), max addresses (histories read; also 8
  work steps per address, `REPLAYS_PER_ADDRESS`) and the history limit per address (default
  2,000 movements). A Tron token history a source shows in one request to be longer (it lists a
  transfer after the 2,100 newest) is not read: the same stop, minutes sooner, and "Verify facts"
  counts the transfers at another source (ADR-0118). At the address paid, or one followed by its label, a token history past the
  limit is followed as far as it was read where the traced funds had left again by then (ADR-0158, §4.5 rule 4c); where a source shows
  in one request that more transfers than that came before the payment, it stops at once.
- **Exact rules.** §4.5 states every rule needed to reproduce an account trace's report
  exactly (ADR-0035 A.8), with the allocation rules' arithmetic in §5.1 and the claims in §6.

### 4.1 Deposit-address detection
Exchanges give each customer a deposit address that forwards (sweeps) everything to a
hot wallet shortly after receiving it. An address that receives from outside and forwards
its full balance to the same high-volume wallet is a deposit address; the destination
is the exchange's hot wallet.
Reference: Victor, *Address Clustering Heuristics for Ethereum*, FC 2020.

Implemented (`ct_heuristics::account::deposit_pattern`): every payment the address made in
the asset went to one wallet and left at most 1% of the payment behind
(`SWEEP_LEFTOVER_PER_MILLE`); it received from at least one other address; and the common
destination is a custodial service by label (exchange, token issuer, swap service, payment
processor, wallet service, gambling, darknet market, sanctioned, unidentified service) or
busy and not a contract. A wallet that always pays the same DEX pool, bridge, DeFi protocol
or mixer is swapping or bridging, not depositing (its swaps are decoded, §4.3). Medium; High with 3+ sweeps from 2+
senders, or when a token deposit address got its first native coin (to pay the sweep's fee)
from the collecting wallet itself (gas funding, §4.2; the funder is listed as evidence
either way). The lead is at the deposit address, named from the destination's label when it
has one ("Likely Exchange X: deposit address").

**Ether left for later fees (ADR-0173).** Several exchanges do not empty a deposit address of ether: their sweep leaves a
round sum there, exact to the last wei (Binance mostly 0.002 ETH), often more than 1% of the deposit. On Ethereum, where
the wallet paid is labelled, a payment that leaves a whole number of ten-thousandths of an ether (`SWEEP_RESERVE_STEP`), at
most 0.05 (`SWEEP_RESERVE_MOST`), counts as a sweep too, if at least one payment did so with a sum that is not round itself:
a person types round sums, and does not work out the one that leaves a round rest. Medium at most, and the evidence says what
was left.

Two refinements (ADR-0053), with labels only. **Several collecting wallets:** exchanges move
to new hot wallets and collect into more than one, so a deposit address may sweep to several
wallets when every labelled one names the same service and at most
one has no label (`DEPOSIT_MAX_UNLABELLED_COLLECTORS`). That unlabelled one counts only when it
is busy, was paid wholly after (or wholly before) every labelled one, and the service paid the
token deposit address's first native coin for fees: two independent ties. Then at most Medium,
and the evidence says the unlabelled wallet is likely the service's newer (earlier) collecting
wallet. **The fee payer:** when only the address that paid the first native coin is labelled,
its label is shown in the evidence as a possibility ("possibly a deposit address of X"), never
as the lead's name, since a customer's own withdrawal from X pays a new wallet's first fee the
same way. Measured on OKX's own list of its deposit addresses (ADR-0053).

### 4.1a Deposit contracts known by their code
Many services give each customer a small contract on Ethereum as their deposit address, and make all of
them with one code: byte for byte the same, up to millions of times. Such a contract pools nobody's funds.
What it receives is one customer's, and it pays that on to a wallet of the service.

ChainTrail has a list of such codes (`data/labels/list-033.toml`, ADR-0127): for each the hash of the
code, how many contracts hold it, how many of them were seen paying, and the wallet most of them paid. A code
is on the list when at least 5 contracts with it were seen paying (`DEPOSIT_CODE_MIN_PAYING`) and at least 95% of
those paid wallets labelled as one service (`DEPOSIT_CODE_SAME_SERVICE_PERCENT`), or, where no label names it, one wallet.
Contracts a protocol makes for its own use are left out, and so is a code that several services share
(BitGo's forwarders). The list names nobody.

A trace that reaches a contract with such a code, and no label on the contract itself that stops it, looks up
the label of the wallet these contracts pay. A service that collects deposits, or a bridge, names the end:
"Likely X: deposit address", an inference (`account.deposit_code`) that states the counts and the label it rests on. It is at
most Medium, with 20 or more contracts seen paying (`DEPOSIT_CODE_MEDIUM_PAYING`; fewer are Low), and never surer than that label. Below the
trace's stop level the name is only a possibility in the evidence of "Sent to a contract". Where no label
names the wallet, the end is "Likely service: deposit address" when the wallet is busy. The contract need not have
paid anyone yet, and nothing more is read for it than the hash of its code, which a trace reads of every contract.

What it does not say: whose account it is, or that the service confirms it. Anyone can make a contract with the same
code. Of 3,743 contracts made in 2026 and seen paying, none of which the list was made from, 3,342 paid the service their code
names, none paid another labelled service, and 401 paid only wallets no label named (ADR-0127). Ethereum only: the codes
were not counted on the rollups or on Tron. The exact rule is §4.5 rule 14a.

### 4.2 Other links
- Gas funding: the address that paid a fresh wallet's first gas fee.
- Contract deployer relationships.
- Token approvals granted to the same spender.

### 4.3 Value through DeFi
Swaps on DEXs are decoded so the trace continues in the output token instead of stopping
at the router contract.

Implemented (with address checks on: a swap needs the contract's facts, §4.5 rules 13 to 18):
when traced funds leave an address to a contract that is not a smart-contract wallet (nor, with
labels on, at a stopping label other than a DEX or DeFi protocol) and the same transaction pays
that address another asset (from anyone), the trace continues at the address in each asset
received: the traced share of what was sent, applied to what came back (an allocation). Where several assets came back
(ADR-0152, §4.5 rule 16a) the money is shared out by worth as far as it is known without a price: transfers of one asset by
amount, the coin and its wrapped form as one, known dollar tokens as a dollar each, and what came back in the kind that was
given counts for what it is of it (of what was swapped: less what came back of the very asset given). A speck (under a millionth of one unit) gets nothing. Assets whose worth beside each other
is not known share equally, and the trace says so. The graph shows the swap through the
contract; the edge names it from labels or the verified contract name; both sides of the swap
carry the contract (`swap` on flows and graph edges). Backward, funds that such a contract paid
are traced back through what the recipient gave in another asset (to anyone) in the same
transaction; a busy wallet that is not a contract is not a swap. Swaps that pay a different
address (swap and send) end at the contract, and who got the other coin is said beside the end (ADR-0161,
`ct_service::swap_payees`; a note: no lead, amount or end changes): of the addresses that send nothing in the
transaction (a pool gives and takes), leaving out the contract, the sender, burn addresses and the token contracts themselves,
the one that got at least 90% of what they were paid, when that is one single other asset. At most 8 such addresses
are said for a trace, the ones most of the traced money stands behind. Wrapping ether into WETH and unwrapping it are swaps at the WETH
contract: its `Deposit` and `Withdrawal` events are read as WETH from and to the contract
(ADR-0021), never as a mint or a burn.

### 4.4 Bridge deposits and withdrawals
A canonical bridge records each deposit in an event of its own contract on the chain the funds
leave (ADR-0025). Forward, each transfer into a labelled bridge that carried traced funds is
matched to such a record in its transaction: OP Stack (standard bridge `ETHDepositInitiated`,
`ERC20DepositInitiated`, a direct portal deposit), Arbitrum (gateway `DepositInitiated`, an ether
deposit at the delayed inbox, a retryable ticket carrying ether without a call), Polygon PoS
(`LockedEther`, `LockedERC20`), and (ADR-0028) Scroll (`DepositETH`, `DepositERC20`), Linea
(`MessageSent` carrying ether without a call, `BridgingInitiated`/`BridgingInitiatedV2`), StarkGate
(`Deposit`) and Ronin (`DepositRequested`), and (ADR-0030) ZKsync (the asset router's or shared
bridge's base-token record of ether paired one to one with the chain's `NewPriorityRequest`, the
token vault's `BridgeBurn`, the shared bridge's `BridgehubDepositInitiated`, the legacy bridge's
`DepositInitiated`, and Era's request alone before the shared bridge), and (ADR-0031) Hop's
L1 bridges (`TransferSentToL2`) and its CCTP bridge for USDC (`CCTPTransferSent`, read only with
Circle's `DepositForBurn` of the same nonce burning the rest for the recipient, in the same
receipt), and (ADR-0032) Synapse's bridge (`TokenDeposit`, `TokenDepositAndSwap`, read only where
its proxy ran an implementation whose source was checked, both before the block and after it),
and (ADR-0033) Wormhole's token bridge (its `Transfer` and `TransferWithPayload` messages, the
core contract's `LogMessagePublished` naming the token bridge, read only where both proxies ran
checked implementations before and after the block; amounts in Wormhole's units, times
10^(decimals − 8) where the token's decimals, read the same before and after the block, exceed 8;
a wrapped token named by the bridge's `wrappedAsset` and burned), and (ADR-0117) Circle's CCTP
(`DepositForBurn`, on all four EVM chains).

- A record counts only when a contract of the **same bridge** (labelled `bridge`, same entity)
  made it, in the **same asset and amount** as the transfer, for the **same depositor** (or its
  Arbitrum/OP alias, the address plus `0x1111…1111`). An unlabelled contract emitting the same
  event is not the bridge. One record is one deposit: where the depositor made more transfers of
  the amount into the bridge in the transaction than its records name, none is chosen and the
  reason is said (ADR-0175).
- **No depositor named** (ADR-0031): Hop's record does not say who paid it; the bridge takes the
  record's amount (with its stated fee) from its caller in one transfer, in the call that
  records it. Such records are paired with transfers **by amount, within the transaction**: a
  transfer of amount k is paid for one of the bridge's records of k only when the
  transaction's transfers of k of the asset into the bridge's contracts from outside them
  (from anyone; between the bridge's own contracts not counted) are as many as the bridge's
  records covering k (none naming a depositor, each stating its fee), and this transfer is one
  of them; for ether, only where the source lists ether moved by contracts. Otherwise no record
  is chosen and both counts are said. The lead says the record was matched this way.
- **Through the bridge's other contracts** (ADR-0032): a zap or router of the bridge often takes
  the user's funds and passes them on. Pairing by amount also needs, for the asset (transfers
  from an address to itself left out): each contract that made records of it received exactly
  their amounts with their fees; each other contract of the bridge passed on, in the order of
  the transaction, what it received (every transfer out matches an earlier transfer in of the
  same amount, nothing left at the end), so none paid from a balance it held; and no recording
  contract sent any of it to the bridge's contracts. Otherwise no record is chosen and the
  reason is said.
- **Ether paid for a record of WETH** (ADR-0032): where the bridge's contracts wrapped the
  ether first (WETH9's `Deposit` crediting them), ether into the bridge is paired with its
  records of WETH only when the ether transfers of k into the bridge from outside are as many as
  the wraps of k crediting its contracts, each credited contract paid WETH9 for its wraps and
  made no record of ether, and the checks above hold for ether and for WETH. The lead says the
  record is of WETH and which wrap (one of several, when several are of k). Records all of
  another asset (funds swapped first) are not paired with the transfer, and the reason says so.
- **Wormhole** (ADR-0033): a `TransferWithPayload` names the token bridge's caller; such records
  are a transfer's only when every record of the amount names its caller, the sender's
  transfers of the amount into Wormhole from outside it are as many as the records naming it,
  all such transfers are as many as the records, and exact intake holds (never by alias). A
  `Transfer` names none and is paired by amount as above. Ether: the token bridge takes the
  core's message fee f (read from the core at the block), sends the part of the rest below
  10^10 wei back to its caller and wraps the rest w; ether is paired with its records of w of
  WETH only when this transfer is one of the transaction's transfers of ether into the token
  bridge, every move of ether into and out of the token bridge in the transaction is such a
  split (or f alone, passed on to the core), WETH9 credited it exactly those wraps, and the
  records of w are paired as above. The order the source lists internal transfers in is not
  used. Ether of f alone is the message fee, passed on to the core as with any message the
  token bridge publishes (what that message was is not said), not a deposit. Records that differ
  only in their sequence are identical.
- **Fees** (ADR-0028): where the bridge takes a fee out of the same transfer, the record's
  stated fee must explain the difference exactly (transfer = amount + fee: Linea's message fee,
  StarkGate's ether fee, a retryable ticket's submission cost and gas, Hop's relayer fee, paid
  in the deposited asset to the relayer on the other chain; Hop's CCTP fee, paid on Ethereum
  to Hop's fee collector). Scroll's ether gateways
  keep a fee their event does not state: such a record matches a transfer of at least its
  amount only when the depositor made exactly one transfer of the asset into the bridge in the
  transaction and exactly one such record matches; otherwise no record is chosen and the reason
  is said.
- One recipient: "recorded for 0x… through <bridge>". The recipient and amount are an on-chain
  fact; the destination is the recording contract's label (an attribution).
- **Chain by id** (ADR-0030): ZKsync's contracts serve every chain Ethereum's Bridgehub registers,
  so the label says only "ZKsync"; the record's chain id is the fact ("into chain 2741"), and the
  chain's name is ZKsync's own list (an attribution). Where the recipient is named by the chain's
  own contract (ether), that contract counts only if the Bridgehub names it for that chain id at
  the deposit's block; otherwise the record is not read. Hop's records name the chain the same
  way (names from Hop's SDK); Hop gives the recipient its own token there, swapped in its pool
  for the chain's token when the deposit asks, so what arrives can differ. Synapse's records
  name the chain by id too (names from Synapse's deployment directories); by Synapse's design
  (its contracts' notes) its nodes, run off-chain, are to pay the recipient there in Synapse's
  token for the asset, less a fee they choose, and to try the swap the record asks for: what
  arrives can differ, and nothing on Ethereum makes them pay. The swap a record asks for (its
  minimum and deadline; Synapse's pool indexes) is shown as what the record states. Wormhole's
  records name the chain by Wormhole's own ids, not EIP-155's (names from Wormhole's SDK, an
  attribution), and the recipient as a 32-byte word; by Wormhole's design (its whitepaper) its
  guardians, run off-chain, are to sign the message and someone must redeem it there: nothing
  on Ethereum makes them.
- Several matching records that differ (recipient, chain, token, amount, fee or the swap they
  ask for there, ADR-0032): ambiguous,
  their recipients listed, none chosen. Several that say the same are identical deposits:
  recorded, with how many; the record shown is one of them, and no arrival is read (each has
  its own transaction there, and which is this transfer's is not known). No record: said,
  with the reason. Nothing is matched across transactions by amount and time.
- **Arrival** (ADR-0026): for OP Mainnet, Base and Arbitrum One ether, the transaction the
  deposit creates on the rollup is derived from the deposit's own records (its hash computed,
  never searched for by amount or time) and read there: "arrived" when that transaction pays
  the recipient the amount, itself or through the OP Stack L2 bridge's delivery event (an
  on-chain fact of the rollup); "not delivered" when it is there but did not pay (a failed
  relay or call, where the funds are instead said); "not known" otherwise, with the reason
  (not there yet, Arbitrum token deposits and ether by retryable ticket, Polygon PoS, and the
  chains the app does not read: Scroll, Linea, Starknet, Ronin, the ZKsync chains; Hop, whose
  message is not followed; Synapse, whose nodes' transaction there is known by an id the app
  does not derive; Wormhole, whose redemption there is not searched for).
- The lead stays an endpoint of this trace. Following the funds there is a new forward trace
  on the rollup from the arrival transaction to the recipient ("Continue on …"), following the
  traced part of the deposit.
- **Withdrawals** (ADR-0027): on Arbitrum One, OP Mainnet and Base, a transfer into the
  rollup's labelled bridge (the L2 standard bridge, the message passer, ArbSys) is matched the
  same way to the rollup's withdrawal record (ether only): "withdrawal to Ethereum recorded for
  0x… through <bridge>". The record names what Ethereum's portal or outbox knows it by (the OP
  Stack withdrawal hash, recomputed from the event; Arbitrum's outbox position). Its arrival is
  the Ethereum transaction in which that contract finalizes it, found by the contract's own
  flag (the first block where it is set) and that block's event naming it, never by amount or
  time: "arrived" when that transaction pays the recipient the amount (Ethereum's standard
  bridge after its messenger relays the withdrawal's message, the portal's successful call, or
  Arbitrum's bridge call); "not delivered" when the relay or call failed (where the ether is
  instead said); "not known" when it is not finalized yet (many never are). "Continue on
  Ethereum" starts a forward trace there.
- **Circle's CCTP** (ADR-0117): USDC burned by Circle's TokenMessenger (versions 1 and 2) on
  Ethereum, Arbitrum One, OP Mainnet or Base names its recipient and, by Circle's own number,
  the chain it is for. "Arrived" when that chain shows a mint whose message says what the burn's
  record says: chain, token, depositor, recipient, amount, largest fee and bytes carried.
  Version 1 also by the message's number. Version 2 has none on the burn's chain, so it counts
  only when no other burn there, from a day before it to the mint, says the same; otherwise "not
  known". The fee kept is the mint's own statement.
- **Passed on into CCTP** (ADR-0117): where a trace of USDC ends at a contract that burned it in
  the paying transaction, the burn is noted with the lead when that transaction has exactly one
  CCTP burn, of the token and no larger than the payment, the payer made one transfer of the
  token (this one) and received none, and no other address gave up more of it than it received.
  The traced part of the burn is the payment's, scaled down where less was burned. At most 20
  payments per trace, read after it; no lead, amount or stop changes.
- **Exact rules:** §4.5 rules 23 and 24 (which transfers get exits, how a record is matched, every
  reason); rule 25 (arrivals are read after the trace).
