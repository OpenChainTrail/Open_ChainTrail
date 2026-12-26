#!/usr/bin/env python3
"""Write the packs `tron-deposit-addresses.toml` and `tron-deposit-addresses-reported.toml` and
their address sets: Tron addresses that services gave their customers to pay into, found by who
pays the addresses' fees (ADR-0137).

    python3 -B tools/import_tron_deposits.py EXPORT data/labels

No request is made. EXPORT is what the Tron study writes at its end (ADR-0137 says how it is made;
its working data is kept outside the repository):

    EXPORT/deposits.json  {"as_of": "YYYY-MM-DD", "packs": {PACK ID: [entry, ...]}}
    EXPORT/<entry's file> one Tron address a line

An entry is one service: `entity`, `category`, `note` (what the name rests on, in plain words) and
`file`. A deposit address on Tron holds no TRX of its own: the service that gave it out lends it
the energy for its payments or sends it the TRX for the fee. An address is listed where every such
lender or payer it had serves one service only, and it paid no other service's wallet.

The two packs differ in whose the service's name is:

  tron-deposit-addresses           the wallets that lend or pay carry a name the built-in packs
                                   hold from a source of their own. The project's match (`derived`).
  tron-deposit-addresses-reported  the wallets' name is a third party's (`third_party`,
                                   `named_by`); that the address belongs to them is our match.

What the tool checks and does:

- every address passes Base58Check, or the run stops;
- an address is kept as its first KEY_BYTES bytes (ADR-0062), one set per service;
- an address another built-in pack labels on Tron, in a list or in a set, is left to that pack.
  Each such address is counted as carrying the same service's name or another's, and the counts
  are written into the pack: the measure of every run. A service is left out whole when more than
  one in OTHER_ONE_IN of its addresses carries another service's name;
- no address may stand under two services of the export, or the run stops;
- the addresses in `tron_deposit_corrections.json` (beside this file) were taken back after a check:
  those under "out" are left out, those under "low" stand in a set of their own at Low.

Standard library only.
"""

import collections
import hashlib
import json
import os
import sys
import tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402
import import_address_sets as sets  # noqa: E402
from import_address_sets import toml_str, write_bytes  # noqa: E402
from import_cospend_published import norm  # noqa: E402
from import_ledger_wallets import stem  # noqa: E402

TOOL = "tools/import_tron_deposits.py"
ADR = "ADR-0137"
KEY_BYTES = 8
RECORD = 20
SAMPLE = 3
OTHER_ONE_IN = 50
OTHER_MIN = 5
ROLE = "customer deposit address"
CORRECTIONS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tron_deposit_corrections.json")
LOW_NOTE = (" Low: the wallets this rests on were named by a lender of energy alone, and a second look found nothing "
            "else that ties them to the service.")

SHARED = ("A deposit address belongs to whichever customer was given it: the service holds the coins, and "
          "only the service can say whose the address is. That this address is one is OpenChainTrail's own "
          "match: every wallet that lent it energy or paid its fee serves this one service, and it paid no "
          "other service's wallet. On days not used to make the rule, 299,472 such matches were right and "
          "38 wrong.")
PACKS = {
    "tron-deposit-addresses": {
        "title": "Tron deposit addresses of services, matched by who pays their fees",
        "publisher": "OpenChainTrail (read from the Tron ledger; the services' names are the built-in packs')",
        "licence": "Ledger facts; the names are those the built-in packs hold for the wallets that pay the fees",
        "basis": "derived",
        "named_by": None,
        "caution": "OpenChainTrail's own match, not the service's statement. " + SHARED,
    },
    "tron-deposit-addresses-reported": {
        "title": "Tron deposit addresses of services a third party's public pages name, matched by who pays their fees",
        "publisher": "OpenChainTrail (read from the Tron ledger; the services' names are Arkham Intelligence's, read "
                     "from its public pages by a person)",
        "licence": "Ledger facts and the name of a service, as a third party's public page states it for the "
                   "wallets that pay the fees (facts, attributed to it; opened one at a time by a person)",
        "basis": "third_party",
        "named_by": "Arkham Intelligence",
        "caution": "The service's name is Arkham Intelligence's, a third party's, for the wallets that pay this "
                   "address's fees; the service has not confirmed it. " + SHARED,
    },
}


def read_export(directory):
    with open(os.path.join(directory, "deposits.json"), encoding="utf-8") as f:
        export = json.load(f)
    for pack, entries in export["packs"].items():
        if pack not in PACKS:
            raise ValueError(f"{pack}: not a pack this tool writes")
        for e in entries:
            with open(os.path.join(directory, e["file"]), encoding="utf-8") as f:
                e["addresses"] = [line.strip() for line in f if line.strip()]
    return export["packs"], export["as_of"], export.get("window", "")


