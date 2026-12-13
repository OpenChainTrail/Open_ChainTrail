# Privacy

ChainTrail is a desktop app with no server of its own. **The project collects nothing**: no
account, no analytics, no telemetry, no crash reports, no update checks.

## What stays on your computer

- Your case files, notes, findings, bookmarks, activity log, saved traces and their evidence,
  your own labels and the cache of chain data, in the app's data folder.
- Your API keys (Alchemy, Infura, TronGrid, Tronscan), in `settings.json` in the same folder.
  A key is sent only to its own provider; it is never shown back in the app, written to logs,
  or put in an export or report.
- Reports and exports you make (PDF, HTML, Excel, CSV, JSON, PNG) are written where you save
  them. What you share is up to you.

## What the data services see

To read the chain, the app asks public services directly from your computer. Like any website,
each one sees your IP address and what it is asked:

| Service | Asked for | Sees |
|---|---|---|
| mempool.space, blockstream.info | Bitcoin transactions, addresses, proofs | the Bitcoin transactions and addresses you trace or open |
| Alchemy (your key) | Ethereum, Arbitrum One, OP Mainnet and Base reads | the addresses and transactions you trace or open, linked to your Alchemy account |
| Infura (your key), publicnode.com | "Verify facts" on Ethereum and the rollups | the transactions and addresses of the trace being checked, linked to your Infura account |
| TronGrid, Tronscan (keys optional) | Tron reads and "Verify facts" | the Tron addresses and transactions you trace or open |
| Sourcify | contract names and method names | the contract addresses and method selectors met, not the wallets you trace |
| US Treasury (OFAC) | the sanctions list, only when you press "Update the OFAC list now" | that you downloaded the list |

Each service's own privacy policy and terms apply to what it receives. For sensitive work, use
a VPN or Tor, or run your own node (planned).

## Personal data in the label packs

The built-in labels name organisations and services. Names of people appear only where an
official sanctions list names a person (OFAC, UK) together with an address; they are kept to
screen addresses against those lists, as published. Court and forfeiture packs keep the case
number and the address, never the names of the people in the filings; victims are never named.
To have a label corrected or removed, see [docs/LABEL_CORRECTIONS.md](docs/LABEL_CORRECTIONS.md).
