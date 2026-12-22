# Changelog

What changed for people who use ChainTrail, newest first. The [ROADMAP](docs/ROADMAP.md) has the full
list, and the decision records in [docs/decisions](docs/decisions) say why. Each release's notes on
GitHub also say what the accuracy gate checked on that commit.

## Unreleased (on main)

### In short

- **Tracing:** one trace can start from several payments. A Bitcoin transaction with likely change asks which
  address you paid, so the payment is traced and not the change. "Look one step past the sweep" and "Trace further
  back" past a service say that what follows are the service's own payments. Guesses about change are now measured
  against payments the WBTC contract itself states.
- **Labels:** more exchange wallets are named, with the dates they were listed, and every label travels with its
  basis and its caution. The built-in address lists are stored in a smaller file and the program is smaller.
  Where no label names an end, the page says how to find the name. The published lists behind the labels are
  read again every week, so each new version carries current names.
- **Reports:** a report opens with the answer in the victim's own money, then the main route as a picture. There is
  a short report to hand over, and the evidence bundle also holds the report as a web page.
- **Views:** a calmer screen with a theme choice, River and Route map drawn as a stream and a transit map, a
  workspace on the graph and the 3D view, snips, "Follow from here", and a first-person ride in 3D.
- **Safety:** "Verify facts" holds on busy addresses and says its time left. Saved case files must add up and are
  refused in plain words when damaged. Pictures lose their hidden details and imported text is checked. SECURITY.md
  says how to report a vulnerability privately.

### In full

**A payment into an exchange's deposit address ends at the exchange**
- Where the Bitcoin address you paid is gathered up by a service together with three or more addresses a label
  already gives to that service, the trace now ends there and says "Likely" and the service's name. Before, it
  followed the service's sweep into its main wallet and answered "Likely service", with no name. On held-out
  labels from unrelated sources the name was the same service at 130 of 131 addresses (ADR-0105).

**A busy Bitcoin address that pays into one exchange says so**
- Where a Bitcoin trace ends at a busy address no label names, the app now reads that address's latest payments.
  If three or more went to wallets one exchange publishes as its own and next to nothing went elsewhere, the
  result says "Possibly at" that exchange beside the end (inferred, low confidence) and to ask that exchange
  first. On 849 addresses whose holder is known, 70 were named, none after another exchange (ADR-0100, addendum).

**3.5 million more exchange addresses named on Bitcoin**
- About 3.47 million more Bitcoin addresses of Bybit, OKX, Bitstamp and Binance now end a trace at the exchange's
  name. WalletExplorer.com groups each of them into one wallet with addresses the exchange publishes itself, and
  gives that wallet no name; ChainTrail names it from the exchange's own list, as our match, with a caution. Addresses
  that court documents call deposit addresses at Bybit or OKX are in the wallet of that name in 20 of 21 cases.
**Names from sources that cannot be checked, shown as such**
- About 2,500 addresses of 69 services (exchanges, mixers, payment services) from a public sample of Codatta's
  address annotations are built in. The sample gives no source for a name, so each is shown with low confidence
  and a caution, beside a trace and never as its end. Where it and another built-in source both name an exchange,
  they name the same one in 47 of 47.
**"Possibly an address at" an exchange, on Ethereum too**
- Where a trace of a token on Ethereum ends at a busy wallet no label names, and that wallet's first payments went
  to wallets one exchange lists as its own, the trace now says so, as on Tron: a possibility beside the end, never
  its name. In the test sample 30 tagged deposit addresses were named, all as their tag says.
**More exchange addresses named on Bitcoin**
- About 26,000 more Bitcoin addresses of 11 exchanges (OKX, Bybit, SwissBorg, Deribit, Bitstamp and others) now end
  a trace at the exchange's name. Each was spent in one transaction together with a wallet the exchange publishes
  itself, so the name is said as our match, with a caution. Where such an address already had a label from another
  source, it named the same exchange 31,604 times out of 31,608.
**Exchange wallets named on the rollups, and more of them on Ethereum**
- About 600 more wallets of exchanges, swap services and custodians are named on Ethereum (ProBit, Bybit, BingX,
  LBank, ShapeShift and others), found the same way as the 1,600 below.
- About 2,800 of these wallets are now named on Arbitrum One, OP Mainnet and Base as well. Each is an ordinary
  account that has signed on Ethereum, so the same key holds the address on those chains. The label says so and
  does not say the wallet was ever used there.
**More exchange wallets named on Ethereum**
- About 1,600 more wallets of exchanges and custodians (Bithumb, Coinbase, Kraken, Huobi, HitBTC, OKX and others)
  now end a trace on Ethereum at their name. A sister explorer of Etherscan tags each on its page for another
  chain, and the address is an ordinary account that has signed on Ethereum, so the same key holds it there. The
  label says where the tag stands. Where an exchange lists such an address itself, the tag named the same
  exchange 165 times out of 165.
**Small windows, plainer words, clearer names**
- On a low or narrow window the answer's bars stay on the first screen: the bar under the Story is one or two
  lines, the list of places opens beside the Story and no longer over it, and a check's result there is its
  verdict, with what was checked one press away. While the results panel is folded away, Save, Report and
  Verify stand above the view.
- The Story of a documented case says most of the money stopped at the document's address only where more
  than half of it did. A backward trace's transfers are said as before the payment. A swap's payment is told
  before its payout.
- On the graph, points that share a name keep the short address that tells them apart, the start says its
  address, and a name never stands right under another point.
- The Route table and the reports say "steps", as the Story does ("hops" stays at the Advanced level).
  "Amounts are split by share" opens its explanation again, and the document's claim links to what it says
  address by address.
- Before a Tron check the page says that a busy wallet can make it much longer. In the demo a check that
  confirmed nothing no longer advises running it again, every file saved there carries the demo mark in its
  name, an id one character short is refused, and the line above a result says that result's own direction.
- A report's share strip is never left at the foot of a page with its rows over the leaf.
- The two-page report keeps every step of the main route when all four details for page one are filled in.
  The answer's bars stand right under the Story's answer, so they stay in view after "Verify facts" and on a
  small window; the check's result there is one line, with what was checked a press away.
- "This is my own payment" stands above the look-up box, where the suggestions do not cover it, and the Story
  offers it again under the answer. The closed results panel counts what the Story counts ("2 places").
- On the graph an end the trace stopped at a labelled address is amber, as its bar is. A labelled start says
  its address, and points named only "Likely service" say which address each is. Two names never stand
  stacked between two points.
- One word for a step: the trace form asks for "Most steps from the start", and a stop at the limit is "step
  limit reached" on screen and in reports. "Edit" over an answer opens the form with that answer's settings.
  A demo report no longer advises a check that the demo cannot make.
- A look-alike address is said in one line before the answer's bars, with a press to the two addresses. The
  two-page report draws steps of a long route before its table of services where both do not fit. A check
  that confirmed nothing says why without a press.
- The two-page report stays on two pages for a trace with every caution at once (details for page one, a
  freeze note, a look-alike address): its closing guide is then said in fewer lines.

