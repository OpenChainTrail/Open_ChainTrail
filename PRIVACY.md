# Privacy

OpenChainTrail is a desktop app with no server of its own. **The project collects nothing**: no
account, no analytics, no telemetry and no crash reports.

One thing the installed app does by itself, once a week while it is open: it fetches new address labels (the
names of exchanges and other services) from this project's page on GitHub. GitHub sees your internet
address (or your proxy's) and the app's name and version, as with any download; nothing about you, your
lookups or your cases is sent. The first time is an hour or more after the first start, and the start page
says so before. Settings → *Address labels* switches it off. The files also name the newest version of
OpenChainTrail, so the app can say that one is out; it never installs one. OpenChainTrail in a browser and the
command line fetch labels only when you ask.

Three short lookups start by themselves. The first goes to the services the trace itself asks; the second also
asks the freeze list's second source (listed below under an address page's freeze list):

- The wallets you watch are looked up every 15 minutes while the app is open, at the services listed below for
  their chain, until you stop watching them: those services can see that you keep asking about them.
- When a trace ends at a deposit address that a service empties and no label names, the app reads
  one step further (the sweep, and the wallet it went into), about the next transaction. It is
  listed with the running work and can be stopped there.
- When a forward trace of a token its issuer can freeze (USDT, for one) is on screen, the app
  reads the address the traced payment went to, once while it runs: what it holds now and
  whether it is frozen. This also happens when you open such a trace again later: one you saved
  in a case. For a trace in a case file you imported it waits until you press *Check what it holds now*, or
  *Check secondary source* has passed here. Making a case report does it for each such trace in
  the case that has no reading kept with it. The chain's reader then sees that address.

## What stays on your computer

- Your case files, notes, findings, bookmarks, activity log (it keeps earlier versions of a note, so
  one you deleted can be put back: they go only with the case), saved traces and their evidence,
  the details you give for a report's first page (a name, a reference, your own address, what
  happened: in the case file, or for a trace outside a case only until the app closes),
  your own labels, the cache of chain data and the last finished traces with the facts they read
  (so a result you did not save is still there when you start the app again), in the app's data folder. On Linux and macOS the
  app makes that folder, and each folder and file it creates in it, readable by your user account
  only; on Windows it sits in your own profile.
- Your API keys (Alchemy, Infura, TronGrid, FastNEAR, Blockscout), in your operating system's keychain: Windows Credential
  Manager, the macOS Keychain, or your desktop's keyring on Linux. It keeps them encrypted for your user account; another
  program you run under that account may still be able to ask for them. Where no keychain can be used (a Linux without a
  desktop, or one that does not open), they are in plain text in `settings.json` in the same folder, and Settings says so
  beside each key. Keys an earlier version saved there move into the keychain at the next start.
  Uninstalling the app leaves the keychain's entry ("OpenChainTrail") where it is: remove the keys in Settings first.
  A key is sent only to its own provider; the app shows no more of it than its last two characters, and it is never written to logs,
  or put in an export or report.
- Reports and exports you make (PDF, HTML, Excel, CSV, JSON, PNG) are written where you save
  them. What you share is up to you.

## What the data services see

To read the chain, the app asks public services directly from your computer (or through your
proxy, below). Like any website, each one sees your internet address and what it is asked. Each
request also names the app and its version (`chaintrail/` and the version number, its User-Agent), as
the services ask of tools that use them; it names nothing about you, but it does tell a service that a tracing app is
asking. A service asked with your own free API key can also tie those requests to your account, and
shows them in its dashboard. This is the same list as Settings → *Who sees your lookups* in the
app (kept in `app/ui/src/lib/privacy.ts`; a test checks that this file names every host in it):

