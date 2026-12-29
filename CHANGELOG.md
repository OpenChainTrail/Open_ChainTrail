# Changelog

What changed for people who use OpenChainTrail, newest first. The [ROADMAP](docs/ROADMAP.md) says what is still open,
and the [decision records](docs/decisions) say why things are as they are. Each release's notes on GitHub also say
what the accuracy gate checked on that commit.

**Adding a line:** one line per change, in plain words, under the theme it belongs to in "Unreleased". Say what a
person now sees or can do. The reasons, numbers and file names go into the decision record, linked by its number.

## Unreleased (on main)

The first release will be 0.1.0. These are the changes for it since the build of 2026-12-13, in short; the
[full list](docs/changes/0.1-detail.md) has each one in detail. What was there before is under "Earlier builds".

**Tracing**
- Where one transaction pays the same address twice, each payment is traced from its own source, and one bridge deposit is never shown for two
  payments (ADR-0175).
- An Ethereum or Tron address that paid out more than its history shows coming in is no longer called a deposit address: part of its history is
  missing, so nothing shows that it passed everything on.
- Ether deposit addresses of Binance, Binance US, Bybit and others that keep an exact round sum back for fees are recognised, at most
  Medium, and the evidence says what was kept (ADR-0173).
- The built-in names are known by a list's number only: where each comes from is kept with the project's own records, and
  the credits that licences ask for are in the notices (ADR-0171).
- The warnings beside a name are shorter, and a trace that reaches two US forfeiture cases tells them apart (ADR-0169).
- Names no longer say where they come from, in the app, reports, saved files and the command line: they say what we think the address is, how sure
  we are and what is not confirmed. Licence credits stay in the notices installed with the app (ADR-0170).
- Texts you copy and pictures you save in the demo say that they are made from example data (ADR-0170).
- The answer page says the answer, then what to do now with one main button; cautions are one line each and open their full words (ADR-0167).
- The two-page report's first page is complete by itself: the payment, the answer, every address to ask about, and what to know before relying on
  it. The route and the graph are on page two (ADR-0167).
- The full report prints each transaction in full once and refers to it by number; the longest example went from 28 pages to 18 (ADR-0167).
- A report on a case with several payments opens with one page: each payment's answer, each company to ask once, and the total in dollars where it
  can be told (ADR-0167).
- The words to copy for a company list every address the money reached there, with the total, and for USDT and USDC what the issuer can freeze and
  what was read of the balance; before, they had one address (ADR-0166).
- The name a trace is saved under and its headline always name the same place, and the short and the full report show the same main route (ADR-0166).
- A saved trace opens again with your marks, pins, hidden points and the picture you chose (ADR-0166).
- The time beside an end is when the money got there, in the saved picture of the graph and the lists as in the reports (ADR-0166).
- A trace back from a whole transaction names the labelled addresses that paid it (ADR-0166).
- "Look one step past the sweep" on Bitcoin opens as that look, with its own explanation.
- Where a swap paid the other coin to somebody else, the traced money's own part is said before the whole payment.
- In the PDF reports long ids are cut into even lines, and amounts get the room they need instead of breaking in two.
- A proxy on port 80 or 443 can be saved. "Forget my data" also deletes settings files set aside as damaged. A recovery phrase is taken out of a
  box with words in front of it too.
- A trace that reaches a sanctioned person's deposit address at an exchange ends at that exchange, and the sanctions listing is said first
  on screen, in reports and in the words to copy; before, it went on into other customers' money (ADR-0165).
- The Story and the reports say what the traced payment was worth in dollars when it was made, as an estimate with its source; nothing is shown
  where no close price is known (ADR-0164).
- An answer whose end is an unnamed busy wallet is short: what is known, the words to copy and the report; estimated shares further on are behind one line (ADR-0163).
- Money paid into a swap service that paid out on another chain is "Swapped through …", never "Still held where it arrived"; going on to the
  other chain is then the main button (ADR-0163).
- What you type into a finding, a note or a report's details is kept as you type and is back when you return; "Forget my data" deletes it.
- Every report made in a case carries the case's name and reference.
- Reports are shorter: transfers and ends of one kind at one address are one row with their count and sum (ADR-0163).
- Beside a check that passed, the page says that the name in the answer is not one of the checked facts.
- Both halves of a swap have the same step number in the Story as in the Route table.
- "Verify facts" on Bitcoin ends when one of its two sources stops answering; before, it could run for more than 20 minutes (ADR-0160).
- A Tron payment through a busy wallet is traced in about half the time or less, and "Report to hand over" there first checks the payment and the
  address paid, in about a minute, and says so (ADR-0160).
- Money that went through what is possibly a swap service is marked on every way on from there, and an end reached years later says so (ADR-0161).
- A swap that paid another address says which one, with a link to trace on from it; a swap that could not be read is no longer "Sent to a contract" (ADR-0161).
- Money still held at an exchange's labelled address names the exchange (ADR-0161).
- Going backward a step has the same number everywhere (ADR-0161).
- A recovery phrase or private key pasted or typed into a box is taken out at once, with a warning.
- The records request in a report has one line for each address, and in the workbook shares are percentages and times are dates.
- The arrow keys choose points without moving the graph; the legend is shown whole; points off the chosen route are easier to see.
- The first thing to do stays in view under the Story, and an answer that ends at an unnamed wallet says that its owner could not be found out.
- A damaged settings file can be set aside in Settings; an exported case file can leave out the name, addresses and account given for reports.
- A Bitcoin payment to an exchange's deposit address ends there, named, also where the exchange spends it in a payment to other customers; before,
  the trace could go on into those customers' money (ADR-0162).
- A Bitcoin deposit address is given its exchange's name more often: also where the exchange gathers into several wallets, or its known addresses are spent with it (ADR-0159).
- Where no exchange is named, the answer says whom to tell and what to send; an end the trace did not follow carries no mark of certainty.
- A paste that is no address or transaction id is told what is wrong with it ("63 characters, an id has 64"), and the trace form asks for
  the free Ethereum key as soon as that network is chosen.
