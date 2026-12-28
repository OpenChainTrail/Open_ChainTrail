# Label corrections

Every built-in label is an attribution by a source, never a finding by OpenChainTrail. The project keeps that source with
the label; the app says how sure the name is, not where it comes from (ADR-0170). Still, a source can be wrong, out of date or withdrawn, and a wrong label can harm
someone. This is how a wrong label is reported and handled, and how a missing name is
[suggested](#suggesting-a-name).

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
   into the next label file at once instead of after three days. Only what the correction takes out or lowers goes
   at once: an address, a name or a kind that the pack did not have, or a surer word for one, waits the three days
   like any other label, so a wrong name is gone the next day and the right one follows. Installed copies fetch that file once a week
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

## Suggesting a name

A trace can end at a wallet that behaves like a service's and that no label names. Somebody may know
which company or service it is.

- In the app: press **Suggest a name** at such an end. It opens an issue form on the project's GitHub
  page with the address and its chain filled in, and nothing else of the trace.
- Or open an issue with the **Suggest a name** form directly. Where one name helps most is in
  [MOST_WANTED.md](MOST_WANTED.md).

The issue page is public, and so is every address in it.

**What counts as proof** is what the project can check itself:

- the company's own page that lists the address;
- an official record or a court document that names it;
- a test on the ledger, such as your own withdrawal: the transaction shows which address paid you.
  Everybody can then see your address in it too. Which service paid is still your word, so it is
  checked against what else the ledger shows, and earns less confidence than a page or a document.

A name tag on an explorer, a post or somebody's word says where to look. It is no proof.

**What happens:** the proof is checked. A name that holds is built in with the next release, with the
confidence its proof earns and its source named. Either way the issue gets an answer that says why.

**What is never taken:** the name of a private person, and a label that states a crime on somebody's
word.
