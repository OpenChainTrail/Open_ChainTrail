#!/usr/bin/env python3
"""Write the pack `swept-into-wallets.toml`: Bitcoin addresses that an exchange's labelled addresses
are swept into, again and again, with nothing paid to anyone else (ADR-0109).

    python3 -B tools/import_swept_into.py data/labels --fetch DIR [--limit N] [--date YYYY-MM-DD]
    python3 -B tools/import_swept_into.py data/labels --from DIR [--date YYYY-MM-DD]

A service gathers what its addresses hold into a wallet of its own: a transaction that spends them
and pays one address, whole, with no second output. A payment to somebody else is not shaped like
that, since it leaves change or pays several people. So the address such transactions keep paying is
read as the service's own collecting wallet.

Each Bitcoin address that a built-in list gives to an exchange at Medium or High is an anchor (the
address sets are not read: they hold millions). Its first history page is read from mempool.space, and
every transaction on it that spends the anchor is looked at. A transaction is a sweep where all of
these hold:

- it has exactly one output with a value, and that output's address is not one it spends;
- every anchor it spends is one exchange's;
- no input carries a built-in label of another owner, in a pack's list or in an address set.

An address is taken where MIN_SWEEPS sweeps or more pay it, they spend MIN_ANCHORS labelled addresses
or more between them, and no sweep of another exchange pays it. One that no built-in pack or set
labels is written to the pack, as the project's match (`basis = "derived"`, with a caution). One that
already carries a label is the measurement: the tool prints how many named the same exchange and how
many another owner, and of the first how many by a source that is none of the packs its anchors came
from. An exchange with an address that another owner's label names is left out whole.

--fetch  read the anchors' pages (one request at a time, PAUSE_SECONDS apart) into DIR/txs.jsonl, one
         line per anchor, and go on where an earlier run stopped; then write the pack
--from   write the pack from DIR/txs.jsonl without a request (the tests use tools/fixtures/swept_into)
--limit  at most this many anchors of one pack, a fixed sample (default 150)
--date   the pack's `as_of` (default: today)

Standard library only.
"""

import collections
import datetime
import http.client
import json
import os
import random
import sys
import time
import tomllib
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402
from import_cospend_published import in_set, norm, toml_str  # noqa: E402
from import_address_sets import bitcoin_program  # noqa: E402

TOOL = "tools/import_swept_into.py"
PACK_ID = "swept-into-wallets"
HOST = "https://mempool.space/api"
USER_AGENT = "chaintrail-label-import (open-source desktop app; reads public ledger data)"
PAUSE_SECONDS = 3
DEFAULT_LIMIT = 150
SAMPLE_SEED = 11
# Sweeps that must pay an address before it is read as the exchange's collecting wallet, and the
# labelled addresses they must spend between them: one mislabelled anchor emptied three times into
# its holder's other wallet must not name that wallet.
MIN_SWEEPS = 3
MIN_ANCHORS = 2

CAUTION = ("Inferred: addresses labelled as this exchange's were emptied into this address in several "
           "transactions that paid nobody else. The exchange has not confirmed this address; an "
           "account holder who is paid whole coins without change would look the same.")


def read_packs(labels_dir, own=PACK_ID):
    """Every pack but `own`. (anchors, listed, sets): anchors {address: (entity, pack id)} of every list that gives a
    Bitcoin address to an exchange at Medium or High; listed {address: {(normalised entity, pack id)}}
    of every pack's lists but this tool's own; sets [(normalised entity, pack id, form, width, bytes)]."""
    anchors, listed, sets = {}, collections.defaultdict(set), []
    for name in sorted(os.listdir(labels_dir)):
        if not name.endswith(".toml") or name == own + ".toml":
            continue
        with open(os.path.join(labels_dir, name), "rb") as f:
            d = tomllib.load(f)
        pack = d.get("pack", {})
        for g in d.get("group", []):
            category = g.get("category", pack.get("category"))
            confidence = g.get("confidence", pack.get("confidence"))
            anchor = category == "exchange" and confidence in ("medium", "high")
            for a in g.get("bitcoin", []):
                listed[a].add((norm(g.get("entity", "")), pack["id"]))
                if anchor:
                    anchors.setdefault(a, (g["entity"], pack["id"]))
        for s in d.get("set", []):
            if s.get("chain") != "bitcoin":
                continue
            with open(os.path.join(labels_dir, "sets", s["file"]), "rb") as f:
                data = f.read()
            width = s.get("key_bytes") or (32 if s["form"] in ("p2wsh", "p2tr") else 20)
            sets.append((norm(s.get("entity", "")), pack["id"], s["form"], width, data))
    return anchors, listed, sets


