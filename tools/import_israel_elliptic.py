#!/usr/bin/env python3
"""Regenerate `israel-seizure-orders.toml` and `elliptic-theft-list.toml` with its sets: two lists other
people publish, built in by the owner's decision of 2026-12-28.

    python3 -B tools/import_israel_elliptic.py data/labels [--only israel,elliptic] [--save DIR | --from DIR]
        [--date YYYY-MM-DD]

israel    The addresses in the seizure and forfeiture orders of Israel's National Bureau for Counter Terror
          Financing, as OpenSanctions carries them (dataset il_mod_crypto, CC BY-NC 4.0; the bureau's own site
          refuses automatic reading, which is respected). Each address keeps the link to its order. An order
          says that the state may seize what is there: not whose the wallet is, and it can be a service's. So
          the category is the one that states no crime, Low, and a trace never ends there. The holder's name,
          where the data has one, is never read. The file does not say the chain: an address is of the chain
          its form says, and an EVM one is taken for Ethereum only where its currency says so. An address that a
          built-in set gives to a service keeps that name alone (three of Binance's on 2026-12-28).
elliptic  The addresses Elliptic, a tracing company, ties to the theft from Binance of 2026-10-29, in the
          list it publishes for blocking (no licence stated, no reason given for a single address). Low, theft
          only, never an end. Of the 627 addresses the FBI published for the same theft 573 were on it on
          2026-12-28. An address another built-in pack or set labels is left out: a
          service's, or one with a better source for the same theft (the FBI's notice).

Two requests. A list that is not what is expected stops its part and leaves the packs as they were.
Standard library only.
"""
import argparse
import datetime
import hashlib
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_address_sets as sets  # noqa: E402
import import_exchanges as ex  # noqa: E402
import import_official as official  # noqa: E402
import label_addresses as la  # noqa: E402
import refresh_labels as refresh  # noqa: E402

TOOL = "tools/import_israel_elliptic.py"
ISRAEL = "https://data.opensanctions.org/datasets/latest/il_mod_crypto/entities.ftm.json"
ISRAEL_PAGE = "https://www.opensanctions.org/datasets/il_mod_crypto/"
ORDERS = "https://nbctf.mod.gov.il/en/seizure-and-forfeiture-orders/"
ELLIPTIC = "https://data-cdn.elliptic.co/blocklists/binance-hack-blocklist.csv"
CHAINS = ("bitcoin", "ethereum", "tron")
# Fewer than these: not the list (1,794 wallets, 802 of them on our chains, and 60,353 lines on 2026-12-28).
LEAST = {"israel": 500, "elliptic": 20_000}
KEY_BYTES = 8
# What a person reads never says whose list it is (the owner, 2026-12-28): that stays in the pack's own record.
ISRAEL_NAME, ELLIPTIC_NAME = "Named in a seizure order", "Possibly from the Binance theft of 2026-10-29"
q = official.toml_str


def order_of(urls):
    """The order's page on the bureau's site, and its short name ("FO-12/26")."""
    for url in sorted(urls):
        if url.startswith(ORDERS) and re.fullmatch(r"[\w./-]+", url[len(ORDERS):]):
            slug = url[len(ORDERS):].strip("/")
            m = re.fullmatch(r"([a-z]+)-?(\d+)(\d\d)", slug)
            return url, f"{m[1].upper()}-{int(m[2])}/{m[3]}" if m else slug
    return ORDERS, None


def parse_israel(body):
    """{(order page, order name): {chain: addresses}} and how many wallets the file holds."""
    found, wallets = {}, 0
    for line in body.decode("utf-8").splitlines():
        d = json.loads(line)
        if d.get("schema") != "CryptoWallet":
            continue
        wallets += 1
        p = d["properties"]
        for raw in p.get("publicKey", []):
            got = la.classify(raw.strip())
            if not got or got[0] not in CHAINS:
                continue
            money = {c.upper() for c in p.get("currency", [])}
            if got[0] == "ethereum" and money and not money & {"ETH", "ETHEREUM", "USDT", "USDC"}:
                continue
            found.setdefault(order_of(p.get("sourceUrl", [])), {}).setdefault(got[0], set()).add(got[1])
    return found, wallets