**More exchanges named on Tron and Ethereum**
- On Tron, a trace now ends at a name at 445 more wallets of 74 exchanges, payment and swap services (Gate, MEXC,
  Bitget, Kraken, Upbit, WhiteBIT and others) and at the deposit addresses that pay into them. The name is the public
  tag Tronscan shows on the address, said as Tronscan's, with a caution.
- On Ethereum, 333 exchange wallets that Etherscan had tagged by 2022 now end a trace. Where an exchange publishes
  the same wallet itself, the tag named that exchange every time we could check.
- Also on Ethereum, Arbitrum One, OP Mainnet and Base: 751 newer wallets of 85 exchanges and other services
  (Coinbase, Kraken, Gemini, MEXC, Upbit and others) and about 24,000 customers' deposit addresses at Binance, Bitget
  and Gate, from a 2026 copy of Etherscan's name tags, said as Etherscan's, with a caution.

**The right result under the right name**
- A trace link, or "Back" after a new trace, never shows an earlier trace's result under another trace's header.
- Where a Bitcoin trace goes on past a possible payout chain, the ends after it are counted apart in the answer, and
  no longer in what "reached exchanges": they may be other people's payments (ADR-0099).
- The documented cases say what their documents say about the end; the address in the Colonial Pipeline affidavit
  is shown as named in a forfeiture case, not as ransomware.

- In a case with several payments, each payment keeps its own "Own address" and "What happened": another payment's
  report never prints them, and the form says when an address looks like one of another chain.

**What to do at an end without a name**
- Right under the answer: a button to look the address up on a free explorer, and what to do with a name found there.

- Where a Tron trace ends at a busy wallet that pays nearly all it sends into one exchange's published wallets, the
  trace says "possibly an address at" that exchange and to ask it first. It stays a possibility beside the end,
  never its name (ADR-0100).
- Measured and not adopted: naming a busy wallet from everything it moves (it named customers' wallets after their
  exchange), and naming a Bitcoin address by who pays it.

**Tidier reports**
- The two-page report says who to ask for records on its first page, and shows the graph where there is room for it.
- A report made in the demo says so on every page, under its cover and in its file name.
- A facts check that could not check anything is reported as "Not checked", not as "Partly checked".
- The graph's page no longer cuts the records table in two, and the note for screen readers is at the end.

**A graph and a board you can read**
- An ordinary trace's graph opens whole, with its names and amounts readable; in a small window the main ones stay.
- The Story uses the full width: the answer and the route side by side, and Save, Report and Verify in a bar below.
- Everything the answer leaves out is in one place, "More about this answer".
- Where money reached an exchange or a service, the details to send them are the main button.
- In narrow windows the results panel starts folded; at 200% zoom the picture keeps most of the window.
- The 3D view is easier to read in the light theme, and Route, River and 3D share the app's buttons.
- Settings opens on Appearance and who sees your lookups, with each key folded; Help shows the steps first.
- Voice control: start-page cards and route ends are named by the words they show.

**Plainer words beside the answer**
- Where a trace starts from a whole transaction, the Story counts the payment itself apart, so its count of transfers
  is the number of steps the panel, the Route tab and the reports give.
- A graph is drawn once its fonts are loaded, so a small trace always opens whole with its names.
- A trace opened from "Recently opened" shows its result again where the app still holds it, with "Trace again";
  it no longer opens as an empty form. Nothing is read for that.
- A documented case's sentence about where the money stopped is said only on a trace that stopped there; a trace
  taken further says that it goes through the address the document names.
- A check of the facts that was stopped says so first, never "No wrong fact found".
- A report saved after a quick check that could confirm nothing says that its facts were not checked.
- The graph names a labelled start under the word "Start", and a short address is printed once per point.
- On the Route map the chosen end's outline no longer crosses its share; an end whose label names no kind of
  service has its own colour in lists and report bars.
- A running trace stops saying how long most traces take once it has taken longer.
- A report's answer bars stay on one page.
- A line drawn as a curve stays close to the graph, and a small graph is shown by its points and names, so it opens
  whole and readable on a system that draws letters a little wider.
- The results panel speaks as the Story does: places, steps and shares. The trade's words (leads, hops, endpoint,
  allocation) stay at the Advanced level, and both count the same places.
- Where the address you paid is a busy wallet, the answer opens with one short instruction and that address, ready
  to copy.

**A facts check you can plan around**
- "Verify facts" says how long it will take before it starts, worked out for each trace.
- Its progress is one line with a bar. When a source stops answering, it says which one it waits for, and the time
  left no longer jumps.
- On Bitcoin too, you can check only the facts behind the answer, where that is much faster. It is never shown as
  the full check.
- On Tron without the optional keys, the time said allows for the slower answers. Before a long check the page
  also says how long it takes with Tron's two free keys, with a link to Settings: on a busy wallet's payment the
  check took 20 minutes without a key and under 6 with one.
- A Tron source that suspends the app for asking too fast is now asked at a steady pace it accepts, so a check
  without keys moves evenly and no longer stops for five seconds every few requests. It is not shorter for it:
  without a key the source answers about once in two seconds.
- Facts a source did not answer the first time are asked once more at the end, after a short pause.
- When a check has run for a minute, saving the report without it is offered first.

**The desktop app**
- A link to an outside page opens in your own browser, and the app stays where it was.
- "Forget my data" also forgets the title of the case last in hand.

**Neutral wording for the report you hand over**
- The two-page report's button is now "Report to hand over (PDF)", and the advice at the end of a trace says to report
  the theft and that services usually answer only an official request, without naming who should receive the report.

**Smaller screen fixes**
- The answer says "your payment" only when you ticked "This is my own payment" on the start page or a trace form.
- On a Bitcoin address page, "Find older payments out" reads older pages until it finds one, and can be stopped.
- The 3D view names every point as the Graph tab does.
- Settings and PRIVACY.md say that API keys are saved as plain text on your computer.
- An unchecked short report stays within two pages when the page-one details are filled in.

**Browser testing server**
- `chaintrail serve` refuses a request that another website's page sends, even one carrying the token. "Who sees your
  lookups" says that "Forget my data" does not clear the browser's own history.

**Possibly a service on the way**
- Where a Bitcoin trace goes on from an address through a run of quick payments at one fee rate, the Story and the
  reports now say, under the answer, that this is possibly a service paying its customers, and that the ends after
  it would then be other people's payments. It is marked inferred, with low confidence: one holder paying out in
  parts looks the same, so no amount and no end is changed (ADR-0098).

**A finished trace is still there after a restart**
- The last finished traces are kept on your computer with the facts they read, so a result you had not saved to a
  case is shown again when ChainTrail starts again, and "Verify facts" still works on it. "Forget my data" deletes
  them, and with the cache switched off none is kept.

**Reports and pages that say what they mean**
- Details of an end chosen on the graph, the Story, the Route or the 3D view open at full height, so the
  answer and "What you can do now" are in sight without scrolling a small panel. A click in the list of ends
  keeps the list in sight. The choice is kept, as before.
- The row of view tabs wraps on a narrow window. The Snip button no longer covers the last tab.
- The Timeline names its rows as the Story does, with the short address where two rows would read the same.
- A screen reader says an end on the River and on the Route map once, starting with the name that is drawn.
- The evidence bundle holds the trace's report as a web page too (`report.html`), listed in its readme and
  its checksums.
