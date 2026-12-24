#!/usr/bin/env python3
"""Saves SideShift's public list of finished swaps before it is gone (ADR-0128), run by
.github/workflows/sideshift-swaps.yml.

SideShift publishes its latest 100 finished swaps, without an address or a transaction: when each was
created, which coin and exactly how much went in, and what came out. The list reaches back an hour or two and
nobody keeps the rest. Each run reads it once and adds the rows it does not hold yet to FOLDER, the checked
out branch `data/sideshift-swaps`:

    2026/2026-12-24.csv   the swaps created on that day (UTC), as SideShift states them
    periods.csv           the stretches in which every reading overlapped the one before: no swap that
                          finished inside one is missing; between two of them some are
    unread.jsonl          entries in a form this tool does not know, as received (the run that finds a new one
                          fails, so that somebody looks, and nothing is lost meanwhile)

A row once saved is never taken away or changed. Rows saved elsewhere while no run came can be added:
ROWS in the environment, the gzipped and base64-encoded JSON list in SideShift's own form.

    python3 -B tools/save_sideshift_swaps.py FOLDER [--answer FILE] [--now TIME]

`--answer` takes a saved answer instead of asking (tests). One request a run; a second and third only after a
pause, when none was answered."""

import argparse
import base64
import csv
import datetime
import gzip
import io
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request

URL = "https://sideshift.ai/api/v2/recent-shifts?limit=100"
FIELDS = ["createdAt", "depositCoin", "depositNetwork", "depositAmount", "settleCoin", "settleNetwork", "settleAmount"]
PERIOD_FIELDS = ["from", "to", "readings"]
# A run may come right after another one: its own schedule and the end of a CI run both start it.
PAUSE_MINUTES = 5
TRIES = 3
WAIT_SECONDS = 20
# An answer had about 19 KB in December 2026.
MAX_ANSWER = 2_000_000
# Entries of an unknown form are kept up to here, so that a new form nobody looks at does not fill the branch.
MAX_UNREAD = 5_000_000

TIME = re.compile(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d{1,9})?Z")
AMOUNT = re.compile(r"\d{1,40}(\.\d{1,40})?")
NAME = re.compile(r"[^\x00-\x1f\x7f]{1,64}")
README = """# SideShift's public list of swaps, saved

SideShift, a service that swaps one coin for another, publishes its latest 100 finished swaps at
<https://sideshift.ai/api/v2/recent-shifts>: when each was created, which coin and exactly how much went in, and
what came out. It names no address and no transaction. The list reaches back an hour or two only. A free
scheduled job of ChainTrail reads it several times an hour and keeps the rows here
([why and how](https://github.com/OpenChainTrail/Open_ChainTrail/blob/main/docs/decisions/0128-sideshifts-public-swaps-are-saved.md)).

- `2026/2026-12-24.csv`: the swaps created on that day (UTC), word for word as SideShift states them.
- `periods.csv`: the stretches in which every reading overlapped the one before, so that no swap that finished
  inside one is missing. Between two of them some are.
- `unread.jsonl`: only there when SideShift gave an entry in a form the job does not know.

What stands here is what SideShift said. It is not checked against any blockchain, and SideShift has no part
in this copy. Only the job writes this branch, and it keeps one commit a day.
"""


def row_of(entry):
    """A swap as a tuple in the order of FIELDS, or None where its form is not the known one."""
    if not isinstance(entry, dict):
        return None
    row = tuple(entry.get(field) for field in FIELDS)
    for field, value in zip(FIELDS, row):
        form = TIME if field == "createdAt" else AMOUNT if field.endswith("Amount") else NAME
        if not isinstance(value, str) or not form.fullmatch(value):
            return None
    return row


def sort_out(answer):
    """An answer's swaps as tuples, and as text the entries that say something else or more than FIELDS."""
    given = json.loads(answer)
    rows, unread = [], []
    for entry in given if isinstance(given, list) else [given]:
        row = row_of(entry)
        if row:
            rows.append(row)
        if not row or set(entry) != set(FIELDS):
            unread.append(json.dumps(entry, sort_keys=True))
    return rows, unread


def read_table(path, fields):
    if not os.path.exists(path):
        return []
    with open(path, newline="", encoding="utf-8") as file:
        table = [tuple(line) for line in csv.reader(file)]
    if not table or list(table[0]) != fields or any(len(line) != len(fields) for line in table):
        raise SystemExit(f"::error::{os.path.basename(path)} on the branch is not a table this tool wrote")
    return table[1:]


def write_table(path, fields, rows):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(fields)
        writer.writerows(rows)