def parse_elliptic(body):
    """{chain: addresses} of the chains the program reads; a line on another chain is passed over."""
    found, lines = {c: set() for c in CHAINS}, 0
    for line in body.decode("utf-8").splitlines():
        lines += 1
        got = la.classify(line.strip())
        if got and got[0] in found:
            found[got[0]].add(got[1])
    return found, lines


def labelled(out, keys, own):
    """The addresses of `keys` that another pack or set labels already."""
    held = set(refresh.other_names(out, set(keys), (own,)))
    path, mine = os.path.join(out, own + ".toml"), set()
    if os.path.exists(path):  # its own sets, under the name they have now
        mine = {s["entity"] for s in refresh.tomllib.loads(refresh.read(path)).get("set", [])}
    return held | {(h[3][0], h[0]) for h in refresh.in_sets(out, keys) if h[2] not in mine}


def header(id, title, source, publisher, licence, as_of, description, category, caution, basis):
    return [f"# Generated by {TOOL}; do not edit.", "[pack]", f"id = {q(id)}", f"title = {q(title)}",
            f"source = {q(source)}", f"publisher = {q(publisher)}", f"licence = {q(licence)}", f"as_of = {q(as_of)}",
            f"description = {q(description)}", f"category = {q(category)}", 'confidence = "low"', f"basis = {q(basis)}",
            f"caution = {q(caution)}"]


def write_israel(out, body, date):
    found, wallets = parse_israel(body)
    if wallets < LEAST["israel"]:
        raise ValueError(f"israel: {wallets} wallets, fewer than {LEAST['israel']} (format changed?)")
    # A set names its address where no list does (ADR-0062): one listed here would lose its exchange's name.
    keys = [(c, a, "") for g in found.values() for c, rows in g.items() for a in rows]
    sets_hold = {(h[3][0], h[0]) for h in refresh.in_sets(out, keys)}
    found = {k: {c: {a for a in rows if (c, a) not in sets_hold} for c, rows in g.items()} for k, g in found.items()}
    total = len({(c, a) for g in found.values() for c, rows in g.items() for a in rows})
    lines = header(
        "israel-seizure-orders", "Addresses in Israel's seizure orders", ISRAEL_PAGE,
        "Israel's National Bureau for Counter Terror Financing (Ministry of Defense), as carried by OpenSanctions",
        "OpenSanctions: CC BY-NC 4.0 (non-commercial). Only the address, the order's number and its link are taken; built in "
        "by the owner's decision of 2026-12-28", date,
        f"{total} addresses that Israel's seizure and forfeiture orders name, each with the order's page. Read from "
        "OpenSanctions' copy, not from the bureau's own site.", "forfeiture",
        "A seizure order names this address as one whose funds may be seized. It is not a judgment, and it does not say "
        "whose wallet this is: it can belong to an exchange or another service that many people use.", "official_act")
    for (url, name), chains in sorted(found.items(), key=lambda x: (x[0][1] or "", x[0][0])):
        if not any(chains.values()):
            continue
        lines += ["", "[[group]]", f"entity = {q(ISRAEL_NAME)}",
                  f"source = {q(url)}", *([f"# Order {name}"] if name else [])]
        for c in CHAINS:
            if chains.get(c):
                lines += [f"{c} = [", *(f"    {q(a)}," for a in sorted(chains[c])), "]"]
    la.write_text(os.path.join(out, "israel-seizure-orders.toml"), "\n".join(lines) + "\n")
    return total, len(found)


