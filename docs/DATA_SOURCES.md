# Data sources

All sources are free. Each was checked from a development machine on **2026-11-25**
(Ethereum and Tron again on 2026-11-28/29, below).
Rate limits are mostly unpublished or change without notice, so the client uses
conservative per-host limits and backs off on HTTP 429 (waiting at most 15 seconds for a
Retry-After). A source that keeps failing (rate limited, down, or blocking with 401/403/451)
is skipped for 60 seconds and the fallback is used directly. A response that cannot be
right (a spend list that does not match the transaction's outputs) is reported as a data
error and never cached.

## Chain data

| Chain | Primary | Fallback | Key needed | Notes |
|---|---|---|---|---|
| Bitcoin | mempool.space (Esplora API) | blockstream.info (Esplora API) | No | Address stats, address txs (25/page), tx detail with prevouts, **outspends** (needed for forward tracing); historical BTC price in USD/CAD offered (not used: see Prices) |
| Ethereum | **eth-mainnet.g.alchemy.com** (the user's free key; ADR-0023) | — (no fallback: without a key Ethereum stops and says so) | **Yes**: a free Alchemy key, saved in Settings or in place where a page asks for it (ADR-0042) | Native, internal and ERC-20 transfers, transactions (node receipts), address details, token balances. "Verify facts" checks it against Infura, with a second free key (below) |
| Arbitrum One, OP Mainnet, Base | **arb-, opt-, base-mainnet.g.alchemy.com** (the same key; ADR-0026) | — | **Yes**: the Alchemy key, with these networks enabled in the user's Alchemy app | As Ethereum, but **no internal transfers on Arbitrum One and OP Mainnet** (Transfers API: "not supported for this network"; traces are a paid feature): native histories are checked against `eth_getBalance` and unlisted ether is reported. Base lists them |
| Tron | api.trongrid.io | apilist.tronscanapi.com (account, tx, tip only) | No (optional free TronGrid and Tronscan keys in Settings; ADR-0020) | TRX transfers with internal transfers and fees, TRC-20 transfers, transaction info with event logs |

### Ethereum: api.etherscan.io (removed, ADR-0023)

Ethereum was read from Etherscan with the user's key from 2026-12-05 (ADR-0017, ADR-0018) to
2026-12-08. Its terms (personal and research use only on the free plan, attribution, no retention)
and its free plan's limits did not suit the project; the owner replaced it with Alchemy (reader) and
Infura (verifier), ADR-0023. Its provider, verifier, key setting, attribution and fixtures are gone;
its record is in git history and ADRs 0017, 0018 and 0022.

### Ethereum: eth-mainnet.g.alchemy.com (the reader since ADR-0023; checked 2026-12-07/08)

> **Now also the reader (ADR-0023, Phase 2, 2026-12-08):** `ct_providers::Alchemy` reads every
> Ethereum fact traces use, with the same key, sent as `Authorization: Bearer` (never in a URL).
> It paces itself at 250 compute units a second (the free plan allows 300): a Transfers API page
> 120, `eth_getLogs` 60, `eth_call` 26, a node call or token balances 20, a token's name 10 (its table, 2026-12-24); node calls go in batches of 10. Histories
> come from `alchemy_getAssetTransfers` (1,000 rows a page, page keys live 10 minutes; pages end at
> block boundaries, cursors are block numbers); native histories add receipts (position, status,
> fee) and a nonce check that finds failed sent transactions the list leaves out. Token histories
> carry the block-wide log index (`tx_index` 0). Recent activity has no positions or fees. Busy-wallet
> counts stop at 10,000 rows. What follows describes it as a verifier: it now checks only traces read
> before ADR-0023 (never facts it gave itself); Infura checks those read from it.

"Verify facts"' second source for Ethereum, with the user's free key (Settings, or
`CT_ALCHEMY_KEY` in the CLI); never read by traces. Code:
`crates/ct-verify/src/account/eth.rs` (node calls) and `eth/alchemy.rs` (Transfers API);
fixtures in `crates/ct-verify/tests/fixtures/al_*.json` (filed without the key).

| Need | Call (JSON-RPC POST to `https://eth-mainnet.g.alchemy.com/v2/<key>`) |
|---|---|
| Transaction, receipt, block (hash, time) | `eth_getTransactionByHash`, `eth_getTransactionReceipt`, `eth_getBlockByNumber` (archive: the whole history) |
| Internal transfers of a transaction | `alchemy_getAssetTransfers` for its block, `category: ["internal"]`, kept for its hash |
| Whole histories | `alchemy_getAssetTransfers` from and to the address: `external` + `internal` (native), `erc20` with `contractAddresses` (one token) |
| Payments between two times (`payments_between`, ADR-0127) | the first and last block found by the blocks' own times (`eth_getBlockByNumber`, 4 to 8 of them), then one `alchemy_getAssetTransfers` for ether and tokens together: `contractAddresses` filters only the tokens (checked 2026-12-24); up to 10,000 rows, never cached |
| Activity counts | nonce at the tip block (`eth_getTransactionCount`; none for a contract, `eth_getCode`) plus distinct top-level transfers to it; ERC-20 transfers from and to it |
| Contract flag, tip | `eth_getCode`, `eth_blockNumber` |

Observed:
- **Free plan:** 30 million compute units a month, 300 a second; a node call costs 20, a
  Transfers API call 120. The client waits 400 ms between requests. Full archive data;
  the Trace and Debug APIs are not in the free plan (internal transfers come from the
  Transfers API instead).
- **What our own tools may use** (since 2026-12-27, when one tool read ten hours at the allowed pace and used more
  than a quarter of the month unseen): the gate and the measuring tools count what each request costs, say
  before a run what it should use and after it what it used, and end the program before the request that
  would pass the run's most: 1,000,000 units at Alchemy, 2,500,000 credits at Infura, 1,000,000 requests at
  TronGrid, 50,000 at Tronscan. `CT_MOST_ALCHEMY`, `CT_MOST_INFURA`, `CT_MOST_TRONGRID` and `CT_MOST_TRONSCAN` set
  another most for one run. The app counts and stops nothing (`ct_providers::allowance`).
- **Transfers API:** 1,000 rows a page (`maxCount` `0x3e8`), continued by a `pageKey` that
  lives 10 minutes; oldest first. Internal transfers leave out zero-value ones and
  `delegatecall`s (as Etherscan's `txlistinternal` does); `rawContract.value` is the exact
  amount in hex; `uniqueId` (`hash:log:N`, `hash:internal:N`, `hash:external`) tells rows
  apart. It lists no fees. A list longer than 100,000 rows is not read (an error, never a
  short list).
- **Key:** at the end of the URL; a bad key answers HTTP 401 `Must be authenticated!`
  (rejected, nothing saved); the key is removed from every error.
- **Agreement:** the Exchange 10 swap and the transaction whose logs Blockscout lacked
  (block 10,081,906: 182.649539 USDT in the archive receipt) agree with Etherscan; histories
  of the 2021 test account (native) and of a busy wallet's USDT (blocks 10,081,000 to
  10,082,000) equalled Etherscan's (2026-12-07). Since ADR-0023 the verifier's own history of
  the test account is compared with what the reader reads (`tests/alchemy_verify.rs`).
- **Before Byzantium** (block 4,370,000) receipts have no `status`: success is unavailable
  there, never guessed.
- **Rows from replaced blocks** (found 2026-12-09, ADR-0029): the Transfers API can keep rows
  it indexed from a block that a reorganization replaced. Block 26,022,196 was first a block of
  the 00:05:23 slot, then of the 00:05:35 slot; for transaction `0xb508ead…`, held by both, it
  lists a WETH transfer twice (log 831, in the receipt, at 00:05:35; log 1526, not in the
  receipt, at 00:05:23) and the transaction's own row at 00:05:23. The reader settles such
  copies from the chain where rows contradict each other or a receipt (receipt logs carry
  `blockTimestamp`, hex); a lone copy is found by "Verify facts" on Infura (the block's time).
- **ZKsync chains by id** (ADR-0030): for a ZKsync ether deposit the reader asks Ethereum's
  Bridgehub (`0x303a465b…`) which contract is the chain's at the deposit's block, with
  `eth_call` (`getZKChain(uint256)`; `getHyperchain(uint256)` where that reverts, as it does at
  blocks before 2025; both answer `0x` before the shared bridge). The verifier asks the same of
  Infura. The chains' names are ZKsync's own list (`data/chains.json` of
  matter-labs/zksync-docs, MIT/Apache-2.0, commit f806431), shown as an attribution.
- **Hop's bridges** (ADR-0031): Hop's records do not name the token, which is the bridge's own;
  the reader takes it from Hop's SDK list (`packages/sdk/src/addresses/mainnet.ts` of
  hop-protocol/hop, MIT, commit 3ae90ba), checked once against each bridge's
  `l1CanonicalToken()`; the verifier asks Infura for it at each deposit's block (`eth_call`,
  selector `0xb7a0bda6`; the ether bridge reverts). Chain names are Hop's SDK's
  (`chains/networks/mainnet.ts`, `shared.ts`), shown as an attribution. Hop's CCTP bridge for
  USDC (`cctpL1Bridge` in the same list; source verified on Sourcify) is read with Circle's
  burn in the same receipt: Circle's TokenMessenger address (CCTP v1, as Hop's node
  configuration names it) and the chain-to-domain map of Hop's SDK
  (`packages/sdk/src/utils/getCctpDomain.ts`, same commit) are constants of the reader; the
  verifier asks the bridge's `nativeToken()` (selector `0xe1758bd8`).
