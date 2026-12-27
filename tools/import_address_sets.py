#!/usr/bin/env python3
"""Large address lists as built-in address sets (ADR-0062).

A list too long for a pack file (hundreds of thousands of addresses) is written as a file of
sorted fixed-width records under data/labels/sets/ (20 bytes; 32 for Bitcoin's P2WSH and P2TR), with a pack file that says what the addresses
are and names each set with its count and SHA3-256. The app searches the records in place.

Sets written:
  okx-deposits   the addresses OKX's monthly proof-of-reserves file lists with under 10,000
                 USDT (Tron) or USDC (Ethereum), each signed "I am an OKX address": customer
                 deposit addresses, mostly. tools/import_exchanges.py takes the file's other
                 rows into ex-okx.toml.

  bitmex-reserves  the Bitcoin addresses of BitMEX's reserve file of 2022-11-15, as GraphSense's
                 TagPacks carry it (MIT; BitMEX's own copy is no longer served): one set per
                 address form, the few P2WPKH addresses as an ordinary group. Read from a
                 checkout, no request: --graphsense <clone of graphsense/graphsense-tagpacks>.
  sextortion-spam, samourai-coinjoin-users
                 two lists held back before and built in by the owner's decision (ADR-0063), from
                 the same checkout and the same option.

  walletexplorer-wallets
                 every address of every wallet WalletExplorer.com's front page names (its
                 Exchanges, Pools, Gambling, Services/others and Old/historic lists, WE_SECTIONS),
                 from the site's own CSV export, one request a wallet with a pause:
                 --walletexplorer DIR [--fetch]. A third party's co-spend clusters, Medium, with a
                 caution, one set per service and address form with the service's category, each
                 address kept as its first 8 bytes (ADR-0063 addenda of 2026-12-19). To refresh,
                 run it with --fetch into an empty DIR: the site updates its exports as blocks come.

  walletexplorer-published-groups
                 wallets WalletExplorer.com groups WITHOUT a name, named from the addresses an
                 exchange publishes itself (ADR-0107): --walletexplorer-groups DIR [--fetch]. The
                 site's address lookup says which wallet each published Bitcoin address is in (one
                 request an address, 6 s apart; an address inside an export already saved is not
                 asked); a wallet is taken when it holds WG_MIN_PUBLISHED addresses of one exchange,
                 none another exchange publishes, none a built-in pack gives to another service,
                 and WG_MIN_SIZE addresses. The project's match, Medium, with a caution; every run
                 writes what it counted into the pack's description.

An address is never removed: OKX's file lists an address only while it holds funds, and a
deposit address that was swept is still OKX's. Each run adds the newest file's addresses to
the set. An address any other built-in pack labels is left out (that pack says more about it);
--prune applies that rule again when a pack later lists an address a set holds (an exchange's
own file read back in time, say). Run it before a release, or at once where the two give the address to
different holders. In between, an address may stand in a set and in a pack's list under the same name: the
weekly refresh leaves it so (ADR-0062, addendum of 2026-12-27).

Usage (one request for the page, one for the file, a pause between; about 110 MB):
  python3 -B tools/import_address_sets.py data/labels [--from DIR | --save DIR]
  python3 -B tools/import_address_sets.py data/labels --graphsense <clone of graphsense/graphsense-tagpacks>
  python3 -B tools/import_address_sets.py data/labels --walletexplorer DIR [--fetch]   # ~380 requests, ~2 GB, ~4 h, resumable
  python3 -B tools/import_address_sets.py data/labels --walletexplorer-groups DIR [--fetch]   # ~1,300 requests the first time, ~2.5 h, resumable
  python3 -B tools/import_address_sets.py data/labels --prune   # after a pack lists an address a set holds
  python3 -B tools/test_import_address_sets.py
--from DIR reads DIR/okx.csv (and DIR/okx.url, the address it came from) instead of the network.
"""

import argparse
import csv
import hashlib
import http.client
import io
import json
import os
import re
import sys
import time
import tomllib
import urllib.error
import urllib.request
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402

TOOL = "tools/import_address_sets.py"
USER_AGENT = "ChainTrail label import (open-source, reads the published reserve file once)"
PAUSE_SECONDS = 5
RECORD = 20

OKX_PAGE = "https://www.okx.com/proof-of-reserves/download"
OKX_ZIP = re.compile(r"https://static\.okx\.com/cdn/okx/por/chain/por_csv_(\d{8})\d{2}_V(\d+)\.zip")
OKX_MESSAGE = "I am an OKX address"
# The rows tools/import_exchanges.py leaves out of ex-okx (its OKX_BULK_COINS and OKX_BULK_MIN).
OKX_COINS = {"USDT-TRC20": ("TRON", "tron"), "USDC": ("ETH", "ethereum")}
OKX_MAX = 10_000
# The first file read into the set: what "listed since" can honestly say.
OKX_FIRST = "2026-12-03"

ADDRESS_IN_PACK = re.compile(r'"(0x[0-9a-fA-F]{40}|T[1-9A-HJ-NP-Za-km-z]{33})"')


def http_get(url):
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT, "Accept": "*/*"})
    with urllib.request.urlopen(req, timeout=600) as r:
        return r.read()


def fetch_okx():
    """The newest snapshot the download page links. The page has linked a version of a file
    that is not there (V2 on 2026-12-18, V1 was): then the versions below it are tried."""
    page = http_get(OKX_PAGE).decode("utf-8", "replace")
    found = sorted({(m.group(1), int(m.group(2)), m.group(0)) for m in OKX_ZIP.finditer(page)})
    if not found:
        raise ValueError("OKX: no snapshot link on the download page")
    date, version, url = found[-1]
    for v in range(version, 0, -1):
        time.sleep(PAUSE_SECONDS)
        tried = re.sub(r"_V\d+\.zip$", f"_V{v}.zip", url)
        try:
            data = http_get(tried)
        except urllib.error.HTTPError as e:
            if e.code == 404 and v > 1:
                continue
            raise
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            names = [n for n in z.namelist() if n.endswith(".csv")]
            if len(names) != 1:
                raise ValueError(f"OKX: expected one CSV in the snapshot, found {names}")
            return z.read(names[0]), tried
    raise ValueError("OKX: no version of the newest snapshot could be read")


def snapshot_date(url):
    m = OKX_ZIP.search(url)
    if not m:
        raise ValueError(f"OKX: no date in {url}")
    d = m.group(1)
    return f"{d[:4]}-{d[4:6]}-{d[6:]}"


def parse_okx(text):
    """{chain: set of 20-byte records} of the small-balance rows, and the rows refused."""
    if isinstance(text, bytes):
        text = text.decode("utf-8")
    out = {"tron": set(), "ethereum": set()}
    bad = []
    header = False
    for row in csv.reader(io.StringIO(text)):
        if len(row) < 7:
            continue
        if not header:
            if row[:5] != ["coin", "Type", "Network", "Snapshot Height", "address"]:
                raise ValueError(f"OKX: unexpected header {row[:7]}")
            header = True
            continue
        coin, kind, network, _height, address, amount, message = row[:7]
        want = OKX_COINS.get(coin)
        if want is None or network != want[0] or kind != "Non Staking":
            continue
        if message.strip() != OKX_MESSAGE or float(amount) >= OKX_MAX:
            continue  # Okcoin's rows are signed otherwise; larger rows are in ex-okx
        chain = want[1]
        if chain == "tron":
            ok = la.tron(address)
            record = bytes.fromhex(la.tron_to_hex(ok)) if ok else None
        else:
            ok = la.ethereum(address)
            record = bytes.fromhex(ok[2:]) if ok else None
        if record is None or len(record) != RECORD:
            bad.append(address)
            continue
        out[chain].add(record)
    if not header:
        raise ValueError("OKX: no address table found")
    return out, bad


# Packs that themselves leave out every address another pack or set labels (a Low name from a
# source that cannot be checked, ADR-0063 addendum of 2026-12-22). They yield to a set, so no set
# yields to them: run their tool again after a set gains addresses.
YIELDING_PACKS = ("codatta-sample.toml",)


