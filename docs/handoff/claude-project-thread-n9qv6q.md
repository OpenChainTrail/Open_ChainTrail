# claude/project-thread-n9qv6q

State: in progress (2026-12-22). Follow-up to the names-at-ends work (ADR-0101).

- Done here: the exchanges' own wallet lists read again (`tools/import_exchanges.py`; OKX's file was not served, its
  pack is as it was). `named_ends` unchanged at 27 of 59.
- In hand: whether the unnamed Bitcoin ends of the short-trace set share a spend with a labelled address deeper in
  their histories (ten pages each from mempool.space; results outside the repository until they state something).
- Looked at and not built: loosening rule 15's sweep test on ether. An address that paid Binance's wallet directly
  turned out to be an ordinary wallet on a live trace, and at a real deposit address the trace already ends one step
  later at the labelled wallet.
- Not to merge before the review commit on main is set (see the pull request).
- Delete this note in the branch's last commit.