- **Synapse's bridge** (ADR-0032): its records are read only where its proxy ran an
  implementation whose source was checked: the reader asks Alchemy, and the verifier Infura, for
  the proxy's EIP-1967 implementation slot (`eth_getStorageAt`) at the block before the
  transaction's and at its own. The seven checked implementations are exact matches on
  Sourcify (sourcify.dev, read once, 2026-12-09; the app does not call it for this). Chain names
  are the names of Synapse's deployment directories (synapsecns/synapse-contracts, MIT, commit
  60f1c25), shown as an attribution.
- **Wormhole's token bridge** (ADR-0033): records are read only where both of Wormhole's
  proxies (the token bridge and the core contract) ran an implementation whose source was
  checked (Sourcify, read once, 2026-12-09), by their EIP-1967 slots at the block before the
  transaction's and at its own; at the same blocks each record's token `decimals()` and the
  core's `messageFee()` (selectors `0x313ce567`, `0x1a90a219`), and at the block a wrapped
  token's address (`wrappedAsset(uint16,bytes32)`, `0x1ff1e286`) are asked of Alchemy by the
  reader and of Infura by the verifier, which also asks the token bridge's `chainId()`
  (`0x9a8a0592`). Chain names are Wormhole's TypeScript SDK's
  (`core/base/src/constants/chains.ts` of wormhole-foundation/wormhole-sdk-ts, Apache-2.0,
  commit 9008e5c), shown as an attribution.
- **Circle's CCTP** (ADR-0117): both ends are read from Alchemy on the user's key: the burn from its
  receipt, the mints and the sender's other burns from `alchemy_getAssetTransfers` and their
  receipts. The verifier reads receipts and `eth_getLogs` of Infura. The contracts and the names
  of Circle's chain numbers are from developers.circle.com/cctp (read 2026-12-23), the names shown
  as an attribution. Circle's own lookup (iris-api.circle.com) answers without a key but is not
  used: its terms allow business purposes only, and the chains' records say it all.
- **Terms** (legal.alchemy.com, last updated 2025-06-27): use for one's own purposes, no
  resale, no sharing one account's access among others (multiplexing), no scraping; no
  attribution requirement found. Each user uses their own key. Re-read 2026-12-07 (version 3.0)
  for ADR-0022: the restrictions are on the *Services* (internal purposes, no selling, framing or
  mirroring the service, no scraping, no circumventing limits, no competing service, no
  benchmarking Alchemy against competitors); nothing limits keeping or publishing the chain data
  returned, so recorded node answers may be test fixtures here.

**Trial: Ethereum from Alchemy alone (2026-12-07, for ADR-0022).** Ten addresses (the
Exchange 10 and Exchange 3 golden addresses, the WETH test wrapper, the 2021 test account,
two 2016 accounts with failed transactions, a busy exchange wallet over blocks
10,000,000–10,200,000, a bot sending 7,557 transactions over blocks 18,000,000–18,010,000),
the Transfers API (`external`, `internal`, `erc20`, zero values kept) against Etherscan's
`txlist` and `txlistinternal`:
- Internal transfers equal Etherscan's on all ten. Every successful sent transaction is
  listed, zero-value ones included; failed ones are never listed as moving value (2016 ones
  included, so the Transfers API knows failure before Byzantium where receipts do not).
