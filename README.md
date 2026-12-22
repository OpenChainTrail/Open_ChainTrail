# ChainTrail

**Free, open-source cryptocurrency tracing.** Follow funds forwards and backwards across
Bitcoin, Ethereum, Tron and the Ethereum rollups Arbitrum One, OP Mainnet and Base, see where
they end up (exchanges, mixers, bridges, DeFi protocols, sanctioned wallets), and get a list
of leads. 

> Status: early development. Releases from 0.4 on are made through the accuracy gate described
> under *Use it*. Bitcoin, Ethereum and Tron tracing (and, new in 0.4, Arbitrum One, OP
> Mainnet and Base) with address labels, an interactive graph and a desktop app; tokens, swaps
> and selectable allocation rules on Ethereum and Tron; deposits from Ethereum into the
> bridges listed under *Coverage* read from the bridge's own records, deposits into OP Mainnet
> and Base and ether deposits into Arbitrum One followed to their arrival, and ether
> withdrawals from the rollups followed to Ethereum; *Verify facts* checks a trace's facts
> against independent sources; case files with notes, findings, bookmarks, an activity log and
> search across cases; reports as PDF, Excel, CSV, JSON and PNG (the Export menu above a trace), and
> case reports as PDF, HTML or Excel. Not
> yet ready to rely on for real investigations: the gate checks facts, not the inferences
> drawn from them, so verify every lead. See [docs/ROADMAP.md](docs/ROADMAP.md).

## Goals

- **Answer "where did the money go?"** Automatic tracing stops at real-world endpoints and
  produces leads: *"4.2 BTC reached a deposit address at Exchange X on 2026-03-02"*.
- **Accurate and honest.** Every claim is marked as an on-chain fact, an inference, or an
  attribution, with its source and confidence. Uncertain links are never shown as certain.
- **Costs nothing to run.** A standalone desktop app that uses free public data sources.
  No servers, no subscriptions. Optionally point it at your own node later.
- **Open data.** Address labels live in this repository with a source for every entry,
  so anyone can review, correct and extend them.

## Coverage

| Chain                          | Assets traced                         | Status                                         |
|--------------------------------|---------------------------------------|------------------------------------------------|
| Bitcoin                        | BTC                                   | available (0.3)                                |
| Ethereum                       | ETH, USDT, USDC (and any ERC-20)      | available (0.3); your free Alchemy key since 0.4 |
| Tron                           | TRX, USDT (and any TRC-20)            | available (0.3)                                |
| Arbitrum One, OP Mainnet, Base | ETH, USDC (and other ERC-20)          | new in 0.4, same Alchemy key; in the accuracy gate on `main` since 0.4 (chosen scenarios), not in 0.4's |

Why these: Bitcoin, Ethereum and Tron carry most of the value in fraud, scam and ransomware
cases, and each has a free data source (Ethereum and the rollups a free plan with your own
key); the rollups follow from Ethereum: its main bridges lead there. See
[docs/decisions](docs/decisions) for the reasoning.

On the rollups the built-in labels name only their own bridge contracts, so other endpoints
there are inferred; WETH on OP Mainnet is not traced, and ether on Arbitrum One and OP
Mainnet can stop where contracts moved ether the data source does not list (TRACING.md, Known
limits). Bridges: deposits from Ethereum into the rollups' own bridges, Polygon PoS, Scroll,
Linea, Starknet, Ronin, the ZKsync chains, Hop, Synapse and Wormhole's token bridge are read
from the bridge's own records (who is to receive, and the destination chain's id); other
bridges end at their label.

## Use it

**Desktop app.** Download the installer for your system from the
[releases page](../../releases) (built by the [release workflow](.github/workflows/release.yml)):
`.msi` or `-setup.exe` for Windows, `.dmg` for macOS (`aarch64` for Apple Silicon; `x64` for
Intel, from 0.4), `.deb`, `.rpm` or `.AppImage` for Linux.

**Check it before you open it.** Download the release's `SHA256SUMS` into the same folder and run
`sha256sum -c SHA256SUMS --ignore-missing` (macOS: `shasum -a 256 -c SHA256SUMS --ignore-missing`):
your installer's line must end in `OK`. On Windows, PowerShell's `Get-FileHash <installer>` must
give the hash on the installer's line in the file (it prints it in capitals). With the GitHub CLI,
`gh attestation verify <installer> --repo <owner>/<repo>` also shows it was built here, by the
release workflow (the release notes give the command in full). Delete a file that fails either check.