| Chain | When | Host | Asked for |
|---|---|---|---|
| Bitcoin | lookups and traces | mempool.space; while it does not answer blockstream.info, then btcscan.org, then mempool.emzy.de (run by a volunteer) | transactions, addresses and their histories; after a trace read from mempool.space, what a bitcoin was worth when the payment was made (only that time is sent, and no other host is asked). An id that these have not answered about within a second is also asked of Tron's hosts below, for it could be a Tron payment's |
| Bitcoin | Check secondary source | mempool.space and blockstream.info (both must agree) | raw transactions, Merkle proofs, block headers |
| Bitcoin | Check secondary source, only when the program was started with a Blockstream key in `CT_BLOCKSTREAM_CLIENT_ID` and `CT_BLOCKSTREAM_CLIENT_SECRET` (no setting does this) | enterprise.blockstream.info in place of blockstream.info; login.blockstream.com | the same facts; the key itself goes to login.blockstream.com, which is told no transaction or address |
| Ethereum | lookups and traces | eth-mainnet.g.alchemy.com (your key) | transactions, addresses, balances, histories; after a trace of ether, there or on a rollup, what one was worth when the payment was made (only that time is sent) |
| Ethereum | the same, when Alchemy does not answer, only with a Blockscout key in Settings | api.blockscout.com (your key) | transactions, addresses, balances, histories |
| Ethereum | Check secondary source | mainnet.infura.io (your key); ethereum-rpc.publicnode.com when no Infura key is saved; eth-mainnet.g.alchemy.com for traces saved before Ethereum was read from Alchemy | every fact the trace read |
| Arbitrum, OP Mainnet, Base | lookups and traces | arb-mainnet.g.alchemy.com, opt-mainnet.g.alchemy.com, base-mainnet.g.alchemy.com (your key) | as for Ethereum |
| BNB Chain, Polygon, Avalanche, Linea, Unichain, Scroll | only when a forward trace on Ethereum, Arbitrum or Base ends at a bridge or contract the app cannot read | bnb-mainnet.g.alchemy.com, polygon-mainnet.g.alchemy.com, avax-mainnet.g.alchemy.com, linea-mainnet.g.alchemy.com, unichain-mainnet.g.alchemy.com, scroll-mainnet.g.alchemy.com (your key) | what the address that sent the payment got there in the hour before and the hour after it |
| Arbitrum, OP Mainnet, Base | Check secondary source | arbitrum-mainnet.infura.io, optimism-mainnet.infura.io, base-mainnet.infura.io (your key) | every fact the trace read |
| Ethereum and rollups | lookups, traces, Check secondary source | sourcify.dev, api.4byte.sourcify.dev | names of the contracts met and of the methods called: contract addresses and method selectors, not the wallets you trace |
| Tron | lookups, traces, Check secondary source | api.trongrid.io (key optional); tron-mainnet.g.alchemy.com with your Alchemy key, to check facts and when TronGrid does not answer; api.zan.top instead, without that key or when Alchemy does not answer for Tron | transactions, addresses, histories, balances; after a trace of TRX, what one was worth when the payment was made (only that time is sent to api.trongrid.io) |
| Bitcoin, Ethereum, Base, Tron | only when a forward trace pays into THORChain (a network that swaps coins across chains) | gateway.liquify.com, a public node of that network; then the host listed above for the chain the network paid out on | the id of the payment into the network, to read its own record of what it paid out; then the one paying transaction on the other chain. A Bitcoin trace can so ask the Ethereum or Tron host for one transaction, and the other way round |
| Bitcoin, Ethereum, Tron | only when a forward trace pays into FixedFloat or SideShift (services that swap one coin for another) | the hosts listed above for Bitcoin, Ethereum and Tron, all three | what the service itself paid out in the hours around the payment into it, and what the coins were worth then: the service's wallets and those times are asked for, never your transaction or address. A Bitcoin trace so asks the Ethereum and Tron hosts, and the other way round |
| Bitcoin, Ethereum, rollups, Tron | only when a forward trace pays into SideShift, which publishes the swaps it finished | raw.githubusercontent.com, this project's page at GitHub; then the host listed above for the chain SideShift paid out on | the day of the payment, to read SideShift's public list of that day's swaps as this project saved it: never the transaction, the address or the amount; then what SideShift's own wallet paid out in the hours after |
| Bitcoin, Ethereum, rollups, Tron | only when a forward trace pays into NEAR Intents (a service that swaps coins across chains) | transfers.main.fastnear.com and tx.main.fastnear.com, a public index of NEAR's ledger (with your FastNEAR key if you saved one); then the host listed above for the chain the service paid out on | the coin and the time of the payment, the account it was credited to on NEAR, and the ids of the transactions there that moved it on, to read what the service paid out; then the paying transaction on the other chain, or the payments between the service's wallet and the address paid |
| Bitcoin | only when a forward trace ends at an unspent coin of the last 14 days, at an address of the kind the NEAR Intents bridge makes | rpc.mainnet.fastnear.com, a public node of NEAR | the ids of those coins (at most 20), to ask the bridge whether it holds them: it leaves coins unspent after it has paid out for them |
| Ethereum, rollups, Tron | address pages and freeze requests | mainnet.infura.io, arbitrum-mainnet.infura.io, optimism-mainnet.infura.io, base-mainnet.infura.io (your key), ethereum-rpc.publicnode.com (no key), tron-rpc.publicnode.com | whether the address is on Tether's or Circle's freeze list, asked again of a second source |
| Labels | by itself, once a week while the app is open, unless you switch it off in Settings → *Address labels*; and when you press "Look for new labels now" there | github.com, which sends the download on to release-assets.githubusercontent.com | the newest address labels: one or two files, the same for everyone; nothing about you or your lookups is sent |
| Labels | only when you press "Update the OFAC list now" | sanctionslistservice.ofac.treas.gov, which sends the download on to OFAC's store at Amazon Web Services, wc2h-sls-prod-public-published.s3.us-gov-west-1.amazonaws.com | the US sanctions list |
| Bitcoin, Ethereum, rollups, Tron | only when you open an explorer's link at an end no label names | www.blockchain.com, etherscan.io, arbiscan.io, optimistic.etherscan.io, basescan.org, tronscan.org, in your browser | the address's page (your browser sends the explorer the address; OpenChainTrail never reads the page) |
| Labels | only when you open "Report this label as wrong" or "Suggest a name" | github.com, in your browser | the address and the label pack, or the address and its chain, in a public issue under your GitHub account |
| OpenChainTrail itself | only when you press "Check for a newer version" in Settings | api.github.com | the number of the latest published version; nothing about you or your lookups is sent |
| OpenChainTrail itself | only when you tick "add a timestamp" and save an evidence bundle | a.pool.opentimestamps.org, b.pool.opentimestamps.org | one hash of 32 bytes: the bundle's fingerprint hashed with 16 random bytes, so neither the fingerprint nor anything about the trace is sent |

