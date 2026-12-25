# 0123: Bitcoin traces ask the change card too

**Status:** Accepted (2026-12-24)

## Context
[0120](0120-a-wallet-and-its-change.md) gave the page that compares wallets a score card that finds the change of a payment. The traces kept
their own rule ([0038](0038-change-detection-signals.md)), which reads the payment alone, and left open whether they should ask the card.

What a change guess does in a trace is less than it sounds. A trace follows **every** output of an ordinary payment, whatever
the guess. Medium or High names one edge "change" and can make a **peel step**: the main money moving on while small payments leave
it, which costs no step of the limit. So a better guess shows as peel chains followed further, and a wrong one as following the person
paid as if they were the sender. A guess that is given up can end a peel chain sooner.

## Decision
1. **The card is asked beside the signals** for each payment it can read (TRACING.md §3.2): exactly two outputs, to two addresses
   that are not the payer's, confirmed, not built by several parties. Any other payment keeps the rule it had.
2. **Where the card names an output** (46 points ahead, at a new address), that is the change: High where the signals say the same at High,
   otherwise Medium.
3. **Where it names none**, a guess of the signals is used only if the card leans to it: 25 points ahead at a new address. It is then Medium at
   most. Any other guess becomes Low, which no trace uses.
4. **It reads only what the answer hangs on**: what spent the two outputs, then whether an address was used before. A fact
   that cannot be read never makes a firmer answer. "Verify facts" checks what the card used and no more: of a transaction it
   only compares, its own bytes and its block; of an address's page, which transactions it lists and in which blocks.
5. **On in the app and the command line; off in what was recorded before** (`TraceConfig::change_card`), so a saved trace, a case or the
   short-trace set gives the result it gave.

## Measured
**The app's own payments** (`cargo run --release -p ct-verify --example card_eval`): the payments the WBTC contract states and every payment of the
stored traces the card can read, 1,164 in all. The change is known in 913, by a sign neither rule reads.

| Payments with known change | Before: right, wrong | Now: right, wrong |
|---|---|---|
| 408 into WBTC (many payers) | 381, 7 | 377, 0 |
| 336 out of WBTC (one payer) | 227, 17 | 278, 1 |
| 31 whose change was later spent with the payer's coins | 20, 1 | 25, 0 |
| 138 to a labelled service | 126, 1 | 123, 1 |
| **All 913** | **754, 26** | **803, 2** |

- 3.3% of the answers were wrong, now 0.2%, with slightly more answers. The two wrong ones: `ac87c241…`, where the person paid also got a new address
  (the old rule was wrong too), and `b4e41a44…`, judged by a label.
- Wallets of companies and services are most of these. The 31 are the nearest to ordinary people's, and they are few.
- The error-rate rows ask the card now. `change-wbtc-mints`: 0 of 473 (it was 7 of 484: eleven fewer answers). The row for burns has 1 error in 440, where it had 17 in 405.

**The part this record adds to the study's card** (point 3) was fixed by a look at the numbers, so it is no clean test. The study's plan
was to give up every such guess. That cost a stored trace 23 steps of a plain peel chain. The study's thread then counted, in its own
payments, guesses of the signals at Medium that the card leans to by 25 at a new address:

| Period | Small wallets: right | Services paid: right |
|---|---|---|
| 2019 | 99.3% | 99.8% |
| 2023 | 98.8% | 99.9% |
| 2024 | 99.8% | 99.8% |
| 2026 | 98.9% | 99.9% |
| April and May 2025, where the points were fitted | 92.6% | 97.7% |

At a lead of 15 to 24 small wallets were right 60 to 98% of the time, and services paid at a used address as little as 15%: neither is used. In our 913, all 30 kept
this way are right, and 19 of the 73 given up were wrong.

**Every stored Bitcoin trace, before and after** (`--example card_traces`: 5 golden, 11 scenarios, 150 short traces, most of them set to stop after two steps): 158 of 166 end exactly where they did, 8 go further, **none gets shorter**.

| Trace | Before | Now |
|---|---|---|
| `bitcoin/116` backward | 2 steps | 7 steps, along five peel steps |
| `bitcoin/053` forward | 67% left at one address after 2 steps | follows it 5 steps on; a first payment into a named exchange (Huobi, 0.2%) |
| `bitcoin/054` backward | 2 steps | 5 steps |
| `bitcoin/043` forward | 98% left at one address after 2 steps | 2 steps further |
| `colonial-pipeline-2021` forward | 85% at the address named in the court paper | one step further, where that address was emptied; 78% at the next one |
| `bitcoin/026`, `037`, `081` | | one step further |

Whether each new step is right is not known here; the measurement above says how often such answers are.

**Traces at the app's own limits** (`--example card_traces -- <cache> <folder> --full`: 8 steps, 100 transactions, no as-of block, read live on
2026-12-24): 59 traces, 42 of them the same and 17 different. Nine of the 59 were picked because the card had changed them above or because
they are the longest, so they flatter the rule. **Of the other 50, four go further, four have parts that stop earlier**, and one moves 0.1% of the money.

