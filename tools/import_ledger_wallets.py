#!/usr/bin/env python3
"""Write the packs `ledger-wallets.toml` and `ledger-wallets-reported.toml` and their address sets:
services' Bitcoin wallets as a grouping of the whole ledger by shared spending finds them, each
built in as a short list of its addresses (ADR-0135).

    python3 -B tools/import_ledger_wallets.py EXPORT data/labels

No request is made. EXPORT is what the whole-ledger study writes at its end (ADR-0135 says how it
is made; its working data, about 12 GB, is kept outside the repository):

    EXPORT/wallets.json   {"as_of": "YYYY-MM-DD", "packs": {PACK ID: [entry, ...]}}
    EXPORT/<entry's file> one Bitcoin address a line

An entry is one service at one confidence: `entity`, `category`, `confidence` ("medium" or "low"),
`note` (what the name rests on, in plain words), `wallet_addresses` (how many addresses the named
groups hold) and `file`. Its addresses are the short list of the service's wallets: the smallest
part, picked greedily, that puts at least one listed address into every shared spend the wallet
made. The rest of a wallet takes the name where it is spent together with a listed address
(TRACING.md, same-wallet rule).

The two packs differ in whose the name is:

  ledger-wallets           a name with a source of its own: an address the service publishes, an
                           official list, labels the built-in packs hold inside the group, a dated
                           public event read on the ledger. The project's match (`derived`).
  ledger-wallets-reported  a name a third party's public page gives for one or a few addresses of
                           the wallet (`third_party`, `named_by`), read by a person; that the
                           other addresses belong to that wallet is the project's match.

What the tool checks and does:

- every address passes its own check (Base58Check or Bech32), or the run stops;
- an address is kept as its first KEY_BYTES bytes (ADR-0062), one set per service, confidence and
  address form;
- an address another built-in pack labels, in a list or in a set, is left to that pack. Each such
  address is counted as carrying the same service's name or another's, and the counts are written
  into the pack: the measure of every run. A service is left out whole when more than one in
  OTHER_ONE_IN of its listed addresses carries another service's name;
- no address may stand under two services of the export, or the run stops.

Standard library only.
"""

import collections
import hashlib
import json
import os
import re
import sys
import tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402
import import_address_sets as sets  # noqa: E402
from import_address_sets import bitcoin_program, toml_str, write_bytes  # noqa: E402
from import_cospend_published import norm  # noqa: E402

TOOL = "tools/import_ledger_wallets.py"
KEY_BYTES = 8
SAMPLE = 3
FORMS = ("p2pkh", "p2sh", "p2wpkh", "p2wsh", "p2tr")
# A service is left out when more than one in this many of its listed addresses carries another
# service's built-in label: its wallet is mixed, or one of the two names is wrong.
OTHER_ONE_IN = 50
# Fewer addresses than this say nothing about a wallet either way.
OTHER_MIN = 5
LEDGER = "https://registry.opendata.aws/aws-public-blockchain/"
ADR = "ADR-0135"

SHARED = ("That this address belongs to the wallet is OpenChainTrail's own match: it was spent together, directly "
          "or through other addresses, with the wallet's other addresses. Most addresses of a service's wallet "
          "are deposit addresses it gave its customers: the service holds the coins, the customer is whoever "
          "was given the address. A grouping by shared spending can join another owner's addresses to a wallet.")
