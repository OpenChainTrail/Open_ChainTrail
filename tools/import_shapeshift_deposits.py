#!/usr/bin/env python3
"""Regenerate `shapeshift-deposits-2019.toml`: Bitcoin deposit addresses of the ShapeShift swap
service of 2019 and 2020, from a research data set (ADR-0111).

    git clone --depth 1 https://github.com/blocksecteam/bitcoinmixing
    python3 -B tools/import_shapeshift_deposits.py bitcoinmixing data/labels
    python3 -B tools/import_shapeshift_deposits.py bitcoinmixing --check DIR [--fetch N]   # the ledger sample
    python3 -B tools/test_import_shapeshift_deposits.py

The data set is the one of "Towards Understanding and Demystifying Bitcoin Mixing Services" (Wu,
Hu, Zhou, Wang, Luo, Wang, Zhang, Ren; The Web Conference 2021). Its authors recorded the swaps
ShapeShift's own public interface listed between 2019-11-07 and 2020-03-18 (coin in, coin out,
amount, time) and matched each Bitcoin one to the payment on the ledger: `txId` pays `serviceAddr`
the `amount`. `serviceAddr` is then the address ShapeShift gave that customer to pay into. The
match is theirs, not ShapeShift's statement, so the pack is `third_party`.

What this project could check is the ledger (`--check`): for a sample of the addresses drawn by a
fixed seed, one request each to mempool.space with a pause, it counts whether the transaction
named pays the address exactly the amount recorded, whether the address was paid once and spent
once, and how many of the other addresses spent with it are in the data set too. The counts are
kept in tools/fixtures/shapeshift_deposits/ledger-sample.json and written into the pack's
description; the answers themselves stay in DIR.

Left out, and counted: an address that is not well formed, and one another built-in pack or
address set labels. The data set is a fixed file of 2021; the repository states no licence.
The file is read as data, never run. Standard library only.
"""
import argparse
import datetime
import hashlib
import json
import os
import random
import sys
import time
import urllib.request

import import_address_sets as sets
import import_codatta as codatta
import label_addresses as la

TOOL = "tools/import_shapeshift_deposits.py"
PACK = "shapeshift-deposits-2019"
SOURCE = "https://github.com/blocksecteam/bitcoinmixing"
FILE = os.path.join("data", "shapeshift_mixing_transactions.json")
FIELDS = ["txId", "serviceAddr", "amount", "outputCoin", "outputType", "withdrawAddr", "withdrawTx"]
ENTITY = "ShapeShift"
FIRST, LAST = "2019-11-07", "2020-03-18"
AS_OF = "2021-04-15"  # the day of the data set's last commit
MIN_ADDRESSES = 5_000
SAMPLE_SEED = 7
PAUSE_SECONDS = 3
SAMPLE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures", "shapeshift_deposits",
                      "ledger-sample.json")
CAUTION = ("Named by researchers, not by ShapeShift: they matched the swaps ShapeShift's public interface "
           "listed in 2019 and 2020 to payments on the ledger. The address was given to one customer for one "
           "swap; what was paid in left ShapeShift as another coin, to an address only its records name. "
           "ShapeShift stopped holding customers' funds in 2021.")


def read(text):
    """[(address, transaction id, amount in satoshi)] from the data set's file, in its order."""
    d = json.loads(text)
    fields = [f.get("name") for f in d.get("schema", {}).get("fields", [])]
    if fields != FIELDS:
        raise ValueError(f"shapeshift-deposits: unexpected fields {fields}")
    rows = []
    for r in d["data"]:
        rows.append((str(r["serviceAddr"]).strip(), str(r["txId"]).strip(), round(float(r["amount"]) * 1e8)))
    return rows


def select(rows, listed=None, in_sets=()):
    """(sorted addresses taken, counts): well formed, once each, labelled by no other pack."""
    counts = {"rows": len(rows), "taken": 0, "invalid": 0, "repeated": 0, "labelled_elsewhere": 0, "same": 0,
              "other": 0}
    taken, seen = [], set()
    for address, _, _ in rows:
        if not (la.bitcoin(address) and sets.bitcoin_program(address)):
            counts["invalid"] += 1
            continue
        if address in seen:
            counts["repeated"] += 1
            continue
        seen.add(address)
        other = codatta.elsewhere("bitcoin", address, listed or {}, in_sets)
        if other:
            counts["labelled_elsewhere"] += 1
            counts["same" if any(codatta.same_name(ENTITY, o) for o in other) else "other"] += 1
            continue
        taken.append(address)
    counts["taken"] = len(taken)
    return sorted(taken), counts


def check_one(address, txid, sats, txs, known):
    """What the ledger says of one address, from mempool.space's list of its transactions."""
    by_id = {t["txid"]: t for t in txs}
    paid = [t for t in txs if any(o.get("scriptpubkey_address") == address for o in t["vout"])]
    spent = [t for t in txs if any(i.get("prevout", {}).get("scriptpubkey_address") == address for i in t["vin"])]
    t = by_id.get(txid)
    amount = bool(t) and any(o.get("scriptpubkey_address") == address and o["value"] == sats for o in t["vout"])
    others = set()
    for s in spent:
        others |= {i.get("prevout", {}).get("scriptpubkey_address") for i in s["vin"]} - {address, None}
    return {"amount": amount, "paid": len(paid), "spent": len(spent), "others": len(others),
            "others_known": len(others & known)}


