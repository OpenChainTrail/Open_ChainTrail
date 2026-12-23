# 0079: The inference rules under mutation testing, a version check that sees pre-releases, and four small fixes

**Status:** Accepted (2026-12-19)

## Context
Planting small bugs one at a time and running the tests showed two kinds of gap.

- **The inference rules were tested less hard than the fact checker.** Earlier rounds closed
  every gap found by planting bugs in `ct-verify/src`. In the CoinJoin rules (`ct-heuristics`,
  `btc/coinjoin.rs`) the condition "inputs from 2 or more addresses" of the Whirlpool-style,
  chip-split and generic kinds could each be deleted with every test passing: the heuristics' and
  the engine's tests, the blind reference comparison (`tests/reference_btc.rs`, also over 10,000
  graphs, since no generated transaction paid equal outputs from inputs at one address), the
  short-trace set and the error-rate corpus. TRACING.md §3.3 states the condition for all three; it
  is what keeps one wallet paying equal amounts from being called a mix, and the Whirlpool-style
  kind answers High. In the Bitcoin fact checker the 3-block tip margin could be dropped from one of
  its four places (a transaction read unconfirmed and confirmed since, against a recorded tip):
  "Verify facts" and the release gate would then call a transaction that confirmed while the trace
  ran wrong.
- **Smaller faults.** The version check (ADR-0065 point 4) asked GitHub for `/releases/latest`,
  which leaves pre-releases out, and every release is one (ADR-0034), so it always said no version
  was published. A case file with one wrong-typed field of 20 MiB froze the page for minutes:
  serde copies the value into its message and the message went to the page whole. Any website
  could tell that `chaintrail serve` runs from whether a `no-cors` request to its port succeeds.
  A label the user removed stayed on disk in `user.toml.bak`, and "Forget my data" did not say that
  it keeps the user's own labels.

## Decision
1. **Each condition a test that fails without it.** Unit tests for the three CoinJoin kinds: the
   round with inputs from two addresses matches, the same round from one address matches none, also
   on real rounds (JoinMarket, Wasabi 1.x, a chip split) with every input moved to one address. One
   checker test walks all four places of the tip margin from 4 blocks under the tip to 1 above,
   with the numbers written out, so dropping the margin anywhere or changing it fails.
2. **The reference sees the condition.** A 14th boundary mode (`one_address` in
   `reference_btc/boundaries.rs`) builds each of the three kinds with every other rule met and the
   inputs at one address, at two, or each at its own, and three mutations let one address be
   enough. The reference's reading of §3.3 is unchanged; the mode and the mutations were written by
   a session that had read the engine, so they test the comparison, not the reading
   (`DISAGREEMENTS.md`).
3. **Mutation testing every week.** `.github/workflows/mutants.yml` runs cargo-mutants on
   `ct-heuristics` and on `ct-trace`'s Bitcoin and account engines, in parts that run side by side,
   on Sundays and from the Actions tab, never on a push or a pull request (it takes hours, and a
   surviving mutant is something to read, not a failed check). Each part's `mutants.out` is kept 30
   days as an artifact and the run's summary lists the missed mutants. Only the mutated crate's own
   tests run, so a missed mutant may be caught elsewhere (the engine's tests, the reference
   comparison): it is planted by hand against those first; a real gap gets a test written to fail
   without the condition. Actions are pinned by commit, as in the other workflows; the
   cargo-mutants version is pinned in the workflow.
4. **The version check reads the release list.** One request, still only on the button:
   `/releases?per_page=30`. The newest is the highest published version that is not a draft,
   pre-release or not; an entry without a publication time or with a tag this version cannot read
   is passed over; an empty list is "none published"; a 404 for the list is an error, never "none
   published". The answer says when the newest is marked a pre-release (`UpdateView::prerelease`).
   ADR-0065 point 4's rules all hold.
5. **A parser's words are short.** At most 200 characters of a parser's message reach the user,
   its start and its end (where serde names the line and column): `short_reason` in ct-service's
   `error.rs`, used wherever a parser's words go into a message (case import, saved traces and case
   files, a trace's request and result when saved, the evidence record, the server's "bad
   request"). The page also cuts any message over 1,000 characters where it comes in, far above the
   longest the app writes (`lib/errorText.ts`).
6. **No other site may read the server's answers.** `chaintrail serve` sends
   `Cross-Origin-Resource-Policy: same-origin` on every answer, refusals included, beside its other
   headers.
7. **A removed label is gone.** The user's own label pack is written without a `.bak` copy of the
   version before (as the settings file is), and a copy an earlier version left goes at the next
   change. "Forget my data" keeps the user's own labels, as it keeps case files, and Settings,
   PRIVACY.md and the README now say so and where to remove one.

## Consequences
- The weekly run costs CI time only (free for a public repository), and its results need someone
  to read them; no list of known survivors is kept in the repository yet. Once the first runs are
  read, such a list (that may only shrink) can be added.
- The release list in the version check's tests is written in the shape of GitHub's documented
  answer, not recorded: the tests make no request. Replace it with a recorded answer when one can
  be made.
- (Changed on 2026-12-22, ADR-0013: no copy is kept.) Case files keep their `case.json.bak` (what a damaged case can be rebuilt from by hand), so a
  deleted note or finding stays in it until the next save; Cross-Origin-Opener-Policy was not
  added. Both are left for a later change.
- A message the app writes longer than 1,000 characters would be cut on the page; none is today.

## Addendum (2026-12-23): the missed ones reach somebody
The weekly run listed what it missed on each job's summary page and kept it as an artifact for 30 days;
nothing told anybody, and two gaps in the fact checker's own account checks stayed open. The run's last
job (`tools/report_mutants.py`) now keeps one issue labelled `agents`: what is new since the last run
first, then all of them, rewritten each week and closed when none is left. A part that left no result is
said, never counted as clean.
