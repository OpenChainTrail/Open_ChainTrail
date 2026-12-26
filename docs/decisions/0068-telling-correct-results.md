# 0068: Telling correct results better

**Status:** Accepted (2026-12-19: the owner asked for every finding of independent review 5 on how
results are told to be corrected before a release; this record amends ADR-0064 points 2 and 4 and
ADR-0041's rule for the tab a trace opens on).

## Context
Independent review 5 (2026-12-19) found results that were right but read wrong:

- **Colonial Pipeline, forward.** The headline opened "99.92% was not followed further. Of that,
  84.92% … stopped at an address labelled … the FBI's 'Subject Address'". The trace did what the
  example promised (it reached the address the FBI seized from), but a newcomer read the first six
  words as a failure, and the bar under it was one grey block "Not followed" (designer M2).
- **SDNY, Tron, backward.** The headline led with a truncated unlabelled address ("Most of the
  funds passed through TGkNWvrC…pLaUui"), while the labelled defendant address the funds passed
  through stood third in a list (investigator 5).
- **Exchange 10, Ethereum.** Every Story step read "Defendant property, United States v. 280
  Virtual Currency Accounts (D.D.C. 1:20-cv-02396) → Defendant property, United States v. 280 …":
  two addresses with one label could not be told apart (designer M1).
- **Colonial, backward.** "12 transfers back to this end" interleaved a 0.19 BTC side route and the
  63.69 BTC main route in one numbered list; the dates went back and forth (investigator 4).
- **Numbers that did not agree** (first-time user m6): the services headline said 87.60% where the
  results panel said "Unidentified service 84.26%" (the rest a DEX); the graph and 3D named the
  start "1,995.64 USDT" where everything else said 2,000; a report's cover said "up to 1 hop" for a
  lead its details called "Hops 2"; the Route map said 16.90% above a heading that said 10.00%.
- **A new trace opened on the last tab used** (Route), not the Story (first-time user m4).

## Decision
All of it is display only: no rule of TRACING.md, no lead, amount, label or claim changes.

1. **The labelled stop leads inside "not followed" (amends ADR-0064 point 2).** Where the largest
   group of ends is "not followed" and a labelled stop is at least half of it, the headline says
   the labelled stop first, still as a label and with what stopped the trace there: "84.92% reached
   an address labelled '…' (ransomware; a label, not a finding), where the trace stopped: it reached
   its hop limit of 3 hops." The whole group follows as "In all, 99.92% was not followed further, at
   2 places (…)". The short form on screen is the same two points. For a labelled stop in a group of
   services found by behaviour, ADR-0064 stands: that label is a possibility ("possibly Gemini"), so
   it is never said before what the trace found.
2. **That stop is its own bar.** The Story's short answer and the reports' bars show the labelled
   stop as a bar of its own ("Stopped at an address labelled '…' (not followed further)"), in the
   colour of its label's kind with the label's category in words beside it, then the rest of the
   group ("Not followed to its end, at other places"). The bars and the headline say the same, in
   the same order, and add up to the same total.
3. **A labelled address a backward trace passed through is said first (amends ADR-0064 point 4).**
   "72.00% passed through an address labelled '…' (TGuqbYqJ…Qkgdyf; a label, not a finding)." The
   other addresses the funds passed through follow, as before.
4. **The services group in the results panel's terms.** Where some of the services group is named
   (by a label, or by what the trace identified) and some found by behaviour alone, the headline
   gives each part its share: "87.60% reached services other than exchanges: 84.26% at wallets that
   behave like a service, which no label names, and 3.34% at services a label names or the trace
   identified (decentralised exchange (DEX) 3.34%)". The panel's "Unidentified service 84.26%" is
   then a number the headline states. "Services that are not known exchanges: wallets a label names
   as a service, or that behave like one" (read three times by the first-time user) is gone.
5. **Names for lines** (`lib/names.ts`). A court caption ("Defendant property, United States v. …
   (court and docket)") is its first words in a line with little room (a Story step's line, a graph
   caption, the Route table, the river's ends), the whole caption a click away (the step's sentence,
   the details panel, the reports). Where two different addresses in one trace carry the same name,
   each gets its short address in those lines: "Defendant property 0x8bb6…1fc5 → Defendant property
   0x742b…4ca9". The label is not changed: the reports and the details print it whole.
6. **One way per numbered list** (`routeWays` in `lib/story.ts`). The Story tells a lead's route as
   ways: the main way first (of the ways from where the funds started to where they ended, the one
   that carried the most at its narrowest step), then the other ways, each its own numbered list,
   folded under "Another route to this end". Within a way, transfers are in the order they were
   made. Every transfer of the route table is in exactly one way (a test says so); the Route table
   still lists them all.
7. **Numbers that agree.** The start point of the graph and the 3D view is captioned with the traced
   amount (the start received it; what moved on from it is less by the small branches and fees,
   which the accounting lists). A report's "up to N hops" counts as a lead's hops do: the most of
   any lead or transfer. The Route map names the share of a point where several leads end, and the
   Route heading says so beside the chosen lead's own share. Where a Bitcoin service was found by
   the transaction that swept it, the details say when the funds arrived and when the sweep was.
8. **A new trace opens on the Story at the Standard level (amends ADR-0041 point 10).** The tab
   chosen last is still kept at the Advanced level, where an investigator works on the graph; at
   the Standard level a newly run trace always starts with its answer. A trace's own kept screen
   state (history, a case) still wins.
9. **Details for page one** (review 5, m7: "the report does not say who the victim is"). The person
   making a report may give a name (victim or complainant), a reference, their own address the
   funds left from and what happened, in "Details for page one…" of a trace's Export menu or step
   3 of a case's "Report…". Every report (full, short, case; PDF, HTML, Excel, and the bundle's PDF)
   prints them right after its cover as "About this report", in the person's words, with the line
   that ChainTrail checked none of it and that the trace does not rest on it. In a case they are
   kept in `case.json` (`CaseFile::about`), and the activity log says only that they changed,
   never what they are; for a trace outside a case they are kept until ChainTrail closes, and go
   with it into a case that has none when it is saved. They are never sent anywhere. `case.json`
   becomes version 3 only for a case that holds them (`written_version`): an older ChainTrail would
   drop them when it rewrote the case, so it refuses such a case; every other case stays version 2
   and still opens there.
10. **Less for a report's reader to wade through** (review 5, m8; amends ADR-0058 point 4). The picture
    of the 3D view is in a report only when chosen ("Add a picture of the 3D view to reports", in a
    trace's Export menu and under a case report's parts; a preference of the window, off unless
    chosen): it added a page and stated nothing the graph does not. A one-trace report says in one
    line how many label packs it was made with and that each pack's id and digest is in the JSON
    export and the evidence bundle (the record keeps the combined digest); a case report still lists
    them, a part that can be left out (since ADR-0067, both list them in a table in the report's
    appendix, a case report there only). The Export menu offers the short report first, "to hand over".
11. **A finding in the writer's own words** (review 5, m10: "the finding form is written for
    analysts"). At the Standard level "New finding" asks for a title, "What happened, in your words"
    and which of the case's saved traces to attach; "All fields" opens the analyst's form (assessment,
    confidence, limitations, open questions, any record) with what was typed kept. The Advanced level,
    and a finding that holds anything in those fields, open the analyst's form, so nothing written is
    out of sight. What is saved is the same either way (the account is the finding's observation). A
    finding with nothing in the analyst's fields is shown on the case page and printed in a case
    report as "What happened: the account of the person who wrote this finding, in their words; not
    checked by ChainTrail", never as "the investigator's summary of the records"
    (`lib/findingForm.ts`).

## Consequences
- The recorded demo traces read differently; their tests (`story.test.ts`, `names.test.ts`) state
  the new wording, one test per finding of the review.
- Reports print the same headline and bars (`reportParts.ts`), so they change with them.
- A labelled stop under half of "not followed" is still said after the group, as ADR-0064 says.

## Addendum (2026-12-22): the address and the account belong to one payment
Point 9 kept all four details with the case, so in a case of two payments the first one's address and
account of what happened were printed on page one of the second one's report. The cause: "for the
trace on screen" was decided outside a case and never inside one. Now:
- the name and the reference stay the case's (`CaseFile::about`); the own address and what happened
  are the saved trace's (`CaseTraceEntry::about`, set by `case_update_trace`). `case.json` is version 5
  only for a case with such a trace;
- a trace's report prints its own only (`savedAbout`). What an older case holds for all its traces is
  printed on the case report's first page as before, by no single trace's report, and offered in the
  form only where the case holds one trace;
- a case report prints each payment's own under its answer;
- "Report to hand over" asks before the first report of a saved trace whose payment nothing is said
  about yet, even where the case has a name;
- the form says when the own address does not read as one of the traced chain (its shape alone; it
  can be kept anyway).

## Addendum (2026-12-23): whose name it is

A form opened with the name and reference of the last report says so and clears both on one press. JSON and CSV files saved in
the demo say inside that they are not a real trace.

## Addendum (2026-12-26): the text to hand over
The letter for a service writes each amount to the last digit, and never "my payment": a report is handed over by whoever makes it. The
form for page one offers the payment's own sender as the own address, and says how many notes were written and that they are printed only
when ticked; the case report says the same.
