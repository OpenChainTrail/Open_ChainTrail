# OpenChainTrail

**Free, open-source cryptocurrency tracing.** Follow a payment forwards or backwards on Bitcoin, Ethereum, Tron,
Arbitrum One, OP Mainnet and Base, see where the money ended up (an exchange, a mixer, a bridge, a sanctioned
wallet), and hand over a report that says how sure each step is.

> **Status: early development.** The first release, 0.1.0, is still to come. What is open is in the
> [roadmap](docs/ROADMAP.md).

- **It answers "where did the money go?"** *"4.2 BTC reached a deposit address at Exchange X on 2026-03-02"*.
- **It is honest.** Everything is marked as an on-chain fact, an inference or a label, with how sure it is.
- **It costs nothing.** A desktop app on free public data sources: no server, no subscription, no telemetry.
- **It is open.** The code, the rules and every built-in address label are in this repository, for anyone to correct.

## How often it is right

Facts read from the chain are checked against a second source. Names and guesses can be wrong, so we count how often:

- **Names.** We test the app like an exam. We took 41 Bitcoin deposit addresses whose exchange is known from court papers, hid those
  answers from the app, and let it work out the names by itself. It got 25 right and 3 wrong, gave no name for 12, and 1 couldn't be
  judged. In normal use the app has those answers too. All groups, and every wrong name, are in [NAMES.md](docs/tracing/NAMES.md).
- **Guesses**, such as which part of a payment is change: [ERROR_RATES.md](docs/tracing/ERROR_RATES.md).

These are counts of the cases tested, not a forecast for your trace. Verify every lead before you act on it.

## Download

Until the first release the [releases page](../../releases) holds only the weekly label file, no installer:
[CONTRIBUTING.md](CONTRIBUTING.md) says how to run the program from its source. Once it is out, take the installer for your system from
there: `.msi` or `-setup.exe` for Windows, `.dmg` for macOS (`aarch64` for Apple Silicon, `x64` for Intel), `.deb`, `.rpm` or
`.AppImage` for Linux.

**Check it before you open it.** Download `SHA256SUMS` from the same release into the same folder, then:

| System | Run this in that folder | It is good when |
|---|---|---|
| Windows (PowerShell) | `Get-FileHash <installer>` | the hash is the one on your installer's line in `SHA256SUMS` (capitals do not matter) |
| macOS | `shasum -a 256 -c SHA256SUMS --ignore-missing` | your installer's line ends in `OK` |
| Linux | `sha256sum -c SHA256SUMS --ignore-missing` | your installer's line ends in `OK` |

