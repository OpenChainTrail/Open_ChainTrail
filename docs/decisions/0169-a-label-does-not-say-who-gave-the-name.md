# 0169: A label says what an address is thought to be, not who gave the name

Date: 2026-12-28. Status: accepted (the owner's decision of the same day).

## Context

A label's name, role and caution were written in its source's terms: `tagged "Binance 14" by Etherscan`, "Arkham
Intelligence, a third party, gives this name on its public pages". The app and every report printed them. The owner decided
that a reader is told what we think an address is and how sure we are, and that where a name comes from stays in the project's
own records: naming the sources beside every address confuses more than it explains.

## Decision

1. The three texts of a label the app shows (`entity`, `role`, `caution`) name no source. A caution keeps its meaning: "The
   service has not confirmed that this address is its own", "an allegation, not a judgment", "It has not been verified".
2. A finding is not a source and stays: a sanctions listing, a seizure or a theft, without docket numbers. A forfeiture
   case is told from another by its year, where the source gives it, and a number of the project's own:
   "Property in a US forfeiture case (2026, our no. 60688)". One case has one name in every pack, and a test holds that two
   cases never share one.
3. "OpenChainTrail's own match" stays, because it says how sure the name is: nobody but the project says it.
4. The source, its date and its own words stay in the pack: `source`, `as_of` and `note` as before, a name or role as the
   source wrote it at the end of `note`, a caution as it was in a comment above the new one. The app shows none of them
   (ADR-0167's branch stops showing the fields).
5. `tools/plain_words.py` does the rewriting, in one table, after any import tool; `tools/refresh_labels.py` calls it for
   every source. The import tools keep writing their source's words, so the record stays exact. `--check` and
   `tools/test_plain_words.py` (CI) fail when a pack's shown text names a source.
6. Credits a licence asks for (CC BY 4.0, the Open Government Licence, MIT) stay in `THIRD_PARTY_NOTICES.md`.

## Consequences

- No address, category or confidence changes, and no trace ends elsewhere: a role that began with "deposit address" still
  does, and one that did not still does not (ADR-0165 reads that opening).
- A crime label no longer says who accuses. Its caution says that it is unproven, and says nothing of who holds the address;
  `docs/LEGAL_REVIEW.md`, finding 2, had asked for the accuser's name as well.
- The repository is public, so the sources can still be read in the packs. Moving the records to a private place is planned
  apart from this.
- Recorded traces and the demo's recordings keep the words they were recorded with.
