# Label corrections

Every built-in label names its source and is an attribution by that source, never a finding by
ChainTrail. Still, a source can be wrong, out of date or withdrawn, and a wrong label can harm
someone. This is how a wrong label is reported and handled.

## Reporting

- In the app: open the address and press **Report this label as wrong** under the label. It opens
  a prefilled issue form on the project's GitHub page.
- Or open an issue with the **Wrong label** form directly.

The issue page is public: do not post personal information. Someone who cannot report in public
may ask the maintainer for a private channel in an issue that holds no details.

## Handling

1. **Acknowledge** within 14 days.
2. **Check** the evidence against the label's own source and any newer official source.
3. **Hide while checking** where the challenge is credible and the label states a crime (scam,
   ransomware, hack, darknet, terrorist financing) or a forfeiture: the label moves out of the
   built-in packs until it is decided.
4. **Decide**: keep (with the reason in the issue), correct (category, confidence, caution or
   dates), or remove. A removal from an imported pack is recorded in the importer's list of
   corrections, so a later import does not bring it back (`drop` in `tools/import_graphsense.py`,
   `tools/forfeiture_outcomes.toml` for forfeiture notices, and the equivalent in each importer),
   and listed in `data/labels/SOURCES.md`.
5. **Ship**: the pull request that corrects a pack also names it in `data/label-corrections.toml`, so that it goes
   into the next label file at once instead of after three days. Installed copies fetch that file once a week
   ([ADR-0130](decisions/0130-weekly-label-file.md)). A copy whose weekly look is switched off, and an address set
   (a list too long for a pack file), get the correction with the next version. The issue says when it went out.

## Automatic corrections

- Sanctions packs (OFAC, UK, EU) are regenerated from the official lists, so delistings drop out
  at each refresh and reach installed copies with the next label file; "Update the OFAC list now" in
  the app reads OFAC's own list at once.
- Forfeiture notices that end without forfeiture (withdrawn, dismissed, property returned) are
  recorded in `tools/forfeiture_outcomes.toml` and taken out at the next import.
- Exchange lists keep their history (`listed_from`, `listed_to`, ADR-0044): an address an exchange
  stops listing is shown as listed before, not removed.
