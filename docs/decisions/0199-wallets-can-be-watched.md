# 0199: Wallets can be watched for money leaving

**Status:** Accepted (2027-01-01).

## Context
Stolen money often lies still for weeks at the address where a trace ends. Who follows it has to open that address again and again to
see whether it has moved. There is no server that could look for them (zero running cost), and nobody but the person should know which
wallets they follow.

## Decision
1. An address page has **"Watch this wallet"**. The start page lists the watched wallets, 20 at most, and a line above every page says
   when money has left one. Each payment out has "Follow it", which starts its trace.
2. **Only while the app is open.** Each wallet is read every 15 minutes, and once at start for the time the app was closed. Money
   that left meanwhile is found then, because everything since the last reading is asked for.
3. **Only money going out is said.** Anybody can send a little to any address, so money coming in would be noise, and a way for a
   stranger to get an address in front of the person.
4. **The chain's coin and the official USDT and USDC only**: a made-up token can list payments its "sender" never made. The screen names
   the coins: "No ETH, USDT or USDC has left".
5. A reading goes back 30 minutes before the last one (3 hours on Bitcoin, where a block's time is its miner's), and a payment known
   already is not counted again. On Bitcoin the block height at the start decides what counts as after it.
6. A reading that fails says so beside the wallet, with the time of the last good one. A wallet with more payments than one reading
   takes is shown with "or more", or as paying out too often to watch. Neither is ever shown as "nothing has left".
7. The list is a file on the person's computer, and "Forget my data" deletes it. The services asked are those of an address page.

## Consequences
- Ether that leaves an Arbitrum, OP Mainnet or Base wallet through a contract, and TRX that leaves through one on Tron, is not in the
  lists the free sources give, and so is not noticed.
- Nothing is said while the app is closed. A notice from outside would need a server.
- Tried on a real theft: twelve payments out of the thief's collecting wallet were found, each equal to the chain's own record, and none at
  the wallet where the ether still lies.
