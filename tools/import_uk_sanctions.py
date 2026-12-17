#!/usr/bin/env python3
"""Regenerate `uk-sanctions.toml`: the crypto addresses the UK Sanctions List prints.

    curl -L -o UK-Sanctions-List.xml https://sanctionslist.fcdo.gov.uk/docs/UK-Sanctions-List.xml
    python3 -B tools/import_uk_sanctions.py UK-Sanctions-List.xml data/labels

The UK Sanctions List (Foreign, Commonwealth and Development Office; Open Government Licence
v3.0) has no field for a crypto address: where it names one, it does so in the free text of a
designation's "Other Information" ("... the following crypto wallets are owned or controlled by
...: (1) ETH: 0x... (2) BNB: 0x... (3) USDT: T..."). This tool reads that text:

- a Tron or Bitcoin address is taken by its form and checksum;
- an EVM address is taken for Ethereum only where the last chain the words before it name, back
  to the previous address, is Ethereum ("ETH", "Ethereum", "ERC20"; not "Ethereum Classic"). The
  same address under "BNB" alone is on a chain the app does not read, and is counted as left out.
  A chain named in brackets right after an EVM address ("0x... (BSC)") is a layout no list uses
  today: it stops the run, for a person to look;
- an address the text wraps over two or more lines ("T...\n...") is joined, only when the joined
  string passes its checksum and no piece does on its own;
- anything that looks like an address and fails its checksum stops the run (a Base58 word in
  prose is passed over, and counted, unless the words just before it name Bitcoin).

A designation is the UK government's statement, so the basis is `official_act` and the category
`sanctioned`; an individual's entry carries "Individual" in its note, as the OFAC pack does, which
is what makes a trace follow through a sanctioned person's wallet (TRACING.md). Standard library only.
"""
import os
import re
import sys
import xml.etree.ElementTree as ET

import import_official as official
import label_addresses as la

TOOL = "tools/import_uk_sanctions.py"
PACK = "uk-sanctions"
URL = "https://sanctionslist.fcdo.gov.uk/docs/UK-Sanctions-List.xml"
ADDRESS = re.compile(r"0x[0-9a-fA-F]{40}(?![0-9a-fA-F])|\b(?:bc1[0-9a-z]{25,70}|[13T][1-9A-HJ-NP-Za-km-z]{25,34})\b")
ETHEREUM = re.compile(r"\b(?:ETH|Ethereum|ERC-?20)\b", re.I)
# The chains a list may name beside an EVM address. The last one named before an address decides;
# only an Ethereum word makes it Ethereum.
CHAINS = (r"Ethereum\s+Classic|ETC|ETH|Ethereum|ERC-?20|BNB\s+Smart\s+Chain|BNB|BSC|BEP-?20|Polygon|MATIC|"
          r"Arbitrum|Optimism|Avalanche|AVAX|Fantom|FTM|Tron|TRX|TRC-?20|Solana|SOL")
CHAIN_WORD = re.compile(r"\b(?:" + CHAINS + r")\b", re.I)
CHAIN_AFTER = re.compile(r"\s*\(\s*(?:" + CHAINS + r")\s*\)", re.I)
BITCOIN_WORD = re.compile(r"\b(?:BTC|XBT|Bitcoin)\b", re.I)
PIECE = re.compile(r"[0-9A-Za-z]+")
MAX_PIECES = 4  # an address wrapped over at most this many lines


def _valid(raw):
    """The address `raw` is, by its checksum (an EVM one only in mixed case, EIP-55), or None."""
    if raw.startswith("0x"):
        body = raw[2:]
        return la.ethereum(raw) if body != body.lower() and body != body.upper() else None
    return la.classify(raw)


def join_wrapped(text):
    """The text with each address the list wrapped over lines joined, and the joined addresses.
    Pieces are joined only across whitespace, only when the joined string passes its checksum
    and no piece is a valid address on its own (so a wrong join is as unlikely as a checksum
    collision)."""
    pieces = list(PIECE.finditer(text))
    out, joined, last, i = [], [], 0, 0
    while i < len(pieces):
        first = pieces[i].group(0)
        if first.startswith(("0x", "bc1", "1", "3", "T")) and la.classify(first) is None:
            for j in range(i + 1, min(i + MAX_PIECES, len(pieces))):
                gap = text[pieces[j - 1].end():pieces[j].start()]
                if not gap or not gap.isspace() or la.classify(pieces[j].group(0)) is not None:
                    break
                raw = "".join(p.group(0) for p in pieces[i:j + 1])
                if len(raw) > 90:
                    break
                if _valid(raw):
                    out += [text[last:pieces[i].start()], raw]
                    joined.append(raw)
                    last = pieces[j].end()
                    i = j
                    break
        i += 1
    out.append(text[last:])
    return "".join(out), joined
MIN_DESIGNATIONS = 1000  # the list has thousands; fewer means another file


