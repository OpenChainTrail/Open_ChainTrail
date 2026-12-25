#!/usr/bin/env python3
"""Records the demo's traces of the start page again (`app/ui/fixtures`), so that the demo says what
the program says today. Run it before a release and after a change of the tracing rules or of the
labels those cases rest on; then `npm test` and `npm run e2e` in app/ui.

  record_demo.py URL [--only NAME,NAME]   asks a running `chaintrail serve` (its token in CT_SERVE_TOKEN)

Each trace is asked for as its stored recording says it was made: its start, direction and limits.
Give the server a fresh data folder (XDG_DATA_HOME) and the keys the chain needs; it reads live, one
trace after another. The recordings of other limits, made-up ones and those the tests need as they
are (an earlier rule's shape) are not in the list."""

import json
import os
import sys
import urllib.error
import urllib.request

FIXTURES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "app", "ui", "fixtures")

# The start page's cases that the demo opens (`DEMO_RECORDED` in app/ui/src/views/Home.tsx).
START_PAGE = ["btc_trace_colonial", "btc_trace_silkroad", "eth_trace_exchange10", "tron_trace_hamas", "tron_trace_sdny"]


def request_of(view):
    """The command and the request that make this recording again."""
    report = view["report"]
    config = report["config"]
    common = {"direction": config["direction"], "max_hops": config["max_hops"], "check_addresses": config["check_addresses"]}
    if "seed_tx" not in report:
        txid, _, vout = report["seed"].partition(":")
        if not vout.isdigit():
            raise ValueError(f"cannot read the start {report['seed']!r}")
        return "btc_trace", {"txid": txid, "vout": int(vout), "max_txs": config["max_txs"], **common}
    contract = report["seed_asset"].get("contract")
    ask = {
        "chain": report["chain"],
        "hash": report["seed_tx"],
        "to": report["seed_to"]["value"],
        "token": contract["value"] if contract else None,
        "max_addresses": config["max_addresses"],
        "max_history": config["max_history"],
        "min_units": config["min_amount"],
        "rule": config["rule"],
        **common,
    }
    if config.get("as_of_height"):
        ask["as_of_height"] = config["as_of_height"]
    return "account_trace", ask


def ends(view):
    """Each end's title and amount, to read what changed."""
    return sorted(f"{lead['title']}: {lead['amount']}" for lead in view["report"]["leads"])


def ask(url, token, command, request):
    r = urllib.request.Request(
        f"{url.rstrip('/')}/api/{command}",
        data=json.dumps(request).encode(),
        headers={"content-type": "application/json", "x-chaintrail-token": token},
    )
    with urllib.request.urlopen(r, timeout=900) as answer:
        return json.load(answer)


def main(args):
    if not args or args[0].startswith("-"):
        sys.exit(__doc__)
    names = START_PAGE
    if "--only" in args:
        names = args[args.index("--only") + 1].split(",")
        unknown = [n for n in names if n not in START_PAGE]
        if unknown:
            sys.exit(f"not one of the start page's recordings: {', '.join(unknown)}")
    token = os.environ["CT_SERVE_TOKEN"]
    for name in names:
        path = os.path.join(FIXTURES, f"{name}.json")
        with open(path, encoding="utf-8") as f:
            old = json.load(f)
        command, request = request_of(old)
        try:
            new = ask(args[0], token, command, request)
        except urllib.error.HTTPError as e:
            sys.exit(f"{name}: {e.read().decode(errors='replace')}")
        with open(path, "w", encoding="utf-8") as f:
            json.dump(new, f, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
            f.write("\n")
        same = ends(old) == ends(new)
        print(f"{name}: {'the same ends' if same else 'other ends'}")
        for line in [] if same else ends(new)[:20]:
            print(f"  {line}")


if __name__ == "__main__":
    main(sys.argv[1:])