- A payment to an address with more movements than a trace reads is followed on where the money had left it again within those it reads; before,
  the trace stopped there (ADR-0158).
- Going backward, the answer always names the source; where that is only an exchange and the money came through a crime's address, the crime is said first (ADR-0163).
- "Forget my data" stops a trace that is still running, and nothing it read is kept.
- A Bitcoin trace stops at a wallet that pays many people in small batches, as some exchanges do, and says that its owner is unknown; before, it could run on and name a stranger's exchange (ADR-0156).
- "Look it up" shows at once that it is working and which chains it asks; a slow or used-up Tron source is passed over after seconds (ADR-0155).
- The sender's own wallet is never offered as the address you paid, nor a labelled service's as "your own wallet"; a payment out of a swap service or an exchange says what that means.
- Headlines use short names with a year; the document's whole wording is one press away (ADR-0155).
- Where the trace stops at its limit it says "we stopped here; the money may have moved on" (ADR-0155).
- One control says how much of a large graph is drawn: the main route, every route or every point; clicking a point no longer moves the graph, and the first arrow key goes to the start.
- After saving a trace its button opens the saved one, and the bar stays as high as it was.
- The short report prints the note you ticked; reports have larger small print, a leads sheet that prints on a page, and files named OpenChainTrail.
- Hidden characters in what a token calls itself are shown, and saved cells can never run as formulas.
- Advice to ask a likely exchange says where its contact is found, as for a labelled one.
- A swap that pays back several assets shares the money by worth, no longer equally by count: a speck of a second token takes nothing (ADR-0152).
- A trace taken further back or onward says that its share was carried over from the first trace, never that it is a fact on the chain.
- The Story says what to do once, with one dark button; going backward it opens with where the money came from; shares have bars (ADR-0153).
- A busy wallet nobody has named says how many transactions it has made (ADR-0153).
- The mark "imported, not checked here" stands in every file saved from an imported trace: CSV, JSON, PNG, Excel and the evidence bundle too.
- The short report says so where a step it leaves out was a guess.
- Payments out of a Bitcoin address can be ticked and traced together, as payments in could (ADR-0095).
- The graph has + and − buttons, Escape closes the details of a point, and saving and checking stay in view beside them.
- The case page lists the saved traces first.
- The trace form says that Arbitrum, OP Mainnet and Base are less tested than the other chains.
- A correction to the labels can only take away or lower at once; anything it adds waits three days (ADR-0130).
- Money still lying at an unnamed Tron address: the app says when it is possibly an exchange's deposit address, by who pays its fees, and to
  ask that exchange soon (ADR-0150).
- Where the money ended at a company that has to do with another, the answer says so with its source: Changelly trades at HitBTC, Bitbuy and
  Coinsquare are one company, Huobi is HTX today. Where two share a wallet the advice is to ask both (ADR-0151).
- A payment that a company made out of a deposit is known by the address its change comes back to, for 27 addresses of 16 companies counted
  on the ledger: the WannaCry payment of 3 August 2017 now ends at Changelly, where it was deposited, no longer at HitBTC (ADR-0149).
- A trace taken on past a possible payout chain keeps the warning that the money may be another customer's (ADR-0098).
- A Tron trace with your key saved no longer runs into TronGrid's half-minute pause in its last lookups: each kind of request keeps the
  distance TronGrid accepts (ADR-0118).
- Hiding a wallet on the graph hides the ticked ends behind it too, and a step of several payments shows its first and last date (ADR-0146, ADR-0080).
- While a trace waits for a data source that asked for a pause, it says so and that it goes on by itself (ADR-0118).
- Headlines name the end, its amount and whose word the name is; the letter for a service gives amounts to the last digit (ADR-0080, ADR-0068).
- The Story is shorter: several payments between the same two points are one step, and an end shows one main action with the rest folded.
- Excel files have a number beside each exact amount, to sort and add up; tiny services no longer fill the records request.
- A token's name is cut short beside amounts and never shown as a web address; a case file stuffed with megabytes of filler is refused.
- Settings open with the API keys; the lists of hosts are folded. A case report holds what the look one step past a sweep found.
- Bitcoin swapped through Bridgers is followed to the payment on Ethereum or Tron, and back from one it paid out (ADR-0147).
- A THORChain or Maya vault too new for the label list is recognised by the notes in its own payments, and named as likely theirs (ADR-0148).
- Whose vault it is, THORChain's or Maya's, is told in nearly every case now, and a test network's vault is no longer called THORChain's (ADR-0148).
- A single large end is said before a sum of small branches that were not followed, and the look one step past a sweep is made at up to
  three of the largest ends, not only the first (ADR-0145).
- Where the money of a labelled crime was divided by a round share, such as 85% to 15%, the step says that both parts may be shares, and no
  longer calls one of them the sender's change alone (ADR-0144).
- The label of the address a payment came from, and who gave a name to a group of addresses, stand beside the name in the Story and in reports.
- A short report says a swap or a bridge on its route, as the full one does (ADR-0145).
- The screen has one dark button, "Report to hand over", and each copy button says what it copies. A contract nobody names has a colour of its own.
- A busy Tron wallet's page says the waiting time that applies to you: with your keys saved, the time with them.
- Where most of the money reached a labelled address and then went on, the answer opens with that address and its share (ADR-0141).
- The Colonial Pipeline example stops at the seized address again, with 85% of the money (ADR-0141).
- Reports name the swap service that took the money under who to ask for records, and a short report always shows the last payment of its
  main route (ADR-0141).