def addresses(text, passed=None):
    """((chain, address) in order, EVM addresses left out for naming no chain we read). Base58
    words of an address's length that fail their checksum and are taken for prose are appended
    to `passed` when given."""
    text, _joined = join_wrapped(text)
    found, left_out, last = [], [], 0
    for m in ADDRESS.finditer(text):
        raw, before = m.group(0), text[last:m.start()]
        last = m.end()
        if raw.startswith("0x"):
            address = la.ethereum(raw)
            if address is None:
                raise ValueError(f"an EVM address that fails its checksum: {raw}")
            if CHAIN_AFTER.match(text, m.end()):
                raise ValueError(f"a chain named in brackets after {raw}: a layout this tool does not read")
            named = CHAIN_WORD.findall(before)
            last_named = named[-1] if named else ""
            ethereum = bool(ETHEREUM.fullmatch(last_named)) and "classic" not in last_named.lower()
            if ethereum or (found and found[-1][0] == "ethereum" and not before.strip(" ;,\n\t")):
                found.append(("ethereum", address))
            else:
                left_out.append(address)
            continue
        if raw.startswith("T"):
            address = la.tron(raw)
            if address is None:
                raise ValueError(f"a Tron address that fails its checksum: {raw}")
            found.append(("tron", address))
            continue
        address = la.bitcoin(raw)
        if address is None:
            # Base58 words of the right length occur in prose; a "bc1" form, or one the words
            # just before it name Bitcoin for, is surely meant.
            if raw.startswith("bc1") or BITCOIN_WORD.search(" ".join(re.findall(r"[A-Za-z]+", before)[-3:])):
                raise ValueError(f"a Bitcoin address that fails its checksum: {raw}")
            if passed is not None:
                passed.append(raw)
            continue
        found.append(("bitcoin", address))
    taken = {a for _c, a in found}
    return found, [a for a in left_out if a not in taken]


def iso(date):
    d, m, y = date.split("/")
    return f"{y}-{m}-{d}"


def read(path, min_designations=MIN_DESIGNATIONS):
    root = ET.parse(path).getroot()
    designations = root.findall("Designation")
    if root.tag != "Designations" or len(designations) < min_designations:
        raise ValueError(f"{len(designations)} designations: not the UK Sanctions List (format changed?)")
    rows, left_out, passed = [], [], []
    for d in designations:
        text = " ".join(e.text or "" for e in d.findall("OtherInformation"))
        found, out = addresses(text, passed)
        left_out += out
        if not found:
            continue
        primary = next(n for n in d.find("Names") if (n.findtext("NameType") or "") == "Primary Name")
        name = " ".join((primary.findtext(f"Name{i}") or "").strip() for i in range(1, 7)).split()
        kind = (d.findtext("IndividualEntityShip") or "").strip()
        if kind not in ("Individual", "Entity"):
            raise ValueError(f"{d.findtext('UniqueID')}: neither an individual nor an entity: {kind!r}")
        rows.append({
            "id": d.findtext("UniqueID").strip(), "name": " ".join(name), "kind": kind,
            "regime": (d.findtext("RegimeName") or "").strip(),
            "designated": iso(d.findtext("DateDesignated").strip()), "addresses": found,
        })
    report_passed(passed)
    return rows, left_out, iso(root.findtext("DateGenerated").strip())


def report_passed(passed):
    if passed:
        print(f"{len(passed)} address-like word(s) failed their checksum and were passed over as prose: "
              f"{', '.join(sorted(set(passed))[:10])}", file=sys.stderr)


def write(rows, left_out, as_of, out_dir):
    q = official.toml_str
    lines = [
        f"# Generated by {TOOL} from the UK Sanctions List; do not edit.",
        "[pack]",
        f"id = {q(PACK)}",
        f"title = {q('UK Sanctions List: crypto addresses named in designations')}",
        f"source = {q(URL)}",
        f"publisher = {q('UK Foreign, Commonwealth and Development Office')}",
        f"licence = {q('Open Government Licence v3.0 (contains public sector information licensed under it)')}",
        f"as_of = {q(as_of)}",
        "description = " + q(
            "Addresses a UK designation names in its \"Other Information\" as owned, controlled by or "
            "associated with a sanctioned person or entity. Dealing with them may be prohibited in the UK. "
            "An EVM address is taken only where the text names Ethereum for it."),
        'category = "sanctioned"',
        'confidence = "high"',
        'basis = "official_act"',
    ]
    n = {"bitcoin": 0, "ethereum": 0, "tron": 0}
    for r in sorted(rows, key=lambda r: r["id"]):
        lines += ["", "[[group]]", f"entity = {q(r['name'])}",
                  f"note = {q('UK Sanctions List ' + r['id'] + '; ' + r['kind'] + '; designated ' + r['designated'] + '; ' + r['regime'])}"]
        for chain in ("bitcoin", "ethereum", "tron"):
            mine = list(dict.fromkeys(a for c, a in r["addresses"] if c == chain))
            n[chain] += len(mine)
            if mine:
                lines.append(f"{chain} = [")
                lines += [f"    {q(a)}," for a in mine]
                lines.append("]")
    la.write_text(os.path.join(out_dir, PACK + ".toml"), "\n".join(lines) + "\n")
    body = "\n".join([
        "## UK Sanctions List",
        "",
        f"`{PACK}.toml`, written by `{TOOL}` from the UK Sanctions List ({URL}; Open Government Licence",
        "v3.0). The list has no address field: the addresses are read from the free text of a designation's",
        "\"Other Information\", each by its checksum, an EVM address only where the text names Ethereum.",
        "",
        f"As of {as_of}: {sum(n.values())} addresses ({n['bitcoin']} Bitcoin, {n['ethereum']} Ethereum, "
        f"{n['tron']} Tron) of {len(rows)} designations ({', '.join(r['id'] for r in sorted(rows, key=lambda r: r['id']))}); "
        f"{len(set(left_out))} EVM addresses left out, named only for a chain the app does not read.",
    ])
    official.replace_section(os.path.join(out_dir, "SOURCES.md"), TOOL, body)
    return n


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    rows, left_out, as_of = read(sys.argv[1])
    n = write(rows, left_out, as_of, sys.argv[2])
    print(f"{PACK}: {sum(n.values())} addresses {n} of {len(rows)} designations, as of {as_of}; "
          f"{len(set(left_out))} EVM addresses left out (no Ethereum named)")


if __name__ == "__main__":
    main()
