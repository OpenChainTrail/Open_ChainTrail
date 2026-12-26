# OpenChainTrail

**Free, open-source cryptocurrency tracing.** Follow a payment forwards or backwards on Bitcoin, Ethereum, Tron,
Arbitrum One, OP Mainnet and Base, see where the money ended up (an exchange, a mixer, a bridge, a sanctioned
wallet), and hand over a report that says how sure each step is.

> **Status: early development.** A release is made only when its accuracy checks pass. They check facts read from
> the chain, not the conclusions drawn from them: verify every lead before you act on it.
> What is still open is in the [roadmap](docs/ROADMAP.md).

- **It answers "where did the money go?"** A trace stops at places in the real world and says so: *"4.2 BTC reached
  a deposit address at Exchange X on 2026-03-02"*.
- **It is honest.** Everything is marked as an on-chain fact, an inference or a label, with its source and
  confidence. An uncertain link is never shown as certain.
- **It costs nothing.** A desktop app on free public data sources: no server, no subscription, no telemetry.
- **Its labels are open.** Every address label is in this repository with its source, for anyone to correct.

## Download

**The first release, 0.1.0, is still to come**, and until then the [releases page](../../releases) holds only
the weekly label file, no installer: [CONTRIBUTING.md](CONTRIBUTING.md) says how to run the program from its
source. Once it is out, take the installer for your system from there: `.msi` or `-setup.exe` for Windows,
`.dmg` for macOS (`aarch64` for Apple Silicon, `x64` for Intel), `.deb`, `.rpm` or `.AppImage` for Linux.

**Check it before you open it.** Download `SHA256SUMS` from the same release into the same folder, then:

| System | Run this in that folder | It is good when |
|---|---|---|
| Windows (PowerShell) | `Get-FileHash <installer>` | the hash is the one on your installer's line in `SHA256SUMS` (capitals do not matter) |
| macOS | `shasum -a 256 -c SHA256SUMS --ignore-missing` | your installer's line ends in `OK` |
| Linux | `sha256sum -c SHA256SUMS --ignore-missing` | your installer's line ends in `OK` |

