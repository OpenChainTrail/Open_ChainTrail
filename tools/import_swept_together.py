#!/usr/bin/env python3
"""Write the pack `swept-together-deposits.toml` and its address sets: Bitcoin addresses emptied in
one transaction together with addresses labelled as one exchange's, into a single output (ADR-0112).

    python3 -B tools/import_swept_together.py data/labels --from DIR [--date YYYY-MM-DD]
    python3 -B tools/import_swept_together.py data/labels --from DIR --held-out

An exchange gathers its customers' deposit addresses into its own wallet with transactions that
spend many of them and pay one address, whole. Every input of such a transaction was signed for by
the same owner (common-input ownership, TRACING.md 3.1), and a transaction with one output cannot be
a CoinJoin. So where one input is an address a built-in list gives to an exchange, the other inputs
are that exchange's addresses too: mostly deposit addresses it gave to other customers.

No request is made here. DIR/txs.jsonl is what `tools/import_swept_into.py --fetch DIR` saved: for
each labelled exchange address (its anchors: Bitcoin list addresses, category exchange, Medium or
High), the transactions on its first history page that spend it and have one output with a value.
A transaction is used where both of these hold:

- every anchor it spends is one exchange's;
- no input carries a built-in label of another owner, in a pack's list or in an address set.

The used transactions of one exchange that share an input form a group. A group counts only when it
holds MIN_LABELLED addresses or more that already carry the exchange's label: one label alone,
if it were wrong, would name every address spent with it. Of a counted group's inputs, one that no
built-in pack or set labels is written to a set of this pack (one set per exchange and address
form), as the project's match (`basis = "derived"`, Medium, with a caution).

The measurement, printed and written into the pack: per exchange, the transactions used, those
refused because an input carries another owner's label, and the transactions that spend labelled
addresses of two exchanges. An exchange is left out whole when more than one transaction in
REFUSED_ONE_IN of those that spend its labelled addresses is refused.

--held-out  write nothing; measure the rule on labels kept from it. Half of all labelled addresses,
        drawn by a hash of the address, are read as unlabelled (anchors, the second label of a group
        and another owner's label alike), the rule runs on the rest, and each hidden address it names
        is counted: its hidden label names the same exchange, or another owner. HELD_OUT_HALVES
        different halves are run. Labels of packs that are themselves inferred (`basis = "derived"`)
        prove little about an inference of the same kind, so the same-exchange count is also given
        without them.
--from  the folder with txs.jsonl (the tests use tools/fixtures/swept_into)
--date  the pack's `as_of` (default: today)

Standard library only.
"""

import collections
import datetime
import hashlib
import os
import sys
import tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402
from import_address_sets import bitcoin_program, write_bytes  # noqa: E402
from import_cospend_published import norm, toml_str  # noqa: E402
from import_swept_into import owners, read_packs as read_all_packs, read_saved  # noqa: E402

TOOL = "tools/import_swept_together.py"
PACK_ID = "swept-together-deposits"
# A group of transactions names its other inputs only when this many of its addresses already
# carry the exchange's label.
MIN_LABELLED = 2
# An exchange is left out when more than one in this many of the transactions spending its labelled
# addresses also spends an address labelled another owner.
REFUSED_ONE_IN = 50
HELD_OUT_HALVES = 4
FORMS = ("p2pkh", "p2sh", "p2wpkh", "p2wsh", "p2tr")

CAUTION = ("Inferred: this address was emptied in one transaction together with addresses labelled as "
           "this exchange's, into a single output. It is the project's match, not the exchange's "
           "statement. Most such addresses are deposit addresses the exchange gave its customers: the "
           "exchange holds the coins, the customer is whoever was given the address. If a label the "
           "match rests on is wrong, so is this name.")


def read_packs(labels_dir):
    """As import_swept_into's, without this tool's own pack and its sets."""
    return read_all_packs(labels_dir, own=PACK_ID)


