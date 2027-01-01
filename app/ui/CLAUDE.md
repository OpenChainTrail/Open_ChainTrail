# The interface: where things are

React and TypeScript, drawing what the Rust side returns; it works out no fact, verdict or amount of its own. `src/api/types.ts`
mirrors `crates/ct-service/src/views.rs`. The why is in the decision record of the number given. A new file worth finding gets a
row here; CI fails when a named file is gone.

At the Standard level the board shows <!-- tabs:standard -->Story and Graph<!-- /tabs -->, at Advanced <!-- tabs:advanced -->Story, Graph and Timeline<!-- /tabs -->
(Standard has no row of tabs: a button leads from the one to the other, `components/board/Tabs.tsx`, ADR-0202; `lib/boardView.ts`; the lists here are written by `tools/check_architecture.py --write`). Route, River and 3D are **parked**
(ADR-0186): `localStorage["chaintrail-parked-views"] = "1"` shows them, and `launchBrowser({ parked: true })` in a browser check.

## Rules for a screen
- Say what was found and what to do, in plain words: "This looks like a peel chain", "Likely ProBit exchange". Never how the app
  works or why it is right, at Advanced either (it adds data and tools); that is in the glossary and in the documents. A guess keeps its "likely" and its mark (ADR-0188).
- Answer first, details on a click: longer sentences go into a `<details className="fold">` (ADR-0055). Under
  the Story's answer a caution is one line; only records open, in "Details" as a `.story-more-part`.
- One name, one share and one set of words for an end everywhere: take them from `lib/leadNames.ts`, `lib/meaning.ts` and
  `lib/story.ts`, never word them again (ADR-0080, ADR-0166). A step is a "step" at both levels; "hop" only in
  files and the glossary (ADR-0200).
- Nothing on screen, in a report or an export says where a name comes from (`lib/quiet.ts`; `lib/noSources.test.ts` reads
  them all, ADR-0170).
- What only decorates (motion, lights, positions, icons) states nothing. Amber is a caution only, the route `--route`, a
  choice `--select` (`lib/colours.test.ts`, ADR-0082). Marks that carry meaning are 3:1 or more.
- The layout all pages share (width, headings, rows, one main button) is `styles/16-screens.css` (ADR-0202).
- Sizes are the steps `--text-xs` to `--text-xxl`. The parts of `styles.css` are `src/styles/NN-*.css`, in cascade order.
- The app never scrolls as a whole; a panel that scrolls is `position: relative` (ADR-0082).
- A mark that opens nothing is flat. A key handler gets its line in `lib/shortcuts.ts`; no bare character key outside
  the control that owns it.
- Long work starts through `lib/tasks.ts`, never around it, so it goes on when the page is left.
- A result is shown only under the request it was made for: `components/traceRun.ts`.
- The first load is near its size limit: a new page or a heavy part is loaded lazily.

## A trace's page

