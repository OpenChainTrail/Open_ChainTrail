# 0176: An outside reviewer reads code before it merges

**Status:** Accepted (2026-12-30)

## Context
Outside readings of the code found real faults that our own tests and comparisons could not (ADR-0174, ADR-0175). They
were made by hand, with the owner carrying text between programs. The owner asked for one that needs nothing from them.

CodeRabbit is free for public repositories, without a card. Tried on pull request 355: with fewer than 10 stars it reviews
only when a comment asks, a comment from our own account is enough, and the allowance is one review an hour. The answer took
about two minutes. Its one finding was right: two settings still let it write a pull request's title and text.

## Decision
1. A pull request that changes code asks for one review when it is ready, while its checks run, and waits at most 30 minutes for it. A missing
   review blocks nothing. Data, labels, documents, tests alone and library updates do not ask.
2. It comments only. Everything in its settings that writes to a branch, a title, a text or a label is off, it is not a
   required check, and it is given no repository but this one.
3. A finding is information: a failing test comes before a fix, as with any outside reading.
4. What it looks for is "Code Review Rules" in AGENTS.md, which other reviewers can read too.

## Consequences
- A second pair of eyes on each code change, for no cost and no work of the owner's.
- With several pull requests in one hour, some go in unreviewed, and say so.
- If its findings turn out to be mostly noise, or it asks for a paid plan or wider access, the section in AGENTS.md goes.

## Added 2027-01-01
Of 29 pull requests that changed the program's code since, 3 had asked; their 20 findings all led to a fix. So
`outside-review.yml` now reminds with one comment when such a pull request is opened or marked ready. It can't ask by itself:
tried on pull request 432, CodeRabbit gave GitHub's own robot no answer, and our account one within seconds.
