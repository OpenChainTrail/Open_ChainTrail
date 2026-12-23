#!/usr/bin/env python3
"""Regenerate `codatta-sample.toml`: the named services in Codatta's public sample of address
annotations (built in by the owner's decision of 2026-12-22, ADR-0063 addendum of that day).

    curl -L -o Crypto-Address-Annotation-10K.csv \\
      https://huggingface.co/datasets/Humanbased-AI/Crypto-Address-Annotation-10K/resolve/main/Crypto-Address-Annotation-10K.csv
    python3 -B tools/import_codatta.py Crypto-Address-Annotation-10K.csv data/labels [--as-of YYYY-MM-DD]
    python3 -B tools/test_import_codatta.py

Codatta publishes 10,000 rows of its address annotations on Hugging Face (5,000 Bitcoin, 5,000
Ethereum; licence tag `openrail`); the full set is sold. A row has a chain, an address, a label,
an entity, categories and `src` ("ground_truth" or "external"). No row says where its name comes
from, so nothing here can be checked against a source: every label is Low with a caution, shown
beside a trace and never its end.

Taken: a row that names an entity and has a category of a service a trace can end at (CATEGORIES).
Left out, and counted: a row without an entity (a category alone names nobody); a row whose label
says the address is a caller or user of the service and not the service; categories of projects
and persons (charity, DAO, oracle and the like); an address that is not well formed; and an address
another built-in pack or address set labels (that pack says more about it). For those last rows
the tool counts how many name the same service as the other pack: that count, written into the
pack's description, is the only measurement the sample allows. Reads the file only: no request.
"""
import argparse
import csv
import datetime
import hashlib
import os
import re
import sys
import tomllib

import import_address_sets as sets
import label_addresses as la

TOOL = "tools/import_codatta.py"
PACK = "codatta-sample"
SOURCE = "https://huggingface.co/datasets/Humanbased-AI/Crypto-Address-Annotation-10K"
CHAINS = {"Bitcoin": "bitcoin", "Ethereum": "ethereum"}
# Codatta's category -> ours, the first of a row's categories found here, in this order.
CATEGORIES = [
    ("Exchange", "exchange"),
    ("Payments", "payment_processor"),
    ("Mixer", "mixer"),
    ("Gambling", "gambling"),
    ("Bridging", "bridge"),
    ("DEX", "dex"),
    ("Lending", "defi"),
    ("Derivatives", "defi"),
    ("Defi", "defi"),
]
# A label with one of these words says who used the service, not whose address it is.
NOT_THE_SERVICE = re.compile(r"(?i)(caller|user|depositor|customer)")
# The sample's spelling -> the name the other packs use.
NAMES = {"Mxc": "MEXC"}
# Where the sample's "Exchange" is not what the service is; the other packs say the same.
KINDS = {"CoinPayments": "payment_processor", "Celsius": "wallet_service"}
WORDS = {"wallet_service": "a service that held customers' coins", "exchange": "an exchange", "payment_processor": "a payment service", "mixer": "a mixer",
         "gambling": "a gambling service", "bridge": "a bridge", "dex": "a decentralised exchange",
         "defi": "a lending or trading protocol"}
CAUTION = ("From a public sample of Codatta's address annotations, a data set gathered from contributors "
           "and other collections. The sample states no source for a name, so this project could not "
           "check it. Read it as a pointer to look into, not as a finding.")


def toml_str(s):
    return sets.toml_str(s)


def same_name(a, b):
    """Whether two packs' names are one service: letters and digits only, a wallet number at the end
    left out, either inside the other ("Huobi" and "Huobi (HTX)")."""
    def norm(s):
        return re.sub(r"[^a-z0-9]", "", re.sub(r"(\s+\d+)+$", "", s.strip()).lower())
    x, y = norm(a), norm(b)
    return bool(x) and bool(y) and (x in y or y in x)


def labelled_elsewhere(out_dir):
    """What the other built-in packs say: ({(chain, address in lower case): {entity}},
    [(chain, form, key bytes, set of keys, entity)]) from their lists and their address sets."""
    listed, in_sets = {}, []
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name == PACK + ".toml":
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        for g in d.get("group", []):
            for chain in CHAINS.values():
                for a in g.get(chain, []):
                    a = a if isinstance(a, str) else a.get("address", "")
                    key = a.lower() if chain == "ethereum" else a
                    listed.setdefault((chain, key), set()).add(g.get("entity", ""))
        for s in d.get("set", []):
            if s.get("chain") not in CHAINS.values():
                continue
            with open(os.path.join(out_dir, "sets", s["file"]), "rb") as f:
                data = f.read()
            width = s.get("key_bytes") or (32 if s.get("form") in ("p2wsh", "p2tr") else 20)
            keys = {data[i:i + width] for i in range(0, len(data), width)}
            in_sets.append((s["chain"], s.get("form"), width, keys, s.get("entity", "")))
    return listed, in_sets


def elsewhere(chain, address, listed, in_sets):
    """The entities other packs give the address (an empty set: none labels it)."""
    found = set(listed.get((chain, address.lower() if chain == "ethereum" else address), ()))
    if chain == "ethereum":
        form, record = None, bytes.fromhex(address[2:])
    else:
        form, record = sets.bitcoin_program(address)
    for c, f, width, keys, entity in in_sets:
        if c == chain and f == form and record[:width] in keys:
            found.add(entity)
    return found