- "Verify facts" says its time left from the pace of the last minute and a half, so it no longer promises
  minutes and then keeps rising when the slow last facts begin. A Tron check says first that it can take half
  an hour through busy wallets.
- The result of "Verify facts" says what could not be verified once for each reason, with a count. The line
  for each transaction or address opens under it. A wrong fact is still shown by itself.
- "Look one step past the sweep" names an exchange as the likely holder of a deposit address only where that
  one exchange took nearly all of the money. Where it was paid on to several places, the page now says who
  was paid and that this does not show who runs the address. It used to name every exchange among them.
- A records request now also gives the address one step before an exchange's wallet, with the transaction and
  the on-chain amount into it: the deposit address, where the exchange gathered the payment into its own
  wallet. An exchange finds the account by that address.
- The details for a report's first page stay with the trace they were typed for. Another trace's report no
  longer prints them; its form opens with the name and the reference only.
- A saved trace opened from its case says when its facts were last checked, as its reports do.
- The app's own trace buttons start the trace again. For a short time on main they showed the "press Trace"
  bar meant for links opened from outside.
- The route picture in a report is now one path from start to end, in order: the largest single path the money
  took. Where steps or other paths are left out, the report says how many and where to find them. It used to
  mix several paths and point to a table the short report does not have.
- A report of a trace of a token its issuer can freeze (USDT, for one) prints what ChainTrail read at the address the payment went to: what it held,
  whether the issuer had frozen it, and the time of that reading.
- The first time you press "Report to hand over", ChainTrail asks for the details of its first page (who
  made it, a reference). You can skip them. Details you give before saving a trace go into the case with it.
- An Ethereum or Tron transaction's page opens with "Follow this payment": one button where the transaction
  moved one amount, a short list where it moved several.
- Opening a link to a trace no longer starts the trace by itself. The page shows what it would trace and one
  "Trace" button; nothing is sent before you press it. ChainTrail also keeps the last 16 results in memory
  (it was 8), so going back to a result shows it again without a new trace.
- The Route table no longer cuts its last columns off without a word: it fits where it can, and says "More
  columns to the right" where it cannot. The transaction id field on the trace forms shows the whole id.
- On the Story, the greyed Snip button says why beside it.

**Privacy**
- The privacy page and PRIVACY.md now say exactly which lookups start by themselves. There are two, not one:
  the look one step past a sweep, and the read of the address a payment of a freezable token went to, which
  is also made when such a trace is opened again from a case.
- A proxy you set or change in Settings now stops every lookup until you start ChainTrail again. Before, the
  lookups went on without the proxy until the restart.
- "Who sees your lookups" also names two Blockstream hosts that are asked only when the program is started
  with a Blockstream key (no setting does this).
- Error messages name a file by its name only, never the whole path with your account's name in it.

**The look past a deposit address runs by itself**
- When a trace's answer is a deposit address that a service empties and no label names, the short look one
  step past it now starts on its own when the trace finishes. It is listed with the running work and can be
  stopped. What it found is one line under the answer: the wallet it was swept into is labelled as an exchange
  (a label, not proof), or it is not labelled either. The trace's own answer and report do not change, and a
  busy wallet is still never looked past.

**A weak name on a busy wallet is said, with its caveat**
- Where the trace finds a busy wallet by its behaviour and a low-confidence source names that address, the
  answer and the lead now say so: "reached a busy wallet; one low-confidence source (a third-party label) calls
  it Coinbase (possibly, not confirmed)". The end stays an inference and no confidence is raised.

**Further back from a service**
- A trace back in time that ends at a service's wallet now offers "Trace further back anyway". It warns first
  that a service pools many customers' funds, and its result says first that what lies behind is the wallet's
  own sources, not the traced money as separate coins.

**Words that agree with themselves**
- Where an output is called likely change and its address is also one of the trace's ends, the Route table, the
  details and the reports' transfer tables say both in one line instead of two things in two places.