- Steps count 1, 2, 3 without gaps at the Standard level, and a route followed backward is called "Route from" (ADR-0141).
- Where a coin was swapped or bridged to another chain, the end offers "Continue on" that chain and no longer a trace through the pool.
- "Copy the details" at an exchange or service copies a letter ready to send, and a warning about recovery scams stands beside it.
- A failed connection says in plain words whether the proxy in Settings or the data source did not answer.
- A Bitcoin trace ends at the first service's wallet the money was already in, instead of naming whoever that wallet paid; a sale
  between two people is not taken for one wallet (ADR-0139).
- A payment that gathers many addresses is no longer named after one of several receivers (ADR-0139).
- A wallet known only by how busy it is reads "Busy wallet, owner unknown" and is no longer counted as a service (ADR-0138).
- A report's answer stays whole on page one where it has room, and the demo compares Tron wallets as Tron wallets.
- "Mixed money" is said only where money was mixed, and nearly certain amounts are called certain first (ADR-0138).
- Following Bitcoin along many payments is about as fast as before change was checked twice (ADR-0123).
- "Are these wallets connected?" says when one Tron account has full control over another (ADR-0142).
- "Are these wallets connected?" no longer takes a buyer and the seller of a token order (`SHORD`) for one owner (ADR-0115).
- Clicking a point of the lit route leaves the graph where it is, a hidden branch says its amount again, and a report's
  picture draws the flag of a crime label, so it can be told apart in a grey print.
- One trace can start from several payments and count the money once (ADR-0095).
- A Bitcoin transaction with likely change asks which address you paid, so your payment is traced and not the
  change (ADR-0081).
- "Look one step past the sweep" is offered at a deposit address a service empties, starts by itself after the trace,
  and says who took the money there (ADR-0077).
- "Trace further back anyway" goes past a service, and says first that what lies behind is the service's own money.
- "Trace onward" and "Trace further back" follow all transfers of a lead together.
- Where a tenth of the money or more stopped at the trace's own limit, one button follows it further (ADR-0089).
- A trace that got no further than a busy address you paid says so in one sentence, gives both readings of such an
  address, and reads all of it on one press where that can finish (ADR-0066).
- At a busy address you paid, the main button copies that payment and that address, as the headline says (ADR-0066).
- Undo takes a followed trace off the board and Redo puts it back; closing one no longer stops the page (ADR-0074).
- At an end no label names, the first button copies what to report; Bitcoin ends have an explorer link too (ADR-0086).
- The Story's headline names the exchange, and says when a label comes from the case's own document (ADR-0089).
- The time left of a running trace starts right and says "many hours" at most, never millions of minutes.
- A run of quick payments at one fee rate is said as possibly a service paying its customers (ADR-0098), and the
  ends after it are counted apart (ADR-0099).
- On Tron, Ethereum and Bitcoin, a busy wallet that pays into one exchange's published wallets is said as "possibly
  an address at" that exchange, never as its name (ADR-0100).
- A Bitcoin payment into an address that a service gathers up together with addresses already labelled as its own
  ends there, as "Likely" that service (ADR-0105).
- A Bitcoin address that an exchange's labelled addresses are emptied into again and again carries that exchange's
  name, marked as our match (ADR-0109).
- About 103,000 more Bitcoin deposit addresses of Binance, KuCoin, Coinbase, Crypto.com and six other exchanges carry
  the exchange's name, marked as our match: each was emptied together with addresses already labelled as that
  exchange's (ADR-0112).
- Money paid into a deposit contract on Ethereum ends at the company, as "Likely" Bitso, Coinbase, Kraken, VALR or one of
  13 others, and no longer at "a contract (not identified)": services make their customers' deposit contracts with one
  code, so the code tells whose they are. Six more companies are said as a possibility. The contract's own page says it
  too, with what was counted (ADR-0127).
- Money paid into a Bitcoin address that several keys share ends at the company whose key is always among them, as
  "Likely" BitMEX for example, one step earlier than before and before it is mixed with other people's. The address's
  own page says it too, with what the name rests on (ADR-0132).
- A company's wallet known on one chain is named on the others too, where one key is seen to run both: a trace on Tron can end
  at "Likely" Gate because the same key's address on Ethereum is Gate's. An address page lists the key's other addresses (ADR-0133).
- USDC sent to another chain through Circle's bridge (CCTP), also by way of another app's contract, is followed between
  Ethereum, Arbitrum One, OP Mainnet and Base, and the trace carries on there by itself (ADR-0117).
- Where money goes into FixedFloat or SideShift, which swap one coin for another, the payment out that fits it by
  amount and time is named as "possibly" the one made for it, with how likely that is; "Follow it" traces on from
  there, nothing does by itself (ADR-0134).
- Where money goes into SideShift, its own public list of swaps is asked first: the swap of that amount says which
  coin came out, how much and on which chain, also on chains ChainTrail does not read, and the payment itself is named
  where only one has that amount. Payments into SideShift on Arbitrum One, OP Mainnet and Base are looked up too (ADR-0143).
- A payment into THORChain, a network that swaps coins across chains, is followed to the other chain: what the
  network's record says it paid out, and a next trace there that starts by itself (ADR-0104).
- A payment into NEAR Intents, a service that swaps coins across chains, is followed to the other chain the same way,
  and a Bitcoin trace no longer runs on into the payment of another of its customers (ADR-0125).
- "Are these wallets connected?" compares up to 20 addresses of one chain you paste. On Ethereum, its rollups and Tron it
  lists who dealt with whom; on Tron one key that signed for two accounts joins them, and on Ethereum it says who gave
  a wallet its first ether (ADR-0121). On Bitcoin it says which of them probably have one owner,
  what joins them, whether the holder may be a service, how that can be wrong, and what only looks like a link (ADR-0115). It also
  looks for a way between them through wallets you did not paste, also along the change of their payments (ADR-0120), as far out as you set, and lists each one's other wallets.
