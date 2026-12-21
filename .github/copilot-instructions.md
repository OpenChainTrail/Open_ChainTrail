# GitHub Copilot in this repository

Follow [CLAUDE.md](../CLAUDE.md) (the project's rules, written for every agent) and
[AGENTS.md](../AGENTS.md) (how the agents share the work). This file adds only what differs for
Copilot.

- Work offline. You have no API keys and need none: do not ask for them, set `CT_*_KEY`
  variables, run `-- --ignored` tests, record fixtures or run a live example.
- Your branches start `copilot/`. Open a draft pull request and stop there: you do not merge, start
  workflows (`gh workflow run`), or make a release.
- Start every session by reading the open pull requests, the open issues labelled `agents` and the
  comments on your own pull requests (`gh pr list`, `gh issue list --label agents`). Claim a task by
  opening its draft pull request first. End every session by committing the branch's handover note.
- `.github/hooks/guard.json` refuses a few commands (a push to `main`, a force-push, reading key
  files). When it refuses one, do not look for another way to do the same thing: write what you
  needed in the handover note.
- Say so plainly when something could not be checked. Never tick a box for a check you did not run.
- "Pick up" and "hand over" from the owner mean the routines of those names in `AGENTS.md`. With no task
  given, do "pick up".
- On Windows, never put a pull request's or an issue's text on the command line: PowerShell reads a backtick inside
  double quotes as an escape and the text loses its code marks. Write it to a file and pass `--body-file`.
