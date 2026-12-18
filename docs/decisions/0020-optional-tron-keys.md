# 0020: Optional TronGrid and Tronscan keys

**Status:** Accepted (2026-12-07).

## Context
Tron traces read from api.trongrid.io and ask apilist.tronscanapi.com for address facts and
block heights; "Verify facts" checks Tron against TronGrid's node API and Tronscan
(ADR-0015). All of it works without a key, but without one both services limit requests by
IP address, so the client paces itself to about 2 requests a second (TronGrid) and 1
(Tronscan), and long Tron traces and their checks are slow. Both offer free keys. The owner
decided (2026-12-07) to add both, as part of setting the program up, like the Etherscan and
Alchemy keys.

## Decision
1. **Both keys are optional.** Tron keeps working without them, exactly as before; a key
   only raises the services' limits. Settings has two sections, "TronGrid key (optional:
   faster Tron)" and "Tronscan key (optional: faster Tron checks)"; the CLI reads
   `CT_TRONGRID_KEY` and `CT_TRONSCAN_KEY`, else the keys saved in the app.
2. **A key goes only to its own host, in a header**: `TRON-PRO-API-KEY`, which both read
   (a made-up key: HTTP 401 `{"Error":"ApiKey not exists"}` from both, checked 2026-12-07).
   The shared HTTP client holds the keys by host (`ct_providers::HostKeys`), so every reader
   (the trace's TronGrid and Tronscan readers, the verifier's own Tron code) sends them
   without each being told, and a key saved in Settings applies at once. A key is never in
   a URL, so it cannot reach a cache key, a recording, an error or a log; an error body is
   scrubbed of it all the same.
