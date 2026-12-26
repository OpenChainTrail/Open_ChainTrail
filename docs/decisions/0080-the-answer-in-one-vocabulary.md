# 0080: The answer in one vocabulary

Status: Accepted (2026-12-20)

## Context

The Story finds the right ends, but some of its sentences told them less well than the trace found them.
An outside test of the app read:

- "87.60% reached services other than exchanges: 84.26% at services no label names…". The advice under
  it said that an end no label names is "an exchange or similar". A victim reading only the headline took
  it to mean "not an exchange, so nobody can help".
- "84.92% reached an address labelled “Colonial Pipeline ransom (2021): the FBI's "Subject Address"”, where
  the trace stopped. In all, 99.92% was not followed further." The results panel beside it said "No
  endpoint reached within the limits". That is three statements, one of them with nested quotes, about one
  result.
- On a backward trace the headline spoke of the 72% that came through a labelled address. The board
  selected the largest *endpoint* (an 11.81% busy wallet), so the Story told that side route, and the graph
  and the panel showed it too.
- Long labels filled whole lines and graph captions, and three Timeline rows read "Colonial Pipeline ransom
  (2…" alike.
- "Passed through: the trace went on past these" listed the Tornado Cash pool the trace ended at, and the
  Lazarus address a backward trace stopped at. Under the al-Qassam case it also listed a Binance wallet the
  trace only looked up, which is not on the route. The sanctions note said "the trace followed the funds on
  through them" of an address the trace stopped at.
- Leads showed "5 hops" and "6 hops" under a hop limit of 4. Peel-chain steps do not count toward the limit
  (TRACING.md), but the screen did not say so.
- Twenty deposits from one address into one pool were told as steps 1 to 20, which reads like a 20-hop
  route.
- The Tornado Cash label read "An official record … names this address", with no word that OFAC removed
  Tornado Cash from its list on 2025-03-21.
- Ether amounts in lists carried all 18 decimals.

## Decision

Display only: no rule of the trace, no label and no lead changes.

1. **"Other than exchanges" only of named services.** The services group is worded by what it holds.
   Ends that no label names are "services no label names (an exchange or similar)", the words of the
   advice under them. A label only a possibility: "services found by behaviour (an exchange or similar; a
   label only a possibility)". Mixed: "services: X% at ones no label names (an exchange or similar), Y% at
   named ones other than exchanges". Only a group that labels or the trace name as something else is
   "services other than exchanges".
2. **A labelled stop is "stopped at", in the words of its bar and of the panel.** "84.92% stopped at an
   address labelled “FBI's ‘Subject Address’” (not followed further)". The rest of that group follows as
   "Another 15.00% was not followed further", never as a total that holds the labelled stop too. The full
   answer keeps the full label and says where the trace stopped: "where the trace reached its hop limit of
   3 hops". With no end reached, the results panel says the same thing: "No end reached within the limits.
   84.92%: Stopped at an address labelled … (not followed further), under “Not followed” below."
3. **The board opens on the answer's lead** (`answerLead` in `lib/story.ts`): the largest lead of the
   answer's first bar, the headline's first point (ADR-0064). The Story, the graph and the panel then tell
   the same route. A "Route to" list above the steps tells any of the largest eight ends instead; the bars
   above it still do the same.
4. **Short names for lines** (`shortLabel` in `lib/names.ts`, beside ADR-0068's court captions):
   - "Case (2021): the case's words" gives the case's words for the address;
   - "Likely …: detail" keeps who comes first;
   - a trailing remark in brackets is dropped;
   - a web address keeps only its host;
   - past 40 characters a name keeps its first words, and a name with no spaces keeps its head and tail;
   - straight quotes inside a name become curly single ones, so a name in quotes never holds the same
     quotes.

   The full label stays in the details, the full answer and the reports. Where two addresses in one view
   read the same, each still gets its short address.
5. **Where a label was met** (`labelPlace` in `lib/model.ts`): the trace went on past it, it stopped there,
   or it only looked the address up (no point of the graph is there). "Passed through" is said only of the
   first. An end on a sanctions list gets its own note: "the trace stopped there". The Advanced list of
   labels says which applies to each. The reports' label table and the Excel Labels sheet have a "Where"
   column.
6. **Hop counts above the limit say why** (`hopsBeyond`, `hopsText` in `lib/meaning.ts`): "6 hops (peel
   steps not counted; limit 4)", and in the details "peel-chain steps do not count toward the limit of
   4".