Early builds are not code-signed, so your system warns before opening them. Open anyway only a
file that passed the check:

- Windows: on "Windows protected your PC", choose *More info*, then *Run anyway*.
- macOS: open the app once, then *System Settings → Privacy & Security → Open Anyway*. If macOS
  still says the app is damaged, `xattr -dr com.apple.quarantine /Applications/ChainTrail.app`
  takes macOS's download mark off that one app, so macOS stops checking it: only for an app from a
  checked download.
- Linux AppImage: `chmod +x ChainTrail_*.AppImage` first.

Releases from 0.4 on carry `SHA256SUMS` and the build record, and their notes say what was
checked on their commit.

Test builds of the latest `main` (not releases: their version reads `<version>+test.<commit>`,
and their installers carry the build number `<version>+<run number>`) are on the [Test build](../../actions/workflows/test-build.yml) runs: open the newest run and
download the installer for your system under *Artifacts* (signed-in GitHub users only).
Releases are made only when the accuracy checks pass
([ADR-0015](docs/decisions/0015-accuracy-standard.md)); the release workflow refuses a commit on
which CI and the live [Accuracy gate](../../actions/workflows/accuracy-gate.yml) have not both
passed ([ADR-0034](docs/decisions/0034-release-pipeline.md)); 0.4 was the first release made this
way (0.3 came before the gate). The gate checks facts, never inferences: it reads the
facts a trace used (transactions, transfers, balances, bridge records, history pages) live
from the chain and from a second source, and a fact it cannot check is listed as a stated gap.

- **In 0.4** it checked the golden cases and the short traces sampled from the chain (150 on
  Bitcoin, 40 on Ethereum, 40 on Tron) plus 11 chosen Bitcoin scenarios (ADR-0035). All of
  these run without labels, so 0.4's gate covered no label rule, no bridge, no swap and none of
  the rollups.
- **From 0.5** the gate also checks chosen account scenarios, run with labels on
  (ADR-0035 A.14): 23 on Ethereum (swaps, a WETH wrap, deposits into 11 bridges, exchange and
  busy-wallet ends), 4 on OP Mainnet, 2 on Base, 1 on Arbitrum One and 2 on Tron. It checks the
  facts those traces read, not whether a label is right: a label is a source's statement,
  shown with that source.

