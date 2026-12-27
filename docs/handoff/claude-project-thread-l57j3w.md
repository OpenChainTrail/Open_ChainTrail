# The weekly label refresh no longer refuses a list that replaces its addresses

- **Branch:** `claude/project-thread-l57j3w`
- **State:** ready for review; it merges when main opens again after the review
- **Updated:** 2026-12-27
- **Asked for by:** the owner, who gets a report after the first run on a Sunday

## Done
- The run of 2026-12-27 refused Bitstamp's own list as cut short. The rule now compares how long the list is
  (ADR-0106, addendum of 2026-12-27), an address listed again is no reason to wait, and an address may stand in an
  address set too under the same name (ADR-0062, addendum of the same day).
- The import of the theft notes leaves out a wallet the notes call a victim's; three such labels are out of
  `tayvano-thefts.toml` (`data/label-corrections.toml` names the pack).
- The import of the forfeiture notices keeps a case number whole.
- Two tests no longer name an address of an exchange's list as one listed today.

## Next step
After the merge, start `label-refresh.yml` by hand on main once. Bitstamp's news should open `labels/weekly`, which should
merge by itself, for the first time; pull request 281 (`labels/weekly-review`) is written again without the two victims'
wallets and with the whole case number.

## Checks
Listed in the pull request.

## Open questions
Whether Claude may approve other people's lists (`labels/weekly-review`): the upkeep thread asks the owner.

## Do not
Put this week's `ex-bitstamp.toml` in by hand: the run after the merge is the proof that it goes by itself.