- When the address you paid is itself a busy wallet, the answer says so first (ADR-0066).
- Look-alike addresses (address poisoning) are named, with the matching characters set apart (ADR-0059).
- Deposit addresses that sweep into several wallets of one labelled exchange are named as that exchange's (ADR-0053).
- Money paid into a contract no label names is its own group, no longer counted as "an exchange or similar"
  (ADR-0064).
- While a trace reads a long history it says how many movements it has read, of how many at most, and the time left.
- Long Bitcoin traces finish sooner: the answers needed next are asked for while the trace waits, and a data source
  that keeps it waiting is passed over for the other one, with the same result (ADR-0113).
- Where the address you paid is too busy to read through, the answer comes first and one button reads on, saying how
  long that takes with and without keys (ADR-0114).
- A Tron trace that ends at a wallet too busy to read answers in seconds without keys, instead of a minute and a half, and its "Verify facts" in about a minute instead of twenty (ADR-0118).
- A mistake in the program ends only the action it happened in, with a message, and the app goes on (ADR-0118).
- A Bitcoin trace marks the wrong output of a payment as its change far less often; an unsure guess is left open, so some traces go further and some stop earlier (ADR-0123).
- A long Bitcoin trace takes about 40% less time, with the same result: what one answer already says is not asked for again (ADR-0119).
- An Ethereum or Tron address page shows its label at once and its payments in seconds; balances and freeze lists follow (ADR-0124).
- "Verify facts" on an ordinary Bitcoin trace takes half the time, with the same facts checked (ADR-0122).
- A trace backward opens with the addresses the money came from, and the Route table says why a step number is missing.
- A trace that meets a wallet too busy to read is a finished result: it is kept and opens again, its limit said once.

**Labels**
- New names: CoinSwitch's and Hotcoin's own wallets, two more of Bybit's, wallets of Bitcasino, Gamdom and Pluang, and 627 addresses the FBI
  published for the theft from Binance of October 2026. At low confidence: 799 addresses named in seizure orders and 42,772 that
  possibly hold money from the same theft; neither ever ends a trace (ADR-0168).
- On Bitcoin, Bitbank's wallets have names, with 5,887 of its deposit addresses, 2,399 more of Bittrex's, and wallets of Bitmain and B2C2 (ADR-0137).
- On Bitcoin, 866 of the wallets Kraken pays customers from, each in use for hours, have its name, and five more of Luno (ADR-0137).
- 6,472 Bitcoin wallets kept at Coinbase have its name, with the warning that the bitcoin may be a client's, and a wallet each of Newton and
  Paxos on Ethereum have theirs (ADR-0137).
- Luno, Gamba, BitGo, SoFi, 1win and 1xBet have named wallets on Ethereum, and Indodax five more on Tron (ADR-0135, ADR-0137).
- Once a week the installed app fetches new address labels by itself, signed and checked before they are used. The start
  page says so before the first time, Settings switches it off, and all labels stay built in as before (ADR-0130).
- The same look says when a newer version of ChainTrail is out; nothing is installed by itself (ADR-0130).
- The weekly label update covers 64 more services on Ethereum, among them Stake.com, 1xBet, Rollbit, Bitrefill and eXch: about 130 more
  wallets from its next run on (ADR-0103).
- "Update the OFAC list now" no longer keeps an older list over a newer one that came with the app (ADR-0130).
- Marketplaces and bridges are no longer called "Darknet market", nor 1inch's and Etherscan's own addresses a scam: the
  kind of service in every built-in list was read again (ADR-0063).
- Wanchain's bridge is named as a bridge on every chain the app reads. On Ethereum it had wrongly been shown
  as a theft address (ADR-0044).
- About 46.7 million labelled addresses are built in (ADR-0062).
- Many more exchange wallets are named on Tron, Ethereum and the rollups, from the public tags of Tronscan and
  Etherscan (ADR-0101, ADR-0103).
- About 2,800 wallets of exchanges and services are named on Arbitrum One, OP Mainnet and Base too, where the same key
  holds the address (ADR-0103).
- About 26,000 more Bitcoin addresses of 11 exchanges are named because they were spent together with a wallet the
  exchange publishes (ADR-0102).
- About 3.47 million more Bitcoin addresses of Bybit, OKX, Bitstamp and Binance are named, from wallets that hold
  addresses the exchange publishes itself (ADR-0107).
- About 2,500 addresses of 69 services are named at low confidence, beside a trace and
  never as its end (ADR-0063).
- About 2,600 more wallets of 73 exchanges are named, 1,050 of them on Ethereum and 250 on Tron.
- About 2.6 million more Bitcoin addresses of some 197 exchanges, casinos, payment and swap services are named, from a grouping of the whole
  Bitcoin ledger by addresses spent together; each label says what its name rests on (ADR-0135).
- About 958 wallets of some 99 services are named one by one on Bitcoin, Ethereum, Tron and the rollups: hot wallets,
  collecting wallets, one wallet per coin of Kraken, Upbit and Bithumb, and addresses services publish themselves (ADR-0135).
- A Bitcoin trace also ends at a named service where the money's address was spent together with one of its labelled
  addresses, in a payment that does not look built by several people (ADR-0140).
- About 1.1 million Tron deposit addresses of 48 services are named by who pays their fees, and some 1,800 wallets of 80 services by
  how they work, each rule tested on days not used to make it (ADR-0137).
- 251 Ethereum and 14 Tron wallets that run copied addresses (address poisoning) are labelled as such, by what they did (ADR-0137).
- Money paid into THORChain or Maya Protocol since April 2021 is recognised at 2,145 more vaults, on Bitcoin, Ethereum, Arbitrum One, Base and Tron (ADR-0137).
- 132 more collecting wallets and addresses of 27 services are named on Ethereum, Tron and Bitcoin, found by the deposit addresses that moved to them: Huobi (HTX), Cryptomus, Heleket, BC.Game and others (ADR-0137).
- Eleven more wallets are named, among them Quidax, Okpay, Crypto Bot, YoBit, Robinhood and Crypto.com (ADR-0137).
- Ether withdrawn from Upbit since April 2023 is named: 342 of its paying wallets and the wallet that fills them (ADR-0137).
- 72 addresses on the US sanctions list are also named as customers' deposit addresses at an exchange, and 78 more company wallets are named
  on Ethereum and Tron (ADR-0137).
