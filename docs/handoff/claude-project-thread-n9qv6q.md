# claude/project-thread-n9qv6q

State: in progress (2026-12-22). Follow-up to the names-at-ends work (ADR-0101).

- Done here: the exchanges' own wallet lists read again (`tools/import_exchanges.py`; OKX's file was not served, its
  pack is as it was). `named_ends` unchanged at 27 of 59.
- Looked at and not built, recorded in ADR-0101's addendum: Bitcoin grouping by shared spends (3,142 co-spent
  addresses of the 13 unnamed ends, none labelled), a research label set, and a looser sweep test on ether.
- Nothing is in hand. OKX's reserve file was not served on 2026-12-22: run `tools/import_exchanges.py data/labels --only okx` again later.
- Not to merge before the review commit on main is set (see the pull request).
- Delete this note in the branch's last commit.