7. **Transfers side by side are one step.** In the Story, transfers in a row between the same two points
   are one step: "20 transfers, … ETH in all, moved from … to …", with the line "A → B, 20 transfers".
   The route's opening says how many steps its transfers make where the two differ.
8. **An official record taken off its list says so**, with both dates: "An official record … named this
   address as Tornado Cash from 2022-08-08 until 2025-03-21, when the authority took it off its list". Its
   tag is "Official record, removed". The dates are the label data's own `listed_from` and `listed_to`.
9. **Long decimals in lists:** an amount of an asset with more than 8 decimals shows six. A faint "…" stands
   for the rest. The exact amount is a hover away and read out in full, and the exports are unchanged.

## Consequences

- The headline, the bars, the panel and the reports use one phrase for each kind of end. A test keeps
  "services other than exchanges: " out of a mixed group's words.
- A forward trace whose largest group is "not followed" now opens on that lead, not on a smaller exchange
  end. The exchange is the headline's second point and one click away. This follows ADR-0064's rule that
  the largest end comes first.
- Short names are display only and can read alike: `distinctNames` still adds the short address where they
  do.

## Addendum (2026-12-21): one name for one end, everywhere

An outside reader of the Colonial Pipeline case saw the Story say that 84.92% stopped at an address labelled
by the FBI's affidavit, while the lead list, the Route heading, the panel's summary and the line read out at
the end said "Not followed: hop limit reached" and "0 endpoints". Decisions:

1. A lead the trace did not follow past, at an address a label names, is called the same in every place:
   "Stopped at a labelled address: <label> (hop limit reached, not followed further)", backward "Came from a
   labelled address: … (not traced further back)"; a low-confidence label says so in the name. It is the
   lead's title in the lists, the Route heading, "Route to", the details, the spoken summary and the reports
   (`lib/leadNames.ts`, applied once in `lib/model.ts`). It stays "stopped at", is never an end by the trace's
   rules, and is never counted as an exchange.
2. The results panel's summary groups are the Story's own bars (`storyAnswer(t).outcomes`), with their words,
   shares and colours.
3. An end the trace found by behaviour whose address carries a label it did not stop on says the name with
   its caveat in the title and the headline: "a busy wallet; one low-confidence source (a third-party label)
   calls it Coinbase (possibly, not confirmed)". The end stays an inference; no confidence changes.
4. Several leads at one address are one line in "Route to", with their share together (`routeChoices`), and
   the board opens on the largest place, backward too.
5. A backward headline says how far back the money was traced, then what it passed through, instead of two
   nearly equal shares side by side.
6. For the start page's documented cases the Story says what the court document says of the addresses the
   trace reached, marked "The document's claim" (`documentSays` in `lib/documented.ts`), never as a finding.
7. At the Standard level a limit and an end are said without the trade's words ("the trace stops after 3
   steps", "Where it ended"); the exact terms stay at Advanced and in reports. A hop count that differs from
   its main route's says both (`routeLengthText`); an output called change whose address is also an end says
   both findings in one line (`changeAlsoEnd`).

Display only: no rule of the engine changed.

## Addendum (2026-12-26): names, amounts and one step per pair of points
1. A headline that said only a kind ("an exchange", "a flagged address") says the name, the amount and, for a name of a weaker source, whose
   word it is (`lib/story.ts`, `lib/storyMoney.ts`, `lib/namedBy.ts`).
2. Transfers of one asset between the same two points are one step of the Story, at the first one's place (`waySteps`).
3. An end offers one leading action; the others open under "Other things you can do from this end".
4. A contract's name is its own word: "Sent to a contract that calls itself Seaport", not "(not identified)".
5. A saved trace's suggested title adds up the ends of one name, as the headline does.
6. In a records request, a service that got under a ten-thousandth of the traced amount is left to the leads table where a larger one is listed.
7. A token's symbol is cut to 12 characters beside an amount and no web address in it can be followed (`tokenSymbol`): anybody can name a
   token. The data columns keep it whole.

## Addendum (2026-12-26): dates, limits and small names
- A step of several payments shows the first and the last date where they differ (`stepDates`): the first alone read as the date of all.
- Where a report's answer is said in money and its main part was not followed, the trace's own limit is said after it (`limitSaid`).
- The records request leaves a service out only under a ten-thousandth of the traced amount: at a thousandth a named exchange went missing.