def owners(address, listed, sets):
    """{(normalised entity, pack id)} of every built-in label of the address."""
    found = set(listed.get(address, ()))
    got = bitcoin_program(address)
    if got:
        form, program = got
        for entity, pack, set_form, width, data in sets:
            if set_form == form and in_set(data, width, program[:width]):
                found.add((entity, pack))
    return found


def choose(anchors, limit):
    """The anchors to read: all of a pack, or a fixed sample of `limit` of it."""
    by_pack = collections.defaultdict(list)
    for a, (_, pack) in anchors.items():
        by_pack[pack].append(a)
    chosen = []
    for pack in sorted(by_pack):
        addresses = sorted(by_pack[pack])
        if len(addresses) > limit:
            addresses = sorted(random.Random(SAMPLE_SEED).sample(addresses, limit))
        chosen += addresses
    return chosen


def slim(anchor, page):
    """What the tool keeps of one history page: the confirmed transactions that spend the anchor and
    have one output with a value."""
    spends = []
    for t in page:
        if not t.get("status", {}).get("confirmed"):
            continue
        ins = [v["prevout"]["scriptpubkey_address"] for v in t["vin"]
               if v.get("prevout") and v["prevout"].get("scriptpubkey_address")]
        paid = [o for o in t["vout"] if o.get("value")]
        if anchor not in ins or len(paid) != 1 or not paid[0].get("scriptpubkey_address"):
            continue
        spends.append({"txid": t["txid"], "ins": sorted(set(ins)), "nin": len(t["vin"]),
                       "to": paid[0]["scriptpubkey_address"], "value": paid[0]["value"],
                       "h": t["status"].get("block_height")})
    return {"anchor": anchor, "n": len(page), "spends": spends}


def read_saved(directory):
    path = os.path.join(directory, "txs.jsonl")
    rows = []
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            for line in f:
                if line.strip():
                    rows.append(json.loads(line))
    return rows


def fetch(directory, chosen):
    os.makedirs(directory, exist_ok=True)
    have = {r["anchor"] for r in read_saved(directory)}
    with open(os.path.join(directory, "txs.jsonl"), "a", encoding="utf-8") as out:
        for i, anchor in enumerate(chosen):
            if anchor in have:
                continue
            req = urllib.request.Request(f"{HOST}/address/{anchor}/txs/chain",
                                         headers={"User-Agent": USER_AGENT})
            page = None
            for wait in (30, 120, None):  # a cut answer is asked for again, slowly; then the run stops
                try:
                    with urllib.request.urlopen(req, timeout=60) as resp:
                        page = json.loads(resp.read())
                    break
                except (OSError, http.client.HTTPException, ValueError) as e:
                    if wait is None:
                        raise SystemExit(f"stopped at {anchor}: {type(e).__name__}; run again to go on") from None
                    time.sleep(wait)
            out.write(json.dumps(slim(anchor, page)) + "\n")
            out.flush()
            print(f"  {i + 1}/{len(chosen)} {anchor}", file=sys.stderr)
            time.sleep(PAUSE_SECONDS)


def select(rows, anchors, listed, sets):
    """Per exchange: the collecting wallets found and the counts. Returns ({entity: result}, both)
    where a result has `new` {address: (sweeps, anchors spent)}, `anchors` read, `sweeps` used,
    `refused`, `same`, `apart` (of `same`, named by a pack none of its anchors came from), `other`,
    `few`; `both` is how many addresses sweeps of two exchanges pay."""
    txs = {}
    read = collections.Counter()
    for r in rows:
        if r["anchor"] not in anchors:
            continue  # no longer listed: nothing rests on it
        read[anchors[r["anchor"]][0]] += 1
        for s in r["spends"]:
            txs.setdefault(s["txid"], s)
    results = {}
    cache = {}

    def result(entity):
        return results.setdefault(entity, {"new": {}, "anchors": read[entity], "sweeps": 0, "refused": 0,
                                           "same": 0, "apart": 0, "other": 0, "few": 0})

    def owned(a):
        if a not in cache:
            cache[a] = owners(a, listed, sets)
        return cache[a]

    for entity in read:
        result(entity)
    paid = collections.defaultdict(lambda: collections.defaultdict(list))  # to -> entity -> sweeps
    for txid in sorted(txs):
        t = txs[txid]
        spent = sorted(a for a in t["ins"] if a in anchors)
        if t["to"] in t["ins"] or len({norm(anchors[a][0]) for a in spent}) != 1:
            continue
        entity = anchors[spent[0]][0]
        me = norm(entity)
        if any(e != me for a in t["ins"] for e, _ in owned(a)):
            result(entity)["refused"] += 1
            continue
        result(entity)["sweeps"] += 1
        paid[t["to"]][entity].append(t)
    both = 0
    for to in sorted(paid):
        if len({norm(e) for e in paid[to]}) > 1:
            both += 1
            continue
        entity = sorted(paid[to])[0]
        res, me = result(entity), norm(entity)
        sweeps = paid[to][entity]
        labelled = {a for t in sweeps for a in t["ins"] if owned(a)}
        if len(sweeps) < MIN_SWEEPS or len(labelled) < MIN_ANCHORS:
            res["few"] += 1
            continue
        found = owned(to)
        if not found:
            if la.bitcoin(to):
                res["new"][to] = (len(sweeps), len(labelled))
        elif {e for e, _ in found} == {me}:
            res["same"] += 1
            from_packs = {p for a in labelled for _, p in owned(a)}
            if any(p not in from_packs for _, p in found):
                res["apart"] += 1
        else:
            res["other"] += 1
    return results, both