- 367 more addresses from public US court filings: 91 wallets of the exchange Garantex, 41 deposit addresses at Binance, OKX, Kraken, MEXC, Coinbase and others, and 235 that held seized or stolen funds.
- 17 newer Ethereum wallets are named, of CEX.IO, Revolut, Kraken, Bitkub and others: each took over payments from a wallet of the company that already had a name (ADR-0137).
- 465 wallets the exchange Garantex used on Ethereum between 2021 and 2025 are named, matched by their shared customers and the money passed on between them; the uncertain ones say "probably" (ADR-0137).
- 281 more Ethereum addresses are named: 221 busy deposit addresses at Binance, HTX, Kraken and others, and 60 wallets of SimpleSwap, WazirX, Revolut, CEX.IO and others; where one company has its account at another, the label says both (ADR-0137).
- A Bitcoin address OFAC lists is also named as a customer's deposit address at HTX; the sanctions entry stays first (ADR-0137).
- Three wallets named AlphaPo read "AlphaPo or CoinsPaid" now: what names them fits both companies (ADR-0137).
- 74 more Ethereum wallets are named because they emptied the same deposit addresses as a company's named wallet: 45 of Garantex and 29 of WhiteBIT, Tapbit, Swapster, Stake.com, YouHodler, MaskEX and others (ADR-0137).
- 72 more Bitcoin addresses at LMAX Digital, its collecting wallet and 27 deposit addresses on Ethereum, and 61 of Cumberland DRW are named, each spent together with a named one (ADR-0137).
- A wrong name is corrected: a Bitcoin wallet called CoinW is FalconX's main wallet. 155 customer deposit addresses at FalconX are named with it (ADR-0137).
- 91 customer deposit addresses at Bullish and six more wallets of Flow Traders are named on Bitcoin, by the payments they were spent in together (ADR-0137).
- 60 more wallets are named, 51 on Bitcoin and nine on Ethereum, of Garantex, Swapster, Paxos, BIT.com, Coinbase, F2Pool, AntPool, Robinhood, CoinSpot, Bullish, Flow Traders, Nexo, Coincheck, Upbit, Cobo, Ledn, n.exchange, Belqi.net, Boerse Stuttgart Digital, Trade Republic, Cumberland DRW, Anchorage Digital, SpiderPool, CoinEx, Luxor, Duel.com, Blockchain.com, Kraken, MoonPay, FalconX, Bridgers, Galaxy Digital, LMAX Digital, Fidelity Digital Assets, B2C2, Zero Hash and Copper (ADR-0135).
- 26 more Ethereum addresses are named, 13 of them Upbit's, most by the small test payment a company makes when it opens a wallet (ADR-0137).
- 22 more Ethereum wallets are named, five of Independent Reserve and payout wallets of Celsius, GMO Coin, Bitcoin Suisse, BlockFi, KuCoin, Indodax, Exmo and Bitbuy, with the years they were in use (ADR-0137).
- Three more wallets are named, RedotPay's payout wallet and two of Shuffle.com's, and four deposit addresses at Binance and Circle that a payment company uses (ADR-0137).
- 47 more Ethereum wallets are named, among them 37 that pay the network fees of a company's deposit addresses (Rainbet, ChangeNOW, CoinEx, BC.Game and others);
  two wrong names are corrected: a wallet called Binance is Binance US's, one called CoinDCX is CoinW's (ADR-0137).
- 243 more Ethereum wallets are named, of Bithumb, OKX, Kraken, Bidesk, HitBTC, Upbit, HTX and GMO Coin (ADR-0137).
- 157 more wallets are named: Coinbase Prime, Luno, Bithumb, Shuffle.com and others on Bitcoin and Tron, and 108 on Ethereum of HitBTC, Bithumb, Bidesk, OKX and others; five trading firms are named as such, since no customer pays in there (ADR-0137).
- 39 more Tron wallets are named (Huobi (HTX), Okpay, BitoPro and others), and seven names that rested on one weak sign are gone; one of them called an Okpay wallet Gate (ADR-0137).
- 6,052 deposit addresses at Deribit are named on Ethereum, and 454 addresses tagged as phishing or an exploit's carry a warning (ADR-0137).
- 658 addresses from Taiwanese fraud and money laundering judgments carry a warning with the role the case gave them, and 32 more are
  named as deposit addresses at Binance, OKX, Huobi (HTX) and Bybit (ADR-0137).
- 477 more wallets of services are named: 39 main wallets on Bitcoin (ChangeNOW, BtcTurk, KuCoin, Bithumb, GMO Coin and others),
  and 438 deposit, collecting and payout wallets on Ethereum and Tron, most of them at Bybit, Binance and OKX (ADR-0137).
- ShapeShift is named on Bitcoin for the first time: 6,306 of its deposit addresses of 2019 and 2020.
- Wallets named in exchanges' own theft notices, in Kraken's court filing and in HTX's and Bybit's earlier lists are
  named, with their dates (ADR-0078, ADR-0091).
- The ShapeShift DAO's treasury, KuCoin's 2022 rollup wallets and Bitget's Protection Fund are named.
- Every label shows who stands behind it and what it does not establish, on screen, in reports and in data files.
- A sanctions label says when the address was listed, and whether each transfer was before or after.
- At an end without a name, the page offers a free explorer's page and "Name the exchange from your own withdrawal"
  (ADR-0050, ADR-0086).
- Where a trace ends at a likely service that nothing names, "Suggest a name" opens a public form with the address and
  its chain filled in. A name is built in only once the project has checked the proof (ADR-0129).
