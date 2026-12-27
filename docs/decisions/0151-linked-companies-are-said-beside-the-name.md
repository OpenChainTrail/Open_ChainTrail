# 0151: Companies that have to do with each other are said beside the name

**Status:** Accepted (2026-12-26). Adds to 0044 and 0083; changes no rule of a trace.

## Context
Changelly sells swaps and trades its customers' coins at exchanges, HitBTC among them, and one large Bitcoin wallet serves both, as far as the
ledger shows. Others tie names together in other ways: a company bought another, a name was given up, an exchange closed and its customers moved. A
person who reads "HitBTC" or "Huobi" at the end of a trace and writes to the wrong company, or to one that no longer exists, loses days.
Until now only the label "HitBTC or Changelly" said any of this, and the advice under it read "Contact HitBTC or Changelly's compliance team".

**Were the two one wallet when WannaCry's money arrived (ADR-0149)?** No. 400 payments of Changelly's change address, 27 July to 4 August 2017, read
from mempool.space: 173 leave their change there, and their largest labelled receivers are Poloniex (13,652 BTC), HitBTC (2,570 BTC) and
Bittrex (378 BTC), the three exchanges Changelly is known to trade at. HitBTC's address and Changelly's are apart, so "Likely Changelly"
stands. The sampled addresses of the shared wallet are in use from 2021 on.

## What the ledger adds
The linking study read the wallets of all labelled companies against each other on 2026-12-26 (Ethereum 71 days, Tron 67, Bitcoin the count of the whole ledger).
- **HitBTC and Changelly on Ethereum and Tron.** One treasury, two doors. Twelve wallets labelled HitBTC take a payment and the payer gets another coin at the
  day's price within five minutes: 524 of 16,597 payers at the seven on Ethereum (10 in the five minutes *before*, which is chance), 1,387 of
  6,784 at the five on Tron (5). HitBTC's main wallets never do: 0 of 9,919 and 0 of 8,363. So an instant-swap service stands at the twelve. That
  it is Changelly is not on the ledger. They, and the two wallets the swaps are paid from, are now labelled "HitBTC or Changelly".
- **AlphaPo and CoinsPaid.** 72 deposit addresses emptied into CoinsPaid's wallets until February 2026 and empty into AlphaPo's since August; one more
  address was seen at both, none went back. Only who holds the keys can do that. CoinsPaid said in 2023 that it has no link to AlphaPo; both are said.
- **BetChain and JetWin.** 25 payments of 2014 and 2015 spend coins of both.
- **MAX and MaiCoin.** Their named Ethereum wallets share 34 private addresses, 109 million dollars; the group's own page names both.
- **WazirX at Binance, 2020 and 2021 (Bitcoin).** WazirX's main collecting address of 2020 (6,035 senders on the days read) was itself emptied whole into a
  Binance wallet, and in 2021 customers' addresses were swept straight into two wallets labelled Binance. Both names are this project's own matches. WazirX had
  wallets of its own too, so only where the coins were held in those years is said, never who owned whom, which the two dispute. It is said at WazirX, not at Binance.
- **Freewallet and HitBTC (Ethereum, 2018 to 2023; added 2026-12-27).** A wallet Etherscan tags HitBTC pays the network fee of deposit addresses. On 260 days read, thousands of those
  empty into HitBTC's main wallets and about 650 others into Freewallet's cold wallet, 13 October 2018 to 21 July 2023; no address did both. Among 13.4 million addresses
  of 32 such wallets no other company's were found. So one operator ran both sets. A news report of September 2025 says London court papers name one owner for the two; the papers
  themselves were not read, so an owner is not named or claimed. Said at Freewallet, not at every HitBTC end. Not shown for bitcoin, nor after July 2023.
- **Looks linked and is not:** Gate with MEXC or KuCoin (Gate sends back coins it does not take), ChangeNOW with HitBTC (people who use both), 001k with WhiteBIT (a large customer), services on Tron
  with one fee payer (rented energy).

## Decision
1. **A list of companies, not of labels.** `data/linked-services.toml`, written by hand, outside `data/labels`: it names no address. Every row
   has its source, the day it was read and whether the page itself could be read. `ct_labels::links_of` finds what is said at a label's name.
2. **Three cases, as the money meets them.**
   - *The receiver is known:* the name stays, and the linked company is said beside it ("Changelly has traded its customers' coins at HitBTC …").
   - *The two cannot be told apart* (`shares_wallet`): "HitBTC or Changelly", at the label's own lower confidence, and the advice and the letter go to both.
   - *One company behind two brands* (`one_company`): each keeps its name and says the other.
   A name given up or taken over (`renamed`, `taken_over`) also says whom to ask today, and the advice and the letter use that name. A
   custodian says it holds coins for others (`holds_for`), and a like name that is another company says so (`separate`).
3. **Nothing else moves.** No name, share, confidence or stop of a trace depends on the list; the fact checker does not read it.
4. **Said only where it helps.** At Deribit that Coinbase owns it, not at every Coinbase end that it owns Deribit. Under a trace's answer for ends
   that hold a tenth of the amount or more, two sentences at most; where coins go next only on a trace that follows them forward.
   The end's details, the address page, the reports and `labels lookup` say it with the sources.
5. **What does not go in.** A disputed link with nothing on the ledger to show it, a shared founder alone, an owner that is no service the labels name, and
   anything without a page to point to. They are in `docs/LABEL_SOURCES.md`, section 8, so that nobody looks twice.

## Consequences
- 34 links at the start, four of them saying that two names are not one company; two more on 2026-12-27, Freewallet with HitBTC and
  Kyrrex with HTX. For 7 a page was read only as a search engine quotes it.
- The list ages: it is read again once a month, and the linking study adds what it meets on the ledger. It comes with a new version, not
  with the weekly label file.
- A trace saved before this has no such sentences.
