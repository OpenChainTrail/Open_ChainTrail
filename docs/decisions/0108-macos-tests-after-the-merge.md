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
