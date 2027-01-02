# Architecture decision records

One file per significant decision: context, decision, consequences. A record is history: supersede it with a new record
instead of editing it. 0069 and 0071 were skipped. Records on where names come from (0008, 0044, 0052, 0063, 0078, 0091,
0101 to 0103, 0106, 0107, 0109 to 0112, 0135, 0137, 0168, 0169) are kept with the project's own records (0171).

**New record:** the next free number (AGENTS.md), and one line here, at most about 15 words. The detail stays in the record.

## Start with these ten

- [0001](0001-standalone-zero-cost.md): no server and no cost: what every other choice has to fit
- [0004](0004-on-demand-analysis.md): why a trace fetches as it goes and keeps no copy of a chain
- [0005](0005-claims-model.md): why every statement is a fact, an inference or an attribution
- [0015](0015-accuracy-standard.md): how facts are checked, and why nothing is released without the gate
- [0035](0035-short-traces-and-error-rates.md): how often the inferences are wrong, and how that is measured
- [0023](0023-alchemy-reads-infura-verifies.md): which source is read and which one checks it
- [0012](0012-account-tracing.md): how a trace works on Ethereum and Tron
- [0046](0046-bitcoin-certain-lower-bound.md): when an amount is certain and when it is a share
- [0170](0170-names-never-say-where-they-come-from.md): what a name in the app says, and what it leaves out
- [0036](0036-investigation-workspace.md): how the screens are arranged around an investigation

## All of them

Accepted unless the line says otherwise.

