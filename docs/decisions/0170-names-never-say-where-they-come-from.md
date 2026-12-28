# 0170: A name says what it is and how sure we are, never where it comes from

Date: 2026-12-28. Status: accepted (the owner's decision of that day).
Amends the wording of ADR-0044, ADR-0083, ADR-0089, ADR-0101, ADR-0145, ADR-0151 and ADR-0167.

## Context

Every label was shown with its pack, its source, that source's date and often a link. On the page and in a report this was
a second story beside the answer: readers asked what the source was, not what the name meant. The owner decided that it
is not needed and confuses, and that it stays with us: "just say what we think it is and our strength of it".

## Decision

1. **What is shown.** The name, what kind of place it is, whether it is a label or an inference, its confidence, and what has to
   be known before relying on it. A caution that says something about the name stays, in words that name nobody ("The company has not confirmed
   this address is its own"). It is left out only where the company itself published the address.
   No warning goes with its source: that a name may be out of date, rests on one report, could not be checked, or that a
   wallet may be another company's account there is said in general words (`WARNED` and `noteWarns` in `lib/quiet.ts`).
2. **What is not shown** on any screen, in a report (PDF, HTML, Excel), CSV, JSON, the evidence bundle, a copied text or the command
   line: a label's pack, its title, source, links, licence and who gave the name. A record that needs a handle has
   `label-` and eight characters of a digest, so two records can be told apart and we can find the pack again.
3. **What is still named**, because it is not where a name comes from: the hosts asked for transactions and checks, a sanctions list
   (being listed is the fact), a court case the person's own trace is about, and an explorer's page offered to look an address up.
4. **One place does it.** `app/ui/src/lib/quiet.ts` takes the sources out of every answer as it comes in, so no view can show what it never got;
   `crates/ct-service/src/quiet.rs` does the same for the facts file handed out and for the command line. `lib/noSources.test.ts` puts
   every recorded trace through every report and export and fails where a source is named.
5. **Kept whole, on purpose:** a saved case and its export, `--record` and the command line's `--json` trace. They are the program's own record, from which a
   result is made again and checked to the byte; changing them would break that.
6. **Credits stay.** Licences that ask for a credit get it in `THIRD_PARTY_NOTICES.md`, which is installed with the app, and in
   `data/labels/SOURCES.md`. The Labels page says where the notices are.
7. **Our records** stay in `data/labels` for now. Moving them to a private place is a step of its own.

## Consequences

Confidence, names, amounts and shares do not change. Someone who doubts a name is told how sure it is and can report it as wrong;
the form no longer asks for the pack. How often names are right is still measured and published, without naming the lists compared.

## Addendum of 2026-12-28: lists known by a number

The lists that ship are to be known by a number alone, their records being kept privately. Two things the app says must
survive that, so they do not hang on a list's name:

- which sanctions list an address is on: the listing is the finding itself, so the three official lists keep their ids;
- that two names rest on one document (`sameDocumentNote`): each document has a number of its own, `document-…`, in the
  place of its page.

No test asks for a built-in list by its name any more, only for one that holds what it needs, and one test saves, opens and
makes again a trace whose end a numbered list names, with that list gone.