def corrected(packs, corrections):
    """The export without the addresses taken back, and those kept at Low under an entry of their own. Stops
    where a correction names an address the export does not hold under that service."""
    new = {pack: [] for pack in packs}
    todo = {(norm(name), a): kind for kind in ("out", "low") for name, found in corrections.get(kind, {}).items()
            for a in found}
    for pack, entries in packs.items():
        for e in entries:
            kinds = collections.defaultdict(list)
            for a in e["addresses"]:
                kinds[todo.pop((norm(e["entity"]), a), "")].append(a)
            new[pack].append({**e, "addresses": kinds[""]})
            if kinds["low"]:
                new[pack].append({**e, "addresses": kinds["low"], "confidence": "low", "note": e["note"] + LOW_NOTE})
    if todo:
        raise ValueError(f"{len(todo)} corrections name an address the export does not hold, e.g. {sorted(todo)[:3]}")
    return new


def keyed(packs):
    """{first KEY_BYTES bytes: (address, pack id, entry)}; stops where an address fails its check
    or stands under two services."""
    mine = {}
    for pack, entries in packs.items():
        for e in entries:
            bad = []
            for a in e["addresses"]:
                if not la.tron(a):
                    bad.append(a)
                    continue
                key = bytes.fromhex(la.tron_to_hex(a))[:KEY_BYTES]
                had = mine.setdefault(key, (a, pack, e))
                if norm(had[2]["entity"]) != norm(e["entity"]):
                    raise ValueError(f"{a} stands under {had[2]['entity']} and {e['entity']}")
            if bad:
                raise ValueError(f"{e['entity']}: {len(bad)} addresses fail their checks, e.g. {bad[:3]}")
    return mine


def labelled_elsewhere(out_dir, mine):
    """{key: {normalised entity}} for those of `mine` another built-in pack labels on Tron."""
    found = collections.defaultdict(set)
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name[:-5] in PACKS or name in sets.YIELDING_PACKS:
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        for g in d.get("group", []):
            for a in g.get("tron", []):
                if la.tron(a):
                    key = bytes.fromhex(la.tron_to_hex(a))[:KEY_BYTES]
                    if key in mine:
                        found[key].add(norm(g.get("entity", "")))
        for s in d.get("set", []):
            if s.get("chain") != "tron":
                continue
            with open(os.path.join(out_dir, "sets", s["file"]), "rb") as f:
                data = f.read()
            width, entity = s.get("key_bytes") or RECORD, norm(s.get("entity", ""))
            for i in range(0, len(data), width):
                key = data[i:i + KEY_BYTES]
                if key in mine:
                    found[key].add(entity)
    return found


def select(packs, mine, elsewhere):
    by_entry = collections.defaultdict(dict)
    counts = collections.defaultdict(lambda: {"same": 0, "other": collections.Counter()})
    for key, (address, _pack, e) in mine.items():
        names = elsewhere.get(key)
        if names is None:
            by_entry[id(e)][key] = address
        elif norm(e["entity"]) in names:
            counts[id(e)]["same"] += 1
        else:
            counts[id(e)]["other"].update(sorted(names)[:1])
    results = []
    for pack, entries in packs.items():
        for e in entries:
            c = counts[id(e)]
            other = sum(c["other"].values())
            listed = len(by_entry[id(e)]) + c["same"] + other
            results.append({"pack": pack, "entry": e, "records": by_entry[id(e)], "listed": listed, "same": c["same"],
                            "other": other, "others": c["other"].most_common(3),
                            "refused": listed >= OTHER_MIN and other * OTHER_ONE_IN > listed})
    return results


