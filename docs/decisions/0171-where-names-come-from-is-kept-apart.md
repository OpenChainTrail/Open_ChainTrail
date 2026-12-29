# 0171: Where names come from is kept with the project's own records, and lists are known by a number

Date: 2026-12-28. Status: accepted (the owner's decision of that day).
Goes on from ADR-0170, which took the sources off every screen and out of every report.

## Context

The app no longer says where a name comes from, yet this repository still did: in the lists' files, the tools that read them, their
saved answers, the register of sources and the decision records about them. A case file saved by the app held it too, since it
keeps the label's record. The owner decided that all of it is kept apart, with nothing but a reference here, and that a credit is
given only where a licence asks for one.

## Decision

1. **The records are in a private repository of the project:** every list with its source, date, terms and evidence, the tools that read them and
   their tests, the decision records about sources, and the reasons for corrections. Labels are changed there.
2. **Here each list has a number** (`data/labels/list-007.toml`), never used twice. A list says what an address is thought to be, how sure
   that is, its kind, role, dates and warning. It says neither who gave the name nor why. The three official sanctions lists keep
   their ids, because the listing is the finding. Names read from one court document share that document's number, so that they still count as one voice.
3. **Nothing about a name changed.** The records' tool compares every address of the full lists with the numbered ones, and stops where a name,
   kind, confidence, role, date or warning differs, or where a text names a source.
4. **How newer labels arrive.** The records push them to the branch `labels/incoming`. `label-take.yml` stops where anything but label data is in
   it and opens the pull request `labels/weekly`, which `label-merge.yml` merges once its checks pass. The key goes one way: the records may
   write here, and nothing here can read them. The label file for installed copies goes on as before (ADR-0130).
5. **Credits.** `data/labels/CREDITS.md` has those a licence requires, and `THIRD_PARTY_NOTICES.md`, installed with the app, repeats them.
6. **A wrong name** is reported as before ([LABEL_CORRECTIONS.md](../LABEL_CORRECTIONS.md)). The number and the address are enough to find its record.
7. **Kept with the records now, by their numbers:** 0008, 0044, 0052, 0063, 0078, 0091, 0101, 0102, 0103, 0106, 0107, 0109, 0110, 0111, 0112, 0135,
   0137, 0168 and 0169. Texts here that name one of these numbers mean those. The rules by which the app itself finds a name stay public, with their measured error rates.

## Consequences

- A case file saved from now on holds a list's number and nothing about a source.
- Somebody who reads this repository can't see for themselves why a wallet has its name. They can see how sure it is, and how often the app's own rules are wrong.
- The history of this repository is not rewritten: earlier versions still hold the earlier files.
- On the day of the change every list has a new name. The label file is then published by hand once with `allow_gone`; no version of the app was released before it.