| Trace | Share that goes further | Share that stops earlier | Ends found |
|---|---|---|---|
| Picked: `bitcoin/053` forward | 26.8% | 0 | 73.1% to 97.9% |
| `bitcoin/043` forward | 93.7% | 0 | 5.5% to 25.4% |
| `bitcoin/037`, `054`, `116` backward | 100% | 0 | none, both times |
| `bitcoin/026`, `081` forward | 0.7%, 6.1% | 0 | about the same |
| `colonial-pipeline-2021` | 9.6% | 2.5% | 82.2%, both times |
| `bitcoin/096` backward | | | the same |
| Not picked: `bitcoin/020`, `069` backward | 100% | 0 | none, both times |
| `bitcoin/042`, `006` backward | 39.5%, 5.7% | 0 | the same; 84.2% to 84.9% |
| `bitcoin-scenarios/010` backward | 0 | 100%: 13 transactions back, not 15 | none, both times |
| `bitcoin/021`, `027` backward | 0, 0.1% | 3.5%, 3.9% | 79.9% to 79.7%; 31.7% to 31.2% |
| `bitcoin/028` forward | 0 | 6.2% | 81.6%, both times |

So longer traces are not the reason for this rule; fewer wrong marks are. In the 56 payments of these traces that lost their mark, the card never names the other
output: it leaves the guess open. Mostly both sides use the same kind of wallet at new addresses (a lead of 14 or less without that), or the
change's address had been used before. In the Colonial trace 19 such guesses look like one regular chain, so they were probably right. The points
were not changed for it: that would fit the rule to one example.

**Cost:** 756 more reads over the 166 traces, about a third more. More than a fifth of them went to a single trace. "Verify facts" asks
8.6% more: 22,080 requests for the 161 stored traces, where it was 20,331, and at most 101 more for one of them. At first the compared transactions and pages were kept whole, so a check also proved what each of their
inputs had held, which the card never looks at: over the first 43 traces 2.4 times the requests, in one of them 1,674 instead of 38 (now 84).

**The accuracy gate** tests the rule now: its 150 short traces and 11 scenarios run with the card on, none left out
([0035](0035-short-traces-and-error-rates.md) A.15). Each new fact was checked live and none was wrong. In 7 the money goes further, as above;
in 28 only marks and their reasons changed; 126 are the same. The
blind reference has a card of its own, written from TRACING.md alone. It agrees with the engine on all 5,440 generated graphs, 1,600 of
them with the card on, and catches every one of its 59 planted mistakes. It found three gaps in the text (`DISAGREEMENTS.md` D6 to D8), now filled.
"Verify facts" reads the two facts about signatures the card uses from each transaction's own bytes; until now nothing checked them.

## Addendum, 2026-12-25: the card asks for less
With the card on, a long trace had become nearly three times slower: 463 seconds where the version before it took 166 (five runs each,
302 transactions followed). Nothing in its answers needed that. The card asked for the list of what spent a payment before the
address's page could show it, read both spending transactions where one or none could still matter, and some answers were
asked for twice because reading ahead dropped them once used.

Now, before each question, the card works out which unread facts could still change the guess (`hangs_on`, tried against every
value the others could have), takes one that was already read if there is one, and else the page that shows the most. Answers read ahead are kept.
Two rules of the text changed with it (TRACING.md §3.2):
- **A fact that cannot be read** silences the card only where the guess depends on it. Before, an unreadable spend always did. So no
  answer hangs on the order of asking, and a source that fails takes away no more than it must.
- **A spend the card read** does not count as known to the trace once its budget is used up. Otherwise the end of a trace would have depended on
  which facts the card happened to need.
- **The evidence** at Medium, where the signals name the output too, says that the card leans to it, whether it leans or names it. Nothing is
  read for a wording. 23 stored short traces were made again from their recordings for this: no amount, end or confidence changed.

| The slow trace, live | Before the card | With it, before | Now |
|---|---|---|---|
| Time | 166 s | 463 s | 154 to 161 s |
| Requests | not counted | not counted | 655 * |
| Spend lists asked for | 68 | 296 | 44 * |

Five runs alone on the hosts: 156, 161, 154, 154 and 157 s. One more took 228 s while a build and a second trace ran beside it; it was
repeated and is not among the five. (*) Counted one step before the last saving, not again on the final version.

What the command prints is the same, line for line, in the version before and in all six runs. The corpus with known change (`card_eval`) gives the same numbers: 803 right, 2 wrong.
The reference follows the new text; it was changed in the same session, so on this point it is not blind (`DISAGREEMENTS.md` D6).

## Not covered
- The transaction page and `btc tx` still show the signals' guess alone, so a page can mark change where a trace no longer does.
- Whether an address is new can only be told as of today. An address used often since then counts as used, and the card is silent.
- A signature in a witness is not covered by the transaction id, so its kind is what the source of the bytes says.