def read(text, listed=None, in_sets=()):
    """({(entity, category, src): {chain: [address]}}, counts, agreement) from the sample's text."""
    listed = listed or {}
    rows = list(csv.DictReader(text.splitlines()))
    if not rows or set(rows[0]) != {"chain", "address", "label", "entity", "categories", "src"}:
        raise ValueError(f"codatta: unexpected columns {sorted(rows[0]) if rows else []}")
    groups, seen = {}, set()
    counts = {"rows": len(rows), "taken": 0, "no_entity": 0, "not_the_service": 0, "other_category": 0,
              "invalid": 0, "repeated": 0, "labelled_elsewhere": 0}
    agreement = {"same": 0, "other": 0, "others": []}
    for r in rows:
        chain = CHAINS.get(r["chain"].strip())
        if chain is None:
            raise ValueError(f"codatta: a chain the tool does not know: {r['chain']!r}")
        entity = " ".join(r["entity"].split())
        entity = NAMES.get(entity, entity)
        if not entity:
            counts["no_entity"] += 1
            continue
        if NOT_THE_SERVICE.search(r["label"]):
            counts["not_the_service"] += 1
            continue
        theirs = {c.strip().strip('"') for c in r["categories"].split(";")}
        category = next((ours for name, ours in CATEGORIES if name in theirs), None)
        if category is None:
            counts["other_category"] += 1
            continue
        kind = KINDS.get(entity, category)
        raw = r["address"].strip()
        if chain == "ethereum":
            address = la.ethereum(raw)
            address = address.lower() if address else None
        else:
            address = raw if la.bitcoin(raw) and sets.bitcoin_program(raw) else None
        if address is None:
            counts["invalid"] += 1
            continue
        if (chain, address) in seen:
            counts["repeated"] += 1
            continue
        seen.add((chain, address))
        other = elsewhere(chain, address, listed, in_sets)
        if other:
            counts["labelled_elsewhere"] += 1
            # Only where both name a service of the same kind is it a comparison of names.
            if category == "exchange":
                if any(same_name(entity, o) for o in other):
                    agreement["same"] += 1
                else:
                    agreement["other"] += 1
                    agreement["others"].append((chain, address, entity, sorted(other)))
            continue
        src = r["src"].strip()
        if src not in ("ground_truth", "external"):
            raise ValueError(f"codatta: a src the tool does not know: {src!r}")
        groups.setdefault((entity, kind, src), {}).setdefault(chain, []).append(address)
        counts["taken"] += 1
    return groups, counts, agreement


def write(csv_path, out_dir, as_of):
    with open(csv_path, "rb") as f:
        data = f.read()
    listed, in_sets = labelled_elsewhere(out_dir)
    groups, counts, agreement = read(data.decode("utf-8"), listed, in_sets)
    if not groups:
        raise ValueError("codatta: no rows taken (format changed?)")
    per_chain = {c: sum(len(g.get(c, [])) for g in groups.values()) for c in CHAINS.values()}
    description = (
        f"The named services in the 10,000-row public sample of Codatta's address annotations: "
        f"{counts['taken']:,} addresses ({per_chain['bitcoin']:,} Bitcoin, {per_chain['ethereum']:,} Ethereum) "
        f"of {len({k[0] for k in groups}):,} services. A row is taken when it names a service a trace can end at; "
        f"left out are {counts['no_entity']:,} rows that name nobody, {counts['not_the_service']:,} whose label says "
        f"the address used the service, {counts['other_category']:,} of other kinds, {counts['invalid']:,} not well "
        f"formed, and {counts['labelled_elsewhere']:,} that another built-in pack labels. Of those last ones that "
        f"both name as an exchange's, {agreement['same']:,} name the same exchange and {agreement['other']:,} "
        f"another. The sample states no source for any name, so every label is Low: a name beside an address, "
        f"never the end of a trace (file SHA-256 {hashlib.sha256(data).hexdigest()[:16]}…).")
    lines = [
        f"# Generated by {TOOL} from Codatta's public sample; do not edit.",
        "[pack]",
        f'id = "{PACK}"',
        'title = "Codatta sample: services named in a public sample of address annotations"',
        f"source = {toml_str(SOURCE)}",
        'publisher = "Codatta (Humanbased-AI on Hugging Face); names gathered from contributors and other collections"',
        'licence = "OpenRAIL as tagged on the data set\'s page; only addresses, entity names and categories are taken; '
        'built in by the owner\'s decision of 2026-12-22"',
        f'as_of = "{as_of}"',
        f"description = {toml_str(description)}",
        'category = "unknown_service"',
        'confidence = "low"',
        'basis = "third_party"',
        f"caution = {toml_str(CAUTION)}",
    ]
    order = sorted(groups.items(), key=lambda kv: (kv[0][0].lower(), kv[0][1], kv[0][2]))
    for (entity, category, src), chains in order:
        role = f"named as {WORDS[category]} in Codatta's sample (marked \"{src}\" there, no source given)"
        lines += ["", "[[group]]", f"entity = {toml_str(entity)}", f'category = "{category}"', f"role = {toml_str(role)}"]
        for chain in CHAINS.values():
            if chains.get(chain):
                lines.append(f"{chain} = [")
                lines += [f"    {toml_str(a)}," for a in sorted(chains[chain])]
                lines.append("]")
    la.write_text(os.path.join(out_dir, PACK + ".toml"), "\n".join(lines) + "\n")
    return counts, agreement


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("csv")
    p.add_argument("out_dir")
    p.add_argument("--as-of", default=datetime.date.today().isoformat(), help="the day the file was read")
    a = p.parse_args()
    counts, agreement = write(a.csv, a.out_dir, a.as_of)
    print(PACK, counts, {k: v for k, v in agreement.items() if k != "others"})
    for row in agreement["others"]:
        print("  named otherwise:", *row, file=sys.stderr)


if __name__ == "__main__":
    main()
