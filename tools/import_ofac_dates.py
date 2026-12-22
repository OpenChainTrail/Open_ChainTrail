#!/usr/bin/env python3
"""Give each address in `ofac-sdn.toml` the date OFAC first listed it (`listed_from`).

    mkdir changes && cd changes
    for y in 18 19 20 21 22 23 24 25 26; do
      curl -L -O https://www.treasury.gov/ofac/downloads/sdnnew$y.pdf; sleep 5; done
    cd .. && python3 -B tools/import_ofac_dates.py changes data/labels

Run it after `labels update-ofac`, which writes the pack without dates (SDN.XML has none). Needs
`pdftotext` (poppler); otherwise the standard library only.

OFAC publishes, for every year, one running file of "Changes to the SDN List" (a work of the U.S.
government, public domain): under a bullet with the day ("• 11/28/18") it prints each entry added,
changed or removed that day, in full. An address is dated by the day of the bullet above its first
appearance in those files, read in order from 2018, the year OFAC first listed a digital currency
address. That is the day the address came onto the list, also where OFAC added it to a person
designated earlier (the entry is then printed under "have been changed").

The files are set in three columns, so the text is rebuilt from the position of every word
(`pdftotext -bbox`): page by page, column by column, top to bottom. The rebuilt text is accepted
only if its day bullets run in order and belong to the file's year; an address whose first
appearance is under "have been removed" gets no date. An address that is not found keeps its label
without a date, and the tool says how many.

The pack's groups are split where one entry's addresses came on different days: the same entity
and note, one group per day. Nothing else in the pack changes.
"""
import concurrent.futures
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402