- A lead's hop count and its main route's are said together where they differ ("shortest route 2 hops, main
  route 4"), in the Route heading, the details and the Story.
- Counts are singular where there is one ("1 lead", "1 transaction").
- At the Standard level an end is headed "Where it ended", a limit is "step limit reached", and the chip beside
  the answer reads "Amounts are split by share". The exact terms stay at Advanced and in reports.

**What to do today comes first**
- On a trace of a token its issuer can freeze (USDT, USDC), the line that says the address paid still holds it
  and can be frozen now stands first in the Story, and its place is kept while it loads so the page does not
  jump. Where that address is also a busy wallet, the answer says so in one sentence ("These amounts are
  shares, because the address you paid behaves like a busy wallet (inferred)") with the explanation a click away.

**One name for one end**
- Where a trace stops at an address a label names before its limits let it go on, every place now calls it the
  same thing the Story does: "Stopped at a labelled address: … (step limit reached, not followed further)". That
  is the lead's name in the lists, the Route heading, the "Route to" list, the details, the spoken summary and
  the reports. It is still not an end by the trace's rules, and it is never counted as an exchange.
- The results panel's summary groups are the Story's own bars, with the same words and shares. The line read
  out when a trace finishes names the answer's first bar instead of "0 endpoints".
- A trace back in time that reaches the same address through many coins lists that address once in "Route to",
  with its whole share and the number of coins, and the board opens on the largest source.
- A backward headline no longer prints two nearly equal shares side by side: it says how far back the money was
  traced, then what it passed through on the way.
- For the documented cases on the start page, the Story says what the court document says about the addresses
  the trace reaches, marked "The document's claim", never as the app's finding. The three addresses of the Silk
  Road forfeiture complaint carry labels from that document (low confidence, with a caution, never an end).
- Several coins at one address are one line in "Route to", with their share together, and the Story opens on
  the largest place.
- At the Standard level a step limit is said in plain words ("the trace stops after 3 steps"); the exact term
  stays at Advanced and in reports.
**More of the guesses are measured**
- The Accuracy page has three new measured rows. Bitcoin change detection is measured on 1,010 payments
  where a public contract (WBTC's) states which output was the payment: of the guesses the trace uses, 7 of
  484 were wrong on merchants' payments. Deposit addresses on Tron are measured on 150 addresses from OKX's
  own published list. What is still not measured (change detection at ordinary wallets) is said there too.

**Trace several payments as one**
- A trace can start from several payments at once: add payments on the trace form, or tick them on an address
  page and press "Trace these payments together". The result is one trace with one accounting, so an end holds
  its money once, whichever payment it came from. Money that passed from one of your starts into another is
  counted once and said so.
- "Trace further back" and "Trace onward" on a lead made of several transfers now follow all of them together
  (it used to follow one and offer the others one by one).
- On the command line: `--also` adds a start to `trace`.

**A checked report to hand over, sooner**
- "Report to hand over" on an Ethereum or Tron trace now runs the quick check of the answer's facts first and
  saves the report with it after minutes, then runs the full check and saves the report again. The first copy
  says plainly that only the facts behind the answer were checked.

**A smaller program, the same labels**
- The large lists of labelled addresses now come as one data file installed with the app, beside the program,
  instead of inside it. Every label still ships with ChainTrail and gives the same answers; the download is the
  same size. The program checks the file is the one it was built with before it uses it, and if the file is
  missing or changed it says so and asks you to reinstall, rather than running without those labels.

**Naming an exchange yourself, said where you need it**
- When a trace's answer ends at an exchange or busy wallet no label names, the Story now says so right under the
  answer with a button, "Name the exchange from your own withdrawal", instead of only after the route. It opens
  the form with the chain already chosen.

**One more name: the ShapeShift DAO's treasury**
- The ShapeShift DAO's treasury addresses on Ethereum, OP Mainnet, Arbitrum One, Base and Bitcoin are named, from
  the DAO's own open-source app. The label says beside it that this is the DAO's own wallet, not the ShapeShift
  exchange that closed in 2021 and not a customer's deposit.

- KuCoin's wallets on Arbitrum One and OP Mainnet are named, from the list KuCoin itself published in November
  2022; the label says it is KuCoin's statement of that date. The three Bitcoin wallets of Bitget's Protection
  Fund are named from Bitget's own page.
- The names taken from Etherscan's lists of exchanges, markets, miners, mixers and gambling sites now state one
  date: September 2022, when the open collection they come through copied them. The label's caution said 2021
  and the exchange list's own date said 2023 before; no name or confidence changes.

**Safer case files**
- A picture you add to a case no longer carries the details a phone or camera hides in its file: where it was
  taken, the phone, a name, the time. The app takes them out and says so; what the picture shows is unchanged.
  To keep the original file, tick the box on the sheet (unticked to begin with). Pictures in a case file you
  import are cleaned the same way.
- A label pack or a case file with a hidden character that can make text read as something else (for example
  "Coinbase" made of other letters in another order) is refused, and the message says where it is.
- Importing a large case file takes much less memory.
- "Who sees your lookups" also lists the explorers you can open from a trace and the server the OFAC list is
  downloaded from; the privacy statement no longer says there is no update check (there is one, when you press
  it). The README now says to check a download against the release's checksums before opening it.

**Checks you can rely on**
- "Verify facts" on a Tron trace through a busy address is much faster: each address history is read once
  and the transactions found in it are confirmed from that list, instead of being asked about one at a time.
  Anything a list does not confirm exactly is still checked on its own, so a wrong fact is still found.
- The time left while facts are checked now moves with the work actually left, including while a busy address's
  activity is counted, instead of standing at "about 40 seconds left".
- A quick check of only the facts behind the answer (the transactions of its routes and the addresses on them)
  can run first. Its result says "The facts behind the answer: checked", and every report and case record says
  it was the quick check, never that every fact was checked.
- "Verify facts" no longer calls a correct trace wrong when a busy address received a payment while the trace
  ran (common at scam collection addresses). A payment that arrived after the trace read the address is listed
  as a note, "arrived after the trace read this address", and the check still passes. A payment that was
  already there and is missing is still reported as wrong.
- Traces saved before this version still check: a payment they cannot place before or after the trace's
  reading is shown as "not verified", never as wrong, and never as passed.
- A case file whose amounts were changed by hand is refused when it is imported or opened, with the trace and
  the sum that does not add up named. "Verify facts" on a saved trace also makes its result again from the facts
  kept with it, and says plainly when the result shown is not the one those facts give.
- Every report on a trace that came in with an imported case file says so on its first page: the PDF, the short
  PDF, the HTML file and the Excel file.
- A "Verify facts" result is no longer lost when the page is reloaded: the trace's page and every export from it
  still say it was checked.
- "Trace further back" and "Trace onward from here" on a lead that came in several transfers now say which part
  they follow: "1 of 7 transfers", with how much of the lead that is. The other transfers are listed, each one a
  trace of its own.
- No follow-up is offered at an address with more movements than the trace reads, where it would stop at once.
  The page says the address is too busy to follow, and opens the trace form to raise the limit if you want to
  try. Such a lead now reads "too busy to follow" instead of "data error".

**The answer in your own money, and the report to hand over**
- Traced forward from your own payment, the Story now says what happened to your money in your money: "About
  1,685 of your 2,000 USDT reached addresses labelled or detected as exchanges", then one sentence with the
  rest. Shares and labels are still said as such, and the full answer is one click away.
- The Story opens on that answer and one sentence; the results panel beside it shows the actions, the leads in a fold.
- "Report to hand over (PDF)" is the one report to hand over: it checks the trace's facts first and then saves
  the two-page report with the result. It can be saved at once without waiting, and the check goes on if you leave
  the page. It comes first in the Export menu, and the other reports are under "Full reports".
- A transaction id not found on the chain chosen offers one button to look it up on the other chains whose ids
  look the same (a Tron id under Bitcoin, say), naming who is asked first.
- The start page has "Were you scammed? Start here": where to find the transaction id and what to do with it.
- At an end no label names, the Story's end offers "Name the exchange from your own withdrawal".
- River and 3D now sit under "More views" on the same tab row at the Standard level.
- Graph names and amounts are never drawn smaller than 11 px: on a large graph shown whole, point at one to read it.
- The Route table shows the amount second, so it is not cut off beside the results panel.
- Better contrast for list boxes in the dark theme, field hints and amounts on dark buttons.
- Reports: no PDF page is left nearly empty by a page break; the label pack appendix lists only the packs whose
  labels the trace shows; every Excel sheet prints at a readable size, wide ones in landscape, with its header
  row (and first column) on each page and page numbers.

**A calmer screen**
- River names no longer print over each other or off the edge; a crowded name is shortened, its share always
  shown. The bands are ordered so they do not cross, and with motion stopped no moving dots are left on them.
- The Export menu is in four groups: Reports, Data, Evidence and Picture. A trace's full report can now be saved
  as one HTML file, as a case report already could.
- The Glossary and Labels pages show the short form first; each word's longer text and the list of label packs
  open in place, with a search for a pack's source.
- On a small screen with a case open, the saved trace starts higher: the notes above it are one line each.
- The Route table fits beside the results panel, and nothing makes a phone-sized window scroll sideways.
- In reports, the graph's names never print over each other (on a large trace some small points' names are left
  out, and the caption says so); the short report prints the start transaction in full.
- The motion button says "Start motion" or "Stop motion" everywhere; the Help sheet dims the page behind it in
  the dark theme too.

**Clearer answers**
- An end that no label names is never called a service "other than exchanges": it may well be an exchange,
  and the answer now says so, in the same words as the advice under it.
- Where most of the funds stopped at a labelled address, the answer says "stopped at", as the bars and the
  results panel do, then "another" share for the rest, not a total that counts the stop twice.
- The board opens on the route the answer leads with, and the Story has a "Route to" list for the others.
- Long label names are short in lines and on the graph; the full name is in the details and reports.
- "Passed through" lists only addresses the trace went on past; an end on a sanctions list is said as an end.
- Hop counts above the hop limit say that peel-chain steps do not count toward it.
- Many transfers between the same two addresses are one step in the Story, not one step each.
- A label from an official list that was later withdrawn says both dates.
- Ether amounts in lists show six decimals; the exact amount is on hover.

**Trace your payment, not your change**
- A Bitcoin transaction with likely change back to the sender now asks "Which address did you pay?" and its main
  button traces that payment alone. Tracing every output is still there, and says it includes the change.
- The trace form warns when it would trace every output of such a transaction, and offers a trace of each payment.

**Freeze route for USDT and USDC**
- An address page that finds USDT or USDC still at the address, not frozen, now says so first, with what to do:
  Tether and Circle can freeze their tokens at an address on an official request, so report it quickly.
- The Story of a USDT or USDC trace says the same for the address the payment went to, and reports say where to
  check it.

**When no label names the end**
- Where a trace ends at a service no label names, "What you can do now" adds a link to the address's page on a
  free explorer (Etherscan, Tronscan and the rollups' own), which may show a name tag; it says that a tag there is
  a lead, not proof.
- It also links to "Label an exchange from your own withdrawal", opened on the trace's chain: a withdrawal you
  made from the exchange you suspect shows one of its wallets, and a trace that reaches it then names it.

**A label's caution goes with it**
- Where a label carries a caution (what it does not establish), the trace's details, its reports and its CSV and
  Excel files now show it, with who stands behind the label (the exchange's own list, an official record, our own
  match).
- A label of low confidence is said as a label in the Story ("an address labelled “DarkSide” (Low, …)"), not as a
  name.
- The reports' table of labels and the Excel "Labels" sheet now list the labelled ends too, not only the labels
  the trace went past.

**A steadier board**
- The window no longer scrolls the whole app away when you scroll over the header or choose a lead.
- The Graph opens on the whole main route, start to end, where it can be read; on a very long route it opens on
  the end, the answer. What it shows is said in the one line above the graph, never over it.
- "Not followed" points are easier to see (3:1 contrast or more), and points outside the chosen route are drawn at
  half strength, in both themes.

**More exchange wallets named, with their dates**
- HTX's and Bybit's earlier reserve files are read back, so a wallet an exchange has since retired keeps its
  name with the dates it was listed (98 HTX addresses, 280 Bybit). Among them is Huobi's best-known Ethereum
  wallet, which until now had only a weak label.
- 14 Ethereum wallets that Kraken itself called its own institutional addresses, in a court filing of 2023, are
  now labelled Kraken at Medium confidence, with the filing and its date as the source.
- Tornado Cash labels now say that OFAC removed Tornado Cash from its sanctions list on 2025-03-21: the label
  says the contracts are Tornado Cash's, not that they are sanctioned now.
- Bitstamp's own wallet list is read in full: 653 wallets on Bitcoin, Ethereum, Tron and Base (11 before), the
  first Bitcoin ones among them.
- KuCoin's two best-known Ethereum hot wallets are now labelled KuCoin at Medium confidence, until 2020-09-26: they
  paid the address KuCoin's own notice of its 2020 theft names. The label says this match is ChainTrail's, not
  KuCoin's list, and that KuCoin retired the wallets that day. Before, only a weak label named them. Three of
  CoinEx's Ethereum hot wallets are named the same way from its notice of its 2023 theft.
- THORChain's vault addresses are refreshed (62 now), and the other bridge and swap services' lists rechecked.

**Checks and small fixes**
- The app is about 87 MB smaller once installed: the built-in address lists are stored in a compact form that
  is searched as it is, with the same answers. Downloads shrink by up to 70 MB (the Windows setup program, which
  already packed the lists tightly, by about 11 MB). Label lookups for Bitcoin addresses take about half the
  time they did.
- Settings' "Check for a newer version" now finds releases marked as pre-releases, which every ChainTrail release
  is, instead of saying that none has been published.
- An error from a damaged file shows at most a short excerpt of what the reader could not read, so a broken case
  file can no longer freeze the page.
- Removing one of your own labels no longer leaves a backup copy of it on disk, and "Forget my data" says that
  your own labels are kept, like your case files, and where to remove one.
- `chaintrail serve` sends `Cross-Origin-Resource-Policy: same-origin`, so another website cannot tell that it is
  running.
- The Accuracy page says how a trace got into the fact-checked set: a wrong fact stops the sampling until it is
  fixed; only traces whose facts could not all be checked are left out, each with its reason.
- The README gives the number of built-in labels as the app holds it (about 39.4 million), checked by a test.
- New tests pin the CoinJoin rules' "inputs from two or more addresses" condition and the Bitcoin fact checker's
  tip margin, and a weekly mutation run checks that the inference rules' tests catch a changed rule (ADR-0079).
- The weekly mutation run now also checks the fact checker, the code that reads each data source's answers, the
  label lists and the screen's code for amounts, routes and reports; the bugs it planted that no test caught
  now have tests, among them a method name from a signature database, which can never be shown as a fact. A
  weekly report shows which code the tests run; it is for reading, never a pass or fail (ADR-0094).
- A malformed address in a data source's answer is refused instead of stopping the trace.
- For contributors: the Ethereum and Tron trace engine is in parts by what each does, with the same results.

**Fixed: what the app says past a service**
- "Look one step past the sweep" is offered only where the trace stopped at a deposit address that a service
  sweeps, and it now goes one step: where the deposit was swept, and how long after the payment. If the wallet
  it was swept into is labelled as an exchange, that exchange likely runs the deposit address. It is no longer
  offered at a busy service wallet, whose next payment is the service's own and says nothing about where your
  funds went (ADR-0077).
- A trace taken on through a service says first that from the service on each payment is the service's own,
  made from many customers' funds, and asks you to go to the service first. Nothing past a service asks anyone
  to hold funds, and its reports send no records request to whoever the service paid.

**New: shape the graph and the 3D view as you work**
- Right-click a point in the Graph or 3D tab (or press the Menu key) for what you can do with it: light its
  route, show only its routes, hide what follows it (the amount hidden stays written on it), pin it, fly to it
  in 3D, trace on from it, add it to a finding, copy its address. Mark points red, amber, green or blue as
  your own notes: a mark is never a label, and it is not in reports. Undo and redo with Ctrl+Z and
  Ctrl+Shift+Z; what you changed is kept with the trace, in a case too, and so are the points you drag. On a
  touch screen, a long press opens the menu. With a case open, the menu adds a note. Find works in 3D as well,
  and takes an amount: "16.9" finds the points that moved 16.9 or 16.95 (ADR-0073).
- Where a trace stops, "Follow from here" (on the lead's card, or in its point's menu) runs the next trace and
  draws it on from that point on the same graph: dotted, with its number before its points' names. It is a
  trace of its own, listed under the first one's leads with its own leads, "Verify its facts" and "Save to
  case"; Close takes it off again. The PDF and Excel reports print each followed trace after the first, as
  your step (ADR-0074).
- Snip (beside the tabs, or Ctrl+Shift+S) keeps a picture of the Graph, 3D, River, Route map or Timeline as
  you have shaped it, with a caption the app writes from what is chosen and your own words. The reports put
  each one where it belongs: after the main route, with the 3D picture, in a lead's details, or under "Your
  pictures", along the route and then by time. Export ▸ "Your pictures" and the case page list them in that
  order to rearrange, crop or leave out. On the case page you can also add a picture from elsewhere, such as
  an exchange's reply; it is printed in a part of its own, marked as supplied by you. Each picture's
  fingerprint is checked when it is read and goes into the evidence bundle (ADR-0075).
- The 3D view has three ways to move: Orbit (as before), Fly and Ride. Fly takes you into the scene like a
  game: W A S D or the arrow keys, Shift for faster, drag to look around, two thumb sticks on a touch screen.
  Ride follows the chosen lead from the start to its end, stopping at each point with a card that says what
  the Route tab says: the amount still followed, its share, how it is known, and any label as a label. A small
  map and a compass to the start go with you. The speed is capped and the horizon stays level, and with
  "reduce motion" a ride jumps from stop to stop (ADR-0076).

**Fixed after the fifth independent review**
- When the address you paid on Ethereum or Tron is itself a very busy wallet, the Story and the reports now
  say so first, in one sentence marked as inferred, with what that means (the amounts after it are shares,
  not your coins followed one by one) and what to report: that address and your payment (ADR-0066).
- "Look one step past the sweep" is no longer offered at a busy wallet on Ethereum and Tron, where it could
  not take a step. A trace that stops at a wallet with more movements than it reads now says so, instead of
  "data errors; trace again to retry them".
- "Verify facts" run after "Save to case" on the same screen is now recorded in the case, so the case report
  no longer calls a trace you just checked "not verified". "Verify facts" now stands beside "Save to case…"
  at the top of the results panel.
- A Bitcoin address page no longer stops at the 50 newest transactions: "Show older transactions" goes back to
  the first one, and "Only payments out" leaves the ones that spent from the address.
- Fewer text sizes: the app's texts now use six sizes, and the smallest are a little larger.
- The app needs less memory: about a third of what it used when idle (the local server, measured here
  three seconds after start: about 100 MB instead of about 350 MB), because a label list's words are now
  kept once for all of its addresses instead of once for each address.
- Results read the way they are: where most of what was not followed stopped at a labelled address (the
  Colonial Pipeline example), the answer now starts with that address, and its bar has the label's colour; a
  backward trace names the labelled address it passed through first (the SDNY example); two points with one
  label get their short addresses ("Defendant property 0x8bb6…1fc5 → Defendant property 0x742b…4ca9"), and long
  court captions are shortened in lines (in full on click); the Story tells each way the funds took to an end
  as its own list; the start of the graph and 3D shows the traced amount; hop counts and shares agree between
  the screen and the report; a new trace opens on the Story (ADR-0068).
- "Verify facts" tells you how long: it says how many facts there are to check as it starts, counts them, and
  after the first one says about how long is left at the pace so far.
- Reports can say who they are for: "Details for page one…" in a trace's Export menu, and a step in a case's
  "Report…", take a name, a case reference, the victim's own address and what happened, printed on the first
  page of every report as your own words. They stay on this computer, in the case file.
- The start page has one search box, which tells you beside it when it is empty or what it could not find; a
  transaction page shows its id once; a Tron USDT payment says it is probably a token transfer and that the
  contract is Tether's own; times on the recall line, the save indicator and the recent list are in UTC; the
  advice on reporting no longer assumes every trace is about a theft.
- Reopening a trace after ChainTrail was restarted no longer runs it again on its own: the page says the result is
  no longer held and offers "Trace again".
- "Save to case…" opens as a form over the page, with its Save button always in view.
- Shorter reports for the person who reads them: the 3D picture is added only when you choose it, a one-trace report names
  its label packs in one line instead of half a page, and the Export menu offers the two-page short report first.
- A running trace says what it is waiting on before its first count, and its counts in plain words ("3 addresses
  read (it stops at 60, the “Max addresses” limit)") instead of "budget 60, 1 branch queued".
- "New finding" asks, at the Standard level, only what happened in your words and which saved trace to attach;
  "All fields" opens the analyst's form. Reports print such a finding as your account, not as an analyst's summary.
- Larger, calmer text: body text is 15 px, nothing is smaller than 13 px, and addresses and amounts are no
  longer drawn smaller than the words around them (ADR-0067).
- The graph opens at a size you can read: the whole graph when its names stay between 11 and 14 px, else the
  start and the main route (on a long route, its first part), with a line saying which and "Show the whole
  graph". The start is no longer off the edge in a narrow window, and the overview box moves off the points.
- At the Standard level the details of a lead open when you choose one; until then the list of results has the
  whole panel. The accounting and what the trace read are one line until opened.
- Buttons such as Copy, the glossary words and the arrow that hides the results panel are easier to hit (at
  least 24 px), and screen readers and voice control name each lead, River end and Route-map end by what it
  shows.
- The trace's tabs are in the order you use them: Story, Graph, Route, River, 3D. On a large trace the River and
  the 3D view open on the main routes, with a line saying how many points are shown and a button for all of
  them. "Stop motion" is remembered for every view and the next trace, and the Route map starts still.
- The 3D view never cuts an amount short (a long name is cut instead), its names no longer sit on other points or
  on each other, and its legend is one line until opened.
- A look-up that fails on the start page is said right under the box. In a narrow window or at 200% zoom the top
  bar's search is a "Search" button that opens it, and Settings has its own gear in the top bar.
- Reports: a route is no longer split across two pages; the label pack digests are a table at the end; the PDF
  says on its cover that the HTML report is the one for screen readers, and the HTML report's headings are in
  order. The Excel workbook's first sheet is now the answer and the key figures, with its title row kept in view;
  the full text stays in the PDF and HTML report.
- Long token amounts show their digits past the sixth decimal faint; "Recently opened" lists each trace once; the
  trace form's fields and the address page's row links line up. Where several coins or leads end at one point, the
  Route map says how many its share covers, and the route under it says its lead is one of them.
- HitBTC is named at 194,824 Bitcoin addresses that WalletExplorer.com puts in its two HitBTC wallets, so the
  WannaCry trace's largest end now reads "HitBTC". Medium, with WalletExplorer named as the source and a caution
  that the site's own rule, not the exchange, joined the address to the wallet (ADR-0063 addendum).
- SECURITY.md says how to report a vulnerability privately (the repository's Security tab, "Report a
  vulnerability"), what is in scope and what to expect.
- Labels page: a label you added yourself can be removed again ("Remove my label" under the address you
  looked up; `chaintrail labels remove` on the command line). Built-in labels cannot be removed: report a
  wrong one instead. A label's name and source must now be one line, and a source a web address or a
  plain reference.
- `chaintrail serve` takes its access token from a file (`--token-file`) or `CT_SERVE_TOKEN`, so it need not
  show in the list of running programs; it checks that a request names this computer before it checks the
  token, for the page itself too, and closes a connection that sends half a request and stops.
- A saved trace whose file was damaged or changed outside ChainTrail now says so in plain words when it is
  opened, saved or imported, with what to do (run it again, or remove it from the case), instead of a
  program error; the rest of the case opens as before. A part of a page that cannot be drawn says so in a
  sentence, with the program's message folded away for a bug report.
- The command-line program is now called `chaintrail`, as its help says (it was built as `ct-cli`), and a
  release build of it is smaller. The README shows how to check a download on Windows too.
- For contributors: a one-page way into the code, `docs/HOW_A_TRACE_FLOWS.md` (a trace in five files).
- For contributors: the UI's lint runs every correctness rule of oxlint; ADR-0034 says what to do when the
  release gate is blocked by a provider's limit or by the account that holds the keys.
- For contributors: "Verify facts" for Bitcoin is tested on every fact it compares, in both directions
  (the review planted two bugs there that no test caught; two sweeps by hand found 42 more, each now
  caught, or removed where the code could not matter), and so is its comparison of an Ethereum or Tron
  transaction (13 more found and caught).
- A running Ethereum, rollup or Tron trace now says what it is reading while it reads it: whose history and
  which page of it, which transaction, which address it checks. A slow answer from the free Tron source no
  longer looks like a hang. The strip of running work at the bottom says the same in short.
- The app has less code to load before its first page: the graph's code is loaded when a trace is first shown.
- "Verify facts" no longer calls two sources that count different things "Changed since": where the trace's
  source counted an address's sent and received transactions and the second source counts only those it sent,
  the finding says "counted differently, nothing changed". Such findings are now headed "Note".
- A trace back from a labelled address now names it: tracing back from a Tornado Cash deposit, the Story,
  the graph, the route picture and the reports call the start "Tornado Cash: 100 ETH" (a label, with its pack
  and confidence) instead of its bare address.
- Where a trace shows a sanctions label, it now says the date the list names the address from (and until, where
  it stopped), and whether the traced transfers at that address were made before or after that date, worded as
  two dates: "made on 2022-04-04 (UTC, read from the chain): 10 days before the listing date". In the Story,
  the details of that point, the sanctions note in the results panel, and the full and short reports.
- Labels page and `chaintrail labels lookup`: labels that read the same (one name, category, confidence and
  source type) are one line with the number of sources ("Binance · Exchange · High · Own list · 5 sources")
  instead of one line per label pack; "Who says so" lists every source with its pack, date and link.
- The search box in the top bar no longer keeps the last address you looked up once you move to another page
  (another trace, say); it keeps it while you are typing, and on the page the look-up opened.
- The evidence bundle has two choices in the Export menu, both off unless you tick them (ADR-0072).
  "Bundle: add the answers as received" puts in the answers the data sources sent for the main route's
  transactions, byte for byte, each file named by the checksum the list of requests already shows; never an
  answer that holds an API key. They are kept in memory for the four newest traces only, never in a case
  file. "Bundle: add a timestamp" sends one 32-byte hash (the bundle's fingerprint mixed with random bytes,
  nothing else) to two public OpenTimestamps calendars and adds a standard proof, `SHA256SUMS.ots`: once
  completed with `ots upgrade`, it shows the files existed no later than a Bitcoin block. The bundle's
  README and `TIMESTAMP.txt` say what each shows and what it does not.

**Labels**
- 38 million more Bitcoin addresses are named: every wallet WalletExplorer.com names, with all of its addresses,
  275 services in all (Kraken, Bittrex, Huobi, Poloniex, Bitstamp, Binance, LocalBitcoins, CoinPayments, BitPay,
  dice sites, old darknet markets, Helix and more). Each says WalletExplorer is the source, Medium, with the
  caution that the site's own rule, not the service, put the address in the wallet (ADR-0063 addendum 2). The
  app grows by about 306 MB for them.
- OKX's customer deposit addresses are built in: 544,641 addresses on Tron and Ethereum that OKX's own
  reserve file lists as its own. A trace that reaches one now ends at "OKX" on the exchange's own statement
  (ADR-0062).
- More names beside a trace, each with its source and a caution (ADR-0063, the owner's decision): WalletExplorer's
  wallet names to 2016 (HitBTC among them), Etherscan's public name tags of 2021, scam and hack reports,
  sextortion payment addresses, Samourai CoinJoin participants, River's and Twenty One Capital's reserve
  addresses. Weak ones are Low: shown, never the end of a trace.
- BitMEX's reserve file of 2022 is built in: 336,206 Bitcoin addresses BitMEX published as its own, most
  of them customer deposit addresses. It was held back before only for its size.

**Story**
- At a service the app could not name, "Look one step past the sweep" is now the main button under the end,
  not a button inside the folded advice.

**Evidence bundle**
- "Save evidence bundle (ZIP)" in a trace's Export menu saves one file to hand over: the PDF report, the
  result, every fact the trace read, a list of every request the app sent for it (time, host and the
  SHA-256 of the answer) and a checksum of each file. The app shows the bundle's fingerprint and, for a
  saved trace, writes it into the case's activity. The checksums show later that the files were not
  changed, never that the trace is right (ADR-0060).

**Reports**
- Reports have a cover, four key figures, the answer in a panel with coloured share bars, the trace's
  graph as a picture (and the 3D scene where the computer can draw it), clearer headings and tables, and
  a contents list in case reports (ADR-0058). What a report says is unchanged.
- "Save short report (PDF)" in the Export menu: the same trace on two pages to hand over
  beside the full report: the answer, the main route, who to ask for records and whether
  the facts were checked (ADR-0061).

**Look-alike addresses (address poisoning)**
- An address that begins and ends like one a wallet already deals with is now named: on the wallet's
  address page, and at the start of an Ethereum, rollup or Tron trace (in the Story and in reports). Both
  addresses are printed in full with the matching characters set apart. That the characters match is a
  fact; "possibly address poisoning" is marked as inferred, low confidence (ADR-0059).

**Less text on screen**
- The Story opens with a short answer and one line per step; the longer sentences, what each step's
  amount rests on and what the trace does and does not establish open with a click (ADR-0055). The side
  panel and the start page are shorter the same way; Glossary, Accuracy and Settings are under "More".
- The trace form, the results list and the address and transaction pages follow: explanations, evidence
  lists and "what the trace read" are one line until opened; labels keep their marks and cautions on screen.

**Labels**
- Ethereum and Tron deposit addresses that sweep into several wallets of one labelled exchange are now
  named as that exchange's deposit addresses (ADR-0053); a labelled wallet that paid the address's fee is
  shown as a hint only, never as the name.

**Trace board**
- When no label names a service the funds reached, the Story says so ("no label names them"), so it
  never reads as "reached an exchange"; a low-confidence label there is shown as "possibly X, to be
  confirmed", in the Story and in the records request, instead of "Owner unknown".
- The River tab has a new look, the Stream: a night panel where small lights ride each band the way the
  money moved, with the largest ends and their shares named above it and on the picture. Its explanations
  are behind "How to read this". The Route tab now opens with a map of the largest routes, one line per
  end; choosing the end of a line shows that route in the table (ADR-0056).
- Fixed: the River drew no bands for a trace run backward (every transfer was counted as going back a
  step); it now draws them towards the start.
- The 3D tab is now one scene, Deep Orbit: the start is a glowing core, each step a ring around it, and
  small lights travel every line the way the money moved. "Main routes only" thins a busy trace and
  "Stop motion" holds it still. It replaces Skyline and Orbits (ADR-0054, after ADR-0043).
- An overview of the whole graph in its corner while part of it is out of view: click or drag it to
  move there ("Overview" turns it off).
- With a case open, drag a point of the graph, a lead or a transfer of the route onto the findings tray
  to add it to a finding (new or already there); "Add to a finding…" still does it from the keyboard.

**Fixed after the fourth independent review**
- The answer at the top of a trace now leads with the largest end. A small labelled side branch, or a
  small part that reached an exchange, is a second sentence from 10% of the traced amount and is not in
  the headline below that; a labelled address where the trace stopped is said as part of "not followed",
  so the headline, its bar and the details agree; a backward trace that was not traced to a source opens
  with what the funds passed through (ADR-0064).
- A "Verify facts" run made before "Save to case" is now recorded in the case, so the case report no
  longer prints a verified trace as "not verified".
- The two seizure addresses matched to documents that redact them (Colonial Pipeline, Bitfinex) are marked
  "Our match", not an official statement; sanctions and court labels read "Official record".
- `chaintrail serve` refuses a request without the access token before reading its body, and only saving a
  trace into a case or importing a case may send a large one.
- On macOS and Linux every file ChainTrail creates in its data folder is readable by your account only.
- PRIVACY.md says what your browser keeps when ChainTrail runs in it.
- Plainer words where a first-time reader looks: "proportional share" with a sentence saying what it
  means, services other than exchanges described in a full sentence, the advice on what to do at an end
  open without a click, and an address or id that cannot be read answered without the parser's wording.
- "?" in the top bar opens Help (how to trace a payment in four steps, with the glossary, the Accuracy
  page and Settings one click away); the keyboard shortcuts follow below it.
- A running trace says roughly how long to expect and that you can open other pages meanwhile.
- Opening a finished trace's link again (a reload, a new window) shows the result as it was traced, with
  the time and a "Trace again" button, instead of reading every address again. Held in memory only until
  the app closes; "Forget my data" empties it.
- Settings has "Appearance": as the system, light or dark. River, the Route map and the 3D view now follow
  the theme: the night sky is their dark version, and in the light theme they are drawn on the page's own
  colours (ADR-0065).
- The results panel is wider and gives the details more room; "Save to case…" and "Save report (PDF)" are
  the first thing in it, and the PDF is first in the Export menu. Three long explanations open on a click
  instead of standing on the page.
- Settings has "Version" with "Check for a newer version". ChainTrail asks only when you press it, never on
  its own, and installs nothing; the host is listed under "Who sees your lookups".

**Fixed by a review of the code**
- Bitcoin traces: a CoinJoin change matched to a coin never counts for more than that coin (such a
  trace could fail or give a wrong share), and a CoinJoin whose input was all change no longer gives the
  next, unrelated lead a lower bound of zero.
- Verify facts, Bitcoin: an unconfirmed status, the block of a spend and the chain tip pass only when
  every source agrees; one source that failed no longer makes the tip "wrong".
- Verify facts, Ethereum and Tron: a stopped trace keeps the chain tip it read, so it can pass; a
  contradicted bridge arrival stays wrong when a later read fails; a history with nothing to compare is a
  note, not "agreed"; Tron's sender, recipient and amount are checked against the hashed transaction; an
  issuer's freeze listing the second source does not confirm is no longer stated as a fact.
- An imported trace keeps its "imported" mark when the checked facts do not hold its start, and facts
  saved by a newer version of the app are refused.
- Tron: a transaction whose source gives no block time takes its block's time, never 1 January 1970;
  the Tronscan fallback no longer drops TRX moved by contract creations and token sales, and treats a
  missing result as an error; a full TronGrid page is read on even when one of its rows is out of range.
- A fallback source's answer is no longer cached as the first source's; a cached Bitcoin history page
  with a transaction missing its witness data is read again; unusual characters or malformed data in an
  answer no longer stop a read.
- A TronGrid or Tronscan key is never sent on to another host after a redirect; answers are read up to
  a size limit.
- Continuing a trace accepts any token symbol; finding an address goes on past a rollup that cannot be
  read; a label lookup answers for the trace's chain.
- "Label an exchange from your own withdrawal" never takes the zero address as the exchange.
- Settings: a settings file that cannot be read is never written over (your keys stay), two changes
  made at once are both kept, and a saved proxy that cannot be used stops requests instead of sending
  them directly.
- Case files: an imported case's counters are checked; removing a trace cannot leave the case pointing
  at missing files; a cut line in the activity log no longer hides the next entry; a cases folder that
  cannot be read, and facts records an import left out, are said; two copies of the app can no longer
  write one case or label file at once.
- "Forget my data" also deletes moved-aside copies of a damaged cache and empties the traces kept open
  in the window.
- Exports and recordings are written through a temporary file, so a failed save leaves the old file
  whole; the desktop app shows why it could not start; `chaintrail trace --verify` exits with an error
  when the check fails; an OFAC update with no readable address keeps the list in use.
- Numbers: negative shares keep their sign, negative CSV amounts stay numbers, and a bridge record's
  chain id too large for the page is no longer printed as the record's number.
- Story, Timeline and reports: the short answer names a labelled stop only where the headline does; a
  backward trace's Timeline and the report's route picture end at the lead's source, not the start, and
  without gaps; the report's transfer table marks "(allocated)" by the same rule as the leads; "The N
  largest leads" counts only those; undated service transfers are listed last; the PDF counts its
  escaped characters right; Excel cells and sheet names are written correctly.
- A malformed link no longer breaks the page; "Saved" shows only when the latest change was saved; a
  failed case reload keeps the open case and its edits; "Save to case" retried after a failure uses the
  case already made; a trace started from a link starts nothing once its page is left; layout changes
  hold together when the browser cannot store them.
- A part of a page that fails shows an error in place, and the rest of the window stays; the graph is
  laid out even when its background worker fails, and an older layout never replaces a newer one; the
  3D view gives its graphics back when closed, and its flight ends when another lead is chosen.
- Accessibility: leads, graph points and River ends are spoken with their marks; Enter on a lead's link
  follows it; the window title names the page and focus moves to it; trace form errors name their field;
  status messages are announced; focus stays when an editor or row goes away; labels' cautions are read
  with them; toggle buttons are named by what they do.
- "Report this label as wrong" opens an issue in the project's current repository,
  OpenChainTrail/Open_ChainTrail.

## 0.5.0 (2026-12-13)

**Labels**
- Exchanges' own published reserve lists, read directly, with the date each was read; every label
  states its basis, and some carry a caution saying what the label does not establish (ADR-0044).
- New label sets: US court-record exchange wallets and defendant property, the UK and EU sanctions
  lists, US forfeiture notices, THORChain and Maya vaults, WBTC custody addresses, bridge escrows as
  L2BEAT lists them, Ledger's clear-signing registry, mining-pool payout addresses, Relay, Meson,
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

## 0.4.0 (2026-12-12)

The first release that passed the full accuracy gate with the short-trace set and measured error rates.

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

## 0.3.0 (2026-11-30)

- Case files: save and reopen investigations with notes; every trace records which chain and label
  data it used (ADR-0013).
- PDF reports of a trace or a whole case (ADR-0014).
- Re-run a trace as the chain stood at a block.
- Fixes from audits: cache safety across reorganisations, Tron block order, Safe wallets.

## 0.2.0 and earlier (November 2026)

- 0.2.0: Ethereum and Tron lookups and traces, with a local cache, golden court cases and token
  balances; amounts mixed only with dust stay facts.
- 0.1.0: Bitcoin tracing with change, CoinJoin and service detection, peel chains, the dormancy rule,
  address labels with named endpoints, golden cases from public court records, and the desktop app.
