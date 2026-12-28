# Roadmap

What is still open, by phase. Everything finished is in [ROADMAP_DONE.md](ROADMAP_DONE.md), word for word.

## Where things stand

The app traces Bitcoin, Ethereum, Tron, Arbitrum One, OP Mainnet and Base, forward and backward, names what it
reaches from its labels, shows a trace in several views, keeps cases and writes reports. Its facts are checked
against second sources, and a release needs the accuracy gate. All phases below are usable; what is left is
listed under each.

**The largest open pieces**
- Releases: code signing for the installers ([Phase 3](#phase-3-desktop-app)).
- Measuring more: change detection at ordinary wallets, more truth for the account rows, more golden cases and
  scenario paths ([Phase 1](#phase-1-bitcoin-tracing-cli), [Accuracy control](#accuracy-control-adr-0015)).
- Labels: the next sources, and lists refreshed ([Phase 2](#phase-2-labels)).
- Bridges: arrivals on more chains, and more bridges read ([Phase 5](#phase-5-cross-chain-and-reports)).
- Tests of the tests, and small items in the app
  ([Phase 6](#phase-6-investigation-workspace-adr-0036-after-the-release-gate)).
- Not started: [Later](#later), such as watchlists, more chains and a mobile app.

Dates are not committed; quality is.

**When you finish an item:** tick its box, and in the same commit move it, unchanged, to the end of the same heading
in [ROADMAP_DONE.md](ROADMAP_DONE.md). If only a part is finished, move that part and leave the rest here as an
item of its own. A new item goes under the heading it belongs to, in one to three lines; the detail belongs in a
decision record. CI refuses this file when it grows past its line limit (`tools/check_architecture.py`).

## Phase 0: Foundations
Finished items: [ROADMAP_DONE.md](ROADMAP_DONE.md#phase-0-foundations).
Nothing is open.

## Phase 1: Bitcoin tracing (CLI)
Finished items: [ROADMAP_DONE.md](ROADMAP_DONE.md#phase-1-bitcoin-tracing-cli).

- [ ] Golden cases from public documents (moved to Phase 2: needs sourced labels)

### Follow-ups found during Phase 1

- [ ] Calibrate heuristic weights against labelled data (ADR-0035 B.6: a separate decision, judged on held-out
      cases). First lead: exchange accounts 7 of 37 not stopped at (27 before the deposit rule, ADR-0045;
      [ERROR_RATES.md](tracing/ERROR_RATES.md))
- [ ] A measured row for payout chains (chains whose owner a court record or the service states), before any
      rule stops at one or folds the ends behind it
- [ ] A measured row for OKX's Ethereum deposit addresses, as there is one for Tron (ADR-0096; needs the keys; about 300 addresses for 35 decided)
- [ ] The transaction page's change mark by the change card as well (ADR-0123)
- [ ] Change detection at ordinary wallets: still not measured (published test seeds' wallets hold too few
      payments with change, ADR-0096); needs wallets whose own descriptor is published and used
- [ ] "Are these wallets connected?" (ADR-0115), next: a lookup in groups made from the whole ledger before the
      live search further out; the same moments shown as a fact between two Ethereum or Tron wallets; a comparison saved to a case and
      printed in a report; the traces' own use of shared spends (`start_wallet_named`, `name_service`,
      `add_common_inputs`) leaving out purchases as this does (`joint`)
- [ ] Let the user "continue through" a detected service or CoinJoin from a lead

## Phase 2: Labels
Finished items: [ROADMAP_DONE.md](ROADMAP_DONE.md#phase-2-labels).

- [ ] Bridge deposit addresses (needed with Ethereum support, Phase 4): bridge **contracts** are labelled
      (canonical L2 bridges, Wormhole, BTTC, Hop, Synapse, Ronin; Phase 4); Celer, Across, Stargate and
      Allbridge lack a permissively licensed official list (`tools/import_official.py` REJECTED)
- [ ] The whole-ledger grouping as a repeatable tool (ADR-0135: the study's scripts and 12 GB of working data are
      outside the repository)
- [ ] WalletExplorer's groups (ADR-0107) read for other confirmed addresses (court-named deposit addresses, third
      parties' tags): a weaker name on the same grouping, to be measured before anything is built
- [ ] "Possibly an address at a named exchange" (ADR-0100) on the rollups, and for ether on Ethereum once a busy
      wallet's first payments can be read without a request per transaction
- [ ] Labels, next stages (ADR-0044 point 6; sources in `docs/LABEL_SOURCES.md`): official acts beyond OFAC and
      an OFAC refresh, the court-record reader, incident packs from open datasets; an entity register; time-aware endpoint decisions for ended listings
- [ ] A payment that goes straight to a labelled deposit address: end the trace there by that label alone, on every chain.
      Now Bitcoin asks for three other labelled addresses in a sweep, and Ethereum and Tron follow one step on (ADR-0165);
      a wider rule, so it needs its own measurement and the owner's yes
- [ ] Rule 15 on ether: a sweep that leaves a fixed fee reserve fails the 1% test (36 of 37 tagged Binance deposit
      addresses missed); a change needs its own measurement and decision record (ADR-0101 point 7)
- [ ] Still to find a route for: the full wbtc.network list, ProBit's wallets (no list of its own,
      no court record found, 2026-12-20; ProBit closed in February 2026), and anything above Low for the hot
      wallets of Coinbase, Gemini, MEXC and Upbit (Upbit's 2019 theft notice would fit ADR-0091 once it can be
      read: its site answers our client with a browser check), fixed Bitcoin addresses of Changelly or the old
      ShapeShift (none exists by their own word; no filing prints one)

## Phase 3: Desktop app
Finished items: [ROADMAP_DONE.md](ROADMAP_DONE.md#phase-3-desktop-app).

- [ ] Code signing for installers (ADR-0034 point 7: macOS needs Apple's paid programme; Windows maybe free
      for open source through SignPath Foundation, the owner applies)

## Phase 4: Ethereum and Tron
Finished items: [ROADMAP_DONE.md](ROADMAP_DONE.md#phase-4-ethereum-and-tron).
Nothing is open.

## Phase 5: Cross-chain and reports
Finished items: [ROADMAP_DONE.md](ROADMAP_DONE.md#phase-5-cross-chain-and-reports).

- [ ] Bridge matching (deterministic where the protocol allows, probable otherwise)
  - [ ] Token withdrawals from the rollups (burned on the rollup: matched at the burn, not at a bridge)
  - [ ] Withdrawals not read yet (ADR-0027 Consequences): OP Stack messages carrying ether through
        the messenger other than the standard bridge's; a withdrawal whose relay failed and was
        replayed later (followed to the replay); Arbitrum Nova; withdrawals before OP Mainnet's
        Bedrock and Arbitrum's Nitro
  - [ ] Unlisted ether in the same block as the wallet's own transaction (a swap or withdrawal paying
        it ether): balances cannot order them within the block, so the branch stops there; a
        transaction's own internal transfers (receipt logs, or a trace API on a free plan) could
  - [ ] ZKsync deposits not read yet (ADR-0030 Consequences): base-token deposits into chains whose
        currency is not ether (their fee is in that token); tokens of the chains bridged back
  - [ ] Hop not read yet (ADR-0031 Consequences): arrivals (Hop's message through the other
        chain's bridge; Circle's mint for its CCTP bridge is found by ADR-0117's reader, not yet asked); deposits from the other chains to Ethereum
  - [ ] Synapse not read yet (ADR-0032 Consequences): deposits that swap first (into nUSD, paired
        with no transfer), its redeem records (burns), its CCTP router and bridge, its RFQ bridge
        (`FastBridge`), arrivals
  - [ ] Wormhole not read yet (ADR-0033 Consequences): messages under the token bridge
        implementation not on Sourcify (blocks 15,521,728 to 15,575,860); other apps publishing
        through the core (NTT, relayers, its CCTP integration); deposits back to Ethereum;
        redemptions (arrivals)
  - [ ] Decode more bridges: Starknet's legacy
        `LogDeposit` and `DepositWithMessage`; Scroll's USDC gateway (not in Scroll's published
        list, so not labelled)
  - [ ] Arrivals of the bridge deposits already read: Scroll, Linea, Starknet, Ronin and the ZKsync chains as account
        chains; Arbitrum
        retryable tickets followed to their redemption
- [ ] Circle's CCTP (ADR-0117, "Not decided here"): backward through a mint; a payment swapped to USDC before the
      burn; Polygon, Avalanche and Solana as destinations
- [ ] Maya Protocol; a swap instruction in a Tron or Ethereum payment to a vault no label names; the swap record
      checked by "Verify facts" against a second node; earlier vaults dated from the records (ADR-0104, "Not
      decided here")
- [ ] NEAR Intents (ADR-0125, "Not decided here"): backward from a payout to the payment in; payouts by its second
      bridge (HOT) read from their own chains; the note checked by "Verify facts"
- [ ] Relay's own record of a deposit: its interface refuses requests without an API key (ADR-0104): the owner's
      decision
- [ ] Bridgers and the vaults (ADR-0147, ADR-0148, "Not decided here"): where Bridgers takes bitcoin since its addresses fell silent on 24 December 2026; Teleport DAO's notes; a vault's addresses on other chains by its key
- [ ] SideShift's list (ADR-0143, "Not decided here"): the payment itself where SideShift pays out bitcoin; which deposit was
      made for a payout, backward; bitcoin paid into SideShift recognised without a label
- [ ] The match through FixedFloat and SideShift (ADR-0134, "Not decided here"): their rates measured again with each
      release, backward, other coins and chains, other services of the kind

## Accuracy control (ADR-0015)
Finished items: [ROADMAP_DONE.md](ROADMAP_DONE.md#accuracy-control-adr-0015).

- [ ] The guard against one person dividing their own money (ADR-0156) for a single payment to 50 or more as well: not tested yet; and
      companies that pay one or two people at a time (`ordered-014` of the names test)
- [ ] Report the Blockscout defects upstream (block 23,397,594, missing logs in blocks 10081906 and
      10340642, wrong gas used): only with the owner's OK
- [ ] Scenario paths not covered yet (ADR-0035 A.14): a WETH unwrap, Arbitrum One's unlisted ether
      (forward and backward: every candidate stopped first), a SunSwap swap
      and a deposit address on Tron; the verifier leaves a contract's first nonce (1, EIP-161) unconfirmed
      in a native history, which kept 8 Safe candidates out
- [ ] More golden cases from court documents (about 30, all chains)
- [ ] Past a deposit address nobody names a trace can go on through the exchange's own unnamed wallets and name another
      service (ordered-014 of `docs/tracing/NAMES.md`; ADR-0156 stops it where the wallet pays many people in batches)
- [ ] Exchange wallet lists refreshed from proof-of-reserves
- [ ] Deposit addresses that sweep to several collecting wallets without labels (OKX's, ADR-0035 B.7): the
      Ethereum exchange-account row is measured with labels off and reads 4 errors of 17. ADR-0053
      covers the labelled case only ("several wallets of one labelled exchange"); what is open is a
      label-free rule, a decision to re-measure the row with labels on (a new version of the row), or to
      accept the 3 errors as the labels-off result
- [ ] More truth for account rows: a Tron exchange account and an owner's own Ethereum or Tron wallet
      described as such in a document (none found yet), rollups
- [ ] EIP-7702 wallets: a wallet that signed EIP-7702 authorizations raises its nonce for each,
      so the nonce completeness check of its ether history cannot close and the trace ends there with a
      data error (TRACING.md §8). A rule that counts the address's authorizations (recover each tuple's
      signer, or accept the residual where the code shows a delegation change and the block has type-4
      transactions), an ADR-0023 addendum, a real type-4 fixture, and the same allowance in the
      verifier's nonce arithmetic
- [ ] Ethereum internal transfers numbered by the transaction's own order in histories too:
      today a history numbers an address's own rows, so one transfer can carry different numbers in the
      sender's and recipient's histories and two transfers between one pair in one transaction can be
      counted twice (TRACING.md §8). Changes stored history pages: recordings and goldens re-recorded
- [ ] "Verify facts" recomputes each bridge arrival's derived transaction hash from its own reading of the
      Ethereum receipt (ADR-0026 addendum of 2026-12-18): OP Stack type `0x7e` and Arbitrum
      ether type `0x64`, own RLP and keccak; fixtures of each kind recorded live
- [ ] "Verify facts" compares a bridge deposit's protocol too: `DepositFact` gains the
      protocol, stated by each of the verifier's own decoders; with the next bridge work
- [ ] Gate re-runs: each gate job uploads a "wrong fact seen" marker parsed from its log, and
      `release.yml` refuses a commit when any attempt's jobs left one; until then the written rule in
      `accuracy-gate.yml` (a wrong fact is never re-run away) is what keeps it
- [ ] Activity counts beside the history lists, or several at once (ADR-0093 "Measured": about 150 s more off a
      busy Tron check; the address step has to run apart from the run's state). Looked at on 2026-12-20, not
      done: the lists are Tronscan's (about 54 requests on the measured trace), so the time to win is TronGrid's on
      both sides, the block headers `settle_by_lists` reads and the count pages; running them together means two
      requests to TronGrid in flight at its pace. Whether TronGrid answers that without suspending the key, and
      what it saves, only a live run with keys can show; `check_address` also writes the run's tallies and
      progress as it goes and would first have to return its outcome instead

## Phase 6: Investigation workspace (ADR-0036, after the release gate)
Finished items: [ROADMAP_DONE.md](ROADMAP_DONE.md#phase-6-investigation-workspace-adr-0036-after-the-release-gate).

Gap audit of the owner's UX specification: `docs/UX_AUDIT.md`.
- [ ] 3D view, later: every point of the largest traces (the view now draws
      the 600 largest and says so); a look at WebGL in WebKitGTK on a Linux test build.
- [ ] Later (ADR-0042): recorded real Ethereum examples that run without a key, marked as recordings
- [ ] Narrow the desktop window's permissions to `core:event:default` (drop `core:default` from
      `app/src-tauri/capabilities/default.json`; the UI uses only `invoke` and `listen`, the save dialog runs in
      Rust), after a smoke test of a test build on each system: a trace with progress, Verify facts, every save
- [ ] Later (ADR-0046): the bound on backward Bitcoin traces and on Bitcoin flows and graph edges
- [ ] Later: count a busy Tron address's activity with fewer requests (a second counting source)
- [ ] Later: one scroll region in the results column: the details/list split is the
      ADR-0036 stage 6 design and stays until the owner decides
- [ ] Later (ADR-0055): the 3D view's overlays (left to the Deep Orbit work)
- [ ] OKX's earlier snapshot files read back with `--replay`, as HTX's and Bybit's are
- [ ] More RECAP searches for exchanges' own statements of their wallets (ADR-0078 lists the gaps)
- [ ] Mutants of the fact checker's account checks that no test notices yet (looked at 2026-12-23, none changes a
  verdict): `balances.rs:34`, `bands.rs:30` and `:87`, `history_check.rs:321`, `compare.rs:185`, `deposits.rs:87-88`;
  the other files of `account/check/` were not gone through one by one. The weekly run keeps the list in one issue.
- [ ] Mutation runs for the reference implementations (`tests/reference_*`: they are tests, so a run needs its own
      check of what would catch a mutant there)
- [ ] Read the first Stryker runs of `model.ts`, `routeTable.ts` and `report.ts`, and what is left of `format.ts`
      (53 of 517 after the sample, most equivalent: a `BigInt` that throws the check's own `RangeError`, message
      words; `distinctShortIds`' round limit and `shortSeed`'s optional groups to look at)
- [ ] The rest of the first weekly mutation run's survivors to read: ct-heuristics `btc/coinjoin.rs` 30, `btc/shape.rs` 13, `btc/change.rs`
      7, `btc/deposit.rs` 6 (threshold edges and arithmetic); ct-trace `btc.rs` 86, `btc/backward.rs` 51,
      `btc/forward.rs` 25, the account engine 131 (now `account/engine/`), `account/allocate.rs` 41, `bridge.rs` 16,
      `graph.rs` 13, others 14. Only the crate's own tests ran: plant each by hand against ct-verify's reference
      comparison before adding a test. The first runs of the fact checker, parsers, labels and Stryker parts are
      still to come
- [ ] A mutation run on a pull request that changes a rule, limited to the files it changes
- [ ] "Possibly an address at" on Ethereum and the rollups: measure first (ADR-0100)
- [ ] Bitcoin "swept into it" as a name for a busy address: needs a sample whose truth does not come from the
      exchanges' own lists (ADR-0100's measurement)
- [ ] Run the deposit check before the busy-wallet check: an engine change, needs busy deposit addresses stated
      by an independent source
- [ ] Small display items: a shortened address can break across two lines in the Story and the
      lead panels (it is plain text there); the graph at 200% zoom shows part of itself

## Working with more than one AI (ADR-0097)
Finished items: [ROADMAP_DONE.md](ROADMAP_DONE.md#working-with-more-than-one-ai-adr-0097).

- [ ] A first Copilot task that tries the hook and the handover end to end; Copilot's training opt-out (the owner's)

## Later

- Several starts (ADR-0095), not done: starts chosen by a typed date range on an address page; several Bitcoin
  starts traced backward; a sampled short-trace set of traces from several starts
- Watchlists and alerts when traced funds move
- Self-hosted node presets for privacy
- More chains (e.g. BNB Smart Chain via own node, Litecoin via Esplora)
- CoinJoin demixing, ML-based entity classification
- Mobile app (same Tauri codebase)
- Court-oriented reporting (methodology appendix, error rates)