- The published lists behind the labels are read again every week, so each new version carries current names (ADR-0106).
- Bitstamp's wallets stay current too: its list changes by a quarter within days, and the weekly read took that for a list cut short (ADR-0106).
- Three wallets that belong to a theft's victims no longer carry the thief's label.
- A label you added yourself can be removed again, and labels that say the same are shown as one line.

**Reports**
- In the full report's table of transfers, what a transfer is stands on a line under it, not in a narrow column; long amounts stay whole.
- A case report says what is still at the addresses paid and whether they are frozen, as a single trace's report does (ADR-0084).
- The short report always names whom to ask for records in a table, and a name a check could not confirm is said beside the check.
- Your own notes stay out of a case report unless you tick them, and a report's graph carries the same signs as the app's.
- A saved trace can be followed further or read to its end from the case, and its suggested title says amount, day, and how much reached
  the end it names.
- In a CSV file, a name that starts with a full-width formula sign is plain text too.
- A saved trace, and every report made from it, keeps what the look one step past the deposit address found (ADR-0077).
- A new case nobody named gets a name of its own, numbered where the day's is taken, and a result the case already holds is said before it is saved again.
- The graph in PDF and HTML reports looks as in the app: the main route straight across, the rest under it (ADR-0116).
- A report counts a route in transfers and keeps "step" for the trace's own count, and a demo's JSON and CSV say so inside (ADR-0061,
  ADR-0068).
- Every report opens with the payment as the chain has it: date and time, amount, from, to, transaction id, and gives a
  transfer's whole amount beside the traced part where they differ (ADR-0061).
- A low-confidence name says "(Low)" in reports and their pictures; a busy address you paid is the first to ask about.
- "Report to hand over" prints a saved trace's earlier check with its date instead of running it again (ADR-0093).
- "Who to ask for records" names every service that took 5% of the money or more, with its address, and says what a
  name rests on where it is a grouping of addresses rather than the service's own word (ADR-0061).
- "Copy what to report" starts with the payment itself, and never adds up two different coins (ADR-0061).
- PDF reports no longer cut a warning in two or leave a heading alone at the foot of a page (ADR-0061).
- A backward trace gives the addresses its headline speaks of right under it, to copy.
- Your name and reference carry over to the next trace's report form.
- The short report has the graph on more traces, reports name the exact build that made them, and the Excel report
  sheet looks like the PDF.
- "Report to hand over (PDF)" checks the facts first, then saves two pages: the answer, the main route and who to ask
  for records (ADR-0061, ADR-0089).
- A report opens with the answer in your own money, with share bars, then the main route and the graph as pictures
  (ADR-0058).
- "Details for page one" prints your name, a case reference, your own address and what happened (ADR-0068).
- One trace can also be saved as one HTML file, and the Excel workbook opens on the answer (ADR-0085).
- "Save evidence bundle (ZIP)" holds the reports, every fact read, every request sent and a checksum of each file
  (ADR-0060). Optional: the answers as received, and a timestamp (ADR-0072).
- A records request also gives the deposit address one step before an exchange's wallet.
- A report of a freezable token says what was still at the address you paid, and whether it was frozen, on page one
  with what to do first (ADR-0084).
- A report's first page keeps the answer and its bars together, and a table's whole amounts are a short mark explained
  once, so full reports are shorter (ADR-0061).
- Ctrl+Z undoes a hidden branch at once, without a click on the graph first (ADR-0073).
- By keyboard, the focus stays on the button after a report is saved or the facts are checked, and is no longer sent
  to the top of the page.
- A report made in the demo, or from an imported case, says so on its first page.
- "Report to hand over" saves one file per press, asks first where the check would take minutes, and its name says how
  far the facts were checked (ADR-0089).
- What "Look one step past the sweep" found is printed in the reports too (ADR-0077).
- PDF reports are tagged for a screen reader: headings, lists, tables and pictures are read in order (ADR-0014).

**Views**
- "Show every route" on a very wide trace draws its branches in blocks that fit the window, not in one tall column (ADR-0116).
- Busy wallets and likely services have a colour each; an address page has Copy beside the address; the start of a trace opens as the start.
- The glossary explains transaction id (hash), address and gas.
- Beside the graph of a large trace, "Find and filter" lists every place the money ended: search it, filter it by kind, and tick places to draw their
  routes. A click on a group opens the list on what is in it (ADR-0146).
- Several points can be hidden, marked or gathered into one at once: drag a box round them with Shift held, or press "Select several" (ADR-0146).
- The app calls itself OpenChainTrail on every screen, in its window titles and messages, in every report and label note, and as the installed
  program and its installer files. A test build installed before is a separate program: uninstall it. Saved cases stay.
- A trace that got no further than the address paid draws who paid it, so the graph shows the payment and not one lone point.
- An address a label ties to a crime is drawn with a flag, no longer as a danger sign: a label is a lead, not proof.
- Choosing a point on the lit route leaves the route lit, and hiding what follows a point no longer covers an amount beside it.
- The River opens still; its lights move when asked.
- An address typed as a transaction id has its page one click away, and a link that leads nowhere says so.
- The graph shows the main route straight across, with the amount and the day on each step, and everything else under
  it. A crowded trace opens on that route alone; "Show every route" draws all of it (ADR-0116).
- The graph keeps both the start and the end of the main route in view, also on long traces and with every route drawn.
- On the graph and in reports, side payments leave and join the main route at the address itself, no line runs through
  another amount, and the whole of a small graph stays in view after a change or Undo (ADR-0116).
- Amber only means caution; the chosen route is violet, a selection dark, and a stop at a labelled address rose with a
  tag, in every view and report (ADR-0082).