| Subject | Files | ADR |
|---|---|---|
| One model for Bitcoin and account traces | `lib/model.ts` | |
| The board and its parts | `components/TraceBoard.tsx`, `components/board/` (`viewState.ts` what is kept, `exports.ts` what each export saves, `fullScreen.ts`) | 0036 |
| The answer: headline, money, steps, short words, what is unknown | `lib/story.ts`, `lib/storyMoney.ts`, `lib/shortAnswer.ts`, `lib/onTheWay.ts`, `components/StoryView.tsx`, `components/story/` | 0041, 0064, 0141, 0163, 0167 |
| The picture of the route in the answer, upright where it has no room | `lib/routePicture.ts`, `components/story/Picture.tsx` | 0202 |
| What to do now, and what to copy (a new kind of end needs its words here) | `lib/nextSteps.ts`, `components/NextSteps.tsx`, `components/MainAction.tsx` | 0048, 0153 |
| Going on: further, to another chain, past a sweep, from a carried share | `lib/goOn.ts`, `lib/goesOn.ts`, `lib/carryOn.ts`, `lib/autoLook.ts`, `lib/carriedShare.test.ts` | 0077, 0089, 0104 |
| Several starts; which address was paid | `lib/starts.ts`, `lib/tickStarts.ts`, `components/MorePayments.tsx`, `components/ChangeWarning.tsx` | 0095, 0081 |
| Links and forms; asking before a trace that a link starts | `lib/route.ts`, `lib/btcForm.ts`, `lib/accountForm.ts`, `lib/formFold.ts`, `lib/linkIntent.ts` | |
| Names: confirmed or not, by key, by code, cautions, linked companies | `lib/namedBy.ts`, `lib/keyName.ts`, `lib/depositCode.ts`, `lib/labelNotes.ts`, `lib/links.ts`, `components/bits.tsx` | 0083, 0132, 0127, 0151 |
| Notes beside a trace, each a `lib` file with a component of the same name | `lib/busyStart.ts`, `lib/lookalike.ts`, `lib/paysInto.ts`, `lib/feePayer.ts`, `lib/payoutChain.ts`, `lib/payoutMatch.ts`, `lib/swaps.ts`, `lib/relay.ts`, `lib/ownAddress.ts`, `lib/swapPayees.ts` | 0066, 0059, 0100, 0150, 0098, 0134, 0104, 0180, 0184, 0161 |
| Freeze lists and the freeze route; worth in dollars | `lib/freezes.ts`, `lib/freezeRoute.ts`, `lib/freezeRead.ts`, `lib/worth.ts` | 0051, 0084, 0164 |
| "Check secondary source": state, words, progress | `lib/factCheck.ts`, `lib/verification.ts`, `components/CheckProgress.tsx`, `lib/nameOutsideCheck.ts` | 0093, 0160 |
| Rules, glossary, accuracy (numbers only from the generated `rules.json`, `errorRates.json`, `factChecks.json`) | `lib/rules.ts`, `components/RuleMethod.tsx`, `lib/glossary.ts`, `lib/accuracy.ts` | 0036, 0040, 0200 |

## The views

| Subject | Files | ADR |
|---|---|---|
| Graph: what is drawn, where points stand, captions, lines | `lib/graph.ts`, `lib/graphFit.ts`, `lib/mainRows.ts`, `lib/bundles.ts`, `lib/names.ts`, `lib/legend.ts`, `components/GraphCanvas.tsx`, `components/graph/` | 0011, 0116 |
| Hide, light, mark, gather, undo; the menu on a point | `lib/workspace.ts`, `lib/pointMenu.ts`, `components/PointBar.tsx` | 0073 |
| "Find and filter", several points at once | `lib/ends.ts`, `components/board/ends.tsx`, `components/board/several.ts` | 0146 |
| "Follow from here" | `lib/join.ts`, `lib/mainWay.ts` (the straight route through them), `lib/follow.ts`, `components/Follows.tsx` | 0074, 0186 |
| The list of a route's transfers (under the Story, or under the graph); bridges and swaps across chains | `lib/routeTable.ts`, `components/RouteView.tsx`, `lib/cross.ts` | 0186 |
| Parked: the Route map | `lib/transit.ts`, `components/TransitMap.tsx` | 0056, 0186 |
| Timeline; parked: River | `lib/timeline.ts`; `lib/river.ts` | 0056, 0067, 0085, 0186 |
| Parked: 3D: layout, first person, the stage | `lib/scene3d.ts`, `lib/firstPerson.ts`, `components/Scene3D.tsx`, `components/scene3d/` | 0054, 0076, 0186 |
| Theme, motion, layout | `lib/theme.ts`, `lib/motion.ts`, `lib/layout.ts` | 0065 |

## Reports and exports