- Missing: only failed sent transactions (9 in all: 2, 2, 1, 1 and 3 on five addresses), whose
  fees the list lacks. The sent count (nonce at the window's ends) found exactly that many on
  every address; each was found from node data alone (binary search of the nonce between its
  listed neighbours, then the block) and matched Etherscan's hash: 160–420 compute units each.
- Cost: lists 120 a page (the busy wallet: 63 pages, 7,580); the fee of every sent transaction
  needs its receipt or transaction (20 each: the bot's 7,557 cost 151,140). 30 million a month.
- `eth_getLogs` is limited to **10 blocks** a request on the free plan, so WETH histories cannot
  come from logs (ADR-0021's Etherscan way). WETH wraps and unwraps are the address's ether
  moves to and from the WETH contract (value above zero; Deposit credits and Withdrawal pays
  the caller): for the wrapper both equal Etherscan's Deposit and Withdrawal logs (2 and 3);
  receipts then confirm each.

### Ethereum: mainnet.infura.io (the verifier, ADR-0023, checked 2026-12-08)

"Verify facts"' second source for Ethereum traces read from Alchemy, with the user's free key
(Settings, or `CT_INFURA_KEY` in the CLI). Code: `ct_verify::account::eth::EthRpc::infura`
(`crates/ct-verify/src/account/eth.rs`, `eth/infura.rs`) and the balance checks in
`account/check/`; tests on saved real answers (`crates/ct-verify/tests/infura_verify.rs`,
fixtures `inf_*`, the key replaced by `<key>`). Requests are spaced 520 ms apart (under 500
credits a second even for log searches).

| Fact | How Infura checks it |
|---|---|
| Transaction: block, time, position, sender, success, fee, value, ERC-20 `Transfer` and WETH `Deposit`/`Withdrawal` logs | Its own `eth_getTransactionByHash`, `eth_getTransactionReceipt`, `eth_getBlockByNumber` |
| Internal transfers (no traces on the free plan) | `eth_getBalance` of the receiver or sender at the block and the one before must equal what the trace knows the address moved in the block (its native history there, else the transaction). One equation per address: a transfer is confirmed only as the address's one unconfirmed internal transfer, repeated until nothing more is confirmed (so two wrong amounts passed through a contract cannot cancel out). Otherwise a stated gap: other activity in the block can explain a difference. |
| Whole native histories | Balance at the window's end minus before its start = listed in − listed out − fees, and the nonce rose by the number of sent transactions. Otherwise a stated gap (mining rewards, staking withdrawals, a self-destruct's refund or a contract's own nonce are in no list). |
| Whole token histories | `eth_getLogs` (`Transfer` from and to the address, WETH `Deposit`/`Withdrawal` too) in windows of 10,000 blocks from the token's first block (its code found by halving `eth_getCode`), at most 800 queries; a wider window by `balanceOf` at both ends (`eth_call`), reported as a note saying so. A difference is a stated gap. |
| Contract flag | `eth_getCode` |
| Activity counts (busy-wallet band) | Not checked (no lists): a stated gap |

Measured (2026-12-08, real answers): the 2024 1inch swap agrees in full, its three internal
transfers confirmed by balance through the sender, the router and the executor in turn once the
sender's native history explains its second transaction in that block (a token approval; without
that history the transfers stay a stated gap, as they should); the sender's whole native history
(34 transactions) agrees by balance and nonce; a token history read to the tip is confirmed by
balance at both ends.

Terms and pricing (read 2026-12-08):
- **Terms:** the MetaMask Terms of Use (metamask.com/terms-of-use, "last updated June 2026")
  cover Infura ("Offerings … include Infura, MetaMask"). Credentials are "for your use only"
  and may not be sold, transferred or sublicensed (3.3); no scraping "except as permitted by a
  Plan", no reselling or sublicensing, no use "intended to avoid incurring fees or exceeding
  usage limits or quotas" (7.3); no circumventing thresholds or limits (Acceptable Use
  Policy); "excessive API requests" may lead to suspension (5.3); their marks only with
  consent, no implied endorsement (7.3). Nothing restricts keeping, caching or publishing the
  chain data returned (it is not "Our Content": that is their software and documentation) and
  no attribution is required. Each user uses their own key, as with Alchemy.
- **Free (Core) plan** (infura.io/pricing; docs.infura.io "Pricing", last updated 2026-10-22):
  3,000,000 credits a day, 500 credits a second, one API key, full archive data at the same
  cost as recent data; the Debug and Trace APIs are paid plans only ("available to paying
  Infura customers"). Over the daily quota: HTTP 402, over the rate: HTTP 429 (neither
  charged); other 4xx cost 5 credits.
- **Credit costs** (docs.infura.io "Credit costs", last updated 2026-10-26): 80 each for
  `eth_blockNumber`, `eth_getBalance`, `eth_getCode`, `eth_getTransactionCount`,
  `eth_getTransactionByHash`, `eth_getTransactionReceipt`, `eth_getBlockByNumber`; 255 for
  `eth_getLogs`; 1,000 for `eth_getBlockReceipts`; 300 for `trace_*`, 1,000 for
  `debug_traceTransaction` (paid plans).
- **Key:** in the URL path only (`https://mainnet.infura.io/v3/<key>`); an optional "API key
  secret" adds HTTP basic auth but never replaces the path key. The key must be removed from
  every error, as Alchemy's is.

Observed with a free key (2026-12-08; tip 26,582,015):
- Archive answers: the Exchange 10 transaction's receipt (block 8,621,070: status, one log,
  `effectiveGasPrice`), the transaction, its block with transactions, `eth_getBlockReceipts`
  (140 receipts), the sender's nonce before and after the block (1 → 2), its balance and
  USDT's code at that block. A 2016 receipt (block 2,000,000) has `root`, no `status`, as
  expected before Byzantium. 0.2–0.5 s an answer.
- **No traces:** `trace_transaction`, `trace_filter`, `trace_block` and
  `debug_traceTransaction` answer `-32601 … does not exist/is not available`. Internal
  transfers cannot be read from Infura on the free plan.
- **`eth_getLogs`: at most 10,000 blocks a request** (`-32602 range 99999 exceeds limit of
  10000`), even with an address and topics, plus the documented 10,000 results and 10 seconds
  a query. 1,000 blocks of every USDT `Transfer` (4,576 logs) took 1.5 s. A token history
  since USDT's first block (about 1,900 windows of 10,000 blocks) would cost about 485,000
  credits: a sixth of a day's quota for one address; a trace's own block window is much less.
- ethereum-rpc.publicnode.com (rechecked): archive requests need a personal token, no
  `debug_traceTransaction`; it cannot replace Infura for old facts.

### Ethereum: eth.blockscout.com (removed, ADR-0019)

Read by traces until ADR-0018 and by "Verify facts" until ADR-0019; no code reads it now.
Why it went: it computes some answers on demand (internal transfers of a 2019 transaction
took 28–50 s each), its Etherscan-compatible lists allowed about 10 requests per 15
minutes, and its data has silent defects (below, "Found by these checks"). Recordings made
before ADR-0018 still name it as the source of what they read.

### Tron: api.trongrid.io, apilist.tronscanapi.com (checked 2026-11-28/29)

Code: `ct_providers::TronGrid`, `ct_providers::Tronscan`; fixtures in
`crates/ct-providers/tests/fixtures/{trongrid,tronscan}`.