TOOL = "tools/import_ofac_dates.py"
PACK = "ofac-sdn"
FIRST_YEAR = 18
CHAINS = ("bitcoin", "ethereum", "tron", "arbitrum", "optimism", "base")
WORD = re.compile(r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="[\d.]+" yMax="[\d.]+">(.*?)</word>')
BULLET = re.compile(r"•\s*(\d\d)/(\d\d)/(\d\d)\b")
ACTION = re.compile(r"have\s+been\s+(added\s+to|removed\s+from|changed)")
# Where the second and third columns begin on the letter page (points); the header and the page
# number lie above and below the body.
COLUMNS = (236.0, 400.0)
BODY = (60.0, 745.0)
MIN_BULLETS = 50  # a year has more than a hundred days of changes; fewer means another file


def column_text(bbox_html):
    """The text of a `pdftotext -bbox` file in reading order: page, column, line."""
    out = []
    for page in bbox_html.split("<page ")[1:]:
        columns = ([], [], [])
        for x, y, word in WORD.findall(page):
            x, y = float(x), float(y)
            if BODY[0] <= y <= BODY[1]:
                columns[0 if x < COLUMNS[0] else 1 if x < COLUMNS[1] else 2].append((round(y), x, word))
        out.extend(" ".join(w for _, _, w in sorted(c)) for c in columns)
    return "\n".join(out)


def days(text, year, min_bullets=MIN_BULLETS):
    """[(position, ISO day)] of the file's day bullets; refuses a text that is out of order."""
    found = [(m.start(), f"20{m.group(3)}-{m.group(1)}-{m.group(2)}") for m in BULLET.finditer(text)]
    if len(found) < min_bullets:
        raise ValueError(f"20{year}: {len(found)} day bullets: not OFAC's yearly change file (format changed?)")
    for (_, a), (_, b) in zip(found, found[1:]):
        if a > b:
            raise ValueError(f"20{year}: day {b} follows {a}: the columns were not read in order")
    wrong = [d for _, d in found if not d.startswith(f"20{year}-")]
    if wrong:
        raise ValueError(f"20{year}: days of another year: {wrong[:3]}")
    return found


def first_listed(texts, addresses, min_bullets=MIN_BULLETS):
    """{address: ISO day} from `texts` ({two-digit year: column text}), earliest year first."""
    dates = {}
    for year in sorted(texts):
        text = texts[year]
        marks = days(text, year, min_bullets)
        actions = [(m.start(), m.group(1).split()[0]) for m in ACTION.finditer(text)]
        # Addresses break across lines: search the text without white space, then map back.
        positions = [i for i, c in enumerate(text) if not c.isspace()]
        flat = "".join(text[i] for i in positions)
        lower = flat.lower()
        for address in addresses:
            if address in dates:
                continue
            at = lower.find(address.lower()) if address.startswith("0x") else flat.find(address)
            if at < 0:
                continue
            at = positions[at]
            day = [d for p, d in marks if p < at]
            action = [a for p, a in actions if p < at]
            if day and action and action[-1] != "removed":
                dates[address] = day[-1]
            else:
                dates[address] = None  # first seen being removed, or before any bullet: no date
    return {a: d for a, d in dates.items() if d}


def split_groups(pack_text):
    head, *groups = pack_text.split("[[group]]\n")
    return head, groups


def rewrite(pack_text, dates):
    """The pack with each group split by listing day. Returns (text, dated, undated)."""
    head, groups = split_groups(pack_text)
    out, dated, undated = [head], 0, 0
    for group in groups:
        fields, chains, chain = [], {}, None
        for line in group.splitlines():
            m = re.match(r"(\w+) = (.*)$", line)
            if m and m.group(1) in CHAINS:
                chain = m.group(1)
                chains[chain] = re.findall(r'"([^"]+)"', m.group(2))
                chain = None if m.group(2).rstrip().endswith("]") else chain
            elif chain:
                chains[chain] += re.findall(r'"([^"]+)"', line)
                chain = None if line.strip() == "]" else chain
            elif m and m.group(1) == "listed_from":
                continue  # set again below
            elif m:
                fields.append(line)
            elif line.strip():
                raise ValueError(f"unexpected line in a group: {line!r}")
        by_day = {}
        for chain, addresses in chains.items():
            for address in addresses:
                day = dates.get(address)
                dated, undated = dated + bool(day), undated + (not day)
                by_day.setdefault(day or "", {}).setdefault(chain, []).append(address)
        for day in sorted(by_day):
            lines = list(fields)
            if day:
                lines.append(f'listed_from = "{day}"')
            for chain in CHAINS:
                if chain in by_day[day]:
                    lines.append(f"{chain} = [")
                    lines += [f'    "{a}",' for a in by_day[day][chain]]
                    lines.append("]")
            out.append("\n".join(lines) + "\n\n")
    return "[[group]]\n".join(out).rstrip("\n") + "\n", dated, undated


def pack_addresses(pack_text):
    _, groups = split_groups(pack_text)
    return sorted({a for g in groups for a in re.findall(r'^\s*"([^"]+)",?$', g, re.M)} |
                  {a for g in groups for line in g.splitlines() if re.match(r"(%s) = \[" % "|".join(CHAINS), line)
                   for a in re.findall(r'"([^"]+)"', line)})


def read_pdf(folder, name):
    done = subprocess.run(["pdftotext", "-bbox", os.path.join(folder, name), "-"], capture_output=True, check=True)
    return column_text(done.stdout.decode("utf-8", "replace"))


def main(argv):
    if len(argv) != 3:
        sys.exit(__doc__)
    folder, labels = argv[1], argv[2]
    path = os.path.join(labels, PACK + ".toml")
    pack_text = open(path, encoding="utf-8").read()
    names = [n for n in sorted(os.listdir(folder)) if re.fullmatch(r"sdnnew\d\d\.pdf", n)]
    # The files are read side by side: the newest ones take pdftotext minutes each.
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count() or 1) as pool:
        texts = dict(zip((int(n[6:8]) for n in names), pool.map(lambda n: read_pdf(folder, n), names)))
    if not texts or min(texts) != FIRST_YEAR or sorted(texts) != list(range(FIRST_YEAR, max(texts) + 1)):
        sys.exit(f"{TOOL}: {folder} needs every sdnnewYY.pdf from 20{FIRST_YEAR} on, without a gap; "
                 f"found {sorted(texts)}")
    dates = first_listed(texts, pack_addresses(pack_text))
    text, dated, undated = rewrite(pack_text, dates)
    la.write_text(path, text)
    print(f"{PACK}: {dated} addresses dated from the change files of 20{FIRST_YEAR}-20{max(texts)}, "
          f"{undated} left without a date")


if __name__ == "__main__":
    main(sys.argv)
