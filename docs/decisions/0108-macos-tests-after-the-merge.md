# 0108: The macOS tests run after the merge

**Status:** Accepted (2026-12-22, the owner's decision)

## Context
Every pull request needed the tests to pass on Linux, Windows and macOS before it could merge. GitHub's
free macOS machines are often all taken: a job then waits up to an hour, ends "not acquired by Runner"
and shows as cancelled, and the pull request stays blocked with nothing wrong in it. On 2026-12-22 five
finished pull requests waited for hours this way, some on their fifth attempt.

## Decision
1. **On a pull request the macOS job is skipped**, which GitHub counts as passed. Linux, Windows and the
   other required checks are as before. A change that is about the Mac can ask for the job on its branch
   ("Run workflow" on CI, with the macOS box ticked).
2. **On `main` it runs after every merge**, the weekly label merge included.
3. **A small job watches it** (`mac-check.yml`, `tools/watch_mac_check.py`), when a CI run on `main` ends and every
   hour (GitHub started none of the first four hourly runs, so the hour alone is not enough). No machine free: the tests
   are started again on the newest commit, which holds the earlier ones' changes. Failed, or not run for
   12 hours: one issue labelled `agents` says so, and closes once they pass. A failure is never retried
   by it, and a run a person stopped is left alone.
4. **A release still needs them.** `release.yml` asks for a CI run of the push to `main` that passed on the
   exact commit, and now also for the macOS job inside it by name, so a skipped one can never count.

## Consequences
- A fault only the Mac shows is found after the merge, not before. `main` can then hold it until the fix.
  It cannot reach a release.
- A release may wait for a Mac. The watching job starts the tests again only on the newest commit, so for an
  older one "Re-run failed jobs" is pressed by hand.
- The rule on `main` still lists the macOS check. That does no harm, as a skipped one passes, and the
  repository's settings did not have to change.
- GitHub stops scheduled workflows after 60 days without activity; the release check does not depend on it.

## Addendum (2026-12-23): a workflow of their own
The job sat in `ci.yml`, so each time GitHub had no Mac free the whole CI run on `main` ended red with
nothing broken: about one run in three. A red that usually means nothing is not looked at.

1. **The macOS tests are `.github/workflows/macos.yml`** ("macOS tests"), with the job's name unchanged.
   A red CI run on `main` now means something is broken. A commit's own mark on GitHub still sums up every
   workflow, so it shows a Mac that was not free until the tests have been started again and passed.
2. **On a pull request that workflow runs with its job skipped.** The rule on `main` asks for a check of
   that name; without one no pull request could merge. The weekly labels' merge (`label-merge.yml`) starts
   the real tests on `main`, where a merge made by a workflow starts nothing.
3. **On a branch** they are started from the Actions tab: "macOS tests", "Run workflow". This replaces the
   box in CI's form.
4. **The watcher** reads this workflow's runs and starts when one ends. **The release** asks for the push to
   `main` of this workflow on the exact commit, and for the job in it by name.

`tools/test_watch_mac_check.py` holds the names in the workflow files together.

## Addendum (2026-12-24): the Mac's test installers
They ran red for the same reason, in one run with the Windows and Linux ones. They are a workflow of their own
too now, and the watcher looks after both (ADR-0126).
