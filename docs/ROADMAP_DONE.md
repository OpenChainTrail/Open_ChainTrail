# Roadmap: what is done

Every finished item of the [roadmap](ROADMAP.md), one line each, under the headings it had there. The number is the
[decision record](decisions/README.md) with the detail. The items word for word, as they were written up to 28 December 2026, are in
[this page's earlier version](https://github.com/OpenChainTrail/Open_ChainTrail/blob/753a696831c045cbe750beda71e0cef736305e19/docs/ROADMAP_DONE.md).

## Phase 0: Foundations
- Architecture, tracing methodology, data sources, decision records; Rust workspace and CI
- `ct-core` domain model; the Bitcoin provider with fixture tests; `btc address` and `btc tx`

## Phase 1: Bitcoin tracing (CLI)
- SQLite cache, a second Bitcoin source, a shared rate limiter
- Heuristics with evidence: transaction shapes, CoinJoin, change, peel chains, clustering, services by behaviour
- Forward and backward traces with limits and pro-rata allocation; leads that always add up to the traced amount

### Follow-ups found during Phase 1
- Bitcoin data kept for good only once 6 blocks deep
- Error rates measured and published (0035), for change against the WBTC contract's requests and for Tron deposit addresses
  against OKX's list (0096)
- Account deposit addresses with labels (0053); a busy wallet's payout chain (0098)
- Fresh-address and fiat-round change signals measured, not adopted (0038); the change score card adopted (0123)
- The wallet that spent the coin, and a service's own sweeps (0105, 0139, 0140)
- "Possibly an address at" a named exchange on Tron, Ethereum and Bitcoin (0100); by who pays the fees on Tron (0150)
- An address without a name worked out on its page, Ethereum first (0190); companies' own wallets too (0197)
- Rule 15 on ether: a sweep that leaves an exact round reserve for fees (0173); 34 of the 37 tagged Binance addresses found
- "Are these wallets connected?" for up to 20 addresses (0115, 0120, 0121)
- One key's label carried between Ethereum, its rollups and Tron (0133); address-poisoning wallets labelled

## Phase 2: Labels
- Label packs in TOML with confidence, checked in tests; the user's own labels; the OFAC importer
- Mixers, markets, ransomware, hacks, scams, mining pools and DeFi contracts; detected services named through labels
- Labels with their basis, role and time; a label from one's own withdrawal (0050)
- Address sets stored compactly, in one data file (0087, 0092)
- The weekly signed label file (0130); where names come from kept apart, with some 50 more finished items (0171)
- Three golden cases from public documents, checked against the originals; the dormancy rule they led to

## Phase 3: Desktop app
- One service for the desktop shell and the local browser mode (0010); React UI with search, address, transaction and label pages
- An interactive graph that stays readable when large (0011); leads with share, confidence and basis
- Exports with provenance: JSON, CSV, PNG, PDF (0014); case files (0013); a demo on recorded data
- Fixes from five audits and the first user test: perpetrator labels followed, CoinJoin and consolidation rules, peel-chain steps free of the hop
  limit, partial results flagged, keyboard use, contrast
- Installers for Windows, macOS (both chips) and Linux with checksums and provenance; the enforced release gate (0034); notices (0009); every
  installer installed and opened by the build (0157)

## Phase 4: Ethereum and Tron
- Readers for Ethereum and Tron with a cache; deposit addresses, gas-funding links
- The account engine, forward and backward, with five allocation rules, fees and re-arrivals (0012); swaps decoded
- Transaction and address pages, trace form, golden cases on real data, real demo recordings
- Token balances; issuer freeze lists as facts (0051); the amount certain under any rule
- Faster: Tron heights from block times and long histories known at once (0118), Bitcoin spends from pages already read (0119), address
  pages in three parts (0124), both Bitcoin sources in a check (0122)

## Phase 5: Cross-chain and reports
- Bridge deposits read from the bridges' own events and checked by a second decoder: OP Stack, Arbitrum, Polygon PoS (0025), Scroll, Linea,
  StarkGate, Ronin, retryable tickets (0028), ZKsync chains (0030), Hop (0031), Synapse (0032), Wormhole (0033)
- Arbitrum One, OP Mainnet and Base as chains, arrivals there, ether they do not list placed by balance (0026); withdrawals to Ethereum (0027)
- Circle's CCTP (0117), THORChain (0104), NEAR Intents (0125), Bridgers and vaults by their notes (0147, 0148), Bridgers from Tron (0177),
  Relay by the number both chains carry (0180), other bridges by the payer's own address, as likely (0184)
- FixedFloat and SideShift: the payout possibly made for a payment (0134), SideShift's own list (0128, 0143)
- Reports as PDF, HTML, CSV and Excel (0014, 0037); a saved trace runs again as of its block

## Accuracy control (ADR-0015)
- The fact checker for Bitcoin, Ethereum, Tron and the rollups, also in the app (0016); release gate; test builds on every push
- Ethereum's sources: Blockscout, then Etherscan (0017, 0018), then Alchemy read and Infura checking (0019, 0023); Etherscan's and the Tron
  services' terms read (0020, 0022); names from Sourcify and counts by nonce (0024)
- WETH wraps (0021), replaced blocks (0029), TRC-10 sales and Bancor exchanges (0039)
- The short-trace set, the scenario sets and the blind reference implementations (0035); names over whole traces (0154)
- Tron facts never agreed by the source that gave them; histories checked to the height they were read at, saved results made again from
  their facts, follow-ups of a whole lead (0088)
- Busy Tron checks by whole lists, a quick check of the answer first, time left from the work (0093)

## Phase 6: Investigation workspace (ADR-0036, after the release gate)
- Stages 0 to 6: place kept, findings and bookmarks, search over all cases, "Why am I seeing this?", glossary, Route tab, Advanced
  view, case reports, layout and running-work strip (0036)
- Views: Story (0041), River and route map (0056), Timeline, 3D with a first-person view (0054, 0076), overview map
- Screens: less text (0055), headline and one vocabulary (0064, 0080), first run without a key wall (0042), a page a first-time user can act on
  (0048), theme (0065), calmer screens (0067, 0085), a fixed shell (0082), the answer page (0153, 0167)
- Tracing from the screen: the payment and not the change (0081), several starts (0095), past a sweep (0077), "Follow from here" (0074)
- The graph workspace (0073), snips (0075), main route straight across (0116), "Find and filter" (0146)
- Reports: opening with the answer (0047), design (0058), two pages to hand over (0061, 0089), evidence bundle (0060, 0072), tags for screen
  readers (0014), numbered transactions and a case's first page (0167)
- Wallets watched for money leaving, while the app is open (0199)
- Said beside a trace: busy starts (0066), look-alikes (0059), cautions of labels (0083), the freeze route (0084), how to find a name (0086)
- Accuracy page (0040); the certain part of a Bitcoin amount (0046)
- Safety: the local server, saved files, pictures and imported text (0070, 0090); privacy list, proxy, "Forget my data"; SECURITY.md
- Tests of the tests: mutation testing of rules, checker, parsers, labels and UI (0079, 0094), weekly coverage, UI types against Rust (0049)
- Code: engines, verifier, 3D view and results board split into parts; documents checked in CI

## Working with more than one AI (ADR-0097)
- `AGENTS.md`, the handover note and the hook that refuses a few commands
- The rule on `main`: pull requests only, with the required checks
