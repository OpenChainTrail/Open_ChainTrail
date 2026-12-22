# claude/project-thread-n9qv6q

State: in progress (2026-12-22). Follow-up to the names-at-ends work (ADR-0101).

- Done here: the exchanges' own wallet lists read again (`tools/import_exchanges.py`; OKX's file was not served, its
  pack is as it was). `named_ends` unchanged at 27 of 59.
- Looked at and not built, recorded in ADR-0101's addendum: Bitcoin grouping by shared spends (3,142 co-spent
  addresses of the 13 unnamed ends, none labelled), a research label set, and a looser sweep test on ether.
- Built here: `cospend-published-wallets` (ADR-0102, `tools/import_cospend_published.py`): 26,360 Bitcoin addresses
  of 11 exchanges spent together with a published address. The saved read is in the project files
  (`independent-review/fix-rounds/names-at-ends/cospend-published-txs-2026-12-22.jsonl`): put it in a folder as
  `txs.jsonl` and run the tool with `--from` to make the pack again. The owner has not read the pack yet.
- Built here too: ADR-0103, `etherscan-tags` gains 1,607 Ethereum wallets whose tag stands on another chain's
  explorer page (accounts that have signed on Ethereum; `tools/import_etherscan_tags.py`, the node's answers in
  `tools/fixtures/etherscan_tags/ethereum-accounts.json`). `named_ends` 28 of 59. The owner has not read these rows.
- Open: the same from every published address (OKX and Bitstamp were sampled), as an address set.
- Nothing is in hand. OKX's reserve file was not served on 2026-12-22: run `tools/import_exchanges.py data/labels --only okx` again later.
- Not to merge before the review commit on main is set (see the pull request).
- Delete this note in the branch's last commit.