| Subject | Files | ADR |
|---|---|---|
| The blocks every report is made of, finished by `finishReport` | `lib/report.ts`, `lib/reportParts.ts`, `lib/reportStyle.ts` | 0014, 0047, 0058 |
| The report on one trace (PDF, HTML): what it answers, its pages, its lists of payments | `lib/reportAnswer.ts`, `lib/reportPaper.ts`, `lib/reportEntries.ts` | 0192 |
| Two pages to hand over; the full one's numbered transactions; a case's first page | `lib/reportShort.ts`, `lib/reportPlaces.ts`, `lib/reportCase.ts`, `lib/handoverReport.ts` | 0061, 0089, 0167 |
| Writers (a new block kind needs all three, and its tag) | `lib/pdf.ts` with `lib/pdfTags.ts`, `lib/html.ts`, `lib/workbook.ts` with `lib/xlsx.ts` | 0014, 0037, 0085 |
| Graph and 3D as pictures | `lib/reportGraph.ts`, `lib/scenePicture.ts` | 0058, 0068 |
| Details for page one; the payment and the build a report names | `lib/reportAbout.ts`, `lib/reportPayment.ts`, `lib/madeWith.ts` | 0068 |
| Snips and pictures | `lib/snips.ts`, `lib/pictureClean.ts`, `lib/reportPictures.ts` | 0075, 0090 |
| Evidence bundle, timestamp | `lib/bundle.ts`, `lib/ots.ts` | 0060, 0072 |
| Case report: check, parts, data | `components/CaseReport.tsx`, `lib/caseChecks.ts`, `lib/caseReportData.ts` | 0036 |

## Other pages
- Cases: `components/CaseMemory.tsx`, `components/CaseRecords.tsx`, `lib/findingForm.ts`, `lib/findingDrop.ts`, `lib/drafts.ts` (typed text
  kept until it is saved), `lib/imported.ts` (the mark on an imported trace), `lib/savedTitle.ts`.
- "Are these wallets connected?": `views/ConnectView.tsx`, `lib/connect.ts` (ADR-0115).
- Address and transaction pages: `views/AddressView.tsx` with `lib/addressPage.ts`, `views/TxView.tsx`, `views/AccountTxView.tsx` with
  `lib/txStarts.ts`; the head of an address `components/AddressHead.tsx`, a transaction drawn `components/PaymentFlow.tsx`. A look-up: `lib/lookingUp.ts`, `lib/pasteHint.ts`, `lib/otherChains.ts`, `lib/secretWords.ts` (a recovery
  phrase is taken out at once).
- Watched wallets (button, start page, notice): `lib/watch.ts`, `components/Watch.tsx`, `components/WatchedWallets.tsx` (ADR-0199).
- Settings: `lib/privacy.ts` is the one list of hosts per action; `components/KeySetup.tsx`, `components/Keychain.tsx`,
  `lib/labelUpdate.ts`.

## The demo and the tests
`http://localhost:5173/?mock=1` runs on `fixtures/`: real answers, except `synthetic-*.json` (written by tests, see
[crates/CLAUDE.md](../../crates/CLAUDE.md#commands)). `fixtures/earlier/` keeps older recordings for shapes the new ones no longer
show. Switches, added to the address: `&delay=5000` slow work, `&ask=1` ask before a link traces, `&carry=1`, `&sweep=1`, `&late=1`,
`&lookup=<ms>`, `&busy=stopped`, `&keychain=locked|none`, `&damaged=1`, `&watch=moved`, `&labels=first|failed|newer|version|off|served|none`.

`npm run e2e` runs `e2e/*.e2e.mjs` on the build; every script runs to its end and the failed ones are named last.
`CT_E2E_BROWSER=<path>` picks a browser, `CT_E2E_PORT_SHIFT=<n>` lets two checkouts run at once, `CT_E2E_PDF_DIR=<folder>` keeps the
reports made (read them with `pdftotext`, `pdftoppm` or `openpyxl`). `.oxlintrc.json` says which lint rules are off and why.
