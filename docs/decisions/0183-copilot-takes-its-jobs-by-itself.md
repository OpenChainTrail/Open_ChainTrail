# 0183: Copilot takes its waiting jobs by itself

**Status:** Accepted (2026-12-31)

## Context
Copilot does small jobs beside Claude (ADR-0097), but only when the owner started each one and picked its model by hand.
They want the jobs to start by themselves, each on the right model, for no more than the plan already costs. GitHub's own
schedules for Copilot do not work on public repositories, and starting it through GitHub's API needs a business plan. Copilot's
command line can run in a GitHub job with the job's own short-lived token (`copilot-requests: write`): the use then counts
against the plan of the repository's owner. A task on the owner's computer would need it switched on and signed in.

## Decision
1. `copilot-jobs.yml` takes the oldest waiting job every four hours. A job is an open "For Copilot:" issue written by the
   project's own account, with one hidden line that names the model, a cap of credits and the files that may change
   (`tools/copilot_queue.py`). Nobody else's issue, and no comment, is ever read as a job.
2. **Copilot runs where it can change nothing.** Its token reads this public repository and spends Copilot credits; it is kept
   from the commands Copilot runs. There is no other key in that job.
3. **What it leaves is a patch.** A second job, where nothing of Copilot's runs, refuses a patch that touches any other file,
   takes a file away or adds a link or a program. It then pushes `copilot/issue-<number>` and opens a draft pull request with
   the key that opens the label pull requests, so that the checks run. Files outside the app's screens and the crates, the
   fact checker and the label code can't be named at all.
4. A job that wants only words (`answer`) runs in an empty folder without the repository or its instructions, so that a second
   opinion is one. The answer becomes a comment.
5. **One failure stops the queue** until somebody has looked and taken the label `copilot-stopped` off. No new job starts while
   six finished ones wait to be read.
6. Copilot merges nothing. Claude reads the code and not only its tests, plants the fault again, and merges.

## Consequences
- No work of the owner's, no key to make or renew, and no more than the plan's monthly credits: extra spending stays at $0.
- A run without a waiting job ends within a minute. The job watch says when the workflow fails (ADR-0131).
- The cap is a soft one: the last answer of a run can go past it.
- The command line's version is written in the workflow and is raised by hand.
