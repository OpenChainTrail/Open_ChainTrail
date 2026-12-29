# Data sources

Every source is free. Rate limits are mostly unpublished and change without notice, so the client asks each host slowly and backs off on
HTTP 429 (waiting at most 15 seconds for a Retry-After). A source that keeps failing (rate limited, down, or blocking with 401, 403 or 451)
is skipped for 60 seconds and the fallback is used. An answer that cannot be right is a data error and is never cached.

Sources used before and dropped: Etherscan (ADR-0022, ADR-0023) and eth.blockscout.com, whose data had silent defects
([below](#found-by-these-checks)). What was measured on the way, such as the trial of Alchemy alone, is in ADR-0017 to ADR-0024.

## Chain data

| Chain | Primary | Fallback | Key needed | Notes |
|---|---|---|---|---|
| Bitcoin | mempool.space (Esplora API) | blockstream.info (Esplora API) | No | Address stats, address txs (25/page), tx detail with prevouts, **outspends** (needed for forward tracing); historical BTC price in USD/CAD offered (not used: see Prices) |
| Ethereum | **eth-mainnet.g.alchemy.com** (the user's free key; ADR-0023) | — (no fallback: without a key Ethereum stops and says so) | **Yes**: a free Alchemy key, saved in Settings or in place where a page asks for it (ADR-0042) | Native, internal and ERC-20 transfers, transactions (node receipts), address details, token balances. "Verify facts" checks it against Infura, with a second free key (below) |
| Arbitrum One, OP Mainnet, Base | **arb-, opt-, base-mainnet.g.alchemy.com** (the same key; ADR-0026) | — | **Yes**: the Alchemy key, with these networks enabled in the user's Alchemy app | As Ethereum, but **no internal transfers on Arbitrum One and OP Mainnet** (Transfers API: "not supported for this network"; traces are a paid feature): native histories are checked against `eth_getBalance` and unlisted ether is reported. Base lists them |
| Tron | api.trongrid.io | apilist.tronscanapi.com (account, tx, tip only) | No (optional free TronGrid and Tronscan keys in Settings; ADR-0020) | TRX transfers with internal transfers and fees, TRC-20 transfers, transaction info with event logs |

### Ethereum: eth-mainnet.g.alchemy.com (the reader, ADR-0023)

Code: `ct_providers::Alchemy`; as a second source for traces read before ADR-0023, `crates/ct-verify/src/account/eth/alchemy.rs`.

| Need | Call (JSON-RPC POST to `https://eth-mainnet.g.alchemy.com/v2/<key>`) |
|---|---|
| Transaction, receipt, block (hash, time) | `eth_getTransactionByHash`, `eth_getTransactionReceipt`, `eth_getBlockByNumber` (archive: the whole history) |
| Internal transfers of a transaction | `alchemy_getAssetTransfers` for its block, `category: ["internal"]`, kept for its hash |
| Whole histories | `alchemy_getAssetTransfers` from and to the address: `external` + `internal` (native), `erc20` with `contractAddresses` (one token) |
| Payments between two times (`payments_between`, ADR-0127) | the first and last block found by the blocks' own times (`eth_getBlockByNumber`, 4 to 8 of them), then one `alchemy_getAssetTransfers` for ether and tokens together: `contractAddresses` filters only the tokens (checked 2026-12-24); up to 10,000 rows, never cached |
| Activity counts | nonce at the tip block (`eth_getTransactionCount`; none for a contract, `eth_getCode`) plus distinct top-level transfers to it; ERC-20 transfers from and to it |
| Contract flag, tip | `eth_getCode`, `eth_blockNumber` |

- **Free plan:** 30 million compute units a month, 300 a second; the client keeps to 250. A Transfers API page costs 120, `eth_getLogs` 60,
  `eth_call` 26, a node call or token balances 20, a token's name 10. Full archive data; no Trace or Debug API. `eth_getLogs` covers **10
  blocks** a request at most, so nothing may depend on it.
- **What our own tools may use** (since 2026-12-27, when one tool read ten hours at the allowed pace and used more
  than a quarter of the month unseen): the gate and the measuring tools count what each request costs, say
  before a run what it should use and after it what it used, and end the program before the request that
  would pass the run's most: 1,000,000 units at Alchemy, 2,500,000 credits at Infura, 1,000,000 requests at
  TronGrid, 50,000 at Tronscan. `CT_MOST_ALCHEMY`, `CT_MOST_INFURA`, `CT_MOST_TRONGRID` and `CT_MOST_TRONSCAN` set
  another most for one run. The app counts and stops nothing (`ct_providers::allowance`).
- **Histories:** `alchemy_getAssetTransfers`, 1,000 rows a page, oldest first. A `pageKey` lives 10 minutes, so pages end at block boundaries
  and cursors are block numbers. A list longer than 100,000 rows is an error, never a short list. `rawContract.value` is the exact amount in
  hex, `uniqueId` tells rows apart. It lists no fees, and leaves out zero-value internal transfers and `delegatecall`s.
- **Failed sent transactions** are not listed, and their fees with them: the nonce at the window's ends says how many are missing, and each is
  found by halving. Receipts give position, status and fee. Token histories carry the log index (`tx_index` 0). Busy-wallet counts stop at
  10,000 rows.
- **WETH** wraps and unwraps are the address's ether moves to and from the WETH contract, confirmed by receipts (ADR-0021).
- **Before Byzantium** (block 4,370,000) receipts have no `status`: success is unavailable there, never guessed.
- **Rows from replaced blocks** can stay in the list (ADR-0029): settled from the chain where rows contradict each other or a receipt; a lone
  one is found by "Verify facts" by the block's time.
- **Key:** sent as `Authorization: Bearer`, never in a URL by the reader; removed from every error. A bad key answers HTTP 401.
- **Bridges** (contracts, selectors and checked implementations are in the records): ZKsync asks the Bridgehub which contract is the chain's
  (ADR-0030); Hop's token comes from Hop's own list and is asked of each bridge by the verifier (ADR-0031); Synapse and Wormhole are read only
  under implementations whose source was checked (ADR-0032, ADR-0033); Circle's CCTP is read from both chains, not from Circle's own lookup,
  whose terms allow business purposes only (ADR-0117). Names of chains come from each project's published list and are shown as attributions.
- **Terms** (v3.0, updated 2025-06-27, read again 2026-12-13): one's own purposes, no resale or sharing of an account, no spreading over
  accounts to get around limits, no scraping, no benchmarking against competitors. No attribution asked, nothing limits keeping or publishing
  chain data. So each user uses their own key, and the project publishes no comparison of providers.

### Ethereum: mainnet.infura.io (the verifier, ADR-0023)

Code: `crates/ct-verify/src/account/eth.rs`, `eth/infura.rs` and the balance checks in `account/check/`.

| Fact | How Infura checks it |
|---|---|
| Transaction: block, time, position, sender, success, fee, value, `Transfer`, `Deposit` and `Withdrawal` logs | Its own transaction, receipt and block |
| Internal transfers (no traces on the free plan) | The balance of the receiver or sender at the block and the one before must equal what the trace knows moved. One equation per address: a transfer is confirmed only as the address's one unconfirmed internal transfer, repeated until nothing more is confirmed. Otherwise a stated gap |
| Whole native histories | Balance at the window's end less before its start = in − out − fees, and the nonce rose by the number sent. Otherwise a stated gap (mining rewards, staking withdrawals, a self-destruct's refund and a contract's own nonce are in no list) |
| Whole token histories | `eth_getLogs` in windows of 10,000 blocks from the token's first block, at most 800 queries; wider windows by `balanceOf` at both ends, with a note saying so |
| Contract flag | `eth_getCode` |
| Activity counts | The nonce, where it is at least the number claimed (ADR-0024); else a stated gap |

- **Free plan:** 3,000,000 credits a day (HTTP 402 past it), 500 a second (HTTP 429); requests are spaced 520 ms apart. 80 credits for most calls,
  255 for `eth_getLogs`, 1,000 for `eth_getBlockReceipts`. Full archive data; no Debug or Trace API. `eth_getLogs` covers at most 10,000 blocks
  and 10,000 results.
- **Key:** in the URL path only, so it is removed from every error.
- **Terms** (MetaMask's, June 2026): the key is for one's own use, not to be sold or shared; no scraping except as a plan permits, no avoiding
  limits, no use of its marks. Nothing limits keeping or publishing chain data.

### Tron: api.trongrid.io, apilist.tronscanapi.com

Code: `ct_providers::TronGrid`, `ct_providers::Tronscan`.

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

- **Pace without a key:** TronGrid one request in 500 ms, Tronscan one a second.
- **Pace with a key** (`TRON-PRO-API-KEY`, a separate key for each, ADR-0020): 250 ms at both. Asked too fast, a key is locked out: TronGrid above
  about 3 a second for 30 seconds, Tronscan above 5 a second for 17. A refusal that states its suspension is waited out once, with every
  request to that host held (`suspended_for` in `http.rs`).
- **TronGrid counts credits, not requests:** a transaction or receipt passes every 0.25 s; a block by its number needs 0.5 s; its lists
  (`/v1/`) 650 ms; `/v1/accounts/{address}` 1.1 s (`KIND_GAPS`). JSON-RPC batches are refused at once. A key has 3,000,000 a day; the answer
  "Exceed the user daily usage" cannot be waited out, so a look-up goes on at Tronscan (ADR-0155).
- **Order:** both lists sort by time only, and no endpoint gives a transaction's place in its block without the whole block.
  `min_timestamp` and `max_timestamp` compare by the second.
- **TRC-20 list:** no block number and no event index; it also lists `Approval` (skipped). Heights follow from Tron's 3-second slots, then
  from the account's transactions, Tronscan's list, and single look-ups (ADR-0118).
- **Fees:** `ret[0].fee` and `fee` are the TRX burned by the sender. In Tronscan's `/api/transaction-info`, `cost.fee` is only the "other" part
  (total = `net_fee` + `energy_fee` + `multi_sign_fee` + `memoFee` + `fee`); in its list rows it is the total, and rows of about mid-2021 and
  before have none. Energy from staked or rented resources costs no TRX.
- **Results:** a system contract (TRX and TRC-10 transfers, votes, freezes) is in a block only once it executed. Its `contractRet` is missing up to
  block 3,111,652 and from two block producers in June 2019 (about blocks 10,403,100 to 10,465,000): such a transaction is read as executed. A
  system contract with any other result, or a contract call without one, is an error.
- **Counts:** TronGrid has none (its summary counts one page of 200); Tronscan counts transactions and TRC-20 transfers.
- **Payments between two times:** `only_from=true` leaves out what a contract itself paid inside calls, and what reached an address inside calls is
  only on the whole list, so that is the one read for payments in. Up to 25 lists of 200 rows a coin, never cached.
- **Not in the history:** TRC-10 assets, staking, voting rewards and other balance changes that are no transfers.
- **TRC-10 sales and Bancor exchanges** (ADR-0039): TRX paid at a sale is a transfer to the token's issuer. TRX through a Bancor exchange is stated from
  the node's `/wallet/` answers, not from TronGrid's `/v1` list, which writes their token ids as the hex of their hex.
- **TronGrid's terms** (supplied by the owner, 2026-12-07): the API is meant for this use; no getting around limits; keys are not shared or
  resold, so the app ships none; no attribution asked. In a key's own settings the User-Agent, request and contract allowlists and JWT must stay
  off, or the app's requests are refused.
- **Tronscan's terms** (of 2022-01-04, read 2026-12-13): section 6 forbids third-party applications **without prior written consent, which
  ChainTrail does not have**. This is a known open risk; the owner chose on 2026-12-13 to keep it, as no free independent replacement was
  found. Section 1 excludes residents of mainland China, Taiwan, Hong Kong, the United States and Singapore, and sanctioned parties: Settings
  tells users to check. Its name is used in plain text only, its logo never; it is a cross-check, never trusted alone.

### Bitcoin's two hosts

mempool.space bans callers who repeatedly exceed its limits; blockstream.info is "rate-limited for prototyping and light use". A trace asks up to 12
questions at once and still sends each host one request per quarter of a second; after 5 seconds without an answer the other is asked (ADR-0113).
blockstream.info refused everything for minutes after 1,383 requests at four a second, so a check asks it for at most 600 proofs in 20 minutes
(ADR-0122). The app and the gate never run two clients of one host at once.

## Verification (ADR-0015)

The fact checker (`crates/ct-verify`) reads the chain itself, live, never through the cache, with its own request and parsing code. For Bitcoin
it asks both hosts:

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

A source that serves bytes not hashing to the txid is not trusted for them. Sources that name different blocks, or fail, leave the fact "not
verified", never "wrong".

**Ethereum and Tron** cannot be proved this cheaply. A fact is agreed when at least one second source confirms it and none contradicts it;
contradicted with no source agreeing, it is "wrong"; sources disagreeing, or none able to answer, is "not verified". A history the trace read
must hold every transfer the sources see touching that address, in that asset, in the blocks it read.

| Chain | Source | What it checks | Limits |
|---|---|---|---|
| Tron | api.trongrid.io's node (`/wallet/…`) | The raw transaction must hash to its id; sender, address paid and amount are compared with those bytes, so they are proved. Block, time, fee, success, events and internal transfers count only where Tronscan agrees too, else "checked by one source only" (ADR-0020 addendum) | Same operator as the lists the trace reads |
| Tron | apilist.tronscanapi.com (`/api/transaction-info`) | Block, time, success, fee, TRX and TRC-20 transfers (not internal) | Another operator's index |
| Tron | Tronscan's lists, read once before the transactions | Whole histories, and transactions read only in histories (ADR-0093); block times from the node's headers and the 3-second slots | Pages of 50, only the first 10,000 rows of a listing: every request restarts at a block boundary; what cannot be read whole is an error |
| Tron | TronGrid's lists | Activity counts, as bands of 1,000 and 10,000 | Counts TronGrid itself gave are not checked |
| Ethereum | mainnet.infura.io, with a free key | Everything in the section above, for the whole history | No traces |
| Ethereum | ethereum-rpc.publicnode.com, without a key | Block, time, position, sender, success, fee, value, `Transfer` and WETH events, contract flag | Receipts for about the last week, blocks from 15,500,000 on; older data is "not verified". Never internal transfers or histories |

- Nothing is checked against the source that gave it: a recording keeps the source of each transaction, address and history.
- A transfer a history lacks is **wrong** when its own transaction, read from a second source, shows it; listed but not shown there, it is **not
  verified**.
- Counts are compared as bands (busy or not, Medium or High).
- Recordings made before 2026-12-05 hold no chain tip: they are checked up to the highest block they hold, with a stated gap.

### Found by these checks

In eth.blockscout.com's data (December 2026), and why it is not used:
- **Missing logs**, silently: none for some 2020 transactions with successful USDT transfers (blocks 10081755, 10081906, 10109549, 10340642).
- **Wrong gas used, so wrong fees:** 8 of 26 transactions of one account (`0x5e90…291b`).
- **An unprocessed block:** the internal transfers of block 23,397,594 were still missing more than a year later.

## Other services

### Contract and method names: sourcify.dev, api.4byte.sourcify.dev (ADR-0024)

No key, no stated limit; 250 ms between requests. Only contract addresses and 4-byte selectors are sent.
- **Contract names** from the verified source. "Verify facts" asks again and checks that Sourcify's code hash equals the one Infura gives.
- **Method names:** from the called contract's verified ABI (a fact); else from up to three implementations of a proxy, or the signature database,
  only where the selector's hash matches ("probably", with how many other names share it).
- Its code is MIT; no data licence is stated. Only a name and a code hash per contract are stored.

### THORChain: gateway.liquify.com (ADR-0104)

- `GET /chain/thorchain_api/thorchain/tx/status/<ID>` (upper-case hex, no `0x`): the network's record of a payment in, its memo and each payment out. No
  key. At most 4 records a trace (`MAX_SWAP_READS`), only when a forward trace pays into the network.
- An id the network never saw answers 200 with only `stages.inbound_observed.started: false`: read as "no record".
- Amounts are in hundred-millionths of any coin. Assets are `CHAIN.SYMBOL-CONTRACT`, the contract in upper case, a Tron contract too.
- It is no archive: it answers for today's vaults, not for an earlier height.

### NEAR's public ledger: FastNEAR (ADR-0125)

- `transfers.main.fastnear.com`, `tx.main.fastnear.com`, and one view call at `rpc.mainnet.fastnear.com` (which Bitcoin coins the bridge holds).
  History since January 2025. A payment takes 2 to 5 requests of the first host and as many of the second.
- Without a key each host answers about 10 requests of one internet address, then refuses for more than 7 minutes: the app leaves it alone for
  10 minutes and says so. With a free key (`CT_FASTNEAR_KEY`): 1,000 a minute, from 500,000 credits given once. 403 is a wrong key, 402 no credits.
- A record counts only from the contract whose record it is (`omft.near`, `omni.bridge.near`, `btc-connector.bridge.near`, `intents.near`), in a step
  that succeeded.
- **Not used:** the service's own lookup (1click.chaindefuser.com), whose terms allow business use only.

### SideShift: sideshift.ai (ADR-0128, ADR-0143)

- `GET /api/v2/recent-shifts?limit=100`: the latest 100 finished swaps, about 100 minutes back; coins, networks and amounts, no address and no
  id. `createdAt` is when the swap was ordered; the order is that of finishing. A scheduled job asks every five minutes at most.
- The rows are kept on the branch `data/sideshift-swaps`, a file per day, with the stretches without a hole in `periods.csv`. The app reads those
  files from raw.githubusercontent.com, about 100 KB a day.
- Compared with the chains on 2026-12-25, all 248 swaps paid out in ether, USDT, USDC or TRX on Ethereum and Tron in 14 hours have a payment of
  exactly the listed amount from SideShift's wallet.

### Not supported (yet), and why

- **BNB Smart Chain:** no free address-history source found.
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
- **CoinGecko public API:** only the last 365 days without a paid plan. Not used.

## Labels

Where the built-in names come from is kept with the project's own records (ADR-0171). The credits that licences ask for
are in the notices installed with the app and in [`data/labels/CREDITS.md`](../data/labels/CREDITS.md). Labels a user adds are
stored on their own computer.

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