A forward trace whose money a bridge delivered on another chain, or went through a THORChain or NEAR
Intents swap whose payment out that chain shows, carries on there by itself: up to two traces on the other chain start
when the first one finishes, each listed as running work with a Stop button. They ask the hosts listed
above for that chain, as the same trace started by hand would. A payment out of FixedFloat or SideShift
that was only possibly made for the money is followed when you press "Follow it", never by itself.

An Ethereum, rollup or Tron trace also asks its chain's host above for the recent activity of the
address that made the payment the trace starts at (the look-alike address check): that address is
then among those the host sees.

A trace's record, and so its saved case file, JSON export and evidence bundle, lists the requests
the app sent for it: the time, the host and a checksum of the answer, never the address asked or a
key. Whoever you give such a file to sees which services the trace used and when. An evidence
bundle made with "add the answers as received" also holds the answers that name the main route's
transactions, as the services sent them: they show the addresses and transactions asked about,
never a key (an answer that holds one is left out). OpenChainTrail keeps those answers in memory only,
for the newest four traces of a run, and never writes them anywhere but into a bundle you save.

A timestamp in a bundle names the calendar that answered. `ots upgrade`, run later by you with the
OpenTimestamps client, asks that calendar (for example alice.btc.calendar.opentimestamps.org) for
the rest of the proof: OpenChainTrail itself never does.