| Need | Endpoint |
|---|---|
| Account's transactions (TRX, call values, internal transfers, fees) | `/v1/accounts/{a}/transactions?only_confirmed=true&order_by=block_timestamp,asc (or desc)&limit=200&min_timestamp=…&max_timestamp=…&fingerprint=…` |
| TRC-20 transfers | `/v1/accounts/{a}/transactions/trc20?…[&contract_address=…]` (same parameters) |
| Transaction and its info (fee, result, internal transfers, event logs) | `/wallet/gettransactionbyid?value=…`, `/wallet/gettransactioninfobyid?value=…` |
| Block hash, tip | `/wallet/getblock?id_or_num=…&detail=false`, `/wallet/getblock?detail=false` |
| Token decimals and symbol | `/v1/trc20/info?contract_list=…` |
| Account, contract name, current TRC-20 balances (`trc20`) | `/v1/accounts/{a}`, `/wallet/getcontract?value=…&visible=true` |
| Tronscan fallback | `/api/account?address=…`, `/api/contract?contract=…`, `/api/token_trc20/transfers?relatedAddress=…&limit=1`, `/api/transaction-info?hash=…`, `/api/block?number=…`, `/api/system/status` |
| TRC-20 block heights (what Tron's 3-second slots do not give, 50 a request; ADR-0118) | Tronscan `/api/token_trc20/transfers?relatedAddress=…&contract_address=…&start_timestamp=…&end_timestamp=…&limit=50&start=…` |
| Whether a token history is longer than a trace reads (one request; ADR-0118) | Tronscan `/api/token_trc20/transfers?relatedAddress=…&contract_address=…&limit=1&start=2100` (its `total` is not used: with a token filter it said 10,000 for every address asked) |

Observed:
- **Limits:** TronGrid sends no rate-limit headers and did not refuse requests at about
  2 per second; the client waits 500 ms (Tronscan: 1 s). Tronscan's `/api/accountv2` needs
  a key (HTTP 401) and is not used.
- **Keys (ADR-0020, measured 2026-12-07 with real free keys):** both read
  `TRON-PRO-API-KEY` (a made-up key: HTTP 401 `{"Error":"ApiKey not exists"}`); the two
  services' keys are separate (TronGrid's key is refused by Tronscan). Neither publishes fixed
  limits. A keyed host that is asked too fast locks the key out for a while: TronGrid above
  about 3 a second (`The user exceeds the frequency limit(500), and the query server is
  suspended for 30 s`; 3 a second for 8 s passed, 4 a second did not), Tronscan above 5 a
  second (`The key exceeds the frequency limit(5), and the query server is suspended for
  17 s`). Without a key, short bursts passed at 3 a second (TronGrid, some refusals at 5)
  and 8 a second (Tronscan), but long keyless traces were refused often (below 2 a second
  is what held). With a key the client waits 250 ms (both).
  TronGrid counts credits, not requests (measured 2026-12-27 with a key): a transaction or its receipt passes every
  0.25 s; a block asked by its number needs about 0.5 s, so a block's id is taken from Tronscan where a trace has its
  key; several requests in one JSON-RPC batch were refused at once (30 s of suspension), so none is sent.
  A day's allowance is a second limit: once the key's 3,000,000 are used, TronGrid answers every request with
  "Exceed the user daily usage (3000000)" and no waiting helps. The client knows that answer by its words, asks
  no more with that key for a while, and a single look-up goes on at Tronscan at once (ADR-0155).
  TronGrid's own lists (`/v1/`) have a tighter limit than its node's requests, with a key too (measured
  2026-12-26): refused within six requests at 0.4 to 0.45 s, never at 0.6 to 0.7 s; what an address is
  (`/v1/accounts/{address}`) refused at 0.5 to 0.65 s, never at 1.1 s. They keep gaps of 650 ms and 1.1 s, a block 500 ms
  (`KIND_GAPS` in `ct-providers`), and hold up nothing else.
  A refusal that states its suspension is waited out once, for the time it states and a second
  more, with every request to that host held until then (`suspended_for` in `http.rs`; tried
  six times with growing waits before, which cost about 48 s for a 30 s suspension; measured
  2026-12-13: TronGrid's transfer list refused the 7th request of a busy-wallet count with a key,
  so a count of 10,000 transfers still meets one or two suspensions).
  Measured end to end: verifying the SDNY golden case (1,170 transactions, 13 addresses, 7
  histories; all agreed) took 2,019 s without keys and 1,292 s with both (36% less).
- **Ordering:** both lists sort by block timestamp only; transactions of one block come in
  varying order, and no endpoint gives a transaction's position in its block without
  downloading the block. `min_timestamp`/`max_timestamp` compare by the second.
- **TRC-20 list:** no block number and no event index; it also lists `Approval` events
  (skipped). Heights are taken from the account's transaction list, then (when 3 or more
  blocks are still missing) from Tronscan's `/api/token_trc20/transfers?relatedAddress=…&contract_address=…&start_timestamp=…&end_timestamp=…&limit=50&start=…`
  (newest first, with `block`; used only where Tronscan lists the same transaction at the
  same block time; checked 2026-11-29 against transaction info for the Hamas case's deposit
  address), and for the rest from transaction info, one lookup each.
- **Fees:** `ret[0].fee` (list) and `fee` (transaction info) are the TRX burned by the
  sender. Tronscan's `/api/transaction-info` `cost.fee` is only the "other" part (total =
  `net_fee` + `energy_fee` + `multi_sign_fee` + `memoFee` + `fee`), while its list rows'
  (`/api/transaction`) `cost.fee` is the total; list rows of about mid-2021 and before have none
  (the verifier then takes the fee from the node's transaction info). Energy paid from staked
  or rented resources costs no TRX.
- **Results (found by the short-trace set, 2026-12-10; checked against java-tron's source and
  about 20,000 blocks):** a system contract (TRX and TRC-10 transfers, votes, freezes: anything
  the virtual machine does not run) is in a block only once it executed; one that fails its
  checks is refused, never recorded as failed. Its `contractRet` is often missing: never written
  before the virtual machine (up to block 3,111,652, 11 October 2018; the node gives no `ret`,
  the account lists `ret: [{"fee": N}]`), and left out by two block producers in June 2019
  (about blocks 10,403,100 to 10,465,000: `ret: [{}]`; Tronscan's lists say `DEFAULT`, its
  transaction pages `SUCCESS`). Such a transaction is read as executed; a system contract with
  any other result, or a contract call without one, is an error. Before this they were read as
  failed, without their TRX transfers (cache migration 16 drops what was kept).
- **Counts:** TronGrid has no counters (its account summary counts one page of 200: a lower
  bound); Tronscan counts transactions and TRC-20 transfers.
- **Payments between two times** (`payments_between`, ADR-0127, checked 2026-12-24): both lists take
  `min_timestamp`, and `only_from=true` or `only_to=true` keep one side. The TRC-20 list has no
  blocks, and none are looked up. For TRX, `only_from` leaves out what a contract itself paid out
  inside calls, and what reached an address inside calls is only on the whole list, so that is
  the one read for payments in. Up to 25 lists of 200 rows a coin, never cached.
- **Not in the history:** TRC-10 assets (ignored), staking (freeze/unfreeze), voting
  rewards and other balance changes that are not transfers between addresses.
- **TRC-10 sales and Bancor exchanges (ADR-0039, checked 2026-12-11 against java-tron's
  actuators and real transactions):** TRX paid for a TRC-10 token at its sale
  (`ParticipateAssetIssueContract`, common in 2018) is a TRX transfer from the buyer to
  `to_address`, which the chain requires to be the token's issuer (Tronscan's row `amount` is
  the tokens bought; the TRX is `contractData.amount`). TRX moved through a Bancor exchange
  (`Exchange{Create,Inject,Withdraw,Transaction}Contract`) goes to or from the exchange's pool,
  not an account: the history states it (`unaddressed`), read from the node's
  `/wallet/gettransactionbyid` (token ids in hex, TRX `5f`), `/wallet/gettransactioninfobyid`
  (`exchange_received_amount`, `exchange_inject_another_amount`,
  `exchange_withdraw_another_amount`) and `/wallet/getexchangebyid` (the pair). TronGrid's
  `/v1` account list is not used for these: it writes their token ids as the hex of their hex
  (`"3566"` for `"_"`) and rebuilds `raw_data_hex` from that. Tronscan's lists give a creation's
  token ids in hex and a sale's as text; its transaction view gives text ids, a sale's
  `exchange_received_amount` and the pair (`exchange_info`), but not an injection's or a
  withdrawal's other amount.