def labelled_elsewhere(out_dir, own_pack):
    """{chain: set of records} of the addresses other built-in packs label on Tron and Ethereum."""
    seen = {"tron": set(), "ethereum": set()}
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name == own_pack or name in YIELDING_PACKS:
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        for g in d.get("group", []):
            for a in g.get("tron", []):
                seen["tron"].add(bytes.fromhex(la.tron_to_hex(a)))
            for a in g.get("ethereum", []):
                seen["ethereum"].add(bytes.fromhex(a[2:].lower()))
    return seen


def read_set(path):
    if not os.path.exists(path):
        return set()
    with open(path, "rb") as f:
        data = f.read()
    if len(data) % RECORD:
        raise ValueError(f"{path}: not a whole number of {RECORD}-byte records")
    return {data[i:i + RECORD] for i in range(0, len(data), RECORD)}


def write_bytes(path, data):
    tmp = path + ".tmp"
    with open(tmp, "wb") as f:
        f.write(data)
    os.replace(tmp, path)


def toml_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def write_okx(out_dir, text, url):
    """Adds the file's addresses to the sets and writes the pack. Returns a summary line."""
    date = snapshot_date(url)
    found, bad = parse_okx(text)
    if bad:
        raise ValueError(f"OKX: {len(bad)} addresses fail their checks, e.g. {bad[:3]}")
    sets_dir = os.path.join(out_dir, "sets")
    os.makedirs(sets_dir, exist_ok=True)
    elsewhere = labelled_elsewhere(out_dir, "okx-deposits.toml")
    blocks, summary = [], []
    for chain, coin in (("tron", "USDT"), ("ethereum", "USDC")):
        file = f"okx-deposits.{chain}.bin"
        path = os.path.join(sets_dir, file)
        before = read_set(path)
        records = (before | found[chain]) - elsewhere[chain]
        if not records:
            raise ValueError(f"OKX: no {chain} addresses")
        data = b"".join(sorted(records))
        write_bytes(path, data)
        summary.append(f"{chain} {len(records)} (+{len(records - before)})")
        blocks += [
            "",
            "[[set]]",
            'entity = "OKX"',
            f"role = {toml_str(f'address OKX lists as its own, holding under {OKX_MAX:,} {coin} when listed (a customer deposit address, as a rule)')}",
            f'chain = "{chain}"',
            f'file = "{file}"',
            f"count = {len(records)}",
            f'sha3_256 = "{hashlib.sha3_256(data).hexdigest()}"',
        ]
    lines = [
        f"# Generated by {TOOL} from the exchange's own publication; do not edit.",
        "[pack]",
        'id = "okx-deposits"',
        'title = "OKX: addresses with small balances in its reserve file (customer deposit addresses)"',
        f"source = {toml_str(OKX_PAGE)}",
        'publisher = "OKX"',
        'licence = "Published by the exchange so that anyone can verify its reserves; only the addresses and the exchange\'s own description of them are taken (facts)"',
        f'as_of = "{date}"',
        "description = " + toml_str(
            f"OKX's monthly proof-of-reserves file lists every address it holds customers' funds at, each "
            f"signed \"{OKX_MESSAGE}\". These are its rows with under {OKX_MAX:,} USDT on Tron or USDC on "
            f"Ethereum: by their number and balances, the deposit addresses OKX gives its customers. The "
            f"larger rows are in ex-okx. OKX states the address is its own, not which customer it was given to: "
            f"only OKX can say. The file lists an address only while it holds funds, so every "
            f"address of a file read since {OKX_FIRST} is kept. Newest file read: {url}. The addresses are "
            f"in data/labels/sets as sorted 20-byte records (ADR-0062)."),
        'category = "exchange"',
        'confidence = "high"',
        'basis = "entity_published"',
    ] + blocks
    la.write_text(os.path.join(out_dir, "okx-deposits.toml"), "\n".join(lines) + "\n")
    write_sources(out_dir)
    return f"okx-deposits ({date}): " + ", ".join(summary)


BITMEX_FILES = re.compile(r"exchange-wallets-bitmex_\d+\.yaml$")
BITMEX_VIA = "GraphSense TagPacks (MIT licence), https://github.com/graphsense/graphsense-tagpacks"
BITCOIN_IN_PACK = re.compile(r'"((?:bc1[0-9a-z]{20,80})|(?:[13][1-9A-HJ-NP-Za-km-z]{25,34}))"')


def bitcoin_program(addr):
    """(form, bytes) of a Bitcoin address: what a set of that form stores. None if not one."""
    if addr.startswith("bc1"):
        if not la.segwit_ok(addr):
            return None
        vals = [la.BECH32.index(c) for c in addr.lower()[3:]]
        acc, bits, prog = 0, 0, bytearray()
        for v in vals[1:-6]:
            acc = (acc << 5) | v
            bits += 5
            while bits >= 8:
                bits -= 8
                prog.append((acc >> bits) & 0xFF)
        form = {(0, 20): "p2wpkh", (0, 32): "p2wsh", (1, 32): "p2tr"}.get((vals[0], len(prog)))
        return (form, bytes(prog)) if form else None
    body = la.b58check(addr)
    if body is None or len(body) != 21 or body[0] not in (0, 5):
        return None
    return ("p2pkh" if body[0] == 0 else "p2sh", body[1:])


def read_bitmex(checkout):
    """(addresses, source, lastmod) of the BitMEX reserve pack in a GraphSense checkout."""
    packs = os.path.join(checkout, "packs")
    names = sorted(n for n in os.listdir(packs) if BITMEX_FILES.match(n))
    if not names:
        raise ValueError(f"{packs}: no exchange-wallets-bitmex_*.yaml")
    addresses, sources, dates = [], set(), set()
    for name in names:
        with open(os.path.join(packs, name), encoding="utf-8") as f:
            for line in f:
                line = line.rstrip("\n")
                if line.startswith("- address: "):
                    addresses.append(line[len("- address: "):].strip())
                elif line.startswith("source: "):
                    sources.add(line[len("source: "):].strip())
                elif line.startswith("lastmod: "):
                    dates.add(line[len("lastmod: "):].strip())
                elif line.startswith("label: ") and "bitmex reserve wallet" not in line:
                    raise ValueError(f"{name}: unexpected {line!r}")
                elif line.startswith(("  ", "- ")) and not line.startswith("- address: "):
                    # A tag with its own fields would need reading, not skipping.
                    raise ValueError(f"{name}: unexpected {line!r}")
    if len(sources) != 1 or len(dates) != 1:
        raise ValueError(f"BitMEX: expected one source and date, found {sorted(sources)} {sorted(dates)}")
    return addresses, sources.pop(), dates.pop()


def bitcoin_elsewhere(out_dir, own_pack):
    seen = set()
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name == own_pack or name in YIELDING_PACKS:
            continue
        with open(os.path.join(out_dir, name), encoding="utf-8") as f:
            seen.update(BITCOIN_IN_PACK.findall(f.read()))
    return seen


def bitcoin_set_records(out_dir, own_pack):
    """{(form, program)} of every whole-record Bitcoin set the other packs name (their sets' files)."""
    found = set()
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name == own_pack:
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        for s in d.get("set", []):
            if s.get("chain") != "bitcoin" or s.get("key_bytes"):
                continue
            with open(os.path.join(out_dir, "sets", s["file"]), "rb") as f:
                data = f.read()
            width = 32 if s["form"] in ("p2wsh", "p2tr") else 20
            found.update((s["form"], data[i:i + width]) for i in range(0, len(data), width))
    return found