def built(res):
    """Whether an exchange's addresses are written: it has some and no label spoke against it."""
    return bool(res["new"]) and res["other"] == 0


def write(results, anchors, out_dir, date):
    packs = collections.defaultdict(set)
    for _, (entity, pack) in anchors.items():
        packs[entity].add(pack)
    kept = {e: r for e, r in results.items() if built(r)}
    total = sum(len(r["new"]) for r in kept.values())
    same = sum(r["same"] for r in results.values())
    apart = sum(r["apart"] for r in results.values())
    other = sum(r["other"] for r in results.values())
    lines = [
        f"# Generated by {TOOL} from the ledger and the built-in exchange labels; do not edit.",
        "[pack]",
        f'id = "{PACK_ID}"',
        'title = "Wallets that an exchange\'s labelled addresses are swept into"',
        'source = "https://mempool.space/"',
        'publisher = "Read from the Bitcoin ledger, anchored on built-in exchange labels"',
        'licence = "Ledger facts; the anchors are addresses the built-in packs already label"',
        f'as_of = "{date}"',
        "description = " + toml_str(
            f"Addresses paid whole, with no other output, by {MIN_SWEEPS} or more transactions that spend "
            f"addresses labelled as one exchange's: {total} addresses of {len(kept)} exchanges. Of the "
            f"addresses found this way that already carried a label, {same} named the same exchange "
            f"({apart} of them by a source other than the one that labels the addresses spent) and "
            f"{other} another owner."),
        'category = "exchange"',
        'confidence = "medium"',
        "caution = " + toml_str(CAUTION),
        'basis = "derived"',
    ]
    for entity in sorted(kept):
        res = kept[entity]
        lines += [
            "",
            "[[group]]",
            "entity = " + toml_str(entity),
            'role = "wallet the exchange\'s labelled addresses are swept into (inferred)"',
            "note = " + toml_str(
                f"Paid by {sum(n for n, _ in res['new'].values())} sweep(s) of addresses that "
                f"{', '.join(sorted(packs[entity]))} label as {entity}, on the first history page of "
                f"{res['anchors']} of them; {res['same']} address(es) found the same way already carried "
                f"a label naming {entity}, none another owner."),
            "bitcoin = [",
        ]
        lines += [f'    "{a}",' for a in sorted(res["new"])]
        lines.append("]")
    la.write_text(os.path.join(out_dir, PACK_ID + ".toml"), "\n".join(lines) + "\n")
    return kept, total, same, apart, other


def report(results, kept, total, same, apart, other, both):
    for entity in sorted(results):
        r = results[entity]
        state = "built in" if entity in kept else ("left out" if r["new"] else "nothing new")
        print(f"  {entity}: {r['anchors']} labelled read, {r['sweeps']} sweeps used, {r['refused']} refused, "
              f"{len(r['new'])} new, {r['same']} same ({r['apart']} by another source), {r['other']} other, "
              f"{r['few']} with too few sweeps: {state}")
    print(f"{PACK_ID}: {total} addresses of {len(kept)} exchanges; {same} of {same + other} labelled "
          f"addresses found name the same exchange, {apart} by another source; left out: {both} paid "
          f"by sweeps of two exchanges")


def main():
    args = sys.argv[1:]
    opts = {}
    for flag in ("--fetch", "--from", "--limit", "--date"):
        if flag in args:
            i = args.index(flag)
            opts[flag] = args[i + 1]
            del args[i:i + 2]
    if len(args) != 1 or ("--fetch" in opts) == ("--from" in opts):
        sys.exit(__doc__)
    out_dir = args[0]
    date = opts.get("--date") or datetime.date.today().isoformat()
    anchors, listed, sets = read_packs(out_dir)
    directory = opts.get("--fetch") or opts["--from"]
    if "--fetch" in opts:
        fetch(directory, choose(anchors, int(opts.get("--limit", DEFAULT_LIMIT))))
    rows = read_saved(directory)
    if not rows:
        sys.exit(f"{directory}/txs.jsonl: nothing saved")
    results, both = select(rows, anchors, listed, sets)
    kept, total, same, apart, other = write(results, anchors, out_dir, date)
    report(results, kept, total, same, apart, other, both)


if __name__ == "__main__":
    main()