Delete a file that fails the check. A matching hash says the download arrived whole, and nothing more: whoever could
swap the installer on the release page could swap `SHA256SUMS` beside it. The stronger check says where the file was
built. With the [GitHub CLI](https://cli.github.com), on any system:

```sh
gh attestation verify <installer> --repo OpenChainTrail/Open_ChainTrail
```

It passes only for a file that this repository's own release workflow built, as GitHub's signed record says.

**Your system will warn you**, because the installers are not code-signed yet. Only for a file that passed:

- Windows: on "Windows protected your PC", choose *More info*, then *Run anyway*.
- macOS: open the app once, then *System Settings → Privacy & Security → Open Anyway*.
- Linux AppImage: `chmod +x OpenChainTrail_*.AppImage` first.

More on checking a download, macOS saying the app "is damaged", test builds, and running from source or in your
browser: [docs/INSTALL.md](docs/INSTALL.md).

## Your first trace

The start page lists documented court cases: *Run trace* replays one against live data. For your own payment, paste
its transaction id into the search box and follow the transfer you made. Bitcoin and Tron work at once. Ethereum,
Arbitrum One, OP Mainnet and Base need [your own free Alchemy key](docs/INSTALL.md#the-free-keys).

Then press *Verify facts* to have what the trace read checked against independent sources, and *Save to case…* to
keep it with your notes. The *Export* menu above a trace saves:

- **reports:** a two-page report to hand over (PDF), and the full report as PDF, HTML or Excel;
- **data:** the result as JSON, the leads as CSV;
- **evidence:** one ZIP with the report, the facts, the requests sent and a checksum of each file;
- **a picture** of the graph as PNG.

A whole case is reported as PDF, HTML or Excel, with *Report…* on its page.

## What it covers

| Chain | Assets | Needs |
|---|---|---|
| Bitcoin | BTC | nothing |
| Ethereum | ETH, USDT, USDC and any other ERC-20 | a free Alchemy key |
| Tron | TRX, USDT and any other TRC-20 | nothing (free keys make it faster) |
| Arbitrum One, OP Mainnet, Base | ETH, USDC and other ERC-20 | the same Alchemy key |

Swaps are followed into the asset received, and deposits into the main Ethereum bridges are read from the bridge's
own records. The limits are in [INSTALL.md](docs/INSTALL.md#what-each-chain-covers) and in
[TRACING.md, Known limits](docs/TRACING.md#8-known-limits).

About 46.7 million labelled addresses ship with the app (about 38.3 million of them the Bitcoin addresses of the
wallets WalletExplorer.com names, about 3.47 million the addresses of wallets that site groups without a name and
that hold addresses an exchange publishes itself, about 545,000 the customer deposit addresses OKX publishes as its own, and
about 336,000 the addresses of BitMEX's 2022 reserve file), each with a link to [its source](data/labels/SOURCES.md).
You can add your own on the Labels page.

## Documentation

- [All documents, one line each](docs/README.md), and what to read first
- [Tracing in plain words](docs/TRACING_SUMMARY.md); the [full rules](docs/TRACING.md) and
  [how often they were wrong](docs/tracing/ERROR_RATES.md)
- [How a trace flows through the code](docs/HOW_A_TRACE_FLOWS.md), then the [architecture](docs/ARCHITECTURE.md)
- [What changed](CHANGELOG.md), the [roadmap](docs/ROADMAP.md) and the [decision records](docs/decisions)
- [Contributing](CONTRIBUTING.md), [security](SECURITY.md) (report a vulnerability privately, never in a public
  issue) and [label corrections](docs/LABEL_CORRECTIONS.md)

## Privacy

The project collects nothing. The public services below see which addresses you look up, and your internet address
unless you set a proxy in Settings. A service you use with your own key can tie the lookups to your account.
[PRIVACY.md](PRIVACY.md) says when each is asked, and *Settings → Who sees your lookups* lists them in the app.

- **Bitcoin:** mempool.space, blockstream.info; enterprise.blockstream.info and login.blockstream.com only when the
  program is started with a Blockstream key.
- **Ethereum:** eth-mainnet.g.alchemy.com, mainnet.infura.io, ethereum-rpc.publicnode.com.
- **Arbitrum One, OP Mainnet, Base:** arb-mainnet.g.alchemy.com, opt-mainnet.g.alchemy.com,
  base-mainnet.g.alchemy.com, arbitrum-mainnet.infura.io, optimism-mainnet.infura.io, base-mainnet.infura.io.
- **Contract names there:** sourcify.dev, api.4byte.sourcify.dev.
- **Tron:** api.trongrid.io, apilist.tronscanapi.com, tron-rpc.publicnode.com.
- **Only when a forward trace pays into THORChain** (a network that swaps coins across chains): gateway.liquify.com,
  and the hosts above of the chain it paid out on. **Into FixedFloat or SideShift:** the hosts above of Bitcoin,
  Ethereum and Tron, for what the service paid out around then; into SideShift also raw.githubusercontent.com, for
  that day of its public list of swaps, and the rollups' hosts where the list says it paid out there.
- **Only when a forward trace pays into NEAR Intents** (a service that does the same), or ends at an unspent bitcoin
  that service may hold: transfers.main.fastnear.com, tx.main.fastnear.com, rpc.mainnet.fastnear.com.
- **By itself, once a week, unless you switch it off in Settings:** github.com, which sends on to
  release-assets.githubusercontent.com (new address labels; nothing about you is sent).
- **Only when you press it:** api.github.com (is there a newer version); sanctionslistservice.ofac.treas.gov, which
  sends on to wc2h-sls-prod-public-published.s3.us-gov-west-1.amazonaws.com (the OFAC list);
  a.pool.opentimestamps.org and b.pool.opentimestamps.org (a timestamp: one hash).
- **Links that open in your browser:** www.blockchain.com, etherscan.io, arbiscan.io, optimistic.etherscan.io,
  basescan.org, tronscan.org, github.com (a wrong label or a name you suggest: a public page).

## Disclaimer

OpenChainTrail is provided as is, without warranty of any kind (see the Apache License 2.0). It reads public blockchain
data; what it infers is marked as inferred, with its confidence. **A label is an attribution by the source it
names, not proof** of who controls an address or that anyone did wrong: labels from court filings are allegations,
research and community lists can be wrong, and an old exchange list may be out of date. Names of exchanges and other
services only identify their addresses; no affiliation or endorsement is implied. Nothing in the app or its reports
is legal, financial or investigative advice. Each data provider's terms apply to your own use of it with your own
key ([DATA_SOURCES.md](docs/DATA_SOURCES.md)).

## License and credits

Apache License 2.0, see [LICENSE](LICENSE). Third-party components and label data, with their licences and credits,
are in [THIRD_PARTY_NOTICES.md](app/src-tauri/THIRD_PARTY_NOTICES.md), which is installed with the app. Thanks for
free public access to mempool.space, Blockstream, Alchemy, Infura, TronGrid, Tronscan, publicnode.com and Sourcify.