def write_elliptic(out, body, date):
    found, count = parse_elliptic(body)
    if count < LEAST["elliptic"]:
        raise ValueError(f"elliptic: {count} lines, fewer than {LEAST['elliptic']} (format changed?)")
    keys = [(c, a, "") for c in CHAINS for a in found[c]]
    left = labelled(out, keys, "elliptic-theft-list")
    records = {}
    for c, a, _ in keys:
        if (c, a) in left:
            continue
        form, data = sets.bitcoin_program(a) if c == "bitcoin" else (
            None, bytes.fromhex(la.tron_to_hex(a) if c == "tron" else a[2:]))
        records.setdefault((c, form), {})[data[:KEY_BYTES]] = a
    total = sum(len(r) for r in records.values())
    lines = header(
        "elliptic-theft-list", "Elliptic's theft list: the theft from Binance of October 2026", ELLIPTIC, "Elliptic",
        "Published by Elliptic for anyone to block by; no licence stated. Only the addresses are taken; built in by the "
        "owner's decision of 2026-12-28", date,
        f"{total:,} addresses the tracing company Elliptic ties to the theft from Binance of 2026-10-29. Of the 627 addresses the "
        "FBI published for that theft, 573 were on this list on 2026-12-28. The addresses are in data/labels/sets as "
        "sorted records (ADR-0062).", "hack",
        "Possibly holds money from the theft from Binance of 2026-10-29. This single address was not confirmed. A person "
        "who received such money may have done nothing wrong.", "third_party")
    os.makedirs(os.path.join(out, "sets"), exist_ok=True)
    for (c, form), rows in sorted(records.items(), key=lambda x: (x[0][0], x[0][1] or "")):
        file = f"elliptic-theft-list.{form or c}.bin"
        order = sorted(rows)
        data = b"".join(order)
        sample = [rows[order[i]] for i in sorted({0, len(order) // 2, len(order) - 1})]
        sets.write_bytes(os.path.join(out, "sets", file), data)
        lines += ["", "[[set]]", f"entity = {q(ELLIPTIC_NAME)}",
                  f"chain = {q(c)}"]
        lines += [f"form = {q(form)}"] if form else []
        lines += [f"file = {q(file)}", f"count = {len(rows)}", f"key_bytes = {KEY_BYTES}", f"sample = [{', '.join(q(a) for a in sample)}]",
                  f"sha3_256 = {q(hashlib.sha3_256(data).hexdigest())}"]
    la.write_text(os.path.join(out, "elliptic-theft-list.toml"), "\n".join(lines) + "\n")
    return total, len(left)


PARTS = {"israel": (ISRAEL, "israel.json"), "elliptic": (ELLIPTIC, "elliptic.csv")}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out_dir")
    ap.add_argument("--only", default="israel,elliptic")
    ap.add_argument("--save")
    ap.add_argument("--from", dest="saved")
    ap.add_argument("--date", default=datetime.datetime.now(datetime.timezone.utc).date().isoformat())
    a = ap.parse_args()
    failed = []
    for part in a.only.split(","):
        url, name = PARTS[part]
        try:
            if a.saved:
                with open(os.path.join(a.saved, name), "rb") as f:
                    body = f.read()
            else:
                body = ex.http_get(url)
            if a.save:
                with open(os.path.join(a.save, name), "wb") as f:
                    f.write(body)
            if part == "israel":
                total, orders = write_israel(a.out_dir, body, a.date)
                said = f"`israel-seizure-orders.toml`: {total} addresses of {orders} orders."
            else:
                total, left = write_elliptic(a.out_dir, body, a.date)
                said = f"`elliptic-theft-list.toml` and its sets: {total} addresses; {left} left out that another pack labels."
            print(said)
        except (OSError, ValueError, KeyError) as e:
            failed.append(part)
            print(f"{part}: FAILED, its pack left as it was: {e}", file=sys.stderr)
    official.replace_section(os.path.join(a.out_dir, "SOURCES.md"), TOOL, "\n".join([
        "## Israel's seizure orders, and Elliptic's theft list", "",
        f"`israel-seizure-orders.toml` and `elliptic-theft-list.toml`, written by `{TOOL}`, by the owner's decision of",
        "2026-12-28: Israel's orders as OpenSanctions carries them (CC BY-NC 4.0, non-commercial), and the list Elliptic",
        "publishes on the theft from Binance of 2026-10-29 (no licence stated). Both Low, both with a caution, and neither",
        "ever ends a trace."]))
    sets.write_sources(a.out_dir)
    if failed:
        sys.exit(f"failed: {', '.join(failed)}")


if __name__ == "__main__":
    main()
