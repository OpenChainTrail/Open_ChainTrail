# Label candidates

Packs in this folder are **not built into the app**: only `data/labels/*.toml` is. A set prepared for
review (ADR-0044) is put here as a valid label pack, so it can be tried by copying it into the app's user
label folder, and it moves to `data/labels` only after a person has read it against its sources. A test
keeps every pack here valid and free of conflicts with built-in labels of high confidence.

One pack waits here for the owner's decision:

- `court-redacted-addresses.toml` (5 Bitcoin addresses): the Colonial Pipeline ransom trail and the address
  that received the coins seized in the Bitfinex case. The documents redact or do not print the addresses;
  the full addresses are matched from the ledger (printed suffix, amount, date), which ADR-0044 point 4 does
  not allow for a built-in label without a decision. To review: read each group's note against its document
  and the golden cases `crates/ct-trace/tests/golden/colonial-pipeline-2021.toml` and
  `bitfinex-2016-hack.toml`. Building it in would also change those two cases' replays if they run with labels.

The six sets that were here before (court records, FBI notices, DeFiHackLabs
attackers, one researcher's theft notes) were read and approved by the owner on 2026-12-13 and are
built in, each with a caution shown beside its labels. What they are and how to check each is in
`data/labels/SOURCES.md`, "Court records, FBI notices and research notes".
