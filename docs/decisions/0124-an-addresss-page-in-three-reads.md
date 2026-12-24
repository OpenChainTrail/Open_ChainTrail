# 0124: An address's page is read in three parts, the quickest first

Date: 2026-12-24. Status: accepted.

## Context

The page of a much used Ethereum address showed only "Loading address…" until everything about it was read: a reader
waited about a minute for the Ronin exploiter's page. Measured here on that address, the page sent about 110
requests, nearly all one after another, and showed nothing for 22 s:

| Read | Requests | Time |
|---|---|---|
| Payments, activity counts, first and last activity (Transfers API) | 17 | 7.5 s |
| Two issuers' freeze lists, with a search for the block of each listing | 51 | 6.0 s |
| Names and decimals of tokens | 29 | 3.8 s |
| Everything else, the second source of the freeze lists included | about 13 | 4.7 s |

The Story's freeze line, a report's freeze reading and the freeze request of a lead asked for this whole page too, for
its tokens and freeze lists alone. A report waits eight seconds for that reading, so on such an address it could say
that nothing had been read.

## Decision

1. The service answers three commands. `account_address`: labels and a page of payments. `account_facts`: contract or
   account, native balance, activity counts, first and last activity. `account_holdings`: token balances and issuers'
   freeze lists, each with its own reason when it could not be read.
2. The page shows the label at once (it is in the program), then the payments, then asks for the other two together.
   Each shows as it comes, room is kept for it, and one failing leaves the others on screen. Until then the page says
   what is still being read: a missing freeze line never looks like "not frozen".
3. The Story, reports and the freeze request ask for the holdings only.
4. The two freeze lists are read side by side; names of tokens four at a time. The pace between requests is unchanged.
5. The units a call is counted at follow Alchemy's published table (read 2026-12-24): a token's name 10 instead of 30,
   `eth_call` 26 instead of 30, the block number 10 instead of 20, and `eth_getLogs` 60, which was counted too low at
   20. The budget stays 250 a second, under the free plan's 300.

Every value on the page is read as before, from the same calls.

## Measured

2026-12-24, no cache, old and new build turn about, the same content each time:

| Address | Old: anything shown | New: payments | New: all of it |
|---|---|---|---|
| Ronin exploiter (Ethereum, on both freeze lists), three runs | 22.0 s | 2.3 s | 17.9 s |
| `0xd8dA…6045` (Ethereum, 67 tokens) | 19.7 s | 4.5 s | 14.4 s |
| `0xdc58…f324` (Ethereum) | 5.6 s | 1.1 s | 5.3 s |
| `TL192d…FnLEx` (Tron, no key), two runs | 52.3 s, 17.8 s | 15.0 s, 10.6 s | 17.7 s, 25.8 s |

The label shows within milliseconds on all of them. A Tron page still waits for the free service. An Ethereum trace
(Exchange 10, three runs) gives the same report in the same time, 13 s.

## Consequences

- The facts take as long as they did: the activity counts and the listing search are bounded by the free plan's units.
- A page that opens and closes at once sends fewer requests; the holdings no longer cost a page read elsewhere.