3. **A keyed host has its own pace** (`KEYED_HOST_INTERVALS`), measured with real free keys
   (DATA_SOURCES.md), since neither service publishes fixed numbers ("do not hard-code fixed
   limits"): 400 ms for TronGrid, 250 ms for Tronscan. A key asked too fast is locked out for
   a while (TronGrid 30 s above about 3 a second, Tronscan 17 s above 5), so the paces stay
   below; a refusal still slows the client down by itself (HTTP 429), and its retries outlast
   a lockout.
4. **A key is tried before it is kept** (TronGrid: `/wallet/getnowblock`; Tronscan:
   `/api/block?limit=1`): a refused key is not saved; one that cannot be tried now is, and
   the result says so. A saved key the service later refuses fails the request with "the
   saved API key was refused", never silently.
5. **Sources and checks are unchanged**: the same endpoints, the same independence (TronGrid's
   node API and lists are one operator, Tronscan another; the keys change neither).

## Consequences
- Tron traces and their verification are faster for users who add the keys (verifying the
  SDNY golden case, 1,170 transactions: 2,019 s without keys, 1,292 s with both, 2026-12-07;
  all facts agreed either way); nothing changes for those who do not. The gain is mostly
  Tronscan's: TronGrid's free key allows little more than keyless use (about 3 a second).
- Settings now offers four keys: two needed for Ethereum (Etherscan; Alchemy to verify) and
  two optional for Tron.
- The keys are stored like the others (`settings.json`, readable by its owner only, never
  sent to the UI, reports, exports or logs).
- **TronGrid's terms** (supplied by the owner, 2026-12-07; DATA_SOURCES.md): the API is meant
  for this use (its scraping ban covers website content); limits must not be got around nor
  the service overloaded, so the app paces itself under the key's limit and slows down when
  refused; keys are confidential and must not be resold or shared, so ChainTrail never ships a
  built-in or shared key (each user adds their own; keys never go in fixtures, tests or
  commits); no attribution; data may be incomplete or inaccurate, hence the cross-check
  against Tronscan; fees for paid plans only, and limits may change, so `KEYED_HOST_INTERVALS`
  may need updating; Singapore law, SIAC arbitration; no countries excluded. A key's own
  settings page may adjust its rate limit and quota; its User-Agent, request-API and
  contract-address allowlists and JWT must stay off, or the app's requests are refused
  (Settings says so).
- **Tronscan's terms** (corrected 2026-12-13): the text recorded here first, "last revised
  2018-09-21", was the TRON Foundation's developer terms, not Tronscan's. Tronscan's own Terms
  of Service (last updated 2022-01-04,
  https://static.tronscan.org/pdf/TRONSCAN_Terms_of_Service.pdf) say in section 6 that users
  must not "develop any third-party applications that interact with our Services without our
  prior written consent". ChainTrail has no such consent; the owner chose on 2026-12-13 to
  keep Tronscan as it is for now, as a known open risk. Section 1(d) excludes the same places
  listed above (Settings asks users to check); Singapore law. Details in DATA_SOURCES.md.

## Addendum (2026-12-18): which source answered each fact (audit LA-5)
Point 5 said the independence of the checks is unchanged. It was weaker than it read: the Tron
reader is TronGrid with Tronscan as fallback (address facts Tronscan first), and a recording
named only the reader, so "Verify facts" could check a fallback's answer against the source
that gave it. The owner decided (2026-12-18) that a fact confirmed only by the source that
produced it is not independently verified.

1. **Recorded per fact.** `AccountProvider::account_sourced` (beside `tx_sourced`) names the
   source that answered; every wrapper passes it on; the cache keeps an address's facts only
   under the source asked first, as it already did for transactions. A recording keeps the
   answering source of each transaction (`tx_sources`) and each address (`account_sources`).
2. **Excluded per fact.** The verifier leaves out, for each fact, the source that answered it
   and any of its sources that reads the same service: TronGrid's node API source counts from
   the `/v1` lists and calls `/wallet/getcontract`, exactly as TronGrid's reader does for an
   address. A fact no other source can check is "not verified", and the finding names the
   source that gave it.
3. **What each source can answer today** (Tron): a transaction TronGrid gave is checked by
   TronGrid's node API (see the open item) and Tronscan; one Tronscan gave (TronGrid failed),
   by the node API only. An address's contract flag and counts Tronscan gave are checked by
   TronGrid's node API and lists (Tronscan's own checks cover neither); those TronGrid gave
   (Tronscan failed) by no source, so they are "not verified". Whole histories are read from
   TronGrid only (Tronscan cannot page them) and checked against Tronscan, as before.
4. **Older recordings** do not say which source answered. They are checked as before, and the
   result states a gap saying so (a gap is printed by the accuracy gate, never a failure), so
   the stored short-trace set keeps its recordings and reports.
5. **The Bitfinex Tron error-rate rows** said "confirmed by api.trongrid.io (node API) and
   apilist.tronscanapi.com". Tronscan checks no address facts; they now name TronGrid's lists
   as the check and say that the stored cases do not record which source answered. No count,
   error or decided case changed.

**Decided by the owner, 2026-12-18 (the audit's open item):** the trace's TronGrid reader
reads transactions from the node API (`/wallet/gettransactionbyid`,
`/wallet/gettransactioninfobyid`), the same service the verifier's "api.trongrid.io (node API)"
source re-reads to check them. What that source proves from the raw bytes (the hash, the
contract type, sender, receiver and amount of the main contract types) is independent of who
served it; block, time, fee, success, events and internal transfers are not. So, for a
transaction TronGrid gave the trace (or, in a recording that does not say who answered, the
recording's reader), the node API's agreement counts only for what the raw bytes prove: the
native TRX transfers it sees. Agreed needs Tronscan's agreement as well; where only the node
API agrees, the transaction is "checked by one source only" (unverified, naming what was not
checked by a second source), and internal transfers, which Tronscan does not read, are
confirmed only through the balance check that runs after Tronscan agrees. A disagreement with
Tronscan while the node API agrees stays "the sources disagree", never a mismatch: the raw bytes
are the chain's. This can lower the Tron gate's agreed counts (unverified facts are listed, they
do not fail the gate); no gate was run with it yet. `raw_bytes_only` in
`ct-verify/src/account/check.rs`, tested by `trongrid_node_alone_does_not_confirm_what_trongrid_gave`.