def select(rows, anchors, listed, sets):
    """({entity: result}, mixed): a result has `new` (addresses to write), `used` and `refused`
    transactions, `groups` counted, `alone` (groups resting on one label), `labelled` (addresses in
    counted groups that already carry the exchange's label), `first` (a used transaction's id);
    `mixed` is how many transactions spend labelled addresses of two exchanges."""
    txs = {}
    for r in rows:
        if r["anchor"] not in anchors:
            continue  # no longer listed: nothing rests on it
        for s in r["spends"]:
            txs.setdefault(s["txid"], s)
    cache = {}

    def owned(a):
        if a not in cache:
            cache[a] = owners(a, listed, sets)
        return cache[a]

    results = {}

    def result(entity):
        return results.setdefault(entity, {"new": set(), "used": 0, "refused": 0, "groups": 0, "alone": 0,
                                           "labelled": 0, "first": None, "txs": []})

    mixed = 0
    for txid in sorted(txs):
        t = txs[txid]
        spent = sorted(a for a in t["ins"] if a in anchors)
        if len({norm(anchors[a][0]) for a in spent}) != 1:
            mixed += 1
            continue
        entity = min(anchors[a][0] for a in spent)
        me = norm(entity)
        res = result(entity)
        if any(e != me for a in t["ins"] for e, _ in owned(a)):
            res["refused"] += 1
            continue
        res["used"] += 1
        res["first"] = res["first"] or txid
        res["txs"].append(t)
    for entity, res in results.items():
        parent = {}

        def find(x):
            while parent.setdefault(x, x) != x:
                parent[x] = parent[parent[x]]
                x = parent[x]
            return x

        for t in res["txs"]:
            root = find(t["ins"][0])
            for a in t["ins"][1:]:
                parent[find(a)] = root
        groups = collections.defaultdict(set)
        for a in list(parent):
            groups[find(a)].add(a)
        for root in sorted(groups):
            members = groups[root]
            labelled = [a for a in members if owned(a)]
            if len(labelled) < MIN_LABELLED:
                res["alone"] += 1
                continue
            res["groups"] += 1
            res["labelled"] += len(labelled)
            res["new"].update(a for a in members if not owned(a) and bitcoin_program(a))
        del res["txs"]
    return results, mixed


def derived_packs(labels_dir):
    """The ids of the packs whose labels are the project's own inference."""
    found = set()
    for name in sorted(os.listdir(labels_dir)):
        if name.endswith(".toml"):
            with open(os.path.join(labels_dir, name), "rb") as f:
                pack = tomllib.load(f).get("pack", {})
            if pack.get("basis") == "derived":
                found.add(pack.get("id"))
    return found


def held_out(rows, anchors, listed, sets, derived, halves=HELD_OUT_HALVES):
    """One result per half: `same` hidden addresses named as their hidden label says, `apart` of
    them by a pack that is not inferred, `other` {address: (exchange named, hidden owners)},
    `unlabelled` addresses named that carry no label at all. Only exchanges that would be built."""
    global owners
    real, truth = owners, {}

    def true_owners(a):
        if a not in truth:
            truth[a] = real(a, listed, sets)
        return truth[a]

    out = []
    try:
        for half in range(halves):
            def seen(a, half=half):
                return hashlib.sha256(f"{half}:{a}".encode()).digest()[0] & 1 == 0

            owners = lambda a, _listed, _sets, seen=seen: true_owners(a) if seen(a) else set()  # noqa: E731
            results, _ = select(rows, {a: v for a, v in anchors.items() if seen(a)}, listed, sets)
            res = {"same": 0, "apart": 0, "other": {}, "unlabelled": 0}
            for entity, r in results.items():
                if not built(r):
                    continue
                me = norm(entity)
                for a in r["new"]:
                    hidden = true_owners(a)
                    if not hidden:
                        res["unlabelled"] += 1
                    elif {e for e, _ in hidden} == {me}:
                        res["same"] += 1
                        res["apart"] += any(p not in derived for _, p in hidden)
                    else:
                        res["other"][a] = (entity, sorted({e for e, _ in hidden} - {me}))
            out.append(res)
    finally:
        owners = real
    return out


def built(res):
    """Whether an exchange's addresses are written."""
    return bool(res["new"]) and res["refused"] * REFUSED_ONE_IN <= res["used"] + res["refused"]