| # | Decision |
|---|---|
| [0001](0001-standalone-zero-cost.md) | Standalone desktop app with zero running cost |
| [0002](0002-rust-tauri-react.md) | Rust core, Tauri 2 shell, React and TypeScript UI |
| [0003](0003-initial-coverage.md) | First chains: Bitcoin, Ethereum, Tron |
| [0004](0004-on-demand-analysis.md) | Data fetched on demand, analysed on the user's computer |
| [0005](0005-claims-model.md) | Facts, inferences and attributions are separate kinds of claim |
| [0006](0006-license.md) | Apache-2.0 licence (to revisit before outside contributions) |
| [0007](0007-dependency-licences.md) | Permissive dependency licences only |
| [0009](0009-mpl-in-desktop-shell.md) | MPL-2.0 allowed for unmodified dependencies of the desktop shell |
| [0010](0010-app-architecture.md) | One service, two front doors: the desktop app and a local browser mode |
| [0011](0011-graph-display-layer.md) | The drawn graph is a readable view of the trace, never a different trace |
| [0012](0012-account-tracing.md) | Tracing on account chains (Ethereum, Tron) |
| [0013](0013-case-files.md) | Case files, kept on the user's computer with what each trace used |
| [0014](0014-pdf-report.md) | PDF reports made from the same model as the screen |
| [0015](0015-accuracy-standard.md) | Accuracy standard: facts verified independently, inferences measured, releases gated |
| [0016](0016-verification-in-the-app.md) | "Verify facts" in the app; the evidence kept with saved traces |
| [0017](0017-etherscan-histories.md) | Ethereum histories from Etherscan (replaced by 0018) |
| [0018](0018-etherscan-only-ethereum.md) | Ethereum from Etherscan only (replaced by 0023) |
| [0019](0019-alchemy-second-source.md) | Alchemy as Ethereum's second source; Blockscout removed (roles changed by 0023) |
| [0020](0020-optional-tron-keys.md) | Optional TronGrid and Tronscan keys |
| [0021](0021-weth-wraps-as-moves.md) | WETH wraps and unwraps read as moves to and from the WETH contract |
| [0022](0022-etherscan-terms.md) | Living with Etherscan's API terms (moot since 0023) |
| [0023](0023-alchemy-reads-infura-verifies.md) | Ethereum read from Alchemy and verified against Infura; Etherscan removed |
| [0024](0024-sourcify-names-infura-counts.md) | Contract and method names from Sourcify; activity counts checked by Infura's nonce |
| [0025](0025-bridge-deposits.md) | Bridge deposits read from the bridge's own events (OP Stack, Arbitrum, Polygon PoS) |
| [0026](0026-rollups.md) | Arbitrum One, OP Mainnet and Base; ether the source does not list is never guessed |
| [0027](0027-rollup-withdrawals.md) | Ether withdrawals from the rollups followed to their finalization on Ethereum |
| [0028](0028-more-bridge-deposits.md) | Deposits into Scroll, Linea, Starknet and Ronin, and Arbitrum's retryable tickets |
| [0029](0029-replaced-blocks.md) | Rows left over from blocks the network replaced are settled from the chain |
| [0030](0030-zksync-deposits.md) | Deposits into the ZKsync chains, the chain named by its id |
| [0031](0031-records-without-a-depositor.md) | Bridge records that do not name the depositor (Hop) |
| [0032](0032-synapse-deposits.md) | Synapse deposits, only under implementations whose source was checked |
| [0033](0033-wormhole-deposits.md) | Wormhole token bridge deposits |
| [0034](0034-release-pipeline.md) | Release pipeline: CI and the live accuracy gate on the released commit |
| [0035](0035-short-traces-and-error-rates.md) | The short-trace set and the measured error rates |
| [0036](0036-investigation-workspace.md) | Investigation workspace: what was taken from the owner's UX specification |
| [0037](0037-excel-export.md) | Excel export by our own small writer, amounts as exact text |
| [0038](0038-change-detection-signals.md) | Two new change-detection signals measured, neither adopted |
| [0039](0039-trc10-sales-and-bancor-exchanges.md) | TRX paid at TRC-10 token sales traced; Bancor exchange movements stated |
| [0040](0040-accuracy-in-the-app.md) | Error rates and facts checks shown in the app and in reports |
| [0041](0041-story-view.md) | The Story: a trace in plain words |
| [0042](0042-first-run-without-a-setup-wall.md) | First run without a setup wall: a key is asked for where it is needed |
| [0043](0043-3d-view.md) | A 3D view (its scenes replaced by 0054) |
| [0045](0045-bitcoin-deposit-forwarding.md) | Bitcoin: a trace stops at an address that behaves like an exchange's deposit address |
| [0046](0046-bitcoin-certain-lower-bound.md) | Bitcoin: the part of an amount that is certain whatever the allocation rule |
| [0047](0047-reports-open-with-the-answer.md) | Reports open with the answer |
| [0048](0048-first-time-user-trace-page.md) | A trace page a first-time user can act on |
| [0049](0049-ui-contract-check.md) | The UI's types are checked against the Rust types by a test |
| [0050](0050-own-withdrawal-as-label-seed.md) | A user's own exchange withdrawal as the source of a label |
| [0051](0051-issuer-freezes-as-facts.md) | Issuer freeze lists read as facts from the token contract |
| [0053](0053-deposit-collectors-and-fee-payers.md) | Account deposit addresses, their collectors and fee payers |
| [0054](0054-deep-orbit.md) | Deep Orbit, the one 3D scene |
| [0055](0055-answer-first-details-on-click.md) | Less text on screen: answer first, details on click |
| [0056](0056-stream-and-transit.md) | The River drawn as a stream; a map of the routes on the Route tab |
| [0057](0057-replay-imported-traces.md) | An imported trace is replayed here before its mark is cleared |
| [0058](0058-report-design.md) | Reports that read like a finished document, with the graph as a picture |
| [0059](0059-look-alike-addresses.md) | Look-alike addresses (address poisoning) named |
| [0060](0060-evidence-bundle.md) | The evidence bundle: one ZIP with report, facts, requests and checksums |
| [0061](0061-short-report.md) | A short report beside the full one |
| [0062](0062-built-in-address-sets.md) | Large address lists are built in, never optional downloads |
| [0064](0064-headline-names-the-main-end.md) | The headline names the main end |
| [0065](0065-theme-choice-and-night-look.md) | A theme choice; the version check only on a press |
| [0066](0066-busy-wallet-at-the-start.md) | A start address that is itself a busy wallet is said first |
| [0067](0067-calmer-results-screen.md) | A calmer results screen |
| [0068](0068-telling-correct-results.md) | Correct results told better; details for a report's first page |
| [0070](0070-local-server-and-saved-files-hardened.md) | The local server and saved files hardened; SECURITY.md |
| [0072](0072-evidence-answers-and-timestamp.md) | Optional in the evidence bundle: answers as received, and a timestamp |
| [0073](0073-graph-workspace.md) | A workspace on the graph and the 3D view: hide, light and mark, with undo |
| [0074](0074-follow-from-here.md) | "Follow from here": the next trace on the same graph |
| [0075](0075-snips.md) | Snips: a picture of a view kept for the reports |
| [0076](0076-first-person-3d.md) | A first-person view in 3D |
| [0077](0077-past-a-service.md) | Past a service, a payment is the service's own |
| [0079](0079-inference-rules-under-mutation-testing.md) | The inference rules under mutation testing |
| [0080](0080-the-answer-in-one-vocabulary.md) | The answer in one vocabulary |
| [0081](0081-the-payment-not-the-change.md) | Trace the payment, not the change |
| [0082](0082-the-shell-stays-the-answer-shows.md) | The shell never scrolls as a whole; the graph opens on the answer |
| [0083](0083-a-label-travels-with-its-caution.md) | A label travels with its caution |
| [0084](0084-the-freeze-route-said-where-it-helps.md) | The freeze route said where it can help |
| [0085](0085-a-calmer-screen.md) | A calmer screen, second round |
| [0086](0086-where-the-labels-run-out.md) | Where the labels run out, say how to find the name |
| [0087](0087-address-sets-stored-compactly.md) | Address sets stored compactly |
| [0088](0088-checks-that-hold-and-whole-follow-ups.md) | Checks that hold: histories, sums of saved results, follow-ups of a whole lead |
| [0089](0089-the-victims-answer-and-the-report-to-hand-over.md) | The answer in the person's own money, and one report to hand over |
| [0090](0090-hidden-details-and-imported-text.md) | Pictures without hidden details; imported text checked |
| [0092](0092-address-sets-in-a-data-file.md) | The address sets in one data file installed with the program |
| [0093](0093-tron-checks-by-the-list.md) | "Verify facts" on busy Tron traces; the check's time; the quick check |
| [0094](0094-wider-mutation-testing-and-the-engines-state.md) | Mutation testing widened to checker, parsers, labels and UI |
| [0095](0095-a-trace-from-several-starts.md) | One trace from several starts, with one accounting |
| [0096](0096-change-detection-measured-on-wbtc-requests.md) | Change detection and Tron deposit addresses measured against independent truth |
| [0097](0097-two-ai-agents-on-one-repository.md) | Two AI agents on one repository |
| [0098](0098-possibly-a-services-payout-chain.md) | Possibly a service's payout chain on Bitcoin (always Low) |
| [0099](0099-ends-past-a-possible-payout-chain-counted-apart.md) | The ends past a possible payout chain are counted apart |
| [0100](0100-possibly-an-address-at-a-named-exchange.md) | "Possibly an address at" a named exchange (always Low) |
| [0104](0104-swaps-across-chains.md) | A payment into THORChain followed to the other chain |
| [0105](0105-a-start-address-in-a-named-services-sweep.md) | A start address in a named service's own sweep ends the trace there |
| [0108](0108-macos-tests-after-the-merge.md) | The macOS tests run on `main` after each merge |
| [0113](0113-reading-ahead-on-bitcoin-traces.md) | Bitcoin answers asked for ahead; the second source after five seconds |
| [0114](0114-reading-past-a-busy-address-paid-is-asked-for.md) | An address with too long a history stops the trace; reading on is a button |
| [0115](0115-are-these-wallets-connected.md) | "Are these wallets connected?" on Bitcoin |
| [0116](0116-the-graph-opens-on-its-main-route.md) | The graph opens on its main route, straight across |
| [0117](0117-usdc-moved-by-circles-cctp.md) | USDC through Circle's CCTP followed to the other chain |
| [0118](0118-tron-traces-in-fewer-requests-and-faults-kept-apart.md) | Fewer Tron requests; a fault ends only its own command |
| [0119](0119-a-coins-spend-from-the-page-already-read.md) | A Bitcoin spend taken from the address page already read |
| [0120](0120-a-wallet-and-its-change.md) | Wallets linked by the change of their payments, by a score card |
| [0121](0121-one-key-behind-two-tron-accounts.md) | Wallets compared on Ethereum and Tron: one key, first ether |
| [0122](0122-both-bitcoin-sources-serve-the-proofs-of-a-check.md) | A Bitcoin check asks both sources side by side |
| [0123](0123-the-change-card-in-the-traces.md) | The change score card in Bitcoin traces |
| [0124](0124-an-addresss-page-in-three-reads.md) | An account address page read in three parts |
| [0125](0125-swaps-through-near-intents.md) | A payment into NEAR Intents followed to the other chain |
| [0126](0126-red-means-something-is-broken.md) | One Rust version for every machine |
| [0127](0127-an-ethereum-deposit-contract-is-named-by-its-code.md) | Deposit contracts known by their code |
| [0128](0128-sideshifts-public-swaps-are-saved.md) | SideShift's public list of swaps saved by a job |
| [0129](0129-suggest-a-name.md) | "Suggest a name" at an end nobody names |
| [0130](0130-weekly-label-file.md) | New labels once a week, as one signed file |
| [0131](0131-daily-jobs-and-replies.md) | Daily live checks, watched schedules and locks, checked replies |
| [0132](0132-a-bitcoin-address-is-named-by-a-companys-key.md) | A Bitcoin address named by a company's key in its script |
| [0133](0133-one-key-names-its-addresses-on-every-chain.md) | One key on several chains carries its name across |
| [0134](0134-the-payout-of-a-swap-service-possibly-made-for-a-payment.md) | The payout of FixedFloat or SideShift possibly made for a payment |
| [0136](0136-what-is-new-changed-and-gone.md) | What changed between two versions, read from their code |
| [0138](0138-a-busy-wallet-is-not-called-a-service.md) | "Busy wallet, owner unknown" is not counted as a service |
| [0139](0139-a-coin-spent-by-a-services-wallet-ends-there.md) | A coin spent with a labelled address that is paid back was that wallet's |
| [0140](0140-an-address-spent-with-a-services-address-is-in-its-wallet.md) | Forward, an address spent together with a labelled one is in that wallet |
| [0141](0141-the-answer-opens-with-the-labelled-address-the-money-went-through.md) | The labelled address most of the money went through opens the answer |
| [0142](0142-full-control-over-a-tron-account.md) | One Tron account that alone controls another, stated as a fact |
| [0143](0143-a-payment-into-sideshift-is-looked-up-in-its-own-list.md) | A payment into SideShift looked up in the service's own list |
| [0144](0144-a-round-share-of-a-crimes-money-is-not-called-change-alone.md) | A round share of a crime's money may be two parties' shares |
| [0145](0145-one-end-before-a-sum-of-scraps.md) | A single large end before a sum of small branches |
| [0146](0146-find-and-filter-beside-the-graph.md) | "Find and filter", and several points at once |
| [0147](0147-a-payment-through-bridgers-is-followed-by-its-own-note.md) | A payment through Bridgers followed both ways by its note |
| [0148](0148-a-swap-networks-vault-is-told-by-its-own-notes.md) | A swap network's vault known by the notes in its payments |
| [0149](0149-a-wallet-is-known-by-where-its-change-comes-back.md) | A company's payment known by where its change comes back |
| [0150](0150-an-end-named-by-who-pays-its-fees.md) | Possibly a deposit address, by who pays its fees (Tron) |
| [0151](0151-linked-companies-are-said-beside-the-name.md) | Companies that have to do with each other are said beside a name |
| [0152](0152-a-swap-of-several-assets-is-shared-by-worth.md) | A swap that pays back several assets is shared by worth |
| [0153](0153-one-list-of-what-to-do.md) | The Story says what to do once |
| [0154](0154-names-are-measured-over-whole-traces.md) | The names measured over whole traces |
| [0155](0155-a-look-up-is-seen-working-and-a-name-is-given-as-its-source-gives-it.md) | A look-up seen working; short, cleaned names |
| [0156](0156-a-wallet-that-pays-many-people-in-batches.md) | A wallet that pays many people in small batches |
| [0157](0157-every-installer-is-opened-before-a-release.md) | Every installer is installed and opened before a release |
| [0158](0158-an-address-past-the-limit-read-in-part.md) | An address read only in part is followed where the money had left it |
| [0159](0159-a-deposit-address-is-named-by-what-is-spent-with-it.md) | Bitcoin deposit addresses named in more cases |
| [0160](0160-a-check-ends-and-a-first-one-takes-a-minute.md) | A check ends when a source goes quiet; a first check takes a minute |
| [0161](0161-who-holds-the-money-now.md) | Who holds the money after a swap; one numbering of steps |
| [0162](0162-a-start-address-spent-in-a-services-payment.md) | A payment to an exchange's deposit address ends there, also in an ordinary spend |
| [0163](0163-an-answer-that-names-nobody-and-a-swapped-coin.md) | A short answer where nobody is named; "Swapped" |
| [0164](0164-what-a-payment-was-worth.md) | What a payment was worth in dollars, as an estimate |
| [0165](0165-a-listed-persons-deposit-address-ends-a-trace.md) | A sanctioned person's deposit address ends at the service |
| [0166](0166-one-rule-for-the-name-and-the-route.md) | One rule for an answer's name and route |
| [0167](0167-answer-and-next-step.md) | The answer page: the answer and the next step |
| [0170](0170-names-never-say-where-they-come-from.md) | A name never says where it comes from |
| [0171](0171-where-names-come-from-is-kept-apart.md) | Where names come from is kept apart, in the project's own records |
| [0172](0172-api-keys-in-the-system-keychain.md) | API keys in the operating system's keychain |
| [0173](0173-a-sweep-of-ether-may-leave-an-exact-reserve.md) | A sweep of ether may leave an exact round sum for later fees |
| [0174](0174-a-transaction-read-whole-is-checked-whole.md) | "Verify facts" checks a transaction the trace read whole for every move in it |
| [0175](0175-each-transfer-is-matched-once.md) | Each transfer and each bridge record is matched once |
| [0176](0176-an-outside-reviewer-reads-code-first.md) | An outside reviewer reads code before it merges |
| [0177](0177-a-payment-into-bridgers-on-tron-is-followed-by-its-order.md) | A payment into Bridgers on Tron followed by the order it writes |
| [0178](0178-the-apps-own-limits-give-way-where-they-held-results-back.md) | The app's own limits give way where they held results back |
| [0179](0179-tron-without-tronscan.md) | Tron is read and checked without Tronscan |
| [0180](0180-a-payment-through-relay-is-followed-by-its-number.md) | A payment through Relay followed by the number both chains carry |
| [0181](0181-a-wallet-is-named-by-where-its-change-went.md) | A Bitcoin wallet named by where its change went (Coinbase deposits) |
| [0183](0183-copilot-takes-its-jobs-by-itself.md) | Copilot takes its waiting jobs by itself |
| [0184](0184-behind-a-bridge-nobody-reads-the-payers-own-address.md) | Behind a bridge nobody reads: the payer's own address, as likely |
| [0185](0185-a-bitcoin-source-that-does-not-answer-is-given-up-soon.md) | A Bitcoin source that does not answer is given up soon, and Tron asked meanwhile |
| [0186](0186-route-river-and-3d-are-parked.md) | Route, River and 3D are parked; the Graph is the one picture |
| [0187](0187-two-more-bitcoin-sources.md) | Two more Bitcoin sources stand in, and a history may change source halfway |
| [0188](0188-one-calm-graph-picture-and-report.md) | One calm graph, a plain picture, shorter reports |
| [0189](0189-check-secondary-source.md) | "Verify facts" is "Check secondary source", at Advanced only |
| [0190](0190-an-address-without-a-name-is-worked-out-on-its-page.md) | An address without a name is worked out on its page, from its own payments |
| [0191](0191-long-reports-say-alike-things-once.md) | Reports give facts, without explanations, and say alike things once |
| [0192](0192-a-report-opens-with-one-sentence.md) | The report on one trace opens with its facts, a picture and who to ask |
| [0193](0193-blockscout-stands-in-for-alchemy-since-2024.md) | Blockscout stands in for Alchemy, for payments since January 2024 |
| [0194](0194-what-an-address-page-already-says-is-not-asked-again.md) | What an address's page already says is not asked again |
| [0195](0195-more-bitcoin-deposits-get-their-name.md) | More Bitcoin deposits get their name: a company with two gathering wallets, and a longer way home for the change |
| [0196](0196-a-companys-account-at-another-company-is-shown-as-one.md) | A company's account at another company is shown as one: "Nexo's account at Kraken" |
| [0197](0197-a-companys-own-wallet-is-worked-out-on-its-page.md) | A company's own wallet is worked out on its page too |
| [0198](0198-a-round-amount-tells-the-change.md) | A deposit paid straight on to one customer gets its company's name, where that customer is paid a round amount or the next payment has the same fee rate |
| [0199](0199-wallets-can-be-watched.md) | Wallets can be watched for money leaving, while the app is open |
| [0200](0200-advanced-adds-data-and-tools-not-words.md) | Advanced adds data and tools, not other words |
| [0201](0201-a-busy-deposit-address-gets-its-name.md) | A very busy deposit address gets its company's name from what is spent together with it |
| [0202](0202-nine-new-screens.md) | Nine screens drawn anew: one frame, the answer with a picture of its route, no tabs at Standard |
| [0203](0203-no-owner-is-said-first-and-the-graph-keeps-its-room.md) | An unknown owner is said first, a cut-off count is "at least", and names and the legend leave the graph's lines free |
