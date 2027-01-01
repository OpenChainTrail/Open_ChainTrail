# Installing and running OpenChainTrail

The [README](../README.md#download) has the short way: download, check, open. This page has the rest.

## Checking a download in more detail

- **Checksums.** Every release carries `SHA256SUMS`; the README says how to compare it on each system. It shows that
  the download arrived whole, not who made it.
- **Where it was built.** With the GitHub CLI, `gh attestation verify <installer> --repo <owner>/<repo>` shows that
  the file was built in this repository by the [release workflow](../.github/workflows/release.yml). The release
  notes give the command in full. Delete a file that fails either check.
- **macOS says the app is damaged.** `xattr -dr com.apple.quarantine /Applications/OpenChainTrail.app` takes macOS's
  download mark off that one app, so macOS stops checking it. Do this only for an app from a checked download.
- **Which installer.** Macs with an Intel processor take the `x64` `.dmg`, Apple Silicon Macs the `aarch64` one.
- **A build with a higher number is already installed.** Development builds made before the first release had higher
  numbers than 0.1.0 ([ADR-0034](decisions/0034-release-pipeline.md)). On Windows the installer then says a newer
  version is installed: keep "Uninstall before installing" chosen and press Next. On macOS replace the app; on
  Debian or Ubuntu use `sudo dpkg -i <file>.deb`, or remove the old package first. Saved cases and settings stay.

## What a release's checks cover

Releases are made only when the accuracy checks pass ([ADR-0015](decisions/0015-accuracy-standard.md)). The release
workflow refuses a commit on which CI and the live
[Accuracy gate](../.github/workflows/accuracy-gate.yml) have not both passed
([ADR-0034](decisions/0034-release-pipeline.md)).

The gate checks facts, never inferences. It reads the facts a trace used (transactions, transfers, balances, bridge
records, history pages) live from the chain and from a second source, and lists a fact it cannot check as a stated
gap.

- **Without labels** it checks the golden cases and the short traces sampled from the chain (150 on Bitcoin, 40 on
  Ethereum, 40 on Tron) plus 11 chosen Bitcoin scenarios ([ADR-0035](decisions/0035-short-traces-and-error-rates.md)).
  These cover no label rule, no bridge, no swap and none of the rollups.
- **With labels on** it checks chosen account scenarios (ADR-0035 A.14): 23 on Ethereum (swaps, a
  WETH wrap, deposits into 11 bridges, exchange and busy-wallet ends), 4 on OP Mainnet, 2 on Base, 1 on Arbitrum One
  and 2 on Tron. It checks the facts those traces read, not whether a label is right: a label is what we
  think a wallet is, not proof.

Each release's notes say what its gate covered and what it left out. What is known about the inferences' errors, and
what is not measured, is in [ERROR_RATES.md](tracing/ERROR_RATES.md): counts on wallets whose owners a cited source
identifies, not accuracy percentages.

## Test builds

Every push to `main` makes installers for testing. They are not releases: their version reads
`<version>+test.<commit>`, and the installers carry the build number `<version>+<run number>`. Open the newest
[Test build](../../../actions/workflows/test-build.yml) run, or
[Test build (Mac)](../../../actions/workflows/test-build-mac.yml) for a Mac, and download the installer for your system
under *Artifacts*. GitHub shows it only to signed-in users, and keeps it for 7 days.

## The free keys

Bitcoin and Tron need no key ([ADR-0023](decisions/0023-alchemy-reads-infura-verifies.md)).

- **Alchemy**, to trace Ethereum, Arbitrum One, OP Mainnet and Base: a free key from dashboard.alchemy.com, no card
  needed. For the three rollups, and to check more of a Tron trace, enable those networks in your Alchemy app. Add it under *Settings*, or set
  `CT_ALCHEMY_KEY` for the command line.
- **Infura**, for *Check secondary source* on those chains: a free key from app.infura.io (`CT_INFURA_KEY`), with the Arbitrum,
  Optimism and Base networks allowed. Without it, Ethereum facts older than about a week, and any fact on the
  rollups, are not checked.
- **TronGrid**, optional: it makes Tron faster
  ([ADR-0020](decisions/0020-optional-tron-keys.md)).

## A first test

The start page lists documented court cases on each chain. *Run trace* replays one against live data: Colonial
Pipeline on Bitcoin, Exchange 10 on Ethereum, al-Qassam donations on Tron. The first run takes up to a minute or two;
repeats come from the cache.

To trace your own transaction, paste its id into the search box. On Bitcoin, use *Trace this output*, or trace the
whole transaction. On Ethereum and Tron, use *Where it went* or *Where it came from* on the transfer you care about.
Click a lead to see its path and why OpenChainTrail believes it.

*Check secondary source* checks the on-chain facts the trace read against independent sources, live, and lists what it could
not check as not verified. Labels and inferences are not facts, and the check does not raise their confidence.

Fetched data is cached in your user data folder (`chaintrail/cache.sqlite`), so repeat traces are fast. Bridge
arrivals and withdrawal finalizations are always read live. *Settings → Forget my data* deletes the cache, the log,
the last finished traces and the recent list, and stops a trace still running; case files, your own labels and the address labels fetched from this
project are kept.

Once a week the installed app fetches new address labels from this project's releases by itself; *Settings → Address
labels* says when it last did and switches it off ([ADR-0130](decisions/0130-weekly-label-file.md)). In a browser and on
the command line it does so only when you ask.

## In your browser, on your own computer

Needs Rust 1.89 or later and Node.js 22. Build once, then run from the repository folder:

```sh
(cd app/ui && npm ci && npm run build)
cargo run --release -p ct-cli -- serve
# open the link it prints (http://127.0.0.1:7878/#token=…)
```

Only your computer can connect, and the link holds an access token made afresh at each start. To choose the token
yourself, put it in a file and pass `--token-file PATH`, or set `CT_SERVE_TOKEN`. `--token VALUE` works too, but
every user of the computer can read it in the process list. To look around without any network use, open
`http://127.0.0.1:7878/?mock=1`: recorded traces, clearly marked as demo data.

The large lists of labelled addresses are one file, `chaintrail-address-sets.bin`, that the build writes beside its
output and the program checks before use; the installers put it beside the app. If you copy the `chaintrail` program
somewhere else, copy that file from `target/release/build/ct-labels/*/out/` beside it.

## Command line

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
# Fetch the newest address labels of all sources
cargo run -p ct-cli -- labels update
```

## Your own labels

Add a label on the Labels page or with `labels add`. A `0x` address needs its chain
(`--chain ethereum|arbitrum|optimism|base`): labels are kept per chain, and one hex address is often another party's
on each. If you once withdrew from an exchange to your own wallet, "Label an exchange from your own withdrawal" on
the Labels page reads which wallet paid you and saves it under the exchange's name, as your own label.

## Building the desktop app

Needs Rust 1.94 or later (the desktop shell's Tauri libraries need it), Node.js 22 and, on Linux,
`libwebkit2gtk-4.1-dev` and friends (see [ci.yml](../.github/workflows/ci.yml)).

```sh
(cd app/ui && npm ci)
cd app/src-tauri && npm exec --no --prefix ../ui -- tauri build   # the Tauri CLI is app/ui's devDependency
```

## What each chain covers

| Chain | Assets traced | Status |
|---|---|---|
| Bitcoin | BTC | available |
| Ethereum | ETH, USDT, USDC and any other ERC-20 | available, with your free Alchemy key |
| Tron | TRX, USDT and any other TRC-20 | available |
| Arbitrum One, OP Mainnet, Base | ETH, USDC and other ERC-20 | available, with the same Alchemy key; in the accuracy gate by chosen scenarios |

Bitcoin, Ethereum and Tron carry most of the value in fraud, scam and ransomware cases, and each has a free data
source. The rollups follow from Ethereum: its main bridges lead there. The reasoning is in the
[decision records](decisions).

- **Labels on the rollups** are far fewer than on Ethereum, so more ends there are inferred from behaviour.
- **WETH on OP Mainnet** is not traced, and ether on Arbitrum One and OP Mainnet can stop where contracts moved ether
  the data source does not list ([TRACING.md §8](TRACING.md#8-known-limits)).
- **Bridges.** Deposits from Ethereum into the rollups' own bridges, Polygon PoS, Scroll, Linea, Starknet, Ronin, the
  ZKsync chains, Hop, Synapse and Wormhole's token bridge are read from the bridge's own records: who is to receive,
  and the destination chain's id. USDC sent through Circle's CCTP, directly or through another app's contract, is
  followed between Ethereum, Arbitrum One, OP Mainnet and Base. Other bridges end at their label.
- **Across chains.** Deposits into OP Mainnet and Base, and ether deposits into Arbitrum One, are followed to their
  arrival. Ether withdrawals from the rollups are followed to Ethereum.

Running against your own node is planned ([roadmap, Later](ROADMAP.md#later)).
