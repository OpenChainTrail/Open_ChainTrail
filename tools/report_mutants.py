#!/usr/bin/env python3
"""Puts the weekly mutation run's missed mutants in front of somebody (ADR-0079), run by the last job
of .github/workflows/mutants.yml: python3 -B tools/report_mutants.py DIR PARTS
(the folder of the run's artifacts, and how many parts the run has)

A list on a run's summary page reaches nobody. This keeps one issue labelled `agents`: what is new
since the last run first, then every missed mutant by file; it is rewritten each week and closes when
none is left. `--dry-run` prints the issue and changes nothing.

Needs GH_TOKEN, GITHUB_REPOSITORY (owner/name) and GITHUB_RUN_ID, and the `gh` command."""

import json
import os
import re
import sys
from collections import Counter

from watch_shared import find_issue, keep_issue

TITLE = "For the agents: planted bugs that no test noticed"
# GitHub refuses an issue of more than 65,536 characters.
MOST = 60_000
# A missed mutant in the issue's text.
LINE = re.compile(r"^- `(.*)`$", re.M)


def read(folder):
    """The missed mutants of every part that left a result, sorted, and how many parts did."""
    missed, parts = set(), 0
    for name in sorted(os.listdir(folder)):
        rust = os.path.join(folder, name, "missed.txt")
        ui = os.path.join(folder, name, "mutation.json")
        if os.path.exists(rust):
            parts += 1
            with open(rust, encoding="utf-8") as file:
                missed.update(line.strip() for line in file if line.strip())
        elif os.path.exists(ui):
            parts += 1
            with open(ui, encoding="utf-8") as file:
                files = json.load(file)["files"]
            for path, one in files.items():
                for m in one["mutants"]:
                    if m["status"] in ("Survived", "NoCoverage"):
                        at = m["location"]["start"]
                        missed.add(f"app/ui/{path}:{at['line']}:{at['column']}: {m['mutatorName']}")
    return sorted(missed), parts


def place(mutant):
    """The mutant without its line, which moves whenever something above it changes."""
    return re.sub(r":\d+(:\d+)?: ", ": ", mutant, count=1)


def text_of(missed, parts, expected, before, run):
    """The issue's text, or None when every part ran and nothing was missed. `before`: the text of
    the last run's issue, or None."""
    if not missed and parts >= expected:
        return None
    head = [
        "Each line is a small bug planted in the code with every test of its part still passing: a test is "
        "missing, or the change makes no difference. Take the fact checker's (`crates/ct-verify`) first. "
        "Plant it by hand and run the workspace's tests before adding one: another crate's may catch it. "
        "This text is rewritten by each weekly run, and the issue closes when nothing is left.",
        f"[The run]({run}): {len(missed)} missed.",
    ]
    if parts < expected:
        head.append(f"**{expected - parts} of {expected} parts left no result**, so this list is not whole.")
    # How many of a kind there were: Stryker's lines say only the file and the kind of bug.
    had = Counter(place(m) for m in LINE.findall((before or "").split("### All")[-1]))
    more = Counter(place(m) for m in missed) - had if before else Counter()
    lines = []
    if more:
        lines += ["", f"### New since the last run: {more.total()}"]
        if any(had[one] for one in more):
            lines.append("Where a file had some of the same kind before, all of that kind are here: their lines move.")
            lines.append("")
        lines += [f"- `{m}`" for m in missed if place(m) in more]
    lines += ["", "### All"] + [f"- `{m}`" for m in missed]
    text = "\n\n".join(head)
    for i, line in enumerate(lines):
        if len(text) + len(line) > MOST:
            return text + f"\n\n… and {len(lines) - i} more lines: see the run."
        text += "\n" + line
    return text


def main():
    dry = "--dry-run" in sys.argv[1:]
    folder, expected = [a for a in sys.argv[1:] if not a.startswith("--")]
    repo = os.environ["GITHUB_REPOSITORY"]
    missed, parts = read(folder)
    issue = find_issue(repo, TITLE)
    run = f"https://github.com/{repo}/actions/runs/{os.environ['GITHUB_RUN_ID']}"
    keep_issue(repo, TITLE, text_of(missed, parts, int(expected), issue and issue["body"], run), dry)


if __name__ == "__main__":
    main()
