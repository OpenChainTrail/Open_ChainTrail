#!/usr/bin/env python3
"""Write the pack `cospend-published-wallets.toml`: Bitcoin addresses spent in one transaction together
with an address an exchange publishes as its own (ADR-0102).

    python3 -B tools/import_cospend_published.py data/labels --fetch DIR [--limit N] [--date YYYY-MM-DD]
    python3 -B tools/import_cospend_published.py data/labels --from DIR [--date YYYY-MM-DD]

An exchange that publishes its wallets (the `entity_published` exchange packs) gives addresses that
are its own by its own word. When one of them is spent, the other inputs of that transaction were
signed for by the same owner (common-input ownership, TRACING.md 3.1): mostly the customers' deposit
addresses the exchange gathers into its wallet. Each published address is an anchor; its first history
page is read from mempool.space, and every transaction on it that spends the anchor is looked at.

A transaction is used only where all of these hold:

- every anchor it spends is one exchange's;
- it does not look like a CoinJoin (one output value repeated across a third of its outputs, three
  times or more): equal outputs are what makes common-input ownership fail;
- no input carries a built-in label of another owner, in a pack's list or in an address set.

Of a used transaction's inputs, one that no built-in pack or set labels is written to the pack, as
the project's match (`basis = "derived"`, Medium, with a caution). An input that is itself published
by the exchange, or that another source labels as the same exchange, is the measurement: the tool
prints, per exchange, how many labelled inputs named the same owner and how many another. An address
reached for two exchanges is left out, and so is an exchange with a refused transaction for another
owner's label among fewer than MIN_AGREEING agreeing inputs.

--fetch  read the anchors' pages (one request at a time, PAUSE_SECONDS apart) into DIR/txs.jsonl, one
         line per anchor, and go on where an earlier run stopped; then write the pack
--from   write the pack from DIR/txs.jsonl without a request (the tests use tools/fixtures/cospend_published)
--limit  at most this many anchors of one pack, a fixed sample (default 150): OKX publishes thousands
--date   the pack's `as_of` (default: today)

Standard library only.
"""

import bisect
import collections
import datetime
import json
import os
import random
import sys
import time
import tomllib
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402
from import_address_sets import bitcoin_program  # noqa: E402

TOOL = "tools/import_cospend_published.py"
PACK_ID = "cospend-published-wallets"
HOST = "https://mempool.space/api"
USER_AGENT = "chaintrail-label-import (open-source desktop app; reads public ledger data)"
PAUSE_SECONDS = 2
DEFAULT_LIMIT = 150
SAMPLE_SEED = 11
# An exchange whose transactions also spend another owner's labelled address is built in only when
# this many labelled inputs agree: below it, one disagreement is too large a share to state.
MIN_AGREEING = 100

CAUTION = ("Inferred: spent in one transaction together with an address this exchange publishes as "
           "its own (common-input ownership). The exchange has not confirmed this address, and a "
           "transaction that several owners sign together would join their addresses.")


def norm(entity):
    """One spelling per owner across packs: 'Huobi (HTX)', 'Huobi' and 'HTX' are one."""
    e = entity.strip().lower()
    for end in (".com", ".io", ".net"):
        if e.endswith(end):
            e = e[: -len(end)]
    e = e.split(" (")[0].strip()
    return {"huobi": "htx", "okex": "okx", "okcoin": "okx", "cash app": "block"}.get(e, e)


def coinjoin_like(outs):
    if len(outs) < 3:
        return False
    most = max(collections.Counter(outs).values())
    return most >= 3 and most * 3 >= len(outs)


def read_packs(labels_dir):
    """(anchors, listed, sets): anchors {address: (entity, pack id)} of the exchange packs that are
    the exchange's own publication; listed {address: {normalised entity}} of every pack's lists but
    this tool's own; sets [(normalised entity, form, width, bytes)] of every Bitcoin address set."""
    anchors, listed, sets = {}, collections.defaultdict(set), []
    for name in sorted(os.listdir(labels_dir)):
        if not name.endswith(".toml") or name == PACK_ID + ".toml":
            continue
        with open(os.path.join(labels_dir, name), "rb") as f:
            d = tomllib.load(f)
        pack = d.get("pack", {})
        own = pack.get("basis") == "entity_published" and pack.get("category") == "exchange"
        for g in d.get("group", []):
            for a in g.get("bitcoin", []):
                listed[a].add(norm(g.get("entity", "")))
                if own:
                    anchors.setdefault(a, (g["entity"], pack["id"]))
        for s in d.get("set", []):
            if s.get("chain") != "bitcoin":
                continue
            with open(os.path.join(labels_dir, "sets", s["file"]), "rb") as f:
                data = f.read()
            width = s.get("key_bytes") or (32 if s["form"] in ("p2wsh", "p2tr") else 20)
            sets.append((norm(s.get("entity", "")), s["form"], width, data))
    return anchors, listed, sets


def in_set(data, width, key):
    n = len(data) // width
    i = bisect.bisect_left(range(n), key, key=lambda k: data[k * width:(k + 1) * width])
    return i < n and data[i * width:(i + 1) * width] == key


