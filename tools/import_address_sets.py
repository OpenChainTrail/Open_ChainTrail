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
                 every address of the wallets WalletExplorer.com names that WE_WALLETS lists
                 (HitBTC's two), from the site's own CSV export, one request a wallet with a
                 pause: --walletexplorer DIR [--fetch]. A third party's co-spend clusters,
                 Medium, with a caution (ADR-0063 addendum of 2026-12-19).

An address is never removed: OKX's file lists an address only while it holds funds, and a
deposit address that was swept is still OKX's. Each run adds the newest file's addresses to
the set. An address any other built-in pack labels is left out (that pack says more about it).

Usage (one request for the page, one for the file, a pause between; about 110 MB):
  python3 -B tools/import_address_sets.py data/labels [--from DIR | --save DIR]
  python3 -B tools/import_address_sets.py data/labels --graphsense <clone of graphsense/graphsense-tagpacks>
  python3 -B tools/import_address_sets.py data/labels --walletexplorer DIR [--fetch]   # two requests, 9 MB
  python3 -B tools/test_import_address_sets.py
--from DIR reads DIR/okx.csv (and DIR/okx.url, the address it came from) instead of the network.
"""

import argparse
import csv
import hashlib
import io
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


def labelled_elsewhere(out_dir, own_pack):
    """{chain: set of records} of the addresses other built-in packs label on Tron and Ethereum."""
    seen = {"tron": set(), "ethereum": set()}
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name == own_pack:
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
        if not name.endswith(".toml") or name == own_pack:
            continue
        with open(os.path.join(out_dir, name), encoding="utf-8") as f:
            seen.update(BITCOIN_IN_PACK.findall(f.read()))
    return seen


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
# owner's decision of 2026-12-19 (ADR-0063 addendum): the name and its source beside the address.
WE_SITE = "https://www.walletexplorer.com"
WE_USER_AGENT = "ChainTrail label import (open-source, reads each wallet's CSV export once)"
WE_PAUSE_SECONDS = 10
WE_HEAD = re.compile(r'^"?#Wallet (\S+) \(([0-9a-f]{16})\)\. Updated to block (\d+) '
                     r'\((\d{4}-\d{2}-\d{2}) [0-9:]+ UTC\)\. Source: WalletExplorer\.com"?$')
WE_WALLETS = [
    dict(wallet="HitBtc.com", entity="HitBTC",
         note="in the wallet WalletExplorer.com names HitBtc.com"),
    dict(wallet="HitBtc.com-old", entity="HitBTC",
         note="in the wallet WalletExplorer.com names HitBtc.com-old, an earlier wallet of the same name"),
]
WE_CAUTION = ("WalletExplorer.com, a third party, names the wallet this address is in. Its author named the "
              "wallet in or before 2016 from the author's own test payments; the address joined the wallet by the "
              "site's rule alone (it was spent together with another address of the wallet, at any time "
              "since). The service has not confirmed it, and such a rule can join another owner's addresses "
              "to a wallet.")


def we_url(wallet):
    return f"{WE_SITE}/wallet/{wallet}/addresses?format=csv&page=all"


def fetch_walletexplorer(directory):
    """Saves each wallet's CSV export as DIR/<wallet>.csv: one request a wallet, a pause between."""
    os.makedirs(directory, exist_ok=True)
    for i, spec in enumerate(WE_WALLETS):
        if i:
            time.sleep(WE_PAUSE_SECONDS)
        req = urllib.request.Request(we_url(spec["wallet"]), headers={"User-Agent": WE_USER_AGENT, "Accept": "text/csv"})
        with urllib.request.urlopen(req, timeout=900) as r:
            write_bytes(os.path.join(directory, spec["wallet"] + ".csv"), r.read())


def parse_walletexplorer(text, wallet):
    """(addresses, wallet id, block, date) of one wallet's CSV export. A changed layout stops."""
    lines = text.splitlines()
    m = WE_HEAD.match(lines[0].strip()) if lines else None
    if not m or m.group(1) != wallet:
        raise ValueError(f"{wallet}: the export does not start with its wallet line")
    if len(lines) < 2 or lines[1].strip() != "address,balance,incoming txs,last used in block":
        raise ValueError(f"{wallet}: unexpected columns {lines[1:2]}")
    addresses = [row[0] for row in csv.reader(lines[2:]) if row]
    return addresses, m.group(2), int(m.group(3)), m.group(4)


def write_walletexplorer(out_dir, directory):
    """Writes the walletexplorer-wallets pack and its sets from DIR/<wallet>.csv. Returns a summary."""
    pack_id = "walletexplorer-wallets"
    elsewhere = bitcoin_elsewhere(out_dir, pack_id + ".toml")
    sets_dir = os.path.join(out_dir, "sets")
    os.makedirs(sets_dir, exist_ok=True)
    taken, blocks, summary, dates, blocks_read = set(), [], [], [], []
    for spec in WE_WALLETS:
        with open(os.path.join(directory, spec["wallet"] + ".csv"), encoding="utf-8") as f:
            addresses, wallet_id, block, date = parse_walletexplorer(f.read(), spec["wallet"])
        dates.append(date)
        blocks_read.append(block)
        by_form, bad = {}, []
        for a in addresses:
            got = bitcoin_program(a)
            if got is None:
                bad.append(a)
            elif a not in elsewhere and got not in taken:
                taken.add(got)
                by_form.setdefault(got[0], set()).add(got[1])
        # The site computes its own addresses: one that fails its checks means a changed export.
        if bad:
            raise ValueError(f"{spec['wallet']}: {len(bad)} addresses fail their checks, e.g. {bad[:3]}")
        stem = spec["wallet"].lower().replace(".", "-")
        note = f"{spec['note']} (wallet id {wallet_id}, to block {block})"
        page = f"{WE_SITE}/wallet/{spec['wallet']}/addresses"
        for form in ("p2pkh", "p2sh", "p2wpkh", "p2wsh", "p2tr"):
            records = by_form.get(form)
            if not records:
                continue
            file = f"{pack_id}.{stem}.{form}.bin"
            data = b"".join(sorted(records))
            write_bytes(os.path.join(sets_dir, file), data)
            summary.append(f"{spec['wallet']} {form} {len(records)}")
            blocks += [
                "",
                "[[set]]",
                f"entity = {toml_str(spec['entity'])}",
                f"note = {toml_str(note)}",
                f"source = {toml_str(page)}",
                'chain = "bitcoin"',
                f'form = "{form}"',
                f'file = "{file}"',
                f"count = {len(records)}",
                f'sha3_256 = "{hashlib.sha3_256(data).hexdigest()}"',
            ]
    lines = [
        f"# Generated by {TOOL} from WalletExplorer.com's CSV exports; do not edit.",
        "[pack]",
        f'id = "{pack_id}"',
        'title = "WalletExplorer.com: every address of the wallets it names (co-spend clusters)"',
        f"source = {toml_str(WE_SITE + '/info')}",
        'publisher = "WalletExplorer.com"',
        'licence = "Addresses and the wallet\'s name only, read from the site\'s own CSV export (facts, attributed '
        'to the site); built in by the owner\'s decision (ADR-0063 addendum of 2026-12-19)"',
        f'as_of = "{max(dates)}"',
        "description = " + toml_str(
            "WalletExplorer.com joins Bitcoin addresses into one wallet when they are spent together in a "
            "transaction, and names some wallets: its author made test payments with each service in or "
            "before 2016 and saw which wallet the coins joined. These are every address of the named wallets "
            f"listed here, as its CSV export gave them on {max(dates)} (to block {max(blocks_read)}). The name "
            "is the site's inference, the wallet's other addresses follow by its co-spend rule: the service "
            "has not stated any of them. An address another built-in pack labels is left to that pack. The "
            "addresses are in data/labels/sets as sorted records, one set per wallet and address form "
            "(ADR-0062)."),
        'category = "exchange"',
        'confidence = "medium"',
        'basis = "third_party"',
        f"caution = {toml_str(WE_CAUTION)}",
    ] + blocks
    la.write_text(os.path.join(out_dir, pack_id + ".toml"), "\n".join(lines) + "\n")
    return f"{pack_id}: " + ", ".join(summary)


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
    ap.add_argument("--fetch", action="store_true",
                    help="with --walletexplorer: first download each wallet's CSV export into DIR")
    args = ap.parse_args()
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