Nothing else is sent: not your cases, notes, findings or labels. Other links you open yourself
(documentation, a provider's sign-up page) go to those sites in your browser. Each service's own privacy policy
and terms apply to what it receives. The app identifies itself to these services as
`chaintrail/<version>` (TronGrid's key settings ask that apps identify themselves).

## A proxy

Settings → *Proxy* sends every request through an HTTP, HTTPS or SOCKS5 proxy (for
Tor, `socks5h://127.0.0.1:9050`). The proxy looks up host names too; an address typed as `socks5://`
is kept as `socks5h://`, which says so. It is saved in
`settings.json`, a password in it is never shown again, and it applies when OpenChainTrail starts
again. Until then nothing is sent at all: a proxy you set or change stops every lookup, so none goes out
around it (removing the proxy does not stop them). A proxy hides your internet address, not what you look up, nor that OpenChainTrail is asking (the
User-Agent above). If the saved proxy cannot be read or used when OpenChainTrail starts, nothing is
sent until it is put right (Settings then says "Nothing is sent: the proxy in Settings cannot be
used."); OpenChainTrail never connects directly instead. Running your own node is
planned.

## Forget my data

Settings → *Forget my data* deletes the cache of chain data (with any copy of a damaged cache
that OpenChainTrail moved aside, `cache.broken-…`), a damaged settings file it set aside (`settings-damaged.json`, which may hold keys), empties the log file (and its one older copy),
deletes the last finished traces kept to be shown again (the `recent` folder), and clears the list of recent lookups, the wallets you watch, text you typed and did not save, and what is held in memory of every trace. A trace or
check still running is stopped, and nothing it read is kept. Your keys, the proxy, your case files and
your own labels are kept, and so are the address labels fetched from this project, which say nothing about you: delete a case from its page, or delete its file from the `cases` folder the app names, and remove one of
your labels on the Labels page. A label you remove is gone from the disk: your labels file is written without a backup copy.
The log file holds no addresses or transaction hashes in its warnings, and is kept under 2 MiB
with one older copy. A second copy of OpenChainTrail still running can write its lookups back into the
cache after this: close every other copy of the app first.

## Pictures you add to a case

A phone or camera writes details into a picture's file, often without saying so: where it was
taken (a GPS position), the camera or phone, a name, the time and the software. OpenChainTrail takes
them out of every picture you add, so they never reach a report or an exported case file; what the
picture shows does not change. The sheet says what the file holds before you add it, and a box,
unticked to begin with, keeps the original file instead. A picture's fingerprint is of the file as
kept; the record also keeps the fingerprint of the file as you added it.

## Case files you receive

A trace in a case file imported from elsewhere is marked *Imported from another case file: not
checked on this computer* until Check secondary source passes for it on your computer: until then, what
it shows is what the file said. After that it is marked *Imported from another case file: its
facts were checked here; its result is the file's*: the facts it read were checked, but its leads,
amounts and ends were not made again here (run it again for that).

A case file, or a label pack, holding text that would read as something it is not is refused, and
the refusal says where: a text-direction character (which can show "Coin" and "esab" as "Coinbase")
or an invisible one in a name, a label or a trace's result, or a text-direction character in notes
and other words. Pictures in it are cleaned as above, unless their record says the person who added
them kept the original by choice.

## Protecting what is on your computer

Case files, the cache and the log are ordinary files in the app's data folder. Full-disk
encryption (FileVault on macOS, BitLocker on Windows, LUKS on Linux) protects them if the
computer is lost or stolen.

## OpenChainTrail in a browser

The desktop app keeps no browsing history. Started with `chaintrail serve`, OpenChainTrail is a page
in your own browser, and the browser keeps its own record: each lookup is part of the page's
address (a transaction hash, an address), so it goes into the browser's history, and into synced
history where browser sync is on. The list of recent lookups and the title of the case you are in
are kept in the browser's storage for that local address, and so is text you have typed into a finding, a note
or a report's details until you save or discard it (the desktop app keeps it the same way, in its own storage; a text in which the app recognises a wallet's recovery phrase in English or a private key is not kept). *Forget my data* clears both, but
it cannot clear the browser's history: clear it in the browser, or use a private window. For
sensitive work, use the desktop app.

The page reaches OpenChainTrail only with the access token in its link, and only under this
computer's own name (`127.0.0.1` or `localhost`). A token given with `--token` can be read by
every user of the computer in its list of running programs: on a shared computer, let OpenChainTrail
make one, or give it in a file (`--token-file`) or in `CT_SERVE_TOKEN`.

## Personal data in the label packs

The labels that come with OpenChainTrail, built in or fetched, name organisations and services. Names of people appear only where an
official sanctions list names a person (OFAC, UK) together with an address; they are kept to
screen addresses against those lists, as published. Court and forfeiture packs keep the case
number and the address, never the names of the people in the filings; victims are never named.
To have a label corrected or removed, see [docs/LABEL_CORRECTIONS.md](docs/LABEL_CORRECTIONS.md).