def write_pack(out_dir, pack_id, results, as_of, window):
    meta = PACKS[pack_id]
    sets_dir = os.path.join(out_dir, "sets")
    os.makedirs(sets_dir, exist_ok=True)
    for name in os.listdir(sets_dir):
        if name.startswith(pack_id + "."):
            os.remove(os.path.join(sets_dir, name))
    blocks, total, same, other, services = [], 0, 0, 0, set()
    refused = [r for r in results if r["refused"]]
    for r in sorted((r for r in results if not r["refused"]), key=lambda r: (r["entry"]["entity"].lower(), r["entry"].get("confidence", ""))):
        e, records = r["entry"], r["records"]
        same += r["same"]
        other += r["other"]
        if not records:
            continue
        keys = sorted(records)
        data = b"".join(keys)
        low = e.get("confidence") == "low"
        file = f"{pack_id}.{stem(e['entity'])}{'-low' if low else ''}.tron.bin"
        write_bytes(os.path.join(sets_dir, file), data)
        sample = [records[keys[i]] for i in sorted({0, len(keys) // 2, len(keys) - 1})][:SAMPLE]
        blocks += ["", "[[set]]", f"entity = {toml_str(e['entity'])}", f'category = "{e["category"]}"',
                   f"role = {toml_str(ROLE)}", f"note = {toml_str(e['note'])}", *(['confidence = "low"'] if low else []), 'chain = "tron"',
                   f'file = "{file}"', f"count = {len(keys)}", f'sha3_256 = "{hashlib.sha3_256(data).hexdigest()}"',
                   f"key_bytes = {KEY_BYTES}", "sample = [" + ", ".join(toml_str(a) for a in sample) + "]"]
        total += len(keys)
        services.add(e["entity"])
    left = ("" if not refused else " Left out whole, because more than one in "
            f"{OTHER_ONE_IN} of the addresses carries another service's built-in label: "
            + ", ".join(f"{r['entry']['entity']} ({r['other']} of {r['listed']})" for r in refused) + ".")
    description = (
        "A deposit address on Tron holds no TRX: the service that gave it out lends it the energy for its payments "
        "or sends it the TRX for the fee. Listed is every address" + (f" seen in {window}" if window else "") +
        " whose lenders and fee payers all serve one service and that paid no other service's wallet: "
        f"{total:,} addresses of {len(services)} services. Counted in this run: of the addresses another built-in pack "
        f"already labels (left to that pack), {same:,} carry the same service's name and {other:,} another's." + left +
        f" Each address is kept as its first {KEY_BYTES} bytes, one set per service (ADR-0062, {ADR}).")
    lines = [f"# Generated by {TOOL} from the Tron study's export ({ADR}); do not edit.", "[pack]",
             f'id = "{pack_id}"', f"title = {toml_str(meta['title'])}",
             f"source = {toml_str('https://github.com/OpenChainTrail/Open_ChainTrail/blob/main/docs/decisions/0137-wallets-named-by-how-they-work.md')}",
             f"publisher = {toml_str(meta['publisher'])}", f"licence = {toml_str(meta['licence'])}",
             f'as_of = "{as_of}"', f"description = {toml_str(description)}", 'category = "exchange"',
             'confidence = "medium"', f'basis = "{meta["basis"]}"', f"caution = {toml_str(meta['caution'])}"]
    if meta["named_by"]:
        lines.append(f"named_by = {toml_str(meta['named_by'])}")
    la.write_text(os.path.join(out_dir, pack_id + ".toml"), "\n".join(lines + blocks) + "\n")
    return {"pack": pack_id, "addresses": total, "services": len(services), "same": same, "other": other,
            "refused": refused}


def write_sources(out_dir, summaries, results, as_of):
    md = ["## Tron deposit addresses by who pays their fees", "",
          f"Generated by `{TOOL}` ({ADR}) from the export of the Tron study of {as_of}: an address is listed where",
          "every wallet that lent it energy or paid its fee serves one service only (address sets in `sets/`, first",
          "8 bytes of each address). Medium, Low where the row says so. Not part of the weekly refresh: the list is made again with each study.",
          "", "| Pack | Service | Addresses | What the name rests on |", "|---|---|---:|---|"]
    for r in sorted(results, key=lambda r: (r["pack"], r["entry"]["entity"].lower())):
        e = r["entry"]
        state = "left out: mixed with another service's labels" if r["refused"] else f"{len(r['records']):,}"
        md.append(f"| `{r['pack']}` | {e['entity']} | {state} | {e['note']} |")
    md.append("")
    for s in summaries:
        md.append(f"`{s['pack']}`: {s['addresses']:,} addresses of {s['services']} services; of the addresses another "
                  f"pack already labels, {s['same']:,} carry the same name and {s['other']:,} another's.")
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


def run(export_dir, out_dir, corrections=None):
    packs, as_of, window = read_export(export_dir)
    packs = corrected(packs, corrections or {})
    mine = keyed(packs)
    results = select(packs, mine, labelled_elsewhere(out_dir, mine))
    summaries = [write_pack(out_dir, pack, [r for r in results if r["pack"] == pack], as_of, window)
                 for pack in PACKS if pack in packs]
    write_sources(out_dir, summaries, results, as_of)
    return summaries, results


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__.split("\n\n")[1])
    with open(CORRECTIONS, encoding="utf-8") as f:
        summaries, results = run(sys.argv[1], sys.argv[2], json.load(f))
    for r in results:
        if r["other"] or r["refused"]:
            print(f"{r['entry']['entity']}: {r['other']} of {r['listed']} addresses carry another name {r['others']}"
                  + (" - LEFT OUT" if r["refused"] else ""))
    for s in summaries:
        print(f"{s['pack']}: {s['addresses']:,} addresses of {s['services']} services "
              f"(already labelled elsewhere: {s['same']:,} same name, {s['other']:,} another)")


if __name__ == "__main__":
    main()
