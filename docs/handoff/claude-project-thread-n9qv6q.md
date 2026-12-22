# claude/project-thread-n9qv6q

State: in progress (2026-12-22). Three pieces that name more ends, each with its measurement.

- `walletexplorer-published-groups` (ADR-0107): `tools/import_address_sets.py --walletexplorer-groups DIR [--fetch]`.
  The folder of the run (answers and exports) is kept outside the repository; with an empty DIR and `--fetch` the tool
  reads everything again in about three hours.
- `codatta-sample` (ADR-0063 addendum of 2026-12-22): `tools/import_codatta.py`. It leaves out what any other pack or
  set labels, so run it after the address sets change (`YIELDING_PACKS` in `import_address_sets.py`).
- The note "possibly an address at" on Ethereum (ADR-0100 addendum): token ends only; `tests/named_service/ethereum.json.gz`.
- Open: add `codatta-sample` and `walletexplorer-published-groups` to `tools/refresh_labels.py` once that tool is on
  main (the first is a fixed file, the second a three-hour read: both belong under what the weekly run leaves out).
- Nothing is in hand. Delete this note in the branch's last commit.