**Terms of the other services** (read 2026-12-13 for docs/LEGAL_REVIEW.md; each user's own key
makes the user the provider's customer, so the app ships no key):

- **Alchemy** (Terms v3.0, legal.alchemy.com, updated 2025-06-27): use for your own purposes
  (2.1), no use "for benchmarking or competitive analysis with respect to competitive or related
  products" (2.2(ix)), no spreading use over accounts to get around limits (2.2(x)), no scraping
  (2.2(xi)); no attribution required; sanctions clause 14.9. So the project states the results of
  its checks as facts checked against the chain, never as a comparison or score of providers, and
  publishes no such comparison.
- **Infura** (MetaMask terms, June 2026): credentials "for your use only" (3.3); no scraping
  except as a plan permits, no avoiding fees or limits, no use of its marks (7.3); excessive
  requests may lead to suspension (5.3).
- **Blockstream Esplora** (blockstream.info): keyless access is "rate-limited for prototyping and
  light use"; general terms with export and embargo clauses (8.8). **mempool.space**: rate limits,
  and "if you repeatedly exceed the limits, you may be banned"; its terms of service (2024-07-10)
  restrict nothing else for the API. The app and the gate pace themselves and never run two
  clients of one host at once.
- **Sourcify**: no terms, data licence or rate limit found (its code is MIT); credited in the
  README. **PublicNode**: automated use explicitly allowed; returned chain data may be used in
  one's own applications.

**TronGrid's terms** (supplied by the owner, 2026-12-07):

- The API is meant for this use: the ban on automated scraping covers the website's
  content, not the API.
- Do not get around limits or overload the service: the app paces itself under the key's
  limit (`KEYED_HOST_INTERVALS`) and slows down when refused.
- API keys are confidential; access to them must not be resold or shared. ChainTrail never
  ships a built-in or shared key: each user adds their own, and keys never go in fixtures,
  tests or commits.
- No attribution is required.
- Data may be incomplete or inaccurate: hence "Verify facts" cross-checks it against
  Tronscan.
- Fees apply to paid plans only. Limits and plans may change at any time, so
  `KEYED_HOST_INTERVALS` may need updating.
- Governed by Singapore law; disputes are settled by SIAC arbitration.
- No countries are excluded.
- **Key setup:** each key has its own settings page, where its rate limit and quota may be
  adjustable. Its User-Agent, request-API and contract-address allowlists and JWT must stay
  off, or the app's requests are refused: the app identifies itself as
  `chaintrail/<version>`, uses several endpoints and reads any address.

**Tronscan's terms** (Terms of Service, "Last updated: January 4, 2022", linked from
tronscan.org: https://static.tronscan.org/pdf/TRONSCAN_Terms_of_Service.pdf; read
2026-12-13). Until then this section described a 2018-09-21 text that was the TRON
Foundation's developer terms (developers.tron.network/page/terms-of-use), not Tronscan's.

- **Section 6 (Acceptable Use): "You must not ... Develop any third-party applications that
  interact with our Services without our prior written consent."** ChainTrail has no such
  consent. This is a known open risk; the owner chose on 2026-12-13 to keep Tronscan as it is
  for now (no free independent replacement was found: PublicNode's Tron node keeps about 14
  days of blocks).
- Section 6 also bans "any robot, spider, crawler, scraper or other automated means or
  interface not provided by us": the API is provided by Tronscan, so this most likely does
  not catch API calls.
- Section 1(d) excludes citizens, residents and organizations of mainland China, Taiwan, Hong
  Kong, the United States and Singapore; 1(c) sanctioned parties. Settings tells users to
  check that they may use it, with or without a key.
- Section 8: duplication of its material needs written permission; excerpts need credit to
  TRONSCAN.io. Its address tags are not used for this reason (LABEL_SOURCES.md).
- Section 9: its name and logo are trademarks. It is named in plain text as a source; the
  logo is never used.
- Section 14: no warranty. It is used as a cross-check, never trusted alone.
- Section 10: it may suspend or end access.
- Section 17: Singapore law; Section 12: operated from Singapore.

### Verification sources (ADR-0015, checked 2026-11-30)

The fact checker (`crates/ct-verify`) reads the chain itself, live and never through the
local cache, with its own request and parsing code. For Bitcoin it asks **both**
mempool.space and blockstream.info:

| Need | Endpoint | How it is used |
|---|---|---|
| Raw transaction | `/tx/{txid}/hex` | Proof: its double SHA-256 (witness removed) must be the txid; inputs, outputs, scripts, addresses, fee and size are read from the bytes. What an input held needs the earlier transaction's bytes too; not for one the trace only compared (ADR-0123) |
| Merkle proof | `/tx/{txid}/merkle-proof` | Proof: must lead to the merkle root of the block header |
| Block header | `/block/{hash}/header` | Proof: 80 bytes whose hash meets their own target (no easier than difficulty 1) |
| Block at a height | `/block-height/{height}` | Both sources must name the same block |
| Where a transaction is now | `/tx/{txid}/status` | Only to explain a failed proof |
| Spend status | `/tx/{txid}/outspends` | Both must agree; a spend whose spending transaction was read is proved from its input. A trace asks only where the address's page did not show the spend (ADR-0119) |
| Address counts | `/address/{address}` | Recorded counts may not exceed what both sources report now |
| Address history | `/address/{address}/txs/chain` | Both must list the transactions the trace read on a page, each in the same block, and none between them that it did not read |
| Tip | `/blocks/tip/height` | The trace's tip may not be above every source's |

A trace asks up to 12 questions at once and still sends each host one request per quarter of a
second (ADR-0113): on 2026-12-23 mempool.space had spells of 10 to 30 seconds in
which it held every answer back, and answered in under a tenth of a second between them. After 5
seconds without an answer the other source is asked.

The checker takes a proof from either source, side by side, and what needs agreement from both (ADR-0122).
blockstream.info answered 1,383 requests at four a second on 2026-12-24 and then refused every one with 429 for
more than six minutes, so it is asked for proofs only up to 600 requests in 20 minutes.

Observed: a 27-transaction trace verifies in about 25 seconds; the five golden recordings
(148 transactions, 254 spends) in about 8 minutes. From GitHub's runners (the accuracy gate,
2026-12-10 and 11) both hosts are slower under a long check: blockstream.info refused with 429
until a trace took about 2.2 minutes, and mempool.space left some `/address/` lookups
unanswered for minutes (no HTTP status; by the time taken, each try ran into the timeout) while
answering everything else; asked
slowly from a fresh runner, the same lookups took under a second. The gate asks them at half the
app's pace and more patiently (`short_traces_live.rs`). A source that serves bytes not hashing to
the txid is not trusted for them (the other source is used); sources naming different
blocks, or failing, leave the fact "not verified", never "wrong".

**Ethereum and Tron** cannot be proved this cheaply, so each fact a trace read is checked
against second sources (`crates/ct-verify/src/account`): a fact is agreed when at least one
confirms it and none contradicts it; a contradiction with no source agreeing is "wrong";
sources disagreeing, or none able to answer, is "not verified". Each address history the
trace read must itself hold every transfer the sources see touching that address, in that
asset, in the blocks it read (from the address's first movement when the first page was
read; the last, possibly unfinished block is left out).