def add(folder, rows):
    """Adds what is new of `rows` to the files of their days: (how many are new, whether any was there)."""
    days = {}
    for row in rows:
        days.setdefault(row[0][:10], set()).add(row)
    new = 0
    for day, wanted in days.items():
        path = os.path.join(folder, day[:4], f"{day}.csv")
        held = set(read_table(path, FIELDS))
        if wanted - held:
            write_table(path, FIELDS, sorted(held | wanted))
        new += len(wanted - held)
    return new, new < len(set(rows))


def add_unread(folder, entries):
    """Keeps entries of another form as received, each once. Returns how many are new."""
    path = os.path.join(folder, "unread.jsonl")
    held = []
    if os.path.exists(path):
        with open(path, encoding="utf-8") as file:
            held = file.read().splitlines()
    fresh = sorted(set(entries) - set(held))
    if fresh and sum(map(len, held)) < MAX_UNREAD:
        with open(path, "w", encoding="utf-8") as file:
            file.writelines(f"{line}\n" for line in held + fresh)
    return len(fresh)


def extend(periods, now, overlapped):
    """The periods after a reading at `now`: the last one goes on where the answer overlapped what was there."""
    if periods and overlapped:
        start, _, readings = periods[-1]
        return periods[:-1] + [(start, now, str(int(readings) + 1))]
    return periods + [(now, now, "1")]


def instant(text):
    return datetime.datetime.fromisoformat(text.replace("Z", "+00:00"))


def fetch():
    """The list as answered, asked for again after a pause where no answer came."""
    request = urllib.request.Request(URL, headers={"User-Agent": "swap-list-archive", "Accept": "application/json"})
    for left in reversed(range(TRIES)):
        try:
            with urllib.request.urlopen(request, timeout=40) as answer:
                return answer.read(MAX_ANSWER)
        except (urllib.error.URLError, TimeoutError, ConnectionError) as error:
            print(f"no answer: {error}")
            # Refused, or asked too often: another try would not help.
            refused = isinstance(error, urllib.error.HTTPError) and error.code < 500
            if refused or not left:
                raise SystemExit("::error::SideShift gave no list. The next run asks again.") from None
            time.sleep(WAIT_SECONDS)


def saved_elsewhere(text):
    """The rows of ROWS: a gzipped, base64-encoded JSON list in SideShift's own form."""
    try:
        with gzip.GzipFile(fileobj=io.BytesIO(base64.b64decode(text, validate=True))) as file:
            rows, unread = sort_out(file.read(MAX_ANSWER * 10))
    except (ValueError, OSError, EOFError) as error:
        raise SystemExit(f"::error::ROWS is not a gzipped and base64-encoded list of swaps: {error}") from None
    if unread or not rows:
        raise SystemExit("::error::ROWS holds something else than swaps in SideShift's form")
    return rows


def run(folder, now, ask, given=""):
    """One reading. Returns 1 where something in the answer was new to this tool and is kept as received."""
    by_hand = saved_elsewhere(given) if given else []
    table = os.path.join(folder, "periods.csv")
    periods = read_table(table, PERIOD_FIELDS)
    if periods and not by_hand:
        since = instant(now) - instant(periods[-1][1])
        if since < datetime.timedelta(minutes=PAUSE_MINUTES):
            print(f"The last reading was at {periods[-1][1]}: nothing to do yet.")
            return 0
    try:
        rows, unread = sort_out(ask())
    except (ValueError, RecursionError):
        raise SystemExit("::error::SideShift's answer is no list (not JSON). The next run asks again.") from None
    if not rows and not unread:
        raise SystemExit("::error::SideShift's list is empty. The next run asks again.")
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "README.md"), "w", encoding="utf-8") as file:
        file.write(README)
    if rows:
        new, overlapped = add(folder, rows)
        extended = extend(periods, now, overlapped)
        write_table(table, PERIOD_FIELDS, extended)
        print(f"{len(rows)} swaps listed, {new} of them new.")
        if len(extended) > len(periods) > 0:
            print(f"::warning::No overlap with the reading of {periods[-1][1]}: some swaps in between are missing.")
    if by_hand:
        # After the reading: these rows do not say what they may themselves have missed.
        print(f"{len(by_hand)} swaps saved elsewhere, {add(folder, by_hand)[0]} of them new.")
    if add_unread(folder, unread):
        print("::error::SideShift gave entries in a form this tool does not know. They are kept as received in "
              "unread.jsonl on the branch: teach tools/save_sideshift_swaps.py the new form.")
        return 1
    return 0


def main(arguments):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("folder")
    parser.add_argument("--answer")
    parser.add_argument("--now")
    options = parser.parse_args(arguments)
    now = options.now or datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    def saved():
        with open(options.answer, "rb") as file:
            return file.read()

    return run(options.folder, now, saved if options.answer else fetch, os.environ.get("ROWS", ""))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