PACKS = {
    "ledger-wallets": {
        "title": "Services' Bitcoin wallets named from the whole ledger (OpenChainTrail's own match)",
        "publisher": "OpenChainTrail (the grouping is read from the Bitcoin ledger; what each name rests on is in its note)",
        "licence": "Ledger facts; each name rests on what its note says: an address the service publishes, an "
                   "official list, a built-in label or a dated public event (ADR-0135)",
        "basis": "derived",
        "named_by": None,
        "what": "A wallet is named where it holds an address the service publishes itself or an official list "
                "names, labels the built-in packs already carry, or the trace of a dated public event; each "
                "set's note says which.",
        "caution": "OpenChainTrail's own match, not the service's statement. The wallet this address is in is named "
                   "for the reason given with the label. " + SHARED + " If the name the match rests on is wrong, "
                   "so is this one.",
    },
    "ledger-wallets-reported": {
        "title": "Bitcoin wallets a third party's public pages name, completed from the whole ledger",
        "publisher": "OpenChainTrail (the grouping is read from the Bitcoin ledger; the names are Arkham Intelligence's, "
                     "read from its public pages by a person)",
        "licence": "Ledger facts and the name of a service, as a third party's public page states it for one or a "
                   "few addresses (facts, attributed to it; opened one at a time by a person, nothing read by a "
                   "program; ADR-0135)",
        "basis": "third_party",
        "named_by": "Arkham Intelligence",
        # The name is what a label is asked about: its source is where a person can see it said, not where the
        # ledger is kept (which the description says).
        "source": "https://intel.arkm.com/",
        "what": "A wallet is named here as Arkham Intelligence's public pages name its main address, a hot "
                "wallet or the wallets that pay into it; the service has not confirmed the name. Where we had "
                "a name of our own to compare, the page agreed for 14 of 16 Bitcoin wallets.",
        "caution": "Arkham Intelligence, a third party, gives this name on its public pages for one or a few "
                   "addresses of the wallet this address is in; the service has not confirmed it. " + SHARED,
    },
}
LOW = " Reported only: nothing we could test confirms the name, so it never ends a trace."
MARKET = " The name of a market for illegal goods says nothing about who was given this address or why they paid."


def stem(entity):
    return re.sub(r"[^a-z0-9]+", "-", entity.lower()).strip("-")


def read_export(directory):
    """{pack id: [entry + "addresses": [...]]} and the export's date."""
    with open(os.path.join(directory, "wallets.json"), encoding="utf-8") as f:
        export = json.load(f)
    for pack, entries in export["packs"].items():
        if pack not in PACKS:
            raise ValueError(f"{pack}: not a pack this tool writes")
        for e in entries:
            if e["confidence"] not in ("medium", "low"):
                raise ValueError(f"{e['entity']}: confidence {e['confidence']!r} (medium or low: the wallet's "
                                 "other addresses follow by an inference)")
            with open(os.path.join(directory, e["file"]), encoding="utf-8") as f:
                e["addresses"] = [line.strip() for line in f if line.strip()]
    return export["packs"], export["as_of"]


def keyed(packs):
    """{form: {first KEY_BYTES bytes: (address, pack id, entry)}}; stops where an address fails its
    check or stands under two services."""
    mine = {form: {} for form in FORMS}
    for pack, entries in packs.items():
        for e in entries:
            bad = []
            for a in e["addresses"]:
                got = bitcoin_program(a)
                if got is None:
                    bad.append(a)
                    continue
                had = mine[got[0]].setdefault(got[1][:KEY_BYTES], (a, pack, e))
                if norm(had[2]["entity"]) != norm(e["entity"]):
                    raise ValueError(f"{a} stands under {had[2]['entity']} and {e['entity']}")
            if bad:
                raise ValueError(f"{e['entity']}: {len(bad)} addresses fail their checks, e.g. {bad[:3]}")
    return mine


def labelled_elsewhere(out_dir, mine):
    """{(form, key): {normalised entity}} for those of `mine` that a built-in pack other than this
    tool's labels on Bitcoin, in a list or in an address set."""
    found = collections.defaultdict(set)
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name[:-5] in PACKS or name in sets.YIELDING_PACKS:
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        for g in d.get("group", []):
            for a in g.get("bitcoin", []):
                got = bitcoin_program(a)
                if got and got[1][:KEY_BYTES] in mine[got[0]]:
                    found[(got[0], got[1][:KEY_BYTES])].add(norm(g.get("entity", "")))
        for s in d.get("set", []):
            if s.get("chain") != "bitcoin":
                continue
            with open(os.path.join(out_dir, "sets", s["file"]), "rb") as f:
                data = f.read()
            width = s.get("key_bytes") or (32 if s["form"] in ("p2wsh", "p2tr") else 20)
            keys, entity = mine[s["form"]], norm(s.get("entity", ""))
            for i in range(0, len(data), width):
                key = data[i:i + KEY_BYTES]
                if key in keys:
                    found[(s["form"], key)].add(entity)
    return found