| Chain | Source | What it checks | Limits seen 2026-11-30 |
|---|---|---|---|
| Tron | api.trongrid.io node API (`/wallet/gettransactionbyid`, `/wallet/gettransactioninfobyid`, `/wallet/getcontract`) | The raw transaction must hash (SHA-256) to its id, and the contract type, and for `TransferContract`, `TriggerSmartContract` and `ParticipateAssetIssueContract` the sender, the address paid and the amount, are compared with those bytes (the verifier's own protobuf reading), so these are proved; block, time, fee, success, TRC-20 `Transfer` events, internal TRX transfers; contract flag | Full history; a different service from the indexed `/v1` lists the trace reads histories and counts from, same operator. The trace reads transactions from this same node API, so for those its agreement counts only for the fields proved from the raw bytes; the rest is agreed only where Tronscan agrees too, else "checked by one source only" (owner's decision 2026-12-18, ADR-0020 addendum) |
| Tron | apilist.tronscanapi.com (`/api/transaction-info`) | Block, time, success, fee (sum of its cost fields), TRX and TRC-20 transfers (not internal) | Full history; another operator's index |
| Ethereum | ethereum-rpc.publicnode.com (JSON-RPC) | Block, time, position, sender, success, fee (gas × price + blob gas), top-level value, ERC-20 `Transfer` and WETH deposit/withdrawal events; contract flag (`eth_getCode`; EIP-7702 delegated accounts are not contracts) | **Receipts only for about the last week** (null beyond ~7,000 blocks back), blocks only from 15,500,000 (2022), `eth_getLogs` beyond recent blocks refused ("archive requests require a personal token"), no traces: older data is "not verified" (never "wrong": an unknown transaction is wrong only if the node holds the named block and it lacks it); internal transfers are never seen |

| Ethereum | mainnet.infura.io (JSON-RPC archive node) with the user's free key (ADR-0023) | As the public node, for the whole history; internal transfers by balance; whole histories by balance, nonce and logs (section above) | Free plan: 500 credits a second, 3,000,000 a day; requests spaced 520 ms apart; no traces |

Whole histories and activity counts (checked 2026-12-05):

| Chain | Check | Source | Notes |
|---|---|---|---|
| Tron | Whole histories (every transfer a read history lacks, up to the trace's tip) | Tronscan `/api/token_trc20/transfers` (TRC-20), `/api/transaction` (TRX transfers, TRX sent with contract calls, fees) and `/api/internal-transaction` | Another operator's index (the trace reads TronGrid's `/v1` lists). Pages of 50 by offset, only the first 10,000 rows of a listing, rows of one block in any order: every request restarts at a block boundary; a block with more rows than a page is read by offset and refused if rows repeat. Never a short list: what cannot be read whole is an error |
| Tron | Transactions read only in histories, confirmed by those lists (ADR-0093) | The same Tronscan lists, read once before the transactions; each block's time from TronGrid's node `/wallet/getblock?id_or_num=N&detail=false` | Only where every history was listed whole and the list holds every transfer and fee of the transaction as the trace has it (ends, amount, block, time); headers read at the ends of a run of blocks, the blocks between dated by Tron's 3-second slots when the two times are exactly a slot a block apart, else split and read; a header off the slots is an error. Anything else is checked one transaction at a time, as above |
| Tron | Activity counts (busy-wallet bands, 1,000 and 10,000) | TronGrid `/v1/accounts/…/transactions` and `/transactions/trc20`, counted as Tronscan's account view (the recorded counts) counts | Pages reused between the two thresholds. Counts TronGrid's reader gave (Tronscan failed) are not checked: no other free source counts, so the address is "not verified" (audit LA-5) |
| Ethereum (Infura key) | Whole histories of traces read from Alchemy | Native: balance and nonce at the window's ends; tokens: `eth_getLogs` within the window, or `balanceOf` at its ends when too wide (section above) | A difference is a stated gap, never "wrong" on that alone |
| Ethereum (Infura key) | Activity counts | — | Infura cannot list or count: a stated gap |
| Ethereum (Alchemy key) | Transactions, internal transfers, contract flags, activity counts, whole histories for traces read before ADR-0023 (ADR-0019) | Alchemy: archive receipts and `alchemy_getAssetTransfers` (above) | Another operator's index; asked first. Histories are transfers only (each transaction's fee is checked from its receipt). Counts are taken up to the trace's tip block and stop once the threshold is reached (a busy wallet's 10,000 transactions: its nonce alone). Checked live 2026-12-07: both 2019 golden cases agree in full, nothing unverified (Exchange 10: 127 transactions, 6 addresses, 5 histories in about 4 minutes; Exchange 3 in 12 s) |
| Any | — | A history is never checked against the source it was read from (recordings keep it) | A history no other source can list is a gap in the result |
| Any | — | A transaction or an address's facts are never checked against the source that answered the trace for them: recordings keep the answering source of each (`tx_sources`, `account_sources`; on Tron Tronscan answers address facts first and TronGrid where it fails, and Tronscan answers a transaction where TronGrid fails). TronGrid's node API source counts from the same `/v1` lists and asks the same `/wallet/getcontract` as TronGrid's reader, so it never checks address facts TronGrid gave (audit LA-5, ADR-0020 addendum) | A fact only its own source could check is "not verified", naming that source. A Tron recording made before the answering sources were kept says so as a gap |
| Ethereum (no key) | Neither | ethereum-rpc.publicnode.com cannot list histories (`eth_getLogs` beyond recent blocks needs a paid token) | Listed as a gap pointing to Settings |

A transfer a read history lacks is **wrong** when its own transaction, read from a second source,
shows it; listed but not shown there, it is **not verified**. Counts are compared as bands
(busy or not, Medium or High): a band the second source does not support is not verified.
Recordings made before 2026-12-05 hold no chain tip: their histories and counts are checked up
to the highest block they hold, and the result lists that as a gap.

**Found by these checks** (2026-12-05), in eth.blockscout.com's data (why it is no longer used):

- **Missing logs:** no logs and no token transfers for some 2020 transactions whose node
  receipts hold successful USDT `Transfer` events (four in the Exchange 10 golden case: blocks
  10081755, 10081906, 10109549, 10340642; in 10081906 and 10340642 the whole block's logs are
  missing). Silent: only the whole-history check catches them.
- **Wrong gas used, so wrong fees:** 8 of the 26 transactions of a small 2021 test account
  (`0x5e90…291b`) have a gas used that differs from the receipt's (`0x390b…`: 30,174 against
  51,854), in both directions; Etherscan's `txlist` matched the receipts on all 8 (2026-12-05); the Alchemy reader takes
  fees from receipts (`alchemy::tests`). Impossible values
  (`0xb559…`, block 8807424: 0 against 21,000) were already refused by the trace.
- **An unprocessed later block:** the internal transfers of block 23,397,594 (September 2025)
  were still "not yet processed" in December 2026, for every address; it is the only such
  block from 4,000,000 to the tip (bisected 2026-12-05). The trace's keyless reader checks for
  unprocessed blocks only below 4,000,000, so a native history read without a key could miss an
  internal transfer in that block without saying so. With a key, histories come from Etherscan.