def write(results, mixed, anchors, out_dir, date):
    packs = collections.defaultdict(set)
    for _, (entity, pack) in anchors.items():
        packs[entity].add(pack)
    kept = {e: r for e, r in results.items() if built(r)}
    sets_dir = os.path.join(out_dir, "sets")
    os.makedirs(sets_dir, exist_ok=True)
    for name in os.listdir(sets_dir):
        if name.startswith(PACK_ID + "."):
            os.remove(os.path.join(sets_dir, name))
    total = sum(len(r["new"]) for r in kept.values())
    used = sum(r["used"] for r in results.values())
    refused = sum(r["refused"] for r in results.values())
    lines = [
        f"# Generated by {TOOL} from the ledger and the built-in exchange labels; do not edit.",
        "[pack]",
        f'id = "{PACK_ID}"',
        'title = "Addresses emptied together with an exchange\'s labelled addresses"',
        'source = "https://mempool.space/"',
        'publisher = "Read from the Bitcoin ledger, anchored on built-in exchange labels"',
        'licence = "Ledger facts; the anchors are addresses the built-in packs already label"',
        f'as_of = "{date}"',
        "description = " + toml_str(
            f"Addresses spent in one transaction together with addresses labelled as one exchange's, "
            f"where the transaction has a single output and the transactions joined by shared inputs "
            f"hold {MIN_LABELLED} or more addresses with that exchange's label: {total} addresses of "
            f"{len(kept)} exchanges. Of {used + refused + mixed} single-output transactions that spend a "
            f"labelled exchange address, {mixed} spend labelled addresses of two exchanges and {refused} "
            f"spend an address that a built-in label gives to another owner (left out). The addresses "
            f"are in data/labels/sets as sorted records, one set per exchange and address form "
            f"(ADR-0062, ADR-0112)."),
        'category = "exchange"',
        'confidence = "medium"',
        'basis = "derived"',
        "caution = " + toml_str(CAUTION),
    ]
    for entity in sorted(kept):
        res = kept[entity]
        by_form = collections.defaultdict(set)
        for a in res["new"]:
            form, program = bitcoin_program(a)
            by_form[form].add(program)
        slug = "".join(c if c.isalnum() else "-" for c in entity.lower()).strip("-")
        for form in FORMS:
            records = by_form.get(form)
            if not records:
                continue
            file = f"{PACK_ID}.{slug}.{form}.bin"
            data = b"".join(sorted(records))
            write_bytes(os.path.join(sets_dir, file), data)
            lines += [
                "",
                "[[set]]",
                f"entity = {toml_str(entity)}",
                "note = " + toml_str(
                    f"emptied together with addresses that {', '.join(sorted(packs[entity]))} label as "
                    f"{entity}: {res['used']} transactions used in {res['groups']} group(s) holding "
                    f"{res['labelled']} labelled addresses, {res['refused']} refused for another "
                    f"owner's label"),
                f'source = "https://mempool.space/tx/{res["first"]}"',
                'chain = "bitcoin"',
                f'form = "{form}"',
                f'file = "{file}"',
                f"count = {len(records)}",
                f'sha3_256 = "{hashlib.sha3_256(data).hexdigest()}"',
            ]
    la.write_text(os.path.join(out_dir, PACK_ID + ".toml"), "\n".join(lines) + "\n")
    return kept, total


def report(results, kept, total, mixed):
    for entity in sorted(results):
        r = results[entity]
        state = "built in" if entity in kept else ("left out" if r["new"] else "nothing new")
        print(f"  {entity}: {r['used']} transactions used, {r['refused']} refused, {r['groups']} groups "
              f"with {r['labelled']} labelled addresses, {r['alone']} resting on one label, "
              f"{len(r['new'])} new: {state}")
    print(f"{PACK_ID}: {total} addresses of {len(kept)} exchanges; {mixed} transactions spend labelled "
          f"addresses of two exchanges")


def main():
    args = sys.argv[1:]
    opts = {}
    measure = "--held-out" in args
    if measure:
        args.remove("--held-out")
    for flag in ("--from", "--date"):
        if flag in args:
            i = args.index(flag)
            opts[flag] = args[i + 1]
            del args[i:i + 2]
    if len(args) != 1 or "--from" not in opts:
        sys.exit(__doc__)
    out_dir = args[0]
    date = opts.get("--date") or datetime.date.today().isoformat()
    anchors, listed, sets = read_packs(out_dir)
    rows = read_saved(opts["--from"])
    if not rows:
        sys.exit(f"{opts['--from']}/txs.jsonl: nothing saved")
    if measure:
        for i, r in enumerate(held_out(rows, anchors, listed, sets, derived_packs(out_dir))):
            print(f"half {i + 1}: {r['same']} hidden addresses named as their label says ({r['apart']} of "
                  f"them labelled by a source that is not inferred), {len(r['other'])} carry another "
                  f"owner's label, {r['unlabelled']} carry none")
            for a in sorted(r["other"]):
                print(f"  {a}: named {r['other'][a][0]}, labelled {', '.join(r['other'][a][1])}")
        return
    results, mixed = select(rows, anchors, listed, sets)
    kept, total = write(results, mixed, anchors, out_dir, date)
    report(results, kept, total, mixed)


if __name__ == "__main__":
    main()
