# 0086: Where the built-in labels run out, say how to find the name

Status: Accepted (2026-12-20)

## Context

Many traces end at a wallet that behaves like a service but that no built-in label names: a busy collection
wallet, a deposit address found by how it moves funds, or a wallet with more movements than the trace reads.
"What you can do now" says to report the theft, and that the name may be learned from analytics firms or the service's
own records. That is right, but it leaves out two things a person can do at once. In an outside test the end
of a real hack trace was such a wallet, and a free block explorer's page for it showed a name tag ("ProBit 2")
that no source we may build in carries. The app also has "Label an exchange from your own withdrawal"
(ADR-0050), which names an exchange's wallet from a withdrawal the person made, but it sat on the Labels page
where a victim at the end of a trace would not look.

The app may not read an explorer's label pages (ADR-0008): their terms forbid copying, and a scraped name
would be built in without its source's consent. A link the person opens themselves is not that: their browser
asks the explorer, as it would if they typed the address there.

## Decision

1. **At an end no label names** (a behaviour-found service or exchange, or a busy wallet the trace did not
   go through, `unnamedService` in `lib/nextSteps.ts`), "What you can do now" gives two more lines under "To
   find the name yourself":
   - **"Look it up on Etherscan"** (Arbiscan, Optimistic Etherscan, Basescan or Tronscan by chain;
     `lib/explorer.ts`), opened in the browser, with "(a lead, not proof)" beside it and a "Copy the link"
     button. Its fold says that a name tag there is the explorer's own, a lead and not proof, and that
     opening the link tells the explorer the address. The link is built only from an address that has its
     chain's shape. Bitcoin has none: every wallet WalletExplorer names is already built in (ADR-0063).
   - **"Label an exchange from your own withdrawal"** (forward traces only), which opens the Labels page on
     that form with the trace's chain chosen (`#/labels?withdrawal=<chain>`). Its fold says how it helps: a
     withdrawal the person made from the exchange they suspect shows one of its wallets; once labelled, a
     trace that reaches it names the exchange, as the person's statement (ADR-0050 points 2 and 5).
2. **Not where a label names the end, and never past a service** (ADR-0077): there the name is known, or the
   end is the service's own payment.
3. **The app reads nothing new.** No request goes to an explorer; nothing an explorer shows is stored, shown
   as a label or put in a report. The reports are unchanged.

## Consequences

- A person at an unnamed end has a step to take now, without waiting for anyone else, and is told what the
  answer will and will not prove.
- An explorer link is a request the person makes from their browser, which Settings' "Who sees your lookups"
  already says ("Links you open yourself (explorers, documentation) go to those sites in your browser").
- A name found this way stays the person's own: to use it in the app they add their own label, which the
  app marks as theirs.

## Addendum (2026-12-20)

"Who sees your lookups", PRIVACY.md and the README now list each explorer's host as a link the person opens,
per chain ([ADR-0090](0090-hidden-details-and-imported-text.md) point 8).

## Addendum (2026-12-20): the offer under the answer

Looked at as a first-time reader would, on the recorded trace whose whole amount ends at an unnamed busy wallet
(1280 px wide, 800 px high): the Story's first screen said "no label names them" and then told the route. The
way to name the end came only after the route's steps (a button at the end's card, below the first screen) and
again as a link under "What you can do now", further down. A reader who stops at the answer never met it.

Where the answer's own end (the headline's first lead) is one no label names, the Story now says under the answer,
before the route: "No label names this end. If you have an account at the exchange you think it is, you can name
it yourself.", with the button "Name the exchange from your own withdrawal" and, on click, how it helps
(`nameOffer` in `lib/nextSteps.ts`, laid out in `components/StoryView.tsx`). The condition is point 1's: forward
only, never where a label names the end, never past a service. The button opens the Labels page on the form with
the trace's chain chosen, as before. The end's card keeps its button only when it tells another end than the
answer's, so the Story shows it once. Short form first, the sentences on click (ADR-0055); the name stays the
person's statement (ADR-0050). Nothing new is read and no report changes.

## Addendum (2026-12-23): what anyone can do comes first

The withdrawal label helps only a person with an account at the right exchange, and it stood as the main button.
Under the answer the order is now: "Copy what to report" (the same details as the end's own steps), the explorer's
page, then the withdrawal as a link.

- An exchange found by behaviour is said by name beside the offer ("No label names this address: X is inferred from how
  it moved the money"), and another label the address carries is said with it as a label. "No label names this end"
  over either read as a contradiction.
- Bitcoin has an explorer link too: www.blockchain.com, whose page of a known exchange wallet is headed with that
  exchange's name (looked at once, by hand). It is a link the person opens, like the others: ChainTrail never reads the
  page. The host is in "Who sees your lookups", PRIVACY.md and the README.
