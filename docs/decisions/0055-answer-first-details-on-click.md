# 0055: Less text on screen: answer first, details on click

**Status:** Accepted (2026-12-17, by the owner, who picked option A of four mocked-up options).

## Context
The owner, looking at the shareable screenshots of the build of 2026-12-13, found too much text on every screen:
the Story's headline ran to some 70 words, each step was two lines of names and addresses, the
side panel repeated what the Story said and ran to a wall of small print, and the start page,
legends and explanation lines added more. A first-time reader has to read a page before they can
see the answer. The owner asked for options that keep the information but put it behind a click.

Four options were mocked up on the Colonial Pipeline demo trace (the canvas "Less text on screen:
options" in the project's artifacts):

- **A. Answer first, details on click.** A short answer, its bar and the next step on screen;
  each step one line; the longer words open in place.
- **B. Picture first.** The route drawn large, words only in a card on clicking a point.
- **C. A Brief / Standard / Full switch.** Three versions of every text.
- **D. Same layout, sentences behind (i) icons.**

## Decision
Option A, as a rule for every screen: **the screen shows the short form; every longer sentence
opens in place**, in a fold (`<details className="fold">`, its summary a link-coloured line), never
in a tooltip alone (tooltips fail on touch and with the keyboard) and never on another page.

What the short form may not do (ADR-0015, the accuracy rules): turn a label into a finding or a
guess into a fact. So the short headline still says "labelled", a service found by behaviour is
still "possibly … to be confirmed", a step's amount that is an allocation still carries "share",
an inference "inferred", and the lead's marks (category, confidence, basis) stay on screen. The
whole sentences are unchanged and are what reports print.

First applied to: the Story tab, the side panel, the start page and the top bar. River's words
go with its redesign; the 3D view's overlays with the Deep Orbit work.

## Consequences
- B was left out because the route picture already exists (Graph, River, 3D) and a picture with
  no words cannot be read without a pointer or in a PDF; C because a first-time reader must find
  the switch and three versions of every text must be kept in step; D because it removes words but
  not clutter, and leans on tooltips.
- A fact a reader needs to act on is never only in a fold: the answer, the share, the marks, the
  primary action and the disclaimer's short form stay on screen.
- Browser checks open the folds they read (`e2e/story.e2e.mjs` checks a step shows one line until
  clicked), and the More menu before Glossary, Accuracy and Settings.

## Addendum, 2026-12-19 (review 4)
The Story's "What this end means and what you can do" fold is **open** when the page loads. The
fourth independent review's first-time reader did not find the advice on reporting the theft
while it was folded shut, and that advice is the next step the short form promises ("A fact a
reader needs to act on is never only in a fold"). It stays a fold, so it can be closed; the
side panel's copy for a chosen lead stays as it was.

## Addendum, 2026-12-21
Settings opens on Appearance and "Who sees your lookups"; each API key is folded to its title and whether one is
saved, and a link to a key opens it. The Help sheet shows its plain steps; the list of keyboard shortcuts under them
is folded. The Story's folds under the answer are one (ADR-0089, addendum of the same day).