def write_bitmex(out_dir, checkout):
    """Writes the BitMEX sets and pack from a GraphSense checkout. Returns a summary line."""
    addresses, source, lastmod = read_bitmex(checkout)
    m = re.search(r"/(\d{4})(\d{2})(\d{2})-reserves-", source)
    if not m:
        raise ValueError(f"BitMEX: no date in {source}")
    as_of = "-".join(m.groups())
    elsewhere = bitcoin_elsewhere(out_dir, "bitmex-reserves.toml")
    by_form, bad = {}, []
    for a in addresses:
        got = bitcoin_program(a)
        if got is None:
            bad.append(a)
        elif a not in elsewhere:
            by_form.setdefault(got[0], {})[got[1]] = a
    if bad:
        raise ValueError(f"BitMEX: {len(bad)} addresses fail their checks, e.g. {bad[:3]}")
    sets_dir = os.path.join(out_dir, "sets")
    os.makedirs(sets_dir, exist_ok=True)
    note = f"listed in BitMEX's reserve file of {as_of}"
    blocks, summary = [], []
    for form in ("p2sh", "p2wsh", "p2pkh", "p2tr"):
        records = by_form.get(form)
        if not records:
            continue
        file = f"bitmex-reserves.{form}.bin"
        data = b"".join(sorted(records))
        write_bytes(os.path.join(sets_dir, file), data)
        summary.append(f"{form} {len(records)}")
        blocks += [
            "",
            "[[set]]",
            'entity = "BitMEX"',
            f"note = {toml_str(note)}",
            'chain = "bitcoin"',
            f'form = "{form}"',
            f'file = "{file}"',
            f"count = {len(records)}",
            f'sha3_256 = "{hashlib.sha3_256(data).hexdigest()}"',
        ]
    few = sorted(by_form.get("p2wpkh", {}).values())
    if len(few) > 1000:
        raise ValueError("BitMEX: the P2WPKH addresses are many now: give them a set")
    if few:
        summary.append(f"p2wpkh {len(few)} (group)")
        blocks += ["", "[[group]]", 'entity = "BitMEX"', f"note = {toml_str(note)}", "bitcoin = ["]
        blocks += [f"    {toml_str(a)}," for a in few] + ["]"]
    lines = [
        f"# Generated by {TOOL} from GraphSense TagPacks; do not edit.",
        "[pack]",
        'id = "bitmex-reserves"',
        'title = "BitMEX: the addresses of its reserve file (2022)"',
        f"source = {toml_str(source)}",
        'publisher = "BitMEX"',
        'licence = "MIT (GraphSense TagPacks); facts attributed to the original source"',
        f'as_of = "{as_of}"',
        f"via = {toml_str(BITMEX_VIA)}",
        "description = " + toml_str(
            f"BitMEX published every address that held its customers' bitcoin, for anyone to verify its "
            f"reserves. This is its file of {as_of} as GraphSense's TagPacks carry it (their copy is dated "
            f"{lastmod}); BitMEX no longer serves the file. BitMEX gives each customer an own multisignature "
            f"deposit address, so most of these are customer deposit addresses: BitMEX states the address is "
            f"its own, not which customer it was given to. Addresses BitMEX made after {as_of} are not here. "
            f"The addresses are in data/labels/sets as sorted records, one set per address form (ADR-0062)."),
        'category = "exchange"',
        'confidence = "high"',
        'basis = "entity_published"',
    ] + blocks
    la.write_text(os.path.join(out_dir, "bitmex-reserves.toml"), "\n".join(lines) + "\n")
    write_sources(out_dir)
    return f"bitmex-reserves ({as_of}): " + ", ".join(summary)


# Sets held back before and built in by the owner's decision of 2026-12-18 (ADR-0063), read from
# a GraphSense checkout. Neither category ends a trace: they are shown beside it, with their source.
GS_SETS = [
    dict(
        id="sextortion-spam", files=("sextortion_excello.yaml", "sextortion_talos.yaml"),
        title="Sextortion spam: payment addresses from two published collections",
        entity="Sextortion spam (payment address)", category="scam", confidence="medium", basis="research",
        caution="A research dataset or a security firm's list names this address as one printed in "
                "sextortion spam e-mails; it says nothing about who controls it.",
        description="Addresses that sextortion spam e-mails asked their victims to pay, as collected by "
                    "Paquet-Clouston, Romiti, Haslhofer and Charvat (Spams meet Cryptocurrencies, 2019) "
                    "and by Cisco Talos (2018)."),
    dict(
        id="samourai-coinjoin-users", files=("samourai.yaml",),
        title="Samourai Wallet CoinJoin: addresses seen in its mixes (2019)",
        entity="Samourai Wallet CoinJoin participant", category="individual", confidence="low",
        basis="research",
        caution="A 2019 comparison of CoinJoin wallets lists this address as one that took part in a "
                "Samourai Wallet mix: a user of a privacy wallet, which says nothing of any wrongdoing.",
        description="Addresses of the transactions nopara73's WasabiVsSamourai study classed as Samourai "
                    "Wallet CoinJoins. They belong to the wallet's users, not to a service."),
]