def select(packs, mine, elsewhere):
    """Per entry: the keys to write by form, and what was counted. An entry whose listed addresses
    carry another service's label too often is left out whole."""
    by_entry = collections.defaultdict(lambda: {form: {} for form in FORMS})
    counts = collections.defaultdict(lambda: {"same": 0, "other": collections.Counter()})
    for form, keys in mine.items():
        for key, (address, _pack, e) in keys.items():
            names = elsewhere.get((form, key))
            if names is None:
                by_entry[id(e)][form][key] = address
            elif norm(e["entity"]) in names:
                counts[id(e)]["same"] += 1
            else:
                counts[id(e)]["other"].update(sorted(names)[:1])
    results = []
    for pack, entries in packs.items():
        for e in entries:
            c = counts[id(e)]
            other = sum(c["other"].values())
            listed = sum(len(v) for v in by_entry[id(e)].values()) + c["same"] + other
            refused = listed >= OTHER_MIN and other * OTHER_ONE_IN > listed
            results.append({"pack": pack, "entry": e, "forms": by_entry[id(e)], "listed": listed,
                            "same": c["same"], "other": other, "others": c["other"].most_common(3),
                            "refused": refused})
    return results


def write_pack(out_dir, pack_id, results, as_of):
    meta = PACKS[pack_id]
    sets_dir = os.path.join(out_dir, "sets")
    os.makedirs(sets_dir, exist_ok=True)
    for name in os.listdir(sets_dir):
        if name.startswith(pack_id + "."):
            os.remove(os.path.join(sets_dir, name))
    blocks, total, wallets, same, other, services = [], 0, 0, 0, 0, set()
    refused = [r for r in results if r["refused"]]
    for r in sorted((r for r in results if not r["refused"]), key=lambda r: (r["entry"]["entity"].lower(),
                                                                             r["entry"]["confidence"])):
        e = r["entry"]
        same += r["same"]
        other += r["other"]
        low = e["confidence"] == "low"
        market = e["category"] == "darknet"
        written = False
        for form in FORMS:
            records = r["forms"][form]
            if not records:
                continue
            keys = sorted(records)
            data = b"".join(keys)
            file = f"{pack_id}.{stem(e['entity'])}" + (".low" if low else "") + f".{form}.bin"
            write_bytes(os.path.join(sets_dir, file), data)
            sample = [records[keys[i]] for i in sorted({0, len(keys) // 2, len(keys) - 1})][:SAMPLE]
            blocks += ["", "[[set]]", f"entity = {toml_str(e['entity'])}", f'category = "{e["category"]}"']
            if low:
                blocks.append('confidence = "low"')
            blocks.append(f"note = {toml_str(e['note'])}")
            if low or market:
                blocks.append("caution = " + toml_str(meta["caution"] + (MARKET if market else "") + (LOW if low else "")))
            blocks += ['chain = "bitcoin"', f'form = "{form}"', f'file = "{file}"', f"count = {len(keys)}",
                       f'sha3_256 = "{hashlib.sha3_256(data).hexdigest()}"', f"key_bytes = {KEY_BYTES}",
                       "sample = [" + ", ".join(toml_str(a) for a in sample) + "]"]
            total += len(keys)
            written = True
        if written:
            services.add(e["entity"])
            wallets += e.get("wallet_addresses", 0)
    left = ("" if not refused else " Left out whole, because more than one in "
            f"{OTHER_ONE_IN} of the listed addresses carries another service's built-in label: "
            + ", ".join(f"{r['entry']['entity']} ({r['other']} of {r['listed']})" for r in refused) + ".")
    description = (
        "Every shared spend of the Bitcoin ledger to " + as_of + " groups the addresses it spends, the payments "
        "several parties built left out (ADR-0135 point 1). " + meta["what"] + " Built in is not the wallet but its "
        f"short list: the smallest part that puts a listed address into every shared spend the wallet made, "
        f"{total:,} addresses of {len(services)} services whose wallets hold about {wallets:,}; the rest of a "
        "wallet takes the name where it is spent together with a listed address. Counted in this run: of the "
        f"listed addresses another built-in pack already labels (left to that pack), {same:,} carry the same "
        f"service's name and {other:,} another's." + left + f" Each address is kept as its first {KEY_BYTES} bytes, "
        "one set per service and address form (ADR-0062, ADR-0135).")
    lines = [
        f"# Generated by {TOOL} from the whole-ledger study's export ({ADR}); do not edit.",
        "[pack]",
        f'id = "{pack_id}"',
        f"title = {toml_str(meta['title'])}",
        f"source = {toml_str(meta.get('source', LEDGER))}",
        f"publisher = {toml_str(meta['publisher'])}",
        f"licence = {toml_str(meta['licence'])}",
        f'as_of = "{as_of}"',
        f"description = {toml_str(description)}",
        'category = "exchange"',
        'confidence = "medium"',
        f'basis = "{meta["basis"]}"',
        f"caution = {toml_str(meta['caution'])}",
    ]
    if meta["named_by"]:
        lines.append(f"named_by = {toml_str(meta['named_by'])}")
    la.write_text(os.path.join(out_dir, pack_id + ".toml"), "\n".join(lines + blocks) + "\n")
    return {"pack": pack_id, "addresses": total, "services": len(services), "wallets": wallets, "same": same,
            "other": other, "refused": refused}


def write_sources(out_dir, summaries, results, as_of):
    md = [
        "## Services' Bitcoin wallets from the whole ledger",
        "",
        f"Generated by `{TOOL}` ({ADR}) from the export of the whole-ledger study of {as_of}: every shared",
        "spend of the ledger groups its addresses, a group is named by what its note says, and the short list",
        "of each wallet is built in (address sets in `sets/`, first 8 bytes of each address). Medium at most;",
        "Low where the name is only reported. Not part of the weekly refresh: the list is made again with",
        "each regrouping.",
        "",
        "| Pack | Service | Confidence | Addresses listed | Addresses in the wallets | What the name rests on |",
        "|---|---|---|---:|---:|---|",
    ]
    for r in sorted(results, key=lambda r: (r["pack"], r["entry"]["entity"].lower(), r["entry"]["confidence"])):
        e = r["entry"]
        written = sum(len(v) for v in r["forms"].values())
        state = "left out: mixed with another service's labels" if r["refused"] else f"{written:,}"
        md.append(f"| `{r['pack']}` | {e['entity']} | {e['confidence']} | {state} | "
                  f"{e.get('wallet_addresses', 0):,} | {e['note']} |")
    md.append("")
    for s in summaries:
        md.append(f"`{s['pack']}`: {s['addresses']:,} addresses of {s['services']} services; of the listed addresses "
                  f"another pack already labels, {s['same']:,} carry the same name and {s['other']:,} another's.")
    path = os.path.join(out_dir, "SOURCES.md")
    if os.path.exists(path):
        begin = f"<!-- BEGIN generated by {TOOL}; edit the tool, not this section -->"
        end = f"<!-- END generated by {TOOL} -->"
        block = f"{begin}\n" + "\n".join(md).rstrip() + f"\n{end}"
        with open(path, encoding="utf-8") as f:
            text = f.read()
        if begin in text and end in text:
            head, rest = text.split(begin, 1)
            text = head + block + rest.split(end, 1)[1]
        else:
            text = text.rstrip() + "\n\n" + block + "\n"
        la.write_text(path, text)
        sets.write_sources(out_dir)


def run(export_dir, out_dir):
    packs, as_of = read_export(export_dir)
    mine = keyed(packs)
    results = select(packs, mine, labelled_elsewhere(out_dir, mine))
    summaries = [write_pack(out_dir, pack, [r for r in results if r["pack"] == pack], as_of) for pack in PACKS
                 if pack in packs]
    write_sources(out_dir, summaries, results, as_of)
    return summaries, results


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__.split("\n\n")[1])
    summaries, results = run(sys.argv[1], sys.argv[2])
    for r in results:
        if r["other"] or r["refused"]:
            print(f"{r['entry']['entity']}: {r['other']} of {r['listed']} listed addresses carry another name "
                  f"{r['others']}" + (" - LEFT OUT" if r["refused"] else ""))
    for s in summaries:
        print(f"{s['pack']}: {s['addresses']:,} addresses of {s['services']} services "
              f"(already labelled elsewhere: {s['same']:,} same name, {s['other']:,} another)")


if __name__ == "__main__":
    main()