A matching hash says only that the download arrived whole. That this repository's own release workflow built the file is shown by the
[GitHub CLI](https://cli.github.com): `gh attestation verify <installer> --repo OpenChainTrail/Open_ChainTrail`. Delete a file
that fails either check.

**Your system will warn you**, because the installers are not code-signed yet. Only for a file that passed:

- Windows: on "Windows protected your PC", choose *More info*, then *Run anyway*.
- macOS: open the app once, then *System Settings → Privacy & Security → Open Anyway*.
- Linux AppImage: `chmod +x OpenChainTrail_*.AppImage` first.

More, and what to do when macOS says the app "is damaged": [docs/INSTALL.md](docs/INSTALL.md).

## Your first trace

The start page lists documented court cases: *Run trace* replays one against live data. For your own payment, paste its transaction id
into the search box and follow the transfer you made. Then press *Report to hand over* for two pages to pass on, and
*Save to case…* to keep it with your notes. At the Advanced level, *Check secondary source* asks a second source for the same facts.

| Chain | Assets | Needs |
|---|---|---|
| Bitcoin | BTC | nothing |
| Ethereum | ETH, USDT, USDC and any other ERC-20 | [your own free Alchemy key](docs/INSTALL.md#the-free-keys) |
| Tron | TRX, USDT and any other TRC-20 | nothing (free keys make it faster) |
| Arbitrum One, OP Mainnet, Base | ETH, USDC and other ERC-20 | the same Alchemy key |

About 105.5 million labelled addresses ship with the app, about 38.3 million of them in one list of Bitcoin wallets of
services. Each says what the wallet is thought to be and how sure that is; none is proof. What the app cannot do is in
[TRACING.md, Known limits](docs/TRACING.md#8-known-limits).

## Documentation

- [Tracing in plain words](docs/TRACING_SUMMARY.md), two pages; the [full rules](docs/TRACING.md)
- [How a trace flows through the code](docs/HOW_A_TRACE_FLOWS.md), one page; the [architecture](docs/ARCHITECTURE.md)
- [All documents, one line each](docs/README.md), and [what changed](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md), [label corrections](docs/LABEL_CORRECTIONS.md) and [security](SECURITY.md) (report a vulnerability
  privately, never in a public issue)

## Privacy

The project collects nothing. The public services the app asks see which addresses you look up, and your internet address unless you set
a proxy in Settings. A service you use with your own key can tie the lookups to your account. [PRIVACY.md](PRIVACY.md) says when each is
asked, and *Settings → Who sees your lookups* lists them in the app.

<details><summary>Every host the app can ask</summary>

- **Bitcoin:** mempool.space, blockstream.info, btcscan.org, mempool.emzy.de; enterprise.blockstream.info and login.blockstream.com only when the
  program is started with a Blockstream key.
- **Ethereum:** eth-mainnet.g.alchemy.com, mainnet.infura.io, ethereum-rpc.publicnode.com; api.blockscout.com only with
  your key for it.
- **Arbitrum One, OP Mainnet, Base:** arb-mainnet.g.alchemy.com, opt-mainnet.g.alchemy.com,
  base-mainnet.g.alchemy.com, arbitrum-mainnet.infura.io, optimism-mainnet.infura.io, base-mainnet.infura.io.
- **BNB Chain, Polygon, Avalanche, Linea, Unichain, Scroll,** only where a forward trace ends at a bridge or contract the app cannot read:
  bnb-mainnet.g.alchemy.com, polygon-mainnet.g.alchemy.com, avax-mainnet.g.alchemy.com, linea-mainnet.g.alchemy.com,
  unichain-mainnet.g.alchemy.com, scroll-mainnet.g.alchemy.com.
- **Contract names there:** sourcify.dev, api.4byte.sourcify.dev.
- **Tron:** api.trongrid.io, tron-mainnet.g.alchemy.com, api.zan.top, tron-rpc.publicnode.com.
- **Only when a forward trace pays into THORChain** (a network that swaps coins across chains): gateway.liquify.com,
  and the hosts above of the chain it paid out on. **Into FixedFloat or SideShift:** the hosts above of Bitcoin,
  Ethereum and Tron, for what the service paid out around then; into SideShift also raw.githubusercontent.com, for
  that day of its public list of swaps, and the rollups' hosts where the list says it paid out there.
- **Only when a forward trace pays into NEAR Intents** (a service that does the same), or ends at an unspent bitcoin
  that service may hold: transfers.main.fastnear.com, tx.main.fastnear.com, rpc.mainnet.fastnear.com.
- **Every 15 minutes while the app is open, for the wallets you watch:** the hosts above of their chain.
- **By itself, once a week, unless you switch it off in Settings:** github.com, which sends on to
  release-assets.githubusercontent.com (new address labels; nothing about you is sent).
- **Only when you press it:** api.github.com (is there a newer version); sanctionslistservice.ofac.treas.gov, which
  sends on to wc2h-sls-prod-public-published.s3.us-gov-west-1.amazonaws.com (the OFAC list);
  a.pool.opentimestamps.org and b.pool.opentimestamps.org (a timestamp: one hash).
- **Links that open in your browser:** www.blockchain.com, etherscan.io, arbiscan.io, optimistic.etherscan.io,
  basescan.org, tronscan.org, github.com (a wrong label or a name you suggest: a public page).

</details>

## Disclaimer

OpenChainTrail is provided as is, without warranty of any kind (see the Apache License 2.0). What it infers is marked as inferred, with
its confidence. **A label says what we think a wallet is. It is not proof** of who controls an address or that anyone did wrong: some rest
on allegations, and an old one may be out of date. Names of exchanges and other services only identify their addresses; no affiliation or
endorsement is implied. Nothing in the app or its reports is legal, financial or investigative advice. Each data provider's terms apply to
your own use of it ([DATA_SOURCES.md](docs/DATA_SOURCES.md)).

## License and credits

Apache License 2.0, see [LICENSE](LICENSE). Third-party components and label data, with their licences and credits,
are in [THIRD_PARTY_NOTICES.md](app/src-tauri/THIRD_PARTY_NOTICES.md), which is installed with the app. Thanks for
free public access to mempool.space, Blockstream, btcscan.org, mempool.emzy.de, Alchemy, Infura, TronGrid, ZAN, publicnode.com and Sourcify.