def check(rows, directory, fetch=0, get=None, pause=PAUSE_SECONDS):
    """The ledger sample: reads up to `fetch` more addresses into `directory`, then counts every saved one."""
    first = {}
    for address, txid, sats in rows:
        first.setdefault(address, (txid, sats))
    known = set(first)
    order = sorted(known)
    random.Random(SAMPLE_SEED).shuffle(order)
    os.makedirs(directory, exist_ok=True)
    if get is None:
        def get(url):
            req = urllib.request.Request(url, headers={"User-Agent": "label-research"})
            with urllib.request.urlopen(req, timeout=30) as r:
                return r.read()
    read_now = 0
    for address in order:
        if read_now >= fetch:
            break
        path = os.path.join(directory, address + ".json")
        if os.path.exists(path):
            continue
        body = get(f"https://mempool.space/api/address/{address}/txs")
        json.loads(body)
        with open(path, "wb") as f:
            f.write(body)
        read_now += 1
        time.sleep(pause)
    total = {"addresses": 0, "amount": 0, "paid_once_spent_once": 0, "spent_with_others": 0, "others": 0,
             "others_known": 0}
    for address in order:
        path = os.path.join(directory, address + ".json")
        if not os.path.exists(path):
            continue
        with open(path, "rb") as f:
            one = check_one(address, *first[address], json.load(f), known)
        total["addresses"] += 1
        total["amount"] += one["amount"]
        total["paid_once_spent_once"] += one["paid"] == 1 and one["spent"] == 1
        total["spent_with_others"] += one["others"] > 0
        total["others"] += one["others"]
        total["others_known"] += one["others_known"]
    return total


def pack_text(addresses, counts, sample, digest):
    description = (
        f"{counts['taken']:,} Bitcoin addresses that ShapeShift, the swap service, gave customers to pay into "
        f"between {FIRST} and {LAST}, as the authors of a paper at The Web Conference 2021 matched them: they "
        f"recorded the swaps ShapeShift's own public interface listed and found each Bitcoin one's payment on the "
        f"ledger. Left out: {counts['invalid']:,} addresses not well formed and {counts['labelled_elsewhere']:,} "
        f"another built-in pack labels ({counts['same']:,} as ShapeShift, {counts['other']:,} as another service). "
        f"Checked by this project on the ledger for {sample['addresses']:,} addresses drawn by a fixed seed: "
        f"{sample['amount']:,} were paid exactly the amount recorded by the transaction named, "
        f"{sample['paid_once_spent_once']:,} were paid once and spent once, and of the {sample['others']:,} other "
        f"addresses spent in one transaction with them, {sample['others_known']:,} are in the data set too: one "
        f"wallet. That the wallet is ShapeShift's rests on the authors' record "
        f"(file SHA-256 {digest[:16]}…).")
    lines = [
        f"# Generated by {TOOL} from the data set of blocksecteam/bitcoinmixing; do not edit.",
        "[pack]",
        f'id = "{PACK}"',
        'title = "ShapeShift deposit addresses of 2019 and 2020, from a research data set"',
        f"source = {sets.toml_str(SOURCE)}",
        'publisher = "Wu, Hu, Zhou, Wang, Luo, Wang, Zhang and Ren, \\"Towards Understanding and Demystifying '
        'Bitcoin Mixing Services\\", The Web Conference 2021 (data set at blocksecteam/bitcoinmixing)"',
        'licence = "The repository states no licence; published with the paper for research. Only addresses are '
        'taken. Built in under ADR-0111; kept by the owner\'s decision of 2026-12-23"',
        f'as_of = "{AS_OF}"',
        f"description = {sets.toml_str(description)}",
        'category = "swap_service"',  # what it was, and what etherscan-tags calls it
        'confidence = "medium"',
        'basis = "third_party"',
        f"caution = {sets.toml_str(CAUTION)}",
        "",
        "[[group]]",
        f"entity = {sets.toml_str(ENTITY)}",
        'role = "deposit address of one swap, 2019 to 2020, as a research data set names it"',
        "bitcoin = [",
    ]
    lines += [f"    {sets.toml_str(a)}," for a in addresses]
    lines.append("]")
    return "\n".join(lines) + "\n"


def write(clone, out_dir, sample_path=SAMPLE):
    with open(os.path.join(clone, FILE), "rb") as f:
        data = f.read()
    listed, in_sets = labelled_elsewhere(out_dir)
    addresses, counts = select(read(data.decode("utf-8")), listed, in_sets)
    if counts["taken"] < MIN_ADDRESSES:
        raise ValueError(f"shapeshift-deposits: only {counts['taken']} addresses (format changed?)")
    with open(sample_path, encoding="utf-8") as f:
        sample = json.load(f)
    la.write_text(os.path.join(out_dir, PACK + ".toml"),
                  pack_text(addresses, counts, sample, hashlib.sha256(data).hexdigest()))
    return counts


def labelled_elsewhere(out_dir):
    """The other packs' lists and sets, this pack's own file left out."""
    own, codatta.PACK = codatta.PACK, PACK
    try:
        return codatta.labelled_elsewhere(out_dir)
    finally:
        codatta.PACK = own


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("clone")
    p.add_argument("out_dir", nargs="?")
    p.add_argument("--check", metavar="DIR", help="count the ledger sample saved in DIR and write the fixture")
    p.add_argument("--fetch", type=int, default=0, help="with --check: read up to N more addresses first")
    a = p.parse_args()
    try:
        if a.check:
            with open(os.path.join(a.clone, FILE), encoding="utf-8") as f:
                total = check(read(f.read()), a.check, a.fetch)
            total["read"] = datetime.date.today().isoformat()
            la.write_text(SAMPLE, json.dumps(total, indent=2) + "\n")
            print(PACK, "ledger sample", total)
        if a.out_dir:
            print(PACK, write(a.clone, a.out_dir))
    except (OSError, ValueError, KeyError) as e:
        sys.exit(f"{PACK} FAILED: {e}")


if __name__ == "__main__":
    main()
