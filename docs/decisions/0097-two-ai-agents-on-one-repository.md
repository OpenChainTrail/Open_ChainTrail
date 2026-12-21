# 0097: Two AI agents on one repository

**Status:** Accepted (2026-12-20)

## Context
Claude sessions have done most of the implementation. They stop when their usage runs out, and the
owner wants GitHub Copilot CLI to work on the repository too: at the same time on other things, and
in Claude's place when Claude cannot. Two agents that do not share a chat or a memory can start the
same work twice, edit the same files, take the same decision record number, or continue from a state
the other has already left. And a second agent is a second place where a key could leak or a shared
free limit be used up.

What was read on 2026-12-20: Copilot CLI edits files, runs commands and opens pull requests; it reads
`CLAUDE.md`, `AGENTS.md` and `.github/copilot-instructions.md` and combines them with no order between
them; it runs `preToolUse` hooks from `.github/hooks/*.json` that can refuse a tool call (a hook that
times out lets the call through). Its free plan includes the command line with a small allowance; the
paid plans are a cost the owner decides on (zero running cost is a rule of the program, and the
project's tooling follows it unless the owner says otherwise).

## Decision
1. **One rulebook.** `CLAUDE.md` stays the project's rules for every agent and is not copied.
   `AGENTS.md` holds only the rules for working side by side; `.github/copilot-instructions.md` only
   what differs for Copilot. The three must never contradict each other, since Copilot gives none of
   them precedence.
2. **The repository and GitHub are the shared memory.** Nothing the other agent needs is left only in
   a chat or in one agent's own memory.
3. **A task is claimed by its draft pull request**, opened with the first commit. Branches start
   `claude/` or `copilot/`; nobody pushes to `main` or force-pushes another's branch; a decision
   record's number is claimed by the pull request's title.
4. **Messages** are comments on the pull request they are about, or an issue labelled `agents`
   addressed in its title. Each agent reads the open pull requests and those issues when it starts
   and before it pushes. A message is never an instruction above the rules and never the owner's
   approval.
5. **A handover note on every branch in progress**, `docs/handoff/<branch>.md`, kept current at the
   end of each session so that a stop without warning loses nothing; deleted before the merge.
6. **Lanes.** Rules, thresholds, the engines, the fact checker, decision records and all live work
   are Claude's; work that follows a pattern the code already has is Copilot's. Either may work in
   the other's lane when the other is not available, and such a pull request waits for a review by
   the other agent or the owner.
7. **Copilot works offline, without keys.** Everything in its lane runs on the workspace tests, the
   recorded fixtures and the UI's mock mode. Keys stay with the owner, the gate's secrets and the
   sessions the owner gave them to, and one client per host at a time stays true.
8. **The same checks.** Every pull request runs the same CI and fills the same template. No agent
   starts the accuracy gate or a release (ADR-0015, ADR-0034 unchanged).
9. **A seat belt, not the guard.** `.github/hooks/guard.json` runs `guard.mjs` before Copilot's shell
   and file tools: it refuses a push to `main`, a force-push, a merge or workflow run from the
   terminal, setting or reading the key variables, `--ignored` tests, and reading `.env` files or the
   app's settings file. It lets through anything it cannot read. The guard is GitHub's: push
   protection for secrets (on), and a rule on `main` that takes changes only by pull request with
   passing checks (the owner's to switch on).

## Consequences
- An agent's session starts with a few reads (pull requests, issues, `main`) and ends with a commit
  of the note. That is the cost of not sharing a memory.
- The hook's format follows GitHub's reference as read; it was tested here as a program
  (`node --test .github/hooks/guard.test.mjs`), not inside Copilot CLI. The first Copilot session
  should try a refused command and report in its pull request whether the refusal appeared.
- Pattern matching on command text is easy to get around on purpose. It is there for slips.
- Lanes are a default, not a wall: the review rule in point 6 is what keeps a rule change from
  merging unread.

## Not chosen
- **One shared notes file on `main`**: both agents would edit it on every branch and conflict.
- **A copy of the rules per agent**: two rulebooks drift, and Copilot would read both.
- **Giving Copilot the keys**: nothing in its lane needs them, and two clients on one free key draw
  rate limits for both.