- Lines and outlines off the chosen route are dark enough to see (ADR-0082).
- The graph's legend stands under the graph and explains only what is drawn.
- The Route table has the window's width below 1440 px, and the trace form's last controls stand on one line.
- The Story opens with a short answer, and the longer sentences open with a click (ADR-0055, ADR-0064).
- Every place on screen and in reports gives an end the same name, the same share and the same words.
- The graph opens at a size you can read, with an overview of the whole while part is out of view.
- On a graph too large for all its names, more of them are shown, each tied to its point by a thin line, and the end
  of the main route and the largest amounts always have theirs. "Undo" and "Show everything" bring back every line and point where it was.
- Point at or press a point on the graph and what you can do with it stands beside it. Every amount is printed on its
  line at a size you can read (ADR-0073).
- Right-click a point to light its route, hide what follows, mark it or trace on from it, with undo (ADR-0073).
- "Follow from here" draws the next trace on the same graph (ADR-0074).
- Snip keeps a picture of any view for the reports (ADR-0075).
- River is drawn as a stream, and the Route tab opens with a map of the largest routes (ADR-0056).
- The 3D view is one scene you can turn, fly through or ride along a route (ADR-0054, ADR-0076).
- Settings has a light and a dark theme (ADR-0065). Texts are larger, and there are fewer sizes.
- The start page has one search box and "Were you scammed? Start here".
- An id not found on one chain can be looked up on the others that look the same, one press away (ADR-0089).
- An Ethereum or Tron transaction page opens with "Follow this payment".
- A Bitcoin address page goes back to the first transaction, and can show only payments out.
- Small and narrow windows, 200% zoom, screen readers and voice control work better throughout.
- Address pages show each movement with its date over its transaction, and no table is wider than its card.

**Checks**
- "Verify facts" on Ethereum and Tron now also reports a payment that a transaction made and the trace left out, and says "not verified" when no
  second source gives a transaction's fee, sender or time (ADR-0174).
- Names are measured over whole traces: payments whose receiver a court paper names, followed as the app follows them, with the
  right, wrong and missing names listed in [NAMES.md](docs/tracing/NAMES.md) (ADR-0154).
- Every installer is installed and opened by the build itself on Windows, macOS and Linux before it can be released (ADR-0157).
- "Verify facts" says how long it will take before it starts, then its time left (ADR-0093).
- A quick check of only the facts behind the answer can run first. It is never shown as the full check.
- A Tron check through busy wallets is much faster, and holds the pace the source accepts.
- A payment that arrived after the trace read an address is a note, no longer a wrong fact (ADR-0088).
- A saved trace's result is made again from its facts, and a case whose amounts do not add up is refused.
- Guesses about change and about Tron deposit addresses are now measured, on the Accuracy page (ADR-0096).
- "Stop" answers at once, and a check stopped half-way never replaces one that finished (ADR-0093).

**Privacy and safety**
- Your API keys are kept in your system's keychain (Windows Credential Manager, the macOS Keychain, the desktop's keyring on Linux) instead of a plain
  text file. Keys you saved before move there by themselves; where no keychain can be used, Settings says so (ADR-0172).
- A case that was deleted no longer leaves its name on the start page, a case's notes go into a trace's report only if you tick it, and opening
  somebody else's saved trace looks up no address until you press a button.
- A `socks5://` proxy looks up host names itself, as `socks5h://` does, so no lookup goes around it.
- Folders are shown without your account's name.
- A picture you add to a case loses the details a camera hides in its file, unless you keep the original (ADR-0090).
- A label pack or case file with hidden characters is refused, with the place named (ADR-0090).
- A proxy you set or change stops every lookup until you start ChainTrail again.
- Opening a link to a trace shows what it would trace, and sends nothing before you press "Trace".
- "Check for a newer version" asks only when you press it, and installs nothing (ADR-0065).
- The last finished traces are kept on your computer, so they are there after a restart. "Forget my data" deletes
  them.
- `chaintrail serve` takes its token from a file, and refuses requests that another website's page sends.
- SECURITY.md says how to report a vulnerability privately.
- A note or finding you change or remove leaves no earlier copy of the case file on the disk (ADR-0013).
- A saved key shows only its last two characters. Settings says when this version is more than two months old.

**Fixes**
- An Ethereum trace no longer stops at an older transaction that was charged less than 21,000 gas after a refund.
- A Tron trace no longer stops at an address that once paid a contract in one of Tron's older tokens, as when wrapping BTT.
- The desktop app's window library (Tauri 2.13) is up to date: a part with a known flaw on Linux is gone, though the app never used it.
- In a narrow, low window the result of "Verify facts" can be scrolled to its end.
- A damaged case or record file with more bitcoin than exist is read or refused, and no longer stops the command (ADR-0118).
- In the browser version, a picture of up to 10 MB can be added to a case.
- A trace link or "Back" never shows an earlier trace's result under another trace's header.
- A CoinJoin's matched change never counts for more than its coin.
- Tron: a transaction without a block time takes its block's time, and TRX moved by contract creations and token
  sales is no longer dropped by the fallback source.
- A damaged case or trace is said in plain words, and a damaged settings file is never written over.
- "Verify facts" run before or after "Save to case" is recorded in the case.
- The River draws its bands for a backward trace too.
- The app needs about a third of the memory it did. The address lists come as one smaller file installed beside the
  program (ADR-0087, ADR-0092).
- The command-line program is called `chaintrail`.

## Earlier builds

Development builds made before the version numbers were restarted at 0.1.0 (ADR-0034). All of it is in 0.1.0,
except where a later change above replaced it.

### Build of 2026-12-13

**Labels**
- Every label states how sure it is, and some carry a caution saying what the label does not establish (ADR-0044).
- New label sets: US court-record exchange wallets and defendant property, the UK and EU sanctions
  lists, US forfeiture notices, THORChain and Maya vaults, WBTC custody addresses, bridge escrows 
  of rollups, mining-pool payout addresses, Relay, Meson,
  rhino.fi, deBridge, JustLend, Chainflip, Axelar and Chainlink CCIP contracts.
