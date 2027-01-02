# Changelog

What changed for people who use OpenChainTrail, newest first. The [roadmap](docs/ROADMAP.md) says what is still open, the
[decision records](docs/decisions/README.md) why things are as they are. Each release's notes on GitHub also say what the accuracy
gate checked on that commit.

**Adding a line:** what a person now sees or can do, in one plain line under its theme. A smaller change goes only into the
[full list](docs/changes/0.1-detail.md); reasons, numbers and file names go into the decision record.

## Unreleased (on main)

This will be 0.1.0, the first release. [Every change, one line each](docs/changes/0.1-detail.md), goes back to November 2026.

**Tracing**
- Follow a payment forward or backward on Bitcoin, Ethereum, Tron, Arbitrum One, OP Mainnet and Base, to the exchange or
  service where it ended.
- Start from one payment or from several, with the money counted once. On Bitcoin the app asks which address you paid, so that
  your payment is followed and not the change.
- Bridges and swaps are followed to the other chain: the main Ethereum bridges, USDC through Circle's CCTP, Relay, THORChain, NEAR
  Intents and Bridgers, which is followed from Tron too. Behind any other bridge the app looks at the
  payer's own address on the other chains and says where the money likely went. For FixedFloat and SideShift the payment out that possibly belongs to yours is named with its chance.
- A trace ends at the first service that took the money: at an exchange's deposit address, a labelled wallet, or a wallet that
  behaves like a service. It does not run on into other customers' money.
- A Bitcoin deposit that an exchange spends on other customers at once, as Coinbase does, is named by where the change of that payment went.
- Open an Ethereum address nobody has named, and the app works out from its payments at which exchange it is likely a customer's deposit address, or says that it is unknown.
- A busy wallet nobody can name is called that, with its owner unknown; a possible owner is said as "possibly".
- "Are these wallets connected?" compares up to 20 addresses and says what joins them, and how that can be wrong.
- Look-alike addresses (address poisoning) are pointed out.
- When a Bitcoin source does not answer, the next one is asked after a few seconds, and a Tron payment is found meanwhile; where nobody answers, one
  sentence says so, with "Try again".
- Bitcoin has four free sources instead of two: when one does not answer, the next is asked.
- With an optional free Blockscout key, Ethereum wallets first used since January 2024 can still be followed while Alchemy is not
  answering.

**Labels**
- About 87.8 million labelled addresses are built in. Each says what the wallet is thought to be and how sure that is.
- Where a company keeps its customers' deposits in an account at another company, the name says so: "Nexo's account at Kraken".
- New labels arrive once a week, signed and checked; Settings switches it off. You can add your own, also from your own withdrawal at
  an exchange.

**The answer and the views**
- The page opens with the answer in your own money and what to do now, with words to copy for the exchange or the token's issuer.
- Whether USDT or USDC still lies at the address you paid, and whether its issuer froze it, is said first.
- Every page has a new, calmer look: one bar on top, large headings, fewer boxes and one main button.
- The answer comes with a picture of the largest route: who was paid, each step with its amount and date, and where it ended.
- A transaction is drawn as money going from one side to the other; "Follow this money" stands with each receiver.
- "Open the full graph" and "Back to the answer" replace the tabs. Settings is one page with a menu.
- The graph is drawn on white, and a label's warning is one short line.
- Comparing wallets gives one sentence, how sure it is, and a picture: arrows where money went, a double line where wallets were spent together.
- Shorter, plainer sentences on every page.
- A graph with the main route straight across, a list of every place the money ended, and under the answer every
  transfer of a route. Advanced adds a timeline, a check by a second source, exact
  amounts and the record of the trace, in the same plain words.
- Following a trace on keeps the main route level, with the whole graph in view and every arrow at the point it leads to.
- Every kind of wallet has its own picture on the graph and in the lists, and "Full screen" shows the graph alone, for a large screen.
- A saved picture is the graph with a small logo. Pages say what was found and what to do, in a few plain words.
- Where the money went to a busy wallet whose owner nobody knows, the answer says that first, then what you can do.
- Names on a small graph leave its lines free, and the open legend leaves the graph as it is.
- A running trace says how many of the wallets it has reached are checked.
- "Watch this wallet" on an address page: while the app is open, it tells you when money leaves that wallet, and where to.
- Hide, light and mark points, follow a trace on from any end on the same graph, keep pictures, with undo.

**Reports and cases**
- "Report to hand over": two pages, the first complete by itself. Also a full report as PDF, HTML or Excel, a report on a whole case,
  and an evidence bundle with every fact, request and checksum.
- The full report opens with the payment and where most of it went, a picture of it, who to ask and the biggest route. After that page come only
  the payments and their numbers: two pages for most traces, three at most in our examples. Every transfer is in the Excel report.
- Cases keep traces, notes, findings, bookmarks and pictures on your computer.

**Checks**
- "Check secondary source" (at Advanced; before, "Verify facts") asks a second source for a trace's facts and says whether the two agree.
- How often guesses and names were wrong is measured and published on the Accuracy page and in
  [ERROR_RATES.md](docs/tracing/ERROR_RATES.md) and [NAMES.md](docs/tracing/NAMES.md).

**Privacy and safety**
- Nothing is collected. Your API keys are kept in your system's keychain, a proxy can be set, and "Forget my data" clears what was looked up.
- A recovery phrase or private key typed into a box is taken out at once. Imported files are checked, and marked until their facts are.