Hence ADR-0017: with a saved key, traces read Ethereum histories from Etherscan. The first
Exchange 10 recording (histories from Blockscout) failed verification on the missing logs;
it was re-recorded with a key. Then ADR-0018: Ethereum traces read everything from Etherscan,
and need a key. Then ADR-0019: Alchemy replaced Blockscout as the second source, and
Blockscout was removed. Then ADR-0023: Alchemy reads, Infura verifies, Etherscan was removed.

### Candidates for Ethereum activity counts and contract names (checked 2026-12-08)

Since ADR-0023 no second source counts Ethereum activity (the busy-wallet check is a stated
gap in every Ethereum "Verify facts") and contract names (Etherscan's) are gone. Checked live:

| Candidate | What it gives | Result |
|---|---|---|
| Infura `eth_getTransactionCount` at the trace's tip (already the verifier) | Transactions the address sent (its nonce) | Confirms "at least N transactions" when N ≤ nonce: all three busy wallets of the golden cases (nonces 86,586, 100,381, 1,981,850 at block 26,567,000). Not for contracts or wallets that mostly receive |
| Infura `eth_getLogs` counting | Token transfers | Impractical: 10,000 blocks a query; 40 queries back from the tip found none for two busy wallets dormant since |
| eth.blockscout.com `/api/v2/addresses/{a}/counters` (no key) | Transaction and token-transfer counts | Removed by the owner (ADR-0019); counts unreliable: 59,708 transactions for 0x4670…, which had sent 1,981,850 |
| Ethplorer (`freekey`) | Address info | No counts in the free answer |
| Ankr Advanced API | Address transactions | Needs a key (not tried) |
| Moralis wallet stats | Counts | No free plan (from $149 a month; trials on request) |
| sourcify.dev `/server/v2/contract/1/{a}` (no key) | Name from verified source (recompiled and matched), ABI, bytecode | Named all 12 contracts tried (USDT, WETH, USDC, YEE, Uniswap V2/V3/Universal routers, 1inch v5, Tornado Cash, Seaport 1.5/1.6, a bridge proxy). Code MIT; whole database exported daily (export.sourcify.dev); no stated data licence or rate limit. Gives the source's own name: a Safe 1.1.1 proxy is `Proxy`, not `GnosisSafeProxy` |
| api.4byte.sourcify.dev (openchain, taken over by Sourcify; includes 4byte.directory) | Method names from selectors | Both selectors tried decoded. A selector can match several names (collisions, some deliberate): a guess unless the called contract's verified ABI has it |
| Blockscout `/api/v2/smart-contracts/{a}` | Verified names | Same names as Sourcify (many verified through it); removed source (ADR-0019) |

### Ethereum: sourcify.dev and api.4byte.sourcify.dev (since ADR-0024, checked 2026-12-08)

No key; 250 ms between requests (the services state no limit). Only contract addresses
and 4-byte selectors are sent, never a key.

- **Contract names** (`/server/v2/contract/1/{address}?fields=compilation.name`): the name
  in the contract's verified source, read when an address view or trace reads a contract.
  A 404 or no match leaves the contract unnamed. Shown as "name in its verified source
  code: X (sourcify.dev)". "Verify facts" asks Sourcify again with its own code and checks
  that Sourcify's on-chain code hash equals Infura's `eth_getCode`: a Note (one source for
  the name, the binding to the code checked independently), different code → not verified.
- **Method names** (transaction view only): the called contract's verified ABI (a fact);
  else up to three implementations Sourcify resolved for a proxy (its *current*
  implementation: "probably"); else the signature database (`/signature-database/v1/lookup`),
  keeping only names whose Keccak selector matches and preferring names seen in a verified
  contract: "probably", with how many other names share the selector.
- Licences: code MIT; the verified-contract database is exported daily (export.sourcify.dev)
  with no stated data licence. We store only a name and a code hash per contract, as facts
  about public code, not a copy of the database.

### THORChain: gateway.liquify.com (since ADR-0104, checked 2026-12-22)

- What: the network's own record of a payment into it, `GET
  /chain/thorchain_api/thorchain/tx/status/<ID>` (the id in upper-case hex, no `0x`): the payment
  in, its memo, and each payment out with chain, address, coin, amount and transaction id. A
  public node gateway the network's documentation names; no key, no account. The label importer
  `tools/import_thorchain.py` reads vault addresses from the same host.
- Limits: none stated. The app asks at most 4 records per trace (`MAX_SWAP_READS`), through the
  shared HTTP client, and only when a forward trace pays into the network.
- An id the network never saw answers 200 with only `stages.inbound_observed.started: false`:
  read as "no record", not as an error.
- Amounts are in hundred-millionths of a coin for every coin; asset names are `CHAIN.SYMBOL` or
  `CHAIN.SYMBOL-CONTRACT`, the contract in upper case (a Tron contract too: compared without case
  only for EVM chains, a Tron payout is checked by the token transfer the transaction makes).
- Not an archive: the node answers for the vaults of today, not of an earlier height. The app
  needs only the record by transaction id, which is kept.
- Midgard on the same host (`/chain/thorchain_midgard/v2/actions`) lists the same swaps but timed
  out on history queries when tried; not used.
- The record is the network's statement: see ADR-0104 for how it is worded and what is read from
  the other chain itself.

### NEAR's public ledger: FastNEAR (since ADR-0125, checked 2026-12-24)

- What: what NEAR's ledger states of a payment into NEAR Intents. `POST transfers.main.fastnear.com/v0/transfers` (an
  account's movements by coin, least amount and time, 100 a page), `POST tx.main.fastnear.com/v0/transactions` (up to 20
  transactions with their records), and one view call of a contract at `rpc.mainnet.fastnear.com` (`list_utxos` of
  `btc-connector.bridge.near`: which Bitcoin coins the bridge holds). History since January 2025.
- Key: optional. The documentation asks for one with every request; without one each host answers about 10 requests of one
  internet address (0.4 or 1.5 seconds apart alike) and then refuses with 429 and `Retry-After: 0`, for more than 7
  minutes. The two hosts tried count apart. The app does not try again into a refusal: it leaves the host alone for 10
  minutes and says so. A payment takes 2 to 5 requests of the first host and as many of the second.
- With a free key (`Authorization: Bearer`, Settings or `CT_FASTNEAR_KEY`): up to 1,000 requests a minute, from 500,000
  credits given once that do not expire. A wrong key: 403 "Invalid API key". Out of credits: 402. The app never needs a
  paid plan. The key path was tried only as far as a wrong key's refusal.
- Terms: no terms page was found; it links a privacy page (fastnear.com/privacy).
- A record counts only from the contract whose record it is (`omft.near`, `omni.bridge.near`, `btc-connector.bridge.near`,
  `intents.near`), and only in a step that succeeded.
- **Not used:** the service's own lookup (1click.chaindefuser.com): business use only, no keeping of answers for more than a
  day, an indemnity (its terms of 2026-12-09; ADR-0125).
- Whom the service pays from is published at docs.near-intents.org, "Treasury Addresses".

### SideShift: sideshift.ai (saved by a scheduled job, the app reads the saved copy; ADR-0128, ADR-0143, checked 2026-12-25)

- What: `GET /api/v2/recent-shifts?limit=100`, the latest 100 finished swaps, the one that finished last
  on top: `createdAt`, `depositCoin`, `depositNetwork`, `depositAmount`, `settleCoin`, `settleNetwork`,
  `settleAmount`, all as text. No address, no transaction, no id. No key.
- Limits: more than 100 is refused ("Limit must be a whole number between 1 and 100"); none stated for the
  number of requests. The list reached back 100 minutes when read. The job asks at most every five minutes.
- `createdAt` is when the swap was ordered, before the coins came in; the list's order is that of finishing.
- The saved rows are on the branch `data/sideshift-swaps`, a file per day
  (`2026/2026-12-24.csv`), with the stretches without a hole in `periods.csv`.
- The app reads them as plain files from raw.githubusercontent.com, without a key (`ct-providers/src/saved_swaps.rs`):
  `periods.csv` and the table of the payment's day (two where it is near midnight), about 100 KB a day. GitHub keeps a
  copy for five minutes and limits callers without an account by internet address; an answer that does not come leaves
  the trace as it was.
- Compared with the chains on 2026-12-25: every one of the 248 swaps paid out in ether, USDT, USDC or TRX on Ethereum and
  Tron in 14 hours has a payment of exactly the listed amount from SideShift's wallet, and so have the 43 in ether
  and USDC on Base and Arbitrum in 18 hours. USDT0 on Arbitrum comes from another wallet. In bitcoin SideShift pays from the
  coins its customers paid in, from no fixed address.

### Not supported (yet), and why

- **BNB Smart Chain:** no free address-history source found. Etherscan v2 returns
  *"Free API access is not supported for this chain"* for `chainid=56` (checked
  2026-11-25). Possible later via a self-hosted node.
- **Solana:** full history is too large to self-host; free APIs are too limited for tracing.

## Prices

What the traced payment was worth in dollars is shown as an estimate (ADR-0164). The worth of ether, bitcoin and TRX at one minute is also
read to compare a payment into FixedFloat or SideShift with what the service paid out (ADR-0134). Ether and TRX come from the ledgers
themselves, no price service asked (`ct-providers/src/prices.rs`):
- **Ether and bitcoin:** `slot0()` of Uniswap V3's WETH/USDT and WBTC/USDT pools (0.05%) at the block of that
  minute, by an `eth_call` to Alchemy.
- **TRX:** the price in the last trade before it in SunSwap V3's WTRX/USDT pool, one event from TronGrid.
- **USDT and USDC** count as one dollar. The pools against USDT are used because those against USDC read about
  0.06% lower. Each was within 0.05% of the market's minute price where compared (December 2026).

For the worth of a traced payment:

- **BTC:** mempool.space `/api/v1/historical-price?currency=USD&timestamp=…` (`ct-providers/src/coin_price.rs`), one or two requests a trace and only
  where the trace was read from that host. It keeps a price an hour since December 2022, one a day from March 2022 and one a week before; now and then an
  answer lacks the hours of a later day (seen for September 2023) and is that day's first price. Between two prices a day or a week apart and at most 20% from each other
  the line between them is taken, else nothing is shown. Compared with Bitstamp's hourly price (December 2026): 15 times since 2023, at
  most 0.1% off; against Coinbase's price of the payment's own minute, 9 times, at most 1% off; between weekly prices, 51 times from 2012 to 2022, half within 2%, the
  worst 10.4%. Between daily prices, against the host's own hourly ones since 2023 (32,032 hours): half within 0.5%, 99 of 100 within 3.8%, the worst 12.2%.
- **ETH, WETH and TRX:** the two pools above. Compared with Coinbase's and Binance's minute prices at 15 times: at most 0.4% off. Uniswap V3 opened in May
  2021; before that, no worth is shown. TRX needs a trade in that pool in the half hour before, so it has none before about mid-2024: a second check found one at 0 of
  6 random times in 2023, 4 of 6 in 2024 and 12 of 12 in 2025 and 2026.
- **USDT, USDC:** one dollar, said as the assumption it is.
- **Any other token:** none.
- **Looked at, not used:** Bitstamp's and Coinbase's public hourly prices are exact for old bitcoin payments too, but would be one more host told of a lookup.
- **CoinGecko public API:** only the last 365 days without a paid plan. Not relied on.

## Attribution (labels)

Implemented in Phase 2; Ethereum and Tron sources added in Phase 4. Every imported pack, its
original source, and every pack or source that was **not** imported (with the reason) is listed
in [`data/labels/SOURCES.md`](../data/labels/SOURCES.md). Before a pack is added, its addresses
are checked on their chain: official contract lists with `tools/import_official.py
--check-chain` (every address must have contract code), and GraphSense packs by the review
recorded in `tools/import_graphsense.py` (wrong-chain and testnet entries are skipped there; a
BTC or TRX tag on a 0x address is skipped; and the tool stops on a USDT or USDC tag on an EVM
address that is neither in the pack already nor in its `REVIEWED_TOKEN_TAGS`, since such a tag
does not say the address is used on Ethereum, until a person has checked it there).
Confidence mapping for GraphSense data: authority / service-owned / ledger data → high,
research ("forensic") → medium, web crawl or untrusted → low.

| Source | Licence / terms | Use |
|---|---|---|
| OFAC SDN list (sanctionslistservice.ofac.treas.gov) | US government work, public domain | Sanctioned addresses |
| Exchange proof-of-reserves address lists (published by the exchanges; read directly by `tools/import_exchanges.py`, ADR-0044; the 2022 lists via GraphSense) | Published for public verification; addresses and the exchange's own description only | Exchange wallets (`ex-*` packs) |
| Protocol documentation and official deployment records (contract addresses of DEXs, bridges, mixers) | Public facts; taken only from documentation or permissively licensed official repositories (a list that exists only under BUSL is not used) | DeFi / bridge / mixer contracts (`tools/import_official.py`) |
| Ledger data (e.g. `owner()` of the USDT contracts) | Public | Token issuers (`tether-usdt-issuer`); re-checked with `--check-chain` |
| GraphSense TagPacks (github.com/graphsense/graphsense-tagpacks) | Repository is MIT; **each pack must be checked individually**, some are derived from sites whose terms forbid redistribution | Candidate import, pack by pack |
| Our own heuristics | — | Behavioural classification (e.g. "likely exchange") |
| User-added labels | User's own | Stored locally, optionally contributed back |

Every source looked at, used or not, with its status is in [`LABEL_SOURCES.md`](LABEL_SOURCES.md).

**Not used:** scraping explorer label pages (e.g. Etherscan name tags). Their terms forbid
it, and it would put the project at legal risk.

## Privacy

Every public API sees the addresses you query. Self-hosting removes this:

- Bitcoin: Bitcoin Core + electrs/Esplora (~0.7 TB disk)
- Ethereum: an archive node with traces (multi-TB)
- Tron: java-tron full node (multi-TB)

Contract names and method names (Ethereum) are asked of Sourcify, which sees the contract
addresses and selectors of what you open, not the wallets you trace.

All are free software. The Esplora adapter takes a base URL in code, but the app does not
yet offer a setting for it (planned); until then every query goes to the public services
above, and on fallback to both.