Each release's notes say what its gate covered and what it left out. What is known about the
inferences' errors, and what is not measured, is in
[TRACING.md](docs/TRACING.md#measured-error-rates): counts on wallets whose owners a cited source identifies, not accuracy percentages.

**In your browser, on your own computer.** Needs Rust 1.89 or later and Node.js 22.
Build once, then run from the repository folder:

```sh
(cd app/ui && npm ci && npm run build)
cargo run --release -p ct-cli -- serve
# open the link it prints (http://127.0.0.1:7878/#token=…)
```

The large lists of labelled addresses are one file, `chaintrail-address-sets.bin`, that the build writes beside
its output and the program checks before use; the installers put it beside the app. If you copy the
`chaintrail` program somewhere else, copy that file from `target/release/build/ct-labels-*/out/` beside it.

Only your computer can connect, and the link contains an access token made afresh at each start.
To choose the token yourself, put it in a file and pass `--token-file PATH` (or set `CT_SERVE_TOKEN`);
`--token VALUE` works too, but every user of the computer can read it in the process list.
To look around without any network use, open `http://127.0.0.1:7878/?mock=1` instead:
recorded traces, clearly marked as demo data.

**A first test.** The home page lists documented court cases on each chain: *Run trace*
replays one against live data (Colonial Pipeline on Bitcoin, Exchange 10 on Ethereum,
al-Qassam donations on Tron; the first run takes up to a minute or two, repeats come from
the cache). To trace your own transaction, paste its id in the search box: on Bitcoin
use *Trace this output* (or trace the whole transaction), on Ethereum and Tron *Where it
went* or *Where it came from* on the transfer you care about. Click a lead to see its path
and why ChainTrail believes it; *Save to case…* keeps it with your notes, and the results
export as PDF, CSV, JSON or PNG; *Report…* on a case page checks the case first, then saves
the parts you pick as one PDF or HTML file. *Verify facts* checks the on-chain facts the trace
read against independent sources, live, and lists what it could not check as not verified;
labels and inferences are not facts, and it does not raise their confidence (for Ethereum facts older than about a week, and for any Arbitrum,
OP Mainnet or Base trace, add a free Infura key under *Settings*).

**Ethereum and the rollups need your own free Alchemy key** (dashboard.alchemy.com, no card
needed; for Arbitrum One, OP Mainnet and Base, enable those networks in your Alchemy app),
added under *Settings* or set as `CT_ALCHEMY_KEY` for the command line. *Verify facts* checks
them against a second, independent source with your own free Infura key (app.infura.io;
`CT_INFURA_KEY`; for the rollups, with the Arbitrum, Optimism and Base networks allowed).
Bitcoin and Tron need no key (ADR-0023); optional TronGrid and Tronscan keys make Tron faster
(ADR-0020).

**Command line.**

```sh
# Where did the 10 BTC of the first Bitcoin payment go?
cargo run -p ct-cli -- btc trace f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16 --vout 0
# Where did the funds of a transaction come from?
cargo run -p ct-cli -- btc trace <txid> --backward
# Where did stolen USDT on Ethereum go? (the transfer's hash, its recipient, the token)
CT_ALCHEMY_KEY=… cargo run -p ct-cli -- eth trace 0x8de5a8ae18cc347467ee9729cfdc6d705a39dac10abb05d6c050f01cd3098e1b \
  --to 0x8bb65fb263585d04a139d4213cc6a96637fd1fc5 --token 0xdac17f958d2ee523a2206206994597c13d831ec7
# Tron works the same way (tron tx | address | trace); --rule fifo|lifo|libr|poison|pro-rata
# Arbitrum One, OP Mainnet and Base too (arb | op | base), with the same Alchemy key
# Who owns this address? (sanctions lists, exchanges, mixers, ransomware, ...)
cargo run -p ct-cli -- labels lookup 1Kr6QSydW9bFQG1mXiPNNu6WpJGmUa9i1g
# Keep the sanctions list current
cargo run -p ct-cli -- labels update-ofac
```

About 39.4 million labelled addresses ship with the app (about 38.3 million of them the Bitcoin
addresses of the wallets WalletExplorer.com names, about 545,000 the customer deposit addresses OKX
publishes as its own, and about 336,000 the addresses of BitMEX's 2022 reserve file), each with a link
to its source (see [data/labels/SOURCES.md](data/labels/SOURCES.md); a test checks these numbers
against the built-in data). Add your own from the Labels page or
with `labels add` (a `0x` address needs its chain, `--chain ethereum|arbitrum|optimism|base`: labels
are kept per chain, and one hex address is often another party's on each). If you once withdrew from an exchange to
your own wallet, "Label an exchange from your own withdrawal" on the Labels page reads which wallet
paid you and saves it under the exchange's name, as your own label. Fetched data is cached in your user
data folder (`chaintrail/cache.sqlite`), so repeat traces are fast; bridge arrivals and
withdrawal finalizations are always read live.

### Build the desktop app yourself

Needs Rust 1.90 or later (the desktop shell's Tauri libraries need it), Node.js 22 and,
on Linux, `libwebkit2gtk-4.1-dev` and friends (see `.github/workflows/ci.yml`).

```sh
(cd app/ui && npm ci)
cd app/src-tauri && npm exec --no --prefix ../ui -- tauri build   # the Tauri CLI is app/ui's devDependency
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md): how the app is put together; new to the code? start with
  [how a trace flows through the code](docs/HOW_A_TRACE_FLOWS.md), one page and five files
- [Documents](docs/README.md): every document in one line, and what to read first
- [Tracing in plain words](docs/TRACING_SUMMARY.md) and the full [tracing methodology](docs/TRACING.md): heuristics, endpoints, leads, confidence
- [Data sources](docs/DATA_SOURCES.md): which free APIs are used and their limits
- [Roadmap](docs/ROADMAP.md): phases and progress
- [Decision records](docs/decisions): why things are the way they are
- [Legal review](docs/LEGAL_REVIEW.md): data terms, label licences and wording, open items
- [Privacy](PRIVACY.md) and [label corrections](docs/LABEL_CORRECTIONS.md)
- [Security](SECURITY.md): how to report a vulnerability privately (never in a public issue)

## Disclaimer

ChainTrail is provided as is, without warranty of any kind (see the Apache License 2.0). It
reads public blockchain data and shows what it finds; the inferences it draws (change, deposit
addresses, allocations) are marked as inferences with their confidence. **A label is an
attribution by the source it names, not proof** of who controls an address or that anyone did
wrong: labels from court filings are allegations, research and community lists can be wrong, and
an old exchange list may be out of date. Names of exchanges and other services are used only to
identify their addresses; no affiliation or endorsement is implied. Nothing in the app or its
reports is legal, financial or investigative advice: verify every lead before acting on it.

A label you believe is wrong can be reported: see [docs/LABEL_CORRECTIONS.md](docs/LABEL_CORRECTIONS.md).
Each data provider's terms apply to your own use of it with your own key (see
[docs/DATA_SOURCES.md](docs/DATA_SOURCES.md)).

## Privacy note

See [PRIVACY.md](PRIVACY.md) for the whole statement. In short: the project collects nothing, no
telemetry. Public services see which addresses you look up, and your internet address unless you
set a proxy (Settings → *Proxy*: HTTP, HTTPS, SOCKS5 or SOCKS5h, for example Tor). Who is asked,
as Settings → *Who sees your lookups* lists it:

- Bitcoin: mempool.space, and blockstream.info (as a fallback, and as the second source for
  *Verify facts*). Only when the program is started with a Blockstream key in its environment
  (`CT_BLOCKSTREAM_CLIENT_ID`, `CT_BLOCKSTREAM_CLIENT_SECRET`; no setting does this), *Verify facts* asks
  enterprise.blockstream.info in its place, and login.blockstream.com is sent the key.
- Ethereum: eth-mainnet.g.alchemy.com with your key; *Verify facts* mainnet.infura.io with your key
  (ethereum-rpc.publicnode.com without one).
- Arbitrum, OP Mainnet, Base: arb-mainnet.g.alchemy.com, opt-mainnet.g.alchemy.com,
  base-mainnet.g.alchemy.com; *Verify facts* arbitrum-mainnet.infura.io, optimism-mainnet.infura.io,
  base-mainnet.infura.io (your keys).
- Contract and method names on these chains: sourcify.dev and api.4byte.sourcify.dev (they see
  contract addresses and selectors, not the wallets you trace).
- Tron: api.trongrid.io and apilist.tronscanapi.com (keys optional).
- Only when a forward trace pays into THORChain (a network that swaps coins across chains):
  gateway.liquify.com, a public node of that network, is asked for its record of that payment, and
  the chain it paid out on is asked for the paying transaction. A trace that a bridge or such a swap
  took to another chain this app reads carries on there by itself (up to two traces, each with a Stop
  button), asking that chain's hosts above.
- Issuer freeze lists on an address page, asked again of a second source: the Infura node of the
  chain with your key (ethereum-rpc.publicnode.com without one on Ethereum), tron-rpc.publicnode.com
  on Tron.
- The OFAC list, only when you update it: sanctionslistservice.ofac.treas.gov, which sends the download on
  to wc2h-sls-prod-public-published.s3.us-gov-west-1.amazonaws.com (OFAC's store at Amazon Web Services).
- An explorer's page, only when you open its link at an end no label names: etherscan.io, arbiscan.io,
  optimistic.etherscan.io, basescan.org or tronscan.org, in your browser.
- A wrong-label report, only when you open "Report this label as wrong": github.com, in your browser (it names the address, in a public issue).
- Whether a newer version exists, only when you press "Check for a newer version" in Settings: api.github.com
  (never at start or on its own; nothing is downloaded or installed).
- A timestamp of an evidence bundle's fingerprint, only when you tick "add a timestamp" and save the bundle:
  a.pool.opentimestamps.org and b.pool.opentimestamps.org (one hash of 32 bytes each; the fingerprint is
  hashed with random bytes first).

A provider you use with your own free API key can tie the lookups to your account and shows them
in its dashboard. Settings → *Forget my data* deletes the cache, the log, the last finished traces and the recent list
(case files and your own labels are kept). Full-disk encryption protects case files on a lost computer. Running your
own node is planned.

## License and credits

Apache License 2.0. See [LICENSE](LICENSE). Third-party components and the address label data,
with their licences and the credits they ask for, are listed in
[app/src-tauri/THIRD_PARTY_NOTICES.md](app/src-tauri/THIRD_PARTY_NOTICES.md), which is installed
with the app; each label source is described in [data/labels/SOURCES.md](data/labels/SOURCES.md).

Chain data comes from mempool.space and Blockstream's Esplora (Bitcoin), Alchemy and Infura
(Ethereum and its rollups, with your own keys), TronGrid and Tronscan (Tron), and publicnode.com;
contract names from Sourcify. Thanks to all of them for free public access.