def owners(address, listed, sets):
    """Normalised entities of every built-in label of the address."""
    found = set(listed.get(address, ()))
    got = bitcoin_program(address)
    if got:
        form, program = got
        for entity, set_form, width, data in sets:
            if set_form == form and in_set(data, width, program[:width]):
                found.add(entity)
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
    """What the tool keeps of one history page: the transactions that spend the anchor."""
    spends = []
    for t in page:
        ins = [v["prevout"]["scriptpubkey_address"] for v in t["vin"]
               if v.get("prevout") and v["prevout"].get("scriptpubkey_address")]
        if anchor in ins:
            spends.append({"txid": t["txid"], "ins": sorted(set(ins)), "nin": len(t["vin"]),
                           "outs": [o["value"] for o in t["vout"]],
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
            with urllib.request.urlopen(req, timeout=60) as resp:
                page = json.loads(resp.read())
            out.write(json.dumps(slim(anchor, page)) + "\n")
            out.flush()
            print(f"  {i + 1}/{len(chosen)} {anchor}", file=sys.stderr)
            time.sleep(PAUSE_SECONDS)


def select(rows, anchors, listed, sets):
    """Per exchange: the new addresses and the counts. Returns ({entity: result}, both) where a
    result has `new` {address: txid}, `txs`, `anchors`, `same`, `other`, `coinjoin`, `refused`, and
    `both` is how many addresses were reached for two exchanges and left out."""
    txs = {}
    read = collections.Counter()
    for r in rows:
        if r["anchor"] not in anchors:
            continue  # no longer published: nothing rests on it
        read[anchors[r["anchor"]][0]] += 1
        for s in r["spends"]:
            txs.setdefault(s["txid"], dict(s, anchors=[]))["anchors"].append(r["anchor"])
    results = {}
    cache = {}

    def result(entity):
        return results.setdefault(entity, {"new": {}, "txs": 0, "anchors": read[entity], "same": 0,
                                           "other": 0, "coinjoin": 0, "refused": 0})

    for entity in read:
        result(entity)
    for txid in sorted(txs):
        t = txs[txid]
        entities = {anchors[a][0] for a in t["anchors"]}
        spent_anchors = {a for a in t["ins"] if a in anchors}
        if len({norm(anchors[a][0]) for a in spent_anchors}) != 1:
            continue  # two exchanges' published addresses in one transaction: neither is inferred
        entity = sorted(entities)[0]
        res = result(entity)
        if coinjoin_like(t["outs"]):
            res["coinjoin"] += 1
            continue
        me = norm(entity)
        same, other, new = -1, 0, []  # the anchor itself is not a held-out input
        for a in t["ins"]:
            if a not in cache:
                cache[a] = owners(a, listed, sets)
            found = cache[a]
            if not found:
                new.append(a)
            elif found == {me}:
                same += 1
            else:
                other += 1
        if other:
            res["refused"] += 1
            res["other"] += other
            continue
        res["txs"] += 1
        res["same"] += same
        for a in new:
            if la.bitcoin(a):
                res["new"].setdefault(a, txid)
    seen = collections.Counter(a for res in results.values() for a in res["new"])
    both = {a for a, n in seen.items() if n > 1}
    for res in results.values():
        for a in both:
            res["new"].pop(a, None)
    return results, len(both)


def built(res):
    """Whether an exchange's new addresses are written: nothing spoke against it, or enough agreed."""
    return bool(res["new"]) and (res["other"] == 0 or res["same"] >= MIN_AGREEING)


def toml_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def write(results, both, anchors, out_dir, date):
    packs = collections.defaultdict(set)
    for _, (entity, pack) in anchors.items():
        packs[entity].add(pack)
    kept = {e: r for e, r in results.items() if built(r)}
    total = sum(len(r["new"]) for r in kept.values())
    same = sum(r["same"] for r in results.values())
    other = sum(r["other"] for r in results.values())
    lines = [
        f"# Generated by {TOOL} from the ledger and the exchanges' own packs; do not edit.",
        "[pack]",
        f'id = "{PACK_ID}"',
        'title = "Exchange wallets spent together with addresses the exchange publishes"',
        'source = "https://mempool.space/"',
        'publisher = "Read from the Bitcoin ledger, anchored on the exchanges\' own publications"',
        'licence = "Ledger facts; the anchors are the addresses each exchange publishes itself"',
        f'as_of = "{date}"',
        "description = " + toml_str(
            f"Addresses spent as inputs of one transaction together with an address the exchange "
            f"publishes as its own: {total} addresses of {len(kept)} exchanges. Of the inputs of those "
            f"transactions that another built-in source labels or the exchange lists itself, {same} "
            f"named the same exchange and {other} another owner (their transactions were not used)."),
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
            'role = "input address of a transaction that spends a wallet the exchange publishes (inferred)"',
            "note = " + toml_str(
                f"Spent together with addresses of {', '.join(sorted(packs[entity]))} in {res['txs']} "
                f"transaction(s) on the first history page of {res['anchors']} published address(es); "
                f"{res['same']} other input(s) with a label named {entity}, {res['other']} another owner."),
            "bitcoin = [",
        ]
        lines += [f'    "{a}",' for a in sorted(res["new"])]
        lines.append("]")
    la.write_text(os.path.join(out_dir, PACK_ID + ".toml"), "\n".join(lines) + "\n")
    return kept, total, same, other


def report(results, kept, total, same, other, both):
    for entity in sorted(results):
        r = results[entity]
        state = "built in" if entity in kept else ("left out" if r["new"] else "nothing new")
        print(f"  {entity}: {r['anchors']} published read, {r['txs']} transactions used, "
              f"{len(r['new'])} new, {r['same']} same, {r['other']} other, "
              f"{r['coinjoin']} CoinJoin-like, {r['refused']} refused: {state}")
    print(f"{PACK_ID}: {total} addresses of {len(kept)} exchanges; {same} of {same + other} labelled "
          f"inputs name the same exchange; left out: {both} reached for two exchanges")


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
    kept, total, same, other = write(results, both, anchors, out_dir, date)
    report(results, kept, total, same, other, both)


if __name__ == "__main__":
    main()