- Fixed: the Ronin exploit labels were worded as the exploiter's own list; they are a third party's
  statement (Ronin's alert), and a test keeps every crime label off that basis.

**Trace board**
- A Story tab that says what happened in plain words, a River of the trace by share, and a Timeline of
  the chosen route (ADR-0041). The Story tab opens first at the Standard level (its tabs: ARCHITECTURE.md).
- A 3D tab with two scenes, Skyline and Orbits (ADR-0043).
- The route table or the timeline can sit under the graph (Advanced).
- Slimmer graph arrows; the graph keeps its zoom and pan.
- The graph is easier to read: exchanges, services, mixers and other kinds carry a small icon (from
  their label, so still a label), dimmed names read at 4.5:1 or more, the first view fills the canvas,
  and small transfers are hidden only from 0.1% of the amount down, with "Show all" beside the count
  (Silk Road's backward trace draws 34 addresses at first, was 9).
- One Export menu above the trace holds every saved file (PDF, Excel, JSON, CSV, PNG); the advice
  names it.
- The short answer leads with a labelled address where the trace stopped (a seizure address a court
  names), as a label, before the limit that stopped it; "still held" says it counts only the traced
  share, and that Tether or Circle can freeze USDT or USDC still at an address.

**Reports**
- Reports open with the answer in one sentence and its share bars, then a picture of the main route;
  what to ask which service for, and every transfer, are in the body; the label pack list is one line
  (ADR-0047).
- Fixed: "What to give them" at the end of a backward Bitcoin trace named the transaction that funded
  the service's wallet; it now gives the service's payout toward the traced funds, and going forward
  each transfer into the address (found by the second independent review).
- A one-trace report is about a third as long: the twelve largest leads, and any that reached an
  exchange or carry a note, are given in full; the others are in the Leads table, with their full
  details in the Excel workbook and the JSON export; very long paths print their two ends.

**Other**
- Excel workbooks of a trace or a case (ADR-0037).
- An Accuracy page with the measured error rates and fact checks in plain words (ADR-0040).
- First run without a setup wall: Bitcoin and Tron work at once, and an Ethereum key is asked for in
  place when it is needed (ADR-0042).
- Tron: TRX paid at TRC-10 token sales traced; Bancor exchange movements stated (ADR-0039).
- Security: dependencies past their published advisories, an advisory check in CI, release actions
  pinned to commit hashes.
- The start page gives the number of labelled addresses the app actually loaded; amber text is darker,
  for contrast; in 3D, names no longer hide under the legend; the River shows the ten largest ends and
  groups the others.
- Privacy: the data folder is readable by your account only (Linux, macOS), the log too; "Report
  this label as wrong" says what it tells GitHub, and github.com is in Who sees your lookups.
- The demo lists only the documented cases it has recordings of, and gives today's label count; the
  key setup scrolls into view when opened.
- For contributors: tests that the Bitcoin verifier refuses a bad Merkle proof; a test keeps the UI's types and command names in step with Rust (ADR-0049), and
  the UI's React hooks are linted in CI.
- Shortened ids no longer break across lines; the top bar keeps one row from 1024 px wide; a lookup
  that fails late no longer shows its error on the next one; PRIVACY.md says the requests name the app.
- For contributors: the Standard and Advanced tab lists in ARCHITECTURE.md and CLAUDE.md are written
  from `lib/boardView.ts` and checked in CI (`tools/check_architecture.py`).
- Verify facts says how many facts it has checked and what it checks now (a busy address's activity
  count can take minutes), and waits out a Tron source's stated suspension once instead of retrying into it.

### Build of 2026-12-12

The first build that passed the full accuracy gate with the short-trace set and measured error rates.

- **Accuracy:** a short-trace set of sampled real traces, checked live before release; blind reference
  implementations of the tracing rules; measured error rates published in TRACING.md (ADR-0035).
- **Ethereum** read from Alchemy with your free key, and checked against Infura (ADR-0023). Etherscan
  removed.
- **Arbitrum One, OP Mainnet and Base** as chains of their own, with bridge deposits followed to their
  arrival and withdrawals to their finalization on Ethereum (ADR-0025 to ADR-0027).
- **Bridges:** deposits read from the bridges' own records: the rollups' canonical bridges, Scroll,
  Linea, StarkGate, Ronin, ZKsync chains, Hop, Synapse and Wormhole (ADR-0028 to ADR-0033).
- **Contract names** from Sourcify and Safe wallets by code hash (ADR-0024).
- **Verify facts** in the app: every fact of a trace re-read from a second source (ADR-0016).
- **Investigation workspace** (ADR-0036): resume where you left off, findings and bookmarks, an
  activity log, search across cases, "Why am I seeing this?" under every verdict, a glossary, a
  Standard and an Advanced view, a route table, case reports in PDF or HTML with a check before them,
  resizable panels, a running-work strip and a shortcut sheet.
- Optional TronGrid and Tronscan keys for faster Tron (ADR-0020); WETH wraps read as moves (ADR-0021).
- Installers for Windows, macOS (Apple Silicon and Intel) and Linux, with checksums and build
  provenance (ADR-0034).

### Build of 2026-11-30

- Case files: save and reopen investigations with notes; every trace records which chain and label
  data it used (ADR-0013).
- PDF reports of a trace or a whole case (ADR-0014).
- Re-run a trace as the chain stood at a block.
- Fixes from audits: cache safety across reorganisations, Tron block order, Safe wallets.

### Earlier in November 2026

- Ethereum and Tron lookups and traces, with a local cache, golden court cases and token
  balances; amounts mixed only with dust stay facts.
- Bitcoin tracing with change, CoinJoin and service detection, peel chains, the dormancy rule,
  address labels with named endpoints, golden cases from public court records, and the desktop app.