def read_gs_pack(checkout, name):
    """(addresses, source, lastmod) of a GraphSense pack whose tags are bare Bitcoin addresses."""
    addresses, head = [], {}
    with open(os.path.join(checkout, "packs", name), encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if line.startswith("- address: "):
                addresses.append(line[len("- address: "):].strip().strip("'\""))
            elif line.strip().startswith("is_cluster_definer: ") or not line.strip() or line == "tags:":
                continue
            elif line.startswith(("  ", "- ")):
                raise ValueError(f"{name}: unexpected {line!r}")
            else:
                key, _, value = line.partition(": ")
                head[key] = value.strip()
    if head.get("currency") != "BTC":
        raise ValueError(f"{name}: not a Bitcoin pack")
    return addresses, head["source"], head["lastmod"]


def write_gs_set(out_dir, checkout, spec):
    """Writes one of GS_SETS: a set per address form and file, and the pack. Returns a summary."""
    elsewhere = bitcoin_elsewhere(out_dir, spec["id"] + ".toml")
    sets_dir = os.path.join(out_dir, "sets")
    os.makedirs(sets_dir, exist_ok=True)
    taken, blocks, summary, sources, dates = set(), [], [], [], []
    for name in spec["files"]:
        addresses, source, lastmod = read_gs_pack(checkout, name)
        sources.append(source)
        dates.append(lastmod)
        by_form, bad = {}, 0
        for a in addresses:
            got = bitcoin_program(a)
            if got is None:
                bad += 1
            elif a not in elsewhere and got not in taken:
                taken.add(got)
                by_form.setdefault(got[0], set()).add(got[1])
        # The lists are other people's collections: an address that fails its checks is left out
        # and counted, never repaired.
        if bad * 100 > len(addresses):
            raise ValueError(f"{name}: {bad} of {len(addresses)} addresses fail their checks")
        stem = name[:-len(".yaml")].replace("_", "-")
        for form in ("p2pkh", "p2sh", "p2wpkh", "p2wsh", "p2tr"):
            records = by_form.get(form)
            if not records:
                continue
            file = f"{spec['id']}.{stem}.{form}.bin" if len(spec["files"]) > 1 else f"{spec['id']}.{form}.bin"
            data = b"".join(sorted(records))
            write_bytes(os.path.join(sets_dir, file), data)
            summary.append(f"{stem} {form} {len(records)}" + (f" ({bad} invalid left out)" if bad else ""))
            bad = 0
            blocks += [
                "",
                "[[set]]",
                f"entity = {toml_str(spec['entity'])}",
                f"source = {toml_str(source)}",
                'chain = "bitcoin"',
                f'form = "{form}"',
                f'file = "{file}"',
                f"count = {len(records)}",
                f'sha3_256 = "{hashlib.sha3_256(data).hexdigest()}"',
            ]
    lines = [
        f"# Generated by {TOOL} from GraphSense TagPacks; do not edit.",
        "[pack]",
        f"id = {toml_str(spec['id'])}",
        f"title = {toml_str(spec['title'])}",
        f"source = {toml_str(sources[0])}",
        'publisher = "GraphSense TagPacks (the collections\' authors are named in the description)"',
        'licence = "MIT (GraphSense TagPacks); facts attributed to the original source"',
        f'as_of = "{max(dates)}"',
        f"via = {toml_str(BITMEX_VIA)}",
        "description = " + toml_str(spec["description"] + " Read from GraphSense's TagPacks. The addresses are "
                                    "in data/labels/sets as sorted records, one set per address form (ADR-0062)."),
        f'category = "{spec["category"]}"',
        f'confidence = "{spec["confidence"]}"',
        f'basis = "{spec["basis"]}"',
        f"caution = {toml_str(spec['caution'])}",
    ] + blocks
    la.write_text(os.path.join(out_dir, spec["id"] + ".toml"), "\n".join(lines) + "\n")
    return f"{spec['id']}: " + ", ".join(summary)


# Wallets WalletExplorer.com names, with every address its co-spend rule merged into them, read
# from its own "CSV Export: all pages" (one request a wallet, a pause between). Built in by the
# owner's decisions of 2026-12-19 (ADR-0063 addenda): the name and its source beside the address.
WE_SITE = "https://www.walletexplorer.com"
WE_USER_AGENT = "ChainTrail label import (open-source, reads each wallet's CSV export once)"
WE_PAUSE_SECONDS = 15
WE_HEAD = re.compile(r'^"?#Wallet (\S+) \(([0-9a-f]{16})\)\. Updated to block (\d+) '
                     r'\((\d{4}-\d{2}-\d{2}) [0-9:]+ UTC\)\. Source: WalletExplorer\.com"?$')
WE_COLUMNS = "address,balance,incoming txs,last used in block"
# The front page's sections whose wallets are read, and the category their addresses get: None
# where the section mixes kinds of service. Such a wallet takes the category of its service's
# wallet in another section, else WE_CATEGORY's, else GraphSense's copy of the site's names
# (gs-walletexplorer), else unknown_service.
WE_SECTIONS = {"Exchanges": "exchange", "Pools": "mining_pool", "Gambling": "gambling",
               "Services/others": None, "Old/historic": None}
# What a service of the mixed sections was, where its own name or site says it plainly (a dice
# site, a pool, a market); a service whose kind is not plain stays unknown_service.
WE_CATEGORY = {
    **dict.fromkeys(["50BTC.com", "BTCGuild.com", "DeepBit.net", "Polmine.pl", "ASICMiner"], "mining_pool"),
    **dict.fromkeys(["BetcoinDice.tm", "Betcoins.net", "BetsOfBitco.in", "BitAces.me", "BitMillions.com",
                     "Bitcoin-Roulette.com", "BtcDice.com", "Chainroll.com", "DaDice.com", "DiceBitco.in",
                     "DiceOnCrack.com", "Ice-Dice.com", "PocketRocketsCasino.eu", "SealsWithClubs.eu"], "gambling"),
    **dict.fromkeys(["AllCoin.com", "AllCrypt.com", "BitNZ.com", "Bitcoin-24.com", "BtcExchange.ro", "BitoEX.com",
                     "CoinMkt.com", "Comkort.com", "Crypto-Trade.com", "Cryptorush.in", "Dgex.com", "Justcoin.com",
                     "MasterXchange.com", "McxNOW.com", "MintPal.com", "Paymium.com", "VaultOfSatoshi.com",
                     "MPEx.co", "Coin.mx", "SmenarnaBitcoin.cz", "Bitcoinica.com"], "exchange"),
    **dict.fromkeys(["BitcoinWallet.com", "CoinBox.me", "CoinKite.com", "Inputs.io", "Instawallet.org",
                     "MyBitcoin.com", "StrongCoin.com-fee", "CoinApult.com"], "wallet_service"),
    **dict.fromkeys(["BitPay.com", "CoinPayments.net", "Cryptopay.me"], "payment_processor"),
    **dict.fromkeys(["DoctorDMarket", "PandoraOpenMarket"], "darknet"),
    "CryptoLocker": "ransomware",
}
# A wallet's later or earlier halves carry its name with a suffix ("Kraken.com-old", "Huobi.com-2").
WE_SUFFIX = re.compile(r"-(old\d*|\d+|cold\d*|output|incoming|hotwallet)$")
# The name a reader knows the service by, where the site's (its domain) differs; else the domain.
WE_ENTITY = {
    "HitBtc.com": "HitBTC", "Huobi.com": "Huobi", "Bittrex.com": "Bittrex", "Luno.com": "Luno",
    "Kraken.com": "Kraken", "Poloniex.com": "Poloniex", "BTC-e.com": "BTC-e", "BitZlato.com": "Bitzlato",
    "Bitstamp.net": "Bitstamp", "LocalBitcoins.com": "LocalBitcoins", "MercadoBitcoin.com.br": "Mercado Bitcoin",
    "Cryptsy.com": "Cryptsy", "Binance.com": "Binance", "CoinSpot.com.au": "CoinSpot", "Cex.io": "CEX.IO",
    "BtcTrade.com": "BtcTrade", "YoBit.net": "YoBit", "OKCoin.com": "OKCoin", "BTCC.com": "BTCC",
    "BX.in.th": "Bitcoin Exchange Thailand (BX.in.th)", "MaiCoin.com": "MaiCoin", "Bter.com": "Bter",
    "Bleutrade.com": "Bleutrade", "AnxPro.com": "ANXPRO", "BitBay.net": "BitBay", "Bitfinex.com": "Bitfinex",
    "Paxful.com": "Paxful", "Exmo.com": "EXMO", "Korbit.co.kr": "Korbit", "QuadrigaCX.com": "QuadrigaCX",
    "Bitso.com": "Bitso", "LakeBTC.com": "LakeBTC", "TheRockTrading.com": "The Rock Trading",
    "FoxBit.com.br": "Foxbit", "Vircurex.com": "Vircurex", "BitVC.com": "BitVC", "Btc38.com": "Btc38",
    "CoinMotion.com": "Coinmotion", "CoinHako.com": "Coinhako", "VirWoX.com": "VirWoX",
    "SpectroCoin.com": "SpectroCoin", "Cavirtex.com": "CAVIRTEX", "C-Cex.com": "C-CEX",
    "BtcMarkets.net": "BTC Markets", "ChBtc.com": "CHBTC", "Coinmate.io": "Coinmate", "Gatecoin.com": "Gatecoin",
    "Hashnest.com": "HashNest", "Matbea.com": "Matbea", "Bit-x.com": "Bit-x", "BitBargain.co.uk": "BitBargain",
    "Igot.com": "igot", "BlockTrades.us": "BlockTrades", "SimpleCoin.cz": "SimpleCoin", "CampBX.com": "CampBX",
    "Bitcurex.com": "Bitcurex", "Vaultoro.com": "Vaultoro", "LiteBit.eu": "LiteBit", "Indacoin.com": "Indacoin",
    "Banx.io": "Banx", "Bitcoin.de": "Bitcoin.de",
}
WE_CAUTION = ("WalletExplorer.com, a third party, names the wallet this address is in. Its author named the "
              "wallet years ago, mostly from the author's own test payments; the address joined the wallet by the "
              "site's rule alone (it was spent together with another address of the wallet, at any time "
              "since). The service has not confirmed it, and such a rule can join another owner's addresses "
              "to a wallet.")
# Each address keeps its first 8 bytes (pack.rs, `key_bytes`): tens of millions of addresses fit in
# a fraction of the room, and a stranger's address matches one with odds below one in 10^11.
WE_KEY_BYTES = 8
WE_SAMPLE = 3
# A set of more records than this is written in equal parts, each a sorted set of its own: no file
# comes near the size GitHub warns about (50 MB).
WE_SET_MAX = 4_000_000


def we_url(wallet):
    return f"{WE_SITE}/wallet/{wallet}/addresses?format=csv&page=all"


def we_wallets(front_page, sections=WE_SECTIONS):
    """[(wallet, category)] of the front page's sections named in `sections`, in the page's order."""
    parts = re.split(r'<(?:h\d|b|strong|th|td)[^>]*>\s*([A-Za-z/ ]+):\s*</(?:h\d|b|strong|th|td)>', front_page)
    found = []
    for i in range(1, len(parts) - 1, 2):
        if parts[i] in sections:
            found += [(w, sections[parts[i]]) for w in re.findall(r'href="/wallet/([^"/?]+)"', parts[i + 1])]
    if not found:
        raise ValueError("WalletExplorer: no wallets in the sections " + ", ".join(sections))
    return found


def we_base(wallet):
    """The site's name of a wallet's service: the name without a suffix such as "-old2"."""
    base = wallet
    while WE_SUFFIX.search(base):
        base = WE_SUFFIX.sub("", base)
    return base


def we_entity(wallet):
    base = we_base(wallet)
    return WE_ENTITY.get(base, base)


def we_known_categories(out_dir):
    """{site name: category} as gs-walletexplorer gives them (GraphSense's copy of the site's names)."""
    path = os.path.join(out_dir, "gs-walletexplorer.toml")
    if not os.path.exists(path):
        return {}
    with open(path, "rb") as f:
        d = tomllib.load(f)
    default = d["pack"].get("category", "unknown_service")
    return {g["entity"]: g.get("category", default) for g in d.get("group", [])}


def we_http_get(url, accept):
    req = urllib.request.Request(url, headers={"User-Agent": WE_USER_AGENT, "Accept": accept})
    with urllib.request.urlopen(req, timeout=1800) as r:
        return r.read()


def we_saved_ok(path, wallet):
    if not os.path.exists(path):
        return False
    with open(path, encoding="utf-8", errors="replace") as f:
        head = [f.readline(), f.readline()]
    m = WE_HEAD.match(head[0].strip())
    return bool(m and m.group(1) == wallet and head[1].strip() == WE_COLUMNS)


def fetch_walletexplorer(directory, sections=WE_SECTIONS):
    """Saves the front page as DIR/index.html and each listed wallet's CSV export as DIR/<wallet>.csv:
    one request a wallet, a pause between. A wallet already saved whole is not read again. An error
    is waited out twice, longer each time; a third stops the run (the site asks for that)."""
    os.makedirs(directory, exist_ok=True)
    index = os.path.join(directory, "index.html")
    if not os.path.exists(index):
        write_bytes(index, we_http_get(WE_SITE + "/", "text/html"))
        time.sleep(WE_PAUSE_SECONDS)
    with open(index, encoding="utf-8") as f:
        wallets = we_wallets(f.read(), sections)
    for wallet, _ in wallets:
        path = os.path.join(directory, wallet + ".csv")
        if we_saved_ok(path, wallet):
            continue
        for attempt in range(3):
            try:
                write_bytes(path, we_http_get(we_url(wallet), "text/csv"))
                break
            except (urllib.error.URLError, http.client.HTTPException, TimeoutError, ConnectionError) as e:
                if attempt == 2:
                    raise
                print(f"{wallet}: {e}; waiting", file=sys.stderr)
                time.sleep(120 * (attempt + 1))
        if not we_saved_ok(path, wallet):
            raise ValueError(f"{wallet}: the export does not start with its wallet line")
        print(f"{wallet}: saved", file=sys.stderr)
        time.sleep(WE_PAUSE_SECONDS)


def parse_walletexplorer(text, wallet):
    """(addresses, wallet id, block, date) of one wallet's CSV export. A changed layout stops."""
    lines = text.splitlines()
    m = WE_HEAD.match(lines[0].strip()) if lines else None
    if not m or m.group(1) != wallet:
        raise ValueError(f"{wallet}: the export does not start with its wallet line")
    if len(lines) < 2 or lines[1].strip() != WE_COLUMNS:
        raise ValueError(f"{wallet}: unexpected columns {lines[1:2]}")
    addresses = [row[0] for row in csv.reader(lines[2:]) if row]
    return addresses, m.group(2), int(m.group(3)), m.group(4)


def write_walletexplorer(out_dir, directory, sections=WE_SECTIONS):
    """Writes the walletexplorer-wallets pack and its sets from DIR/index.html and DIR/<wallet>.csv:
    one set per service and address form. Returns a summary."""
    pack_id = "walletexplorer-wallets"
    elsewhere = bitcoin_elsewhere(out_dir, pack_id + ".toml")
    in_sets = bitcoin_set_records(out_dir, pack_id + ".toml")
    sets_dir = os.path.join(out_dir, "sets")
    os.makedirs(sets_dir, exist_ok=True)
    for name in os.listdir(sets_dir):
        if name.startswith(pack_id + "."):
            os.remove(os.path.join(sets_dir, name))
    with open(os.path.join(directory, "index.html"), encoding="utf-8") as f:
        wallets = we_wallets(f.read(), sections)
    known = we_known_categories(out_dir)
    by_entity = {}
    for wallet, category in wallets:
        by_entity.setdefault(we_entity(wallet), []).append((wallet, category))
    categories = {}
    for entity, members in by_entity.items():
        bases = [we_base(w) for w, _ in members]
        categories[entity] = next(
            (c for c in [c for _, c in members] + [WE_CATEGORY.get(b) for b in bases]
             + [known.get(b) for b in bases] if c), "unknown_service")
    blocks, summary, dates, blocks_read, total = [], [], [], [], 0
    for entity, members in by_entity.items():
        by_form, read = {}, []
        for wallet, category in members:
            with open(os.path.join(directory, wallet + ".csv"), encoding="utf-8") as f:
                addresses, wallet_id, block, date = parse_walletexplorer(f.read(), wallet)
            dates.append(date)
            blocks_read.append(block)
            read.append(f"{wallet} ({wallet_id})")
            bad = []
            for a in addresses:
                got = bitcoin_program(a)
                if got is None:
                    bad.append(a)
                elif a not in elsewhere and got not in in_sets:
                    by_form.setdefault(got[0], {}).setdefault(got[1][:WE_KEY_BYTES], a)
            # The site computes its own addresses: one that fails its checks means a changed export.
            if bad:
                raise ValueError(f"{wallet}: {len(bad)} addresses fail their checks, e.g. {bad[:3]}")
        category = categories[entity]
        stem = re.sub(r"[^a-z0-9]+", "-", entity.lower()).strip("-")
        named = "the wallet" if len(read) == 1 else "the wallets"
        note = f"in {named} WalletExplorer.com names {', '.join(read)}, to block {max(blocks_read)}"
        page = f"{WE_SITE}/wallet/{members[0][0]}/addresses"
        for form in ("p2pkh", "p2sh", "p2wpkh", "p2wsh", "p2tr"):
            records = by_form.get(form)
            if not records:
                continue
            every = sorted(records)
            summary.append(f"{entity} {form} {len(every)}")
            total += len(every)
            parts = -(-len(every) // WE_SET_MAX)
            size = -(-len(every) // parts)
            for part in range(parts):
                keys = every[part * size:(part + 1) * size]
                file = f"{pack_id}.{stem}.{form}" + (f".{part + 1}" if parts > 1 else "") + ".bin"
                data = b"".join(keys)
                write_bytes(os.path.join(sets_dir, file), data)
                sample = [records[keys[i]] for i in sorted({0, len(keys) // 2, len(keys) - 1})][:WE_SAMPLE]
                blocks += [
                    "",
                    "[[set]]",
                    f"entity = {toml_str(entity)}",
                    f'category = "{category}"',
                    f"note = {toml_str(note)}",
                    f"source = {toml_str(page)}",
                    'chain = "bitcoin"',
                    f'form = "{form}"',
                    f'file = "{file}"',
                    f"count = {len(keys)}",
                    f'sha3_256 = "{hashlib.sha3_256(data).hexdigest()}"',
                    f"key_bytes = {WE_KEY_BYTES}",
                    "sample = [" + ", ".join(toml_str(a) for a in sample) + "]",
                ]
    lines = [
        f"# Generated by {TOOL} from WalletExplorer.com's CSV exports; do not edit.",
        "[pack]",
        f'id = "{pack_id}"',
        'title = "WalletExplorer.com: every address of the wallets it names (co-spend clusters)"',
        f"source = {toml_str(WE_SITE + '/info')}",
        'publisher = "WalletExplorer.com"',
        'licence = "Addresses and the wallet\'s name only, read from the site\'s own CSV export (facts, attributed '
        'to the site); built in by the owner\'s decisions (ADR-0063 addenda of 2026-12-19)"',
        f'as_of = "{max(dates)}"',
        "description = " + toml_str(
            "WalletExplorer.com joins Bitcoin addresses into one wallet when they are spent together in a "
            "transaction, and names some wallets: its author made test payments with most services years "
            "ago and saw which wallet the coins joined. These are every address of the named wallets "
            f"of its front page's {', '.join(sections)} lists, as its CSV export gave them on {max(dates)} "
            f"(to block {max(blocks_read)}): {total:,} addresses of {len(by_entity)} services. The name "
            "is the site's inference, the wallet's other addresses follow by its co-spend rule: the service "
            "has not stated any of them. An address another built-in pack labels is left to that pack. The "
            "addresses are in data/labels/sets, one set per service and address form (a large one in parts of "
            f"at most {WE_SET_MAX:,}), each address kept as its first {WE_KEY_BYTES} bytes (ADR-0062, ADR-0063 "
            "addenda)."),
        'category = "unknown_service"',
        'confidence = "medium"',
        'basis = "third_party"',
        f"caution = {toml_str(WE_CAUTION)}",
        'named_by = "WalletExplorer.com"',
    ] + blocks
    la.write_text(os.path.join(out_dir, pack_id + ".toml"), "\n".join(lines) + "\n")
    return f"{pack_id}: {total} addresses of {len(by_entity)} services: " + ", ".join(summary)


# Wallets WalletExplorer.com groups but does not name, named here from addresses an exchange publishes
# itself (ADR-0107). The site's address lookup says which wallet an address is in; a wallet without a
# name that holds several addresses one exchange publishes, and no address any built-in pack gives to
# another service, is taken as that exchange's, every address of it.
WG_PACK = "walletexplorer-published-groups"
WG_LOOKUP = WE_SITE + "/api/1/address-lookup?address={}&caller=ChainTrail-label-import"
WG_LOOKUP_PAUSE_SECONDS = 6
# A wallet is taken only with at least this many addresses the exchange publishes in it, and only
# when it holds at least WG_MIN_SIZE addresses (a smaller one adds nothing a pack does not list).
WG_MIN_PUBLISHED = 3
WG_MIN_SIZE = 100
WG_HEAD = re.compile(r'^"?#Wallet ([0-9a-f]{16})\. Updated to block (\d+) '
                     r'\((\d{4}-\d{2}-\d{2}) [0-9:]+ UTC\)\. Source: WalletExplorer\.com"?$')
# A label of one of these kinds for another name inside a wallet means the wallet is not one
# service's alone (or the site's rule joined two): the wallet is left out. A mining pool's or a
# sanctions list's label does not: pools pay miners at their exchange addresses, and lists name
# persons' addresses at exchanges.
WG_SERVICE_KINDS = {"exchange", "swap_service", "gambling", "mixer", "darknet", "payment_processor",
                    "wallet_service", "unknown_service", "bridge", "defi"}
WG_CAUTION = ("OpenChainTrail's own match, not the exchange's statement and not WalletExplorer.com's name: the "
              "site groups this address into one wallet with addresses the exchange publishes as its own "
              "(spent together with one of them, directly or through other addresses, at any time), and "
              "gives that wallet no name. Most addresses of such a wallet are deposit addresses the exchange "
              "gave its customers: the exchange holds the coins, the customer is whoever was given the "
              "address. A grouping rule can join another owner's addresses to a wallet.")


def wg_published(out_dir):
    """{address: entity} of the Bitcoin addresses exchanges publish themselves, and
    {address: (entity, category, pack)} of every other Bitcoin address a pack lists."""
    published, others = {}, {}
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name == WG_PACK + ".toml":
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        pack = d["pack"]
        for g in d.get("group", []):
            basis = g.get("basis", pack.get("basis", ""))
            category = g.get("category", pack.get("category", ""))
            for a in g.get("bitcoin", []):
                a = a if isinstance(a, str) else a["address"]
                if basis == "entity_published" and category == "exchange":
                    published[a] = g["entity"]
                else:
                    others.setdefault(a, (g["entity"], category, pack["id"]))
    return published, others


def wg_read_lookups(directory):
    """{address: wallet id or None, named or not} from DIR/lookups.jsonl."""
    found = {}
    path = os.path.join(directory, "lookups.jsonl")
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            for line in f:
                j = json.loads(line)
                found[j["address"]] = (j.get("wallet_id"), j.get("label"))
    return found


def wg_saved(directory):
    """{wallet id: path} of the exports already in DIR."""
    return {n[:-4]: os.path.join(directory, n) for n in sorted(os.listdir(directory))
            if re.fullmatch(r"[0-9a-f]{16}\.csv", n)}


def parse_wg(text, wallet_id):
    """(addresses, block, date) of the export of a wallet the site does not name."""
    lines = text.splitlines()
    m = WG_HEAD.match(lines[0].strip()) if lines else None
    if not m or m.group(1) != wallet_id:
        raise ValueError(f"{wallet_id}: the export does not start with its wallet line")
    if len(lines) < 2 or lines[1].strip() != WE_COLUMNS:
        raise ValueError(f"{wallet_id}: unexpected columns {lines[1:2]}")
    return [row[0] for row in csv.reader(lines[2:]) if row], int(m.group(2)), m.group(3)


def wg_candidates(published, lookups):
    """{wallet id: {entity: [addresses]}} of the wallets without a name that looked-up addresses are in."""
    by = {}
    for a, (wallet_id, label) in lookups.items():
        if wallet_id and not label and a in published:
            by.setdefault(wallet_id, {}).setdefault(published[a], []).append(a)
    return by


def fetch_wg(out_dir, directory, get=we_http_get, pause=time.sleep):
    """Asks the site which wallet each published address is in (one request an address, a pause
    between; an address in an export already saved is not asked), and saves the export of each
    wallet without a name that holds WG_MIN_PUBLISHED addresses of one exchange. Resumable."""
    os.makedirs(directory, exist_ok=True)
    published, _ = wg_published(out_dir)
    lookups = wg_read_lookups(directory)
    inside = set()

    def note_export(path, wallet_id):
        with open(path, encoding="utf-8") as f:
            addresses, _, _ = parse_wg(f.read(), wallet_id)
        inside.update(a for a in addresses if a in published)

    def save_due():
        """Saves the export of every wallet the answers so far make due."""
        for wallet_id, entities in sorted(wg_candidates(published, lookups).items()):
            if wallet_id in wg_saved(directory) or len(entities) != 1:
                continue
            if len(next(iter(entities.values()))) < WG_MIN_PUBLISHED:
                continue
            path = os.path.join(directory, wallet_id + ".csv")
            write_bytes(path, get(f"{WE_SITE}/wallet/{wallet_id}/addresses?format=csv&page=all", "text/csv"))
            note_export(path, wallet_id)
            print(f"{wallet_id}: saved", file=sys.stderr)
            pause(WE_PAUSE_SECONDS)

    for wallet_id, path in wg_saved(directory).items():
        note_export(path, wallet_id)
    save_due()
    with open(os.path.join(directory, "lookups.jsonl"), "a", encoding="utf-8") as log:
        for a in sorted(published, key=lambda x: hashlib.sha256(x.encode()).hexdigest()):
            if a in lookups or a in inside:
                continue
            j = json.loads(get(WG_LOOKUP.format(a), "application/json"))
            if "found" not in j:
                raise ValueError(f"WalletExplorer: unexpected answer for {a}: {str(j)[:200]}")
            lookups[a] = (j.get("wallet_id"), j.get("label"))
            log.write(json.dumps({"address": a, "wallet_id": j.get("wallet_id"), "label": j.get("label")}) + "\n")
            log.flush()
            pause(WG_LOOKUP_PAUSE_SECONDS)
            if j.get("wallet_id") and not j.get("label"):
                save_due()


def select_wg(directory, published, others):
    """The wallets taken, [(entity, wallet id, addresses, block, date, facts)], and why each other
    saved wallet was left out, [(wallet id, reason)]. A wallet is taken when the addresses exchanges
    publish in it are all one exchange's and at least WG_MIN_PUBLISHED, it holds WG_MIN_SIZE
    addresses or more, and no address in it is one a pack gives to another service."""
    taken, left = [], []
    for wallet_id, path in wg_saved(directory).items():
        with open(path, encoding="utf-8") as f:
            addresses, block, date = parse_wg(f.read(), wallet_id)
        own = {}
        for a in addresses:
            if a in published:
                own.setdefault(published[a], []).append(a)
        if len(own) != 1:
            left.append((wallet_id, "addresses of " + (", ".join(sorted(own)) or "no exchange") + " in it"))
            continue
        entity, anchors = next(iter(own.items()))
        if len(anchors) < WG_MIN_PUBLISHED:
            left.append((wallet_id, f"only {len(anchors)} addresses {entity} publishes"))
            continue
        if len(addresses) < WG_MIN_SIZE:
            left.append((wallet_id, f"only {len(addresses)} addresses"))
            continue
        same, foreign, beside = 0, [], {}
        for a in addresses:
            if a not in others:
                continue
            name, category, pack = others[a]
            if name == entity:
                same += 1
            elif category in WG_SERVICE_KINDS:
                foreign.append((a, name, pack))
            else:
                beside[category] = beside.get(category, 0) + 1
        if foreign:
            left.append((wallet_id, f"{len(foreign)} addresses of another service, e.g. "
                         f"{foreign[0][1]} ({foreign[0][2]})"))
            continue
        facts = {"published": len(anchors), "of": sum(1 for e in published.values() if e == entity),
                 "same": same, "beside": beside}
        taken.append((entity, wallet_id, addresses, block, date, facts))
    return sorted(taken), left


def write_wg(out_dir, directory):
    """Writes the walletexplorer-published-groups pack and its sets from DIR's saved exports: one
    set per exchange and address form. Returns a summary."""
    published, others = wg_published(out_dir)
    taken, left = select_wg(directory, published, others)
    elsewhere = bitcoin_elsewhere(out_dir, WG_PACK + ".toml")
    in_sets = bitcoin_set_records(out_dir, WG_PACK + ".toml")
    sets_dir = os.path.join(out_dir, "sets")
    os.makedirs(sets_dir, exist_ok=True)
    for name in os.listdir(sets_dir):
        if name.startswith(WG_PACK + "."):
            os.remove(os.path.join(sets_dir, name))
    if not taken:
        raise ValueError("no wallet is taken: " + "; ".join(f"{w}: {why}" for w, why in left))
    by_entity = {}
    for row in taken:
        by_entity.setdefault(row[0], []).append(row)
    blocks, summary, total, measured = [], [], 0, []
    for entity, rows in by_entity.items():
        by_form, read = {}, []
        for _, wallet_id, addresses, block, date, facts in rows:
            read.append(wallet_id)
            beside = ", ".join(f"{n} {k.replace('_', ' ')}" for k, n in sorted(facts["beside"].items()))
            measured.append(
                f"wallet {wallet_id}: {len(addresses):,} addresses, {facts['published']:,} of the {facts['of']:,} "
                f"{entity} publishes itself, {facts['same']:,} more that another pack gives to {entity}, none "
                "that a pack gives to another service" + (f" ({beside} labels beside)" if beside else ""))
            bad = []
            for a in addresses:
                got = bitcoin_program(a)
                if got is None:
                    bad.append(a)
                elif a not in elsewhere and got not in in_sets:
                    by_form.setdefault(got[0], {}).setdefault(got[1][:WE_KEY_BYTES], a)
            if bad:
                raise ValueError(f"{wallet_id}: {len(bad)} addresses fail their checks, e.g. {bad[:3]}")
        stem = re.sub(r"[^a-z0-9]+", "-", entity.lower()).strip("-")
        where = (f"in a wallet WalletExplorer.com groups without naming it ({read[0]})" if len(read) == 1 else
                 f"in one of {len(read)} wallets WalletExplorer.com groups without naming them ({', '.join(read)})")
        note = f"{where}, together with addresses {entity} publishes itself, to block {max(r[3] for r in rows)}"
        page = f"{WE_SITE}/wallet/{read[0]}/addresses"
        for form in ("p2pkh", "p2sh", "p2wpkh", "p2wsh", "p2tr"):
            records = by_form.get(form)
            if not records:
                continue
            every = sorted(records)
            summary.append(f"{entity} {form} {len(every)}")
            total += len(every)
            parts = -(-len(every) // WE_SET_MAX)
            size = -(-len(every) // parts)
            for part in range(parts):
                keys = every[part * size:(part + 1) * size]
                file = f"{WG_PACK}.{stem}.{form}" + (f".{part + 1}" if parts > 1 else "") + ".bin"
                data = b"".join(keys)
                write_bytes(os.path.join(sets_dir, file), data)
                sample = [records[keys[i]] for i in sorted({0, len(keys) // 2, len(keys) - 1})][:WE_SAMPLE]
                blocks += [
                    "",
                    "[[set]]",
                    f"entity = {toml_str(entity)}",
                    'category = "exchange"',
                    f"note = {toml_str(note)}",
                    f"source = {toml_str(page)}",
                    'chain = "bitcoin"',
                    f'form = "{form}"',
                    f'file = "{file}"',
                    f"count = {len(keys)}",
                    f'sha3_256 = "{hashlib.sha3_256(data).hexdigest()}"',
                    f"key_bytes = {WE_KEY_BYTES}",
                    "sample = [" + ", ".join(toml_str(a) for a in sample) + "]",
                ]
    as_of = max(r[4] for r in taken)
    lines = [
        f"# Generated by {TOOL} from WalletExplorer.com's address lookup and CSV exports; do not edit.",
        "[pack]",
        f'id = "{WG_PACK}"',
        'title = "Wallets WalletExplorer.com groups without a name, named from addresses an exchange publishes"',
        f"source = {toml_str(WE_SITE + '/info')}",
        'publisher = "OpenChainTrail (the grouping is WalletExplorer.com\'s, the name is from the exchange\'s own list)"',
        'licence = "Addresses only, read from the site\'s own CSV export (facts, attributed to the site); the '
        'name is OpenChainTrail\'s own match (ADR-0107)"',
        f'as_of = "{as_of}"',
        "description = " + toml_str(
            "WalletExplorer.com joins Bitcoin addresses into one wallet when they are spent together, and "
            "leaves most wallets without a name. A wallet is named here when it holds at least "
            f"{WG_MIN_PUBLISHED} addresses one exchange publishes itself, none that another exchange publishes, "
            f"none that any built-in pack gives to another service, and at least {WG_MIN_SIZE} addresses: "
            f"{total:,} addresses of {len(by_entity)} "
            f"{'exchange' if len(by_entity) == 1 else 'exchanges'}, as the site's export gave them on {as_of}. "
            "Counted in this run: " + "; ".join(measured) + ". An address another built-in pack labels is "
            f"left to that pack. Each address is kept as its first {WE_KEY_BYTES} bytes (ADR-0062), one set "
            "per exchange and address form (ADR-0107)."),
        'category = "exchange"',
        'confidence = "medium"',
        'basis = "derived"',
        f"caution = {toml_str(WG_CAUTION)}",
    ] + blocks
    la.write_text(os.path.join(out_dir, WG_PACK + ".toml"), "\n".join(lines) + "\n")
    word = "exchange" if len(by_entity) == 1 else "exchanges"
    out = f"{WG_PACK}: {total} addresses of {len(by_entity)} {word}: " + ", ".join(summary)
    out += "".join(f"\n  {m}" for m in measured)
    out += "".join(f"\n  left out {w}: {why}" for w, why in left)
    return out


def replace_section(path, body):
    begin = f"<!-- BEGIN generated by {TOOL}; edit the tool, not this section -->"
    end = f"<!-- END generated by {TOOL} -->"
    block = f"{begin}\n{body.rstrip()}\n{end}"
    with open(path, encoding="utf-8") as f:
        text = f.read()
    if begin in text and end in text:
        head, rest = text.split(begin, 1)
        text = head + block + rest.split(end, 1)[1]
    else:
        text = text.rstrip() + "\n\n" + block + "\n"
    la.write_text(path, text)


def write_sources(out_dir):
    md = [
        "## Large address lists (address sets)",
        "",
        f"Generated by `{TOOL}` (ADR-0062). Lists too long for a pack file: the pack says what the",
        "addresses are, and the addresses are in `data/labels/sets` as sorted fixed-width records.",
        "",
        "| Pack | Chain | Addresses | As of | Published at |",
        "|---|---|---:|---|---|",
    ]
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml"):
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        for s in d.get("set", []):
            chain = s["chain"] + (f" ({s['form']})" if "form" in s else "")
            md.append(f"| `{d['pack']['id']}` | {chain} | {s['count']} | {d['pack'].get('as_of', '')} | "
                      f"{s.get('source', d['pack']['source'])} |")
    path = os.path.join(out_dir, "SOURCES.md")
    if os.path.exists(path):
        replace_section(path, "\n".join(md))


def listed_programs(out_dir):
    """{(chain, form, program)} of every address a built-in pack lists in its groups (form None
    off Bitcoin): what no set should hold as well (ADR-0062: an address is in a list or a set)."""
    found = set()
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name in YIELDING_PACKS:
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        for g in d.get("group", []):
            for a in g.get("bitcoin", []):
                got = bitcoin_program(a)
                if got:
                    found.add(("bitcoin", got[0], got[1]))
            for a in g.get("ethereum", []):
                found.add(("ethereum", None, bytes.fromhex(a[2:].lower())))
            for a in g.get("tron", []):
                found.add(("tron", None, bytes.fromhex(la.tron_to_hex(a))))
    return found


def _set_block_replace(text, file, key, value):
    """`key = value` in the [[set]] block that names `file`; the block must have the key."""
    start = text.index(f'file = "{file}"')
    head, block = text[:start], text[start:]
    nxt = block.find("\n[[")
    body, tail = (block, "") if nxt < 0 else (block[:nxt], block[nxt:])
    body, n = re.subn(rf"(?m)^{key} = .*$", lambda _m: f"{key} = {value}", body, count=1)
    if n != 1:
        raise ValueError(f"{file}: no {key} line in its set")
    return head + body + tail


def prune_sets(out_dir, only=None):
    """Drops from every built-in set the addresses a pack lists in its own groups, the rule each
    set was built by (an address another pack labels is left to that pack), applied again after a
    pack grew. With `only`, just the addresses given, as {(chain, form, program)}. A set's file,
    count, SHA3-256 and sample are rewritten, and a pack description's total where it states one.
    A sample left empty stops the run: rebuild that set from its source. Returns one line per set
    changed."""
    listed = listed_programs(out_dir) if only is None else only
    changed = []
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml"):
            continue
        path = os.path.join(out_dir, name)
        with open(path, "rb") as f:
            d = tomllib.load(f)
        if not d.get("set"):
            continue
        with open(path, encoding="utf-8") as f:
            text = f.read()
        before = sum(s["count"] for s in d["set"])
        removed_here = 0
        for s in d["set"]:
            chain, form = s["chain"], s.get("form")
            width = s.get("key_bytes") or (32 if form in ("p2wsh", "p2tr") else RECORD)
            drop = {prog[:width] for c, fm, prog in listed if c == chain and fm == form}
            file = os.path.join(out_dir, "sets", s["file"])
            with open(file, "rb") as f:
                data = f.read()
            keys = [data[i:i + width] for i in range(0, len(data), width)]
            kept = [k for k in keys if k not in drop]
            if len(kept) == len(keys):
                continue
            new = b"".join(kept)

            def key_of(a):
                if chain == "bitcoin":
                    return bitcoin_program(a)[1][:width]
                if chain == "tron":
                    return bytes.fromhex(la.tron_to_hex(a))[:width]
                return bytes.fromhex(a[2:].lower())[:width]

            sample = [a for a in s.get("sample", []) if key_of(a) not in drop]
            if s.get("sample") and not sample:
                raise ValueError(f"{s['file']}: every sample address is listed by a pack; rebuild the set")
            write_bytes(file, new)
            text = _set_block_replace(text, s["file"], "count", str(len(kept)))
            text = _set_block_replace(text, s["file"], "sha3_256", f'"{hashlib.sha3_256(new).hexdigest()}"')
            if "sample" in s:
                text = _set_block_replace(text, s["file"], "sample",
                                          "[" + ", ".join(toml_str(a) for a in sample) + "]")
            removed_here += len(keys) - len(kept)
            changed.append(f"{s['file']}: {len(keys) - len(kept)} listed by a pack, {len(kept)} left")
        if removed_here:
            text = text.replace(f"{before:,} addresses", f"{before - removed_here:,} addresses", 1)
            la.write_text(path, text)
    return changed


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out_dir")
    ap.add_argument("--from", dest="src", help="read DIR/okx.csv and DIR/okx.url instead of the network")
    ap.add_argument("--save", help="keep the downloaded file in DIR")
    ap.add_argument("--bitmex", "--graphsense", metavar="CHECKOUT", dest="bitmex",
                    help="write the sets read from a clone of graphsense/graphsense-tagpacks (BitMEX, "
                         "sextortion spam, Samourai CoinJoin users), and nothing else")
    ap.add_argument("--walletexplorer", metavar="DIR",
                    help="write the walletexplorer-wallets sets from DIR/<wallet>.csv, and nothing else")
    ap.add_argument("--walletexplorer-groups", metavar="DIR", dest="groups",
                    help="write the walletexplorer-published-groups sets from DIR's saved exports "
                         "(ADR-0107), and nothing else")
    ap.add_argument("--fetch", action="store_true",
                    help="with --walletexplorer: first download each wallet's CSV export into DIR; with "
                         "--walletexplorer-groups: first ask which wallet each published address is in")
    ap.add_argument("--prune", action="store_true",
                    help="drop from every set the addresses a pack now lists itself (after a pack "
                         "grew), and nothing else")
    args = ap.parse_args()
    if args.prune:
        print("\n".join(prune_sets(args.out_dir)) or "no set holds an address a pack lists")
        write_sources(args.out_dir)
        return
    if args.groups:
        if args.fetch:
            fetch_wg(args.out_dir, args.groups)
        print(write_wg(args.out_dir, args.groups))
        write_sources(args.out_dir)
        return
    if args.walletexplorer:
        if args.fetch:
            fetch_walletexplorer(args.walletexplorer)
        print(write_walletexplorer(args.out_dir, args.walletexplorer))
        write_sources(args.out_dir)
        return
    if args.bitmex:
        print(write_bitmex(args.out_dir, args.bitmex))
        for spec in GS_SETS:
            print(write_gs_set(args.out_dir, args.bitmex, spec))
        write_sources(args.out_dir)
        return
    if args.src:
        with open(os.path.join(args.src, "okx.csv"), "rb") as f:
            text = f.read()
        with open(os.path.join(args.src, "okx.url"), encoding="utf-8") as f:
            url = f.read().strip()
    else:
        text, url = fetch_okx()
        if args.save:
            os.makedirs(args.save, exist_ok=True)
            write_bytes(os.path.join(args.save, "okx.csv"), text)
            la.write_text(os.path.join(args.save, "okx.url"), url + "\n")
    print(write_okx(args.out_dir, text, url))


if __name__ == "__main__":
    main()
