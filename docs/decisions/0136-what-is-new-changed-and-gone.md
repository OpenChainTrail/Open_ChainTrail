# 0136: A program lists what is new, changed and gone in every version

**Status:** Accepted (2026-12-24, the owner: "anything gets the okay from me first then sent out")

## Context
Nothing reaches users without the owner's OK, except labels that pass their checks (ADR-0130). An OK is worth
as much as what it is given to. The changelog is written by whoever made a change: it does not say what they forgot,
and a button that disappeared by mistake is exactly what nobody writes down.

## Decision
1. **`app/ui/scripts/whats-new.mjs` compares two versions' code** and writes, part by part, what is gone, changed and new, the
   gone first: pages, views, the words on buttons, links, fields and headings, names in menus and reports, every host that is asked and
   why, what the app's window may do, the rules a trace follows with their thresholds, the measured error rates, the label
   lists with the number of addresses each gained and lost, shortcuts, glossary, the command line, the commands between pages and
   program, the libraries built in, and the changelog's lines beside all that.
2. **The Release workflow puts it on the draft** as `WHATS-NEW.md` and on the run's page, before anybody can publish the
   version. For the first version there is nothing to compare with, so it lists everything the program has.
3. **It reads code, never a description of it.** A test fails when a part comes out empty for the present version, so a list
   that moved to another file cannot read as "nothing changed".

It needs one library, `@babel/parser` (MIT), which the interface's tests already bring with them; it is not part of the app.

## Consequences
- What it cannot see: how something behaves, looks or how fast it is, and words the program puts together while it runs (shown
  as "…"). Those stay with the tests, the changelog and the owner's own look at the app.
- Reworded text shows as one gone and one new.
- It works for any two folders, so it also answers "what changed since last Sunday".
