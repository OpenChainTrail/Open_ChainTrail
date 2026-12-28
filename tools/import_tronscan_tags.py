#!/usr/bin/env python3
"""Regenerate `tronscan-tags.toml`: the public name tags Tronscan shows on Tron addresses of
exchanges and other custodial services (ADR-0101).

    python3 -B tools/import_tronscan_tags.py data/labels --from DIR [--date YYYY-MM-DD] [--unclassified]
    CT_TRONSCAN_KEY=… python3 -B tools/import_tronscan_tags.py data/labels --fetch DIR [--date YYYY-MM-DD]

Tronscan (tronscan.org) is the Tron network's block explorer. It shows a "public tag" on some
addresses and says how one is given: the requester signs a message with the address itself
("TronScan Address Public Tag Verification Guide", support.tronscan.org, article 44804216760857).
It publishes no list of its tags. Its public interface (apilist.tronscanapi.com, the one the app's
facts check already reads, with the user's free key) shows a tag beside an address in three
answers, and those are what `--fetch` reads into DIR, once, with a pause between requests:

- the 10,000 largest holders of USDT (`holders-usdt-<start>.json`) and the 10,000 largest TRX
  accounts (`accounts-trx-<start>.json`), 50 a page: lists nobody chose;
- its address search by a word of the tag (`search-<term>.json`, at most 50 answers each, no
  further pages): general words ("exchange", "hot wallet", …), then every name found so far, and
  where a search comes back full, the same words followed by each digit, until nothing new comes.

Taken: tags of a service that holds its customers' funds (an exchange, a payment processor, a
swap service, a wallet service, a gambling site), by the table `SERVICES` below; the tag's own
words are kept as the address's role. Not taken: tags that name no such service (`NOT_TAKEN`:
burn addresses, block producers, treasuries, energy rental, contracts of protocols) and any tag
the table does not know, which the run counts and `--unclassified` prints: a new name is
looked at by a person and added to one of the two tables.

An address another built-in pack already names is left out (the exchange's own list comes first),
and the run counts how often Tronscan's tag and an exchange's own publication name the same
exchange there: that count is the measurement behind the pack's confidence (ADR-0101).

Tronscan's terms of service restrict reuse of its content; the tags are built in by the owner's
decision (ADR-0063), as facts with their source named. Nothing here runs on a schedule, and the
app never reads a tag. Basis `third_party`, confidence medium. Standard library only.
"""
import datetime
import glob
import json
import os
import re
import sys
import time
import tomllib
import urllib.parse
import urllib.request

import import_official as official
import label_addresses as la

TOOL = "tools/import_tronscan_tags.py"
PACK = "tronscan-tags"
API = "https://apilist.tronscanapi.com/api"
USDT = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"
GUIDE = "https://support.tronscan.org/hc/en-us/articles/44804216760857"
PAUSE_SECONDS = 3.5
PAGE = 50
LIST_ROWS = 10_000
SEARCH_FULL = 50
# Words a tag of a custodial service usually holds, and names of large services: where the
# search starts. Every name found is searched in turn, so the list only has to reach each
# family once.
START_TERMS = (
    "exchange", "hot wallet", "cold wallet", "wallet", "hot", "cold", "deposit", "withdraw",
    "reserve", "custody", "pay", "payment", "otc", "swap", "casino", "bet", "game", "fund",
    "bot", "market", "finance", "card", "bank", "trade", "coin", "bit", "ex", "global", "pro",
    "binance", "okx", "okex", "htx", "huobi", "bybit", "kucoin", "gate", "mexc", "mxc",
    "bitget", "kraken", "coinbase", "bitfinex", "upbit", "bithumb", "poloniex",
)

EXCHANGE, PAYMENT, SWAP, WALLET, GAMBLING, SERVICE = (
    "exchange", "payment_processor", "swap_service", "wallet_service", "gambling", "unknown_service")
# (how the tag starts, lower case) -> (the service's name in the pack, its category). The first
# entry that fits decides, so a longer start stands before a shorter one. `unknown_service`: the
# tag says a service's wallet and the kind of service is not established here.
SERVICES = (
    ("88ex", "88EX", EXCHANGE),
    ("8max", "8MAX", EXCHANGE),
    ("bgx", "BGX", EXCHANGE),
    ("binance", "Binance", EXCHANGE),
    ("bitfinex", "Bitfinex", EXCHANGE),
    ("bitflow exchange", "Bitflow", EXCHANGE),
    ("bitget", "Bitget", EXCHANGE),
    ("bithumb global", "Bithumb Global", EXCHANGE),
    ("bithumb", "Bithumb", EXCHANGE),
    ("bitmart", "BitMart", EXCHANGE),
    ("bitpanda", "Bitpanda", EXCHANGE),
    ("bitrustexchange", "Bitrust", EXCHANGE),
    ("bybit", "Bybit", EXCHANGE),
    ("byex exchange", "BYEX", EXCHANGE),
    ("ceex", "CEEX", EXCHANGE),
    ("coinex", "CoinEx", EXCHANGE),
    ("coinone", "Coinone", EXCHANGE),
    ("coinsbit", "Coinsbit", EXCHANGE),
    ("coinspot", "CoinSpot", EXCHANGE),
    ("cryptoforce exchange", "Cryptoforce", EXCHANGE),
    ("dex-trade", "Dex-Trade", EXCHANGE),
    ("flipster", "Flipster", EXCHANGE),
    ("gate", "Gate", EXCHANGE),
    ("bibox", "Bibox", EXCHANGE),
    ("gokumarket", "GokuMarket", EXCHANGE),
    ("hotcoin", "Hotcoin", EXCHANGE),
    ("iscat exchange", "iSCAT", EXCHANGE),
    ("kraken", "Kraken", EXCHANGE),
    ("kuantist exchange", "Kuantist", EXCHANGE),
    ("kucoin", "KuCoin", EXCHANGE),
    ("lbank", "LBank", EXCHANGE),
    ("maskex", "MaskEX", EXCHANGE),
    ("mexc", "MEXC", EXCHANGE),
    ("mxc", "MEXC", EXCHANGE),
    ("nonkyc exchange", "NonKYC", EXCHANGE),
    ("nv exchange", "NV Exchange", EXCHANGE),
    ("okex", "OKX", EXCHANGE),
    ("okx", "OKX", EXCHANGE),
    ("onebullex", "OneBullEx", EXCHANGE),
    ("onus exchange", "ONUS", EXCHANGE),
    ("ourbit", "OURBIT", EXCHANGE),
    ("paribu", "Paribu", EXCHANGE),
    ("paybis", "Paybis", EXCHANGE),
    ("phemex", "Phemex", EXCHANGE),
    ("probit", "ProBit", EXCHANGE),
    ("rapidz exchange", "Rapidz", EXCHANGE),
    ("satoexchange", "SatoExchange", EXCHANGE),
    ("ueex", "UEEx", EXCHANGE),
    ("upbit", "Upbit", EXCHANGE),
    ("urban crypto exchange", "Urban Crypto", EXCHANGE),
    ("walbi exchange", "Walbi", EXCHANGE),
    ("wallib", "Wallib", EXCHANGE),
    ("wazirx", "WazirX", EXCHANGE),
    ("whitebit", "WhiteBIT", EXCHANGE),
    ("xeggex", "XeggeX", EXCHANGE),
    ("youhodler", "YouHodler", EXCHANGE),
    ("cce cash cross-chain exchange", "CCE Cash", SWAP),
    ("fixedfloat", "FixedFloat", SWAP),
    ("swapster", "Swapster", SWAP),
    ("cfj global: usdt payments", "CFJ Global", PAYMENT),
    ("cryptomus", "Cryptomus", PAYMENT),
    ("dtcpay", "DTCPay", PAYMENT),
    ("globopay", "GloboPay", PAYMENT),
    ("heleket", "Heleket", PAYMENT),
    ("pallapay", "PallaPay", PAYMENT),
    ("pawpayments", "PawPayments", PAYMENT),
    ("upay", "UPay", PAYMENT),
    ("cobo custody", "Cobo", WALLET),
    ("cropty wallet hot wallet", "Cropty Wallet", WALLET),
    ("well wallet", "Well Wallet", WALLET),
    ("westwallet", "WestWallet", WALLET),
    ("tronlucky depositandwithdraw", "TronLucky", GAMBLING),
    ("001k.bot hot wallet", "001k.bot", SERVICE),
    ("anwin hot wallet", "AnWin", SERVICE),
    ("anwin withdrawal", "AnWin", SERVICE),
    ("bitanica hot wallet", "Bitanica", SERVICE),
    ("oxialink hot wallet", "Oxialink", SERVICE),
    ("vgofx hot wallet", "VgoFx", SERVICE),
    ("b.ai deposit wallet", "B.AI", SERVICE),
    ("sable wallet", "Sable Wallet", SERVICE),
    ("vir8 hot wallet", "VIR8", SERVICE),
)
# Starts of tags that name no custodial service's wallet: left out, and not counted as unknown.
NOT_TAKEN = (
    "001k bot", "anwin gas", "bitpie", "black hole", "btt speed", "coconut chicken", "cropty wallet energy",
    "cyx finance bridge", "feesaver", "gasfree", "hifiswap", "just treasury", "lip treasury",
    "multiswap", "reaklink", "sr", "sun.io", "sunx", "tether treasury", "the official address",
    "tron energy", "tronbid", "tronlucky", "tronsave", "trxfee", "vaneck", "zethyr",
)
# Packs in which an exchange states its own wallets: what the tags are measured against.
# GraphSense's `gs-*-reserves` packs are copies of the exchanges' own publications of 2022.
OWN_LISTS = re.compile(r"^(ex-[a-z]+|gs-[a-z]+-reserves)$")
SAME = {"Huobi": "HTX", "OKEx": "OKX"}

CAUTION = (
    "Tronscan, the Tron network's block explorer, shows this name tag on the address. Tronscan says it gives a "
    "public tag after the requester signs a message with the address; it does not publish that proof or the "
    "tag's date, and the service has not confirmed the tag to this project. A tag can be out of date."
)


def classify(tag):
    """(entity, category) for a tag the pack takes, None for one it leaves out, and
    ("", "") for a tag neither table knows."""
    t = " ".join(tag.lower().split())
    for start, entity, category in SERVICES:
        if t.startswith(start):
            return entity, category
    if any(t.startswith(s) for s in NOT_TAKEN):
        return None
    return "", ""


def family(tag):
    """A tag without its number: "MaskEX Hot Wallet 12" -> "MaskEX Hot Wallet"."""
    return re.sub(r"[\s.:\-#]*\d+\s*$", "", tag).strip()


def _rows(name, data):
    """(address, tag) pairs of one saved answer. Another shape stops the run."""
    d = json.loads(data)
    try:
        if name.startswith("holders-"):
            return [(r["holder_address"], r.get("addressTag") or "") for r in d["trc20_tokens"]]
        if name.startswith("accounts-"):
            return [(r["address"], r.get("addressTag") or "") for r in d["data"]]
        if name.startswith("search-"):
            return [(r["address"], r.get("address_tag") or "") for r in d.get("address") or []]
    except (KeyError, TypeError) as e:
        raise ValueError(f"{name}: not the answer expected ({e!r}; format changed?)") from e
    raise ValueError(f"{name}: not a file of this tool")


def parse(files):
    """{address: tag} over the saved answers {file name: bytes}, in the files' order by name.
    An address must pass its checksum; one shown with two different name tags stops the run."""
    tags, invalid = {}, 0
    for name in sorted(files):
        for raw, tag in _rows(name, files[name]):
            tag = " ".join(str(tag).split())
            if not tag:
                continue
            address = la.tron(raw)
            if address is None:
                invalid += 1
                continue
            before = tags.setdefault(address, tag)
            if before == tag:
                continue
            # The account list shows a block producer's partner mark ("SR Partners") in the
            # tag's place; the name tag is the other one. Two name tags stop the run.
            if classify(before) is None:
                tags[address] = tag
            elif classify(tag) is not None:
                raise ValueError(f"{address}: two tags, {before!r} and {tag!r}")
    if invalid > len(tags) * 0.05:
        raise ValueError(f"{invalid} addresses fail their checksum (format changed?)")
    return tags


def other_packs(out_dir):
    """{tron address: [(pack id, entity)]} of every other pack's lists in the folder."""
    known = {}
    for path in sorted(glob.glob(os.path.join(out_dir, "*.toml"))):
        with open(path, "rb") as f:
            d = tomllib.load(f)
        if d["pack"]["id"] == PACK:
            continue
        for g in d.get("group", []):
            for a in g.get("tron", []):
                known.setdefault(a, []).append((d["pack"]["id"], g.get("entity", "")))
    return known


def select(tags, known):
    """What the pack takes, and the counts the run reports.

    Returns (rows, report): rows are (entity, category, tag, address) sorted; report has
    `agree` and `differ` (tagged addresses an exchange lists itself, by whether both name the
    same exchange; `differ` holds the cases), `elsewhere` (left out, another pack names them),
    `not_taken` and `unknown` (tags by family)."""
    rows, agree, differ, elsewhere, not_taken, unknown = [], 0, [], 0, 0, {}
    for address in sorted(tags):
        tag = tags[address]
        c = classify(tag)
        own = [(p, SAME.get(e, e)) for p, e in known.get(address, []) if OWN_LISTS.match(p)]
        if c and c[0] and own:
            if all(e == c[0] for _p, e in own):
                agree += 1
            else:
                differ.append((address, tag, own))
        if c is None:
            not_taken += 1
        elif not c[0]:
            unknown[family(tag)] = unknown.get(family(tag), 0) + 1
        elif address in known:
            elsewhere += 1
        else:
            rows.append((c[0], c[1], tag, address))
    rows.sort(key=lambda r: (r[0].lower(), r[2].lower(), r[3]))
    return rows, {"agree": agree, "differ": differ, "elsewhere": elsewhere, "not_taken": not_taken,
                  "unknown": unknown}


def write(rows, report, as_of, out_dir):
    q = official.toml_str
    measured = report["agree"] + len(report["differ"])
    lines = [
        f"# Generated by {TOOL} from the name tags Tronscan shows; do not edit.",
        "[pack]",
        f"id = {q(PACK)}",
        f"title = {q('Tronscan: public name tags of exchanges and other services on Tron')}",
        f"source = {q('https://tronscan.org')}",
        f"publisher = {q('TRONSCAN')}",
        "licence = " + q(
            "Addresses and the name tag only, as Tronscan's public interface shows them (facts, attributed to "
            "Tronscan), whose terms of service restrict reuse of its content; built in by the owner's decision "
            "(ADR-0063, ADR-0101)"),
        f"as_of = {q(as_of)}",
        "description = " + q(
            "The public name tag Tronscan, the Tron network's block explorer, shows on addresses of exchanges, "
            "payment processors, swap and wallet services, read once from its lists of the largest USDT and TRX "
            "holders and from its address search. Tronscan says a public tag is given after the requester signs a "
            f"message with the address ({GUIDE}). Where an exchange also publishes the address itself, the tag "
            f"named the same exchange in {report['agree']} of {measured} cases on {as_of}; those addresses are "
            "left to the exchange's own pack."),
        'category = "exchange"',
        'confidence = "medium"',
        'basis = "third_party"',
        f"caution = {q(CAUTION)}",
    ]
    for entity, category, tag, address in rows:
        lines += ["", "[[group]]", f"entity = {q(entity)}"]
        if category != "exchange":
            lines.append(f"category = {q(category)}")
        lines += [f"role = {q('tagged ' + json.dumps(tag, ensure_ascii=False) + ' by Tronscan')}",
                  f"source = {q('https://tronscan.org/#/address/' + address)}", f"tron = [{q(address)}]"]
    la.write_text(os.path.join(out_dir, PACK + ".toml"), "\n".join(lines) + "\n")
    services = len({r[0] for r in rows})
    body = "\n".join([
        "## Tronscan's public name tags (Tron)",
        "",
        f"`{PACK}.toml`, written by `{TOOL}` (ADR-0101) from the name tag Tronscan shows beside an address in",
        "its lists of the largest USDT and TRX holders and in its address search, read once. Only tags of",
        "services that hold customers' funds are taken, by a table in the tool; an address another pack names is",
        "left out. Medium, third party, with a caution. Tronscan's terms restrict reuse of its content: built in",
        "by the owner's decision (ADR-0063).",
        "",
        f"As of {as_of}: {len(rows)} addresses of {services} services. Tagged addresses an exchange also lists",
        f"itself: {measured}, the same exchange named in {report['agree']}. Left out: {report['elsewhere']} another",
        f"pack names, {report['not_taken']} tags of no custodial service, {sum(report['unknown'].values())} tags the",
        "tool's table does not know.",
    ])
    official.replace_section(os.path.join(out_dir, "SOURCES.md"), TOOL, body)


# ---- reading Tronscan -------------------------------------------------------------------------

def search_file(term):
    return "search-" + urllib.parse.quote(term, safe="") + ".json"


def next_terms(term, answers, seen):
    """The searches an answer leads to: every new tag's family and its first word, and after a
    full answer the term followed by each digit (the search gives no second page)."""
    out = []

    def add(t):
        t = " ".join(t.split())
        if len(t) >= 2 and t.lower() not in seen:
            seen.add(t.lower())
            out.append(t)

    for _address, tag in answers:
        if tag:
            add(family(tag))
            add(family(tag).split()[0] if family(tag) else "")
    if term and len(answers) >= SEARCH_FULL and len(term) < 60:
        for digit in "0123456789":
            add(term + digit if term[-1:].isdigit() else term + " " + digit)
    return out


def fetch(directory, get=None, pause=PAUSE_SECONDS):
    """Read the two holder lists and the searches into `directory`; a file already there is not
    read again, so a stopped run goes on where it was."""
    key = os.environ.get("CT_TRONSCAN_KEY", "").strip()
    if get is None:
        if not key:
            sys.exit("--fetch needs CT_TRONSCAN_KEY (a free Tronscan key), in the environment only")

        def get(url):
            request = urllib.request.Request(url, headers={"TRON-PRO-API-KEY": key, "User-Agent": "label-import"})
            with urllib.request.urlopen(request, timeout=60) as r:
                return r.read()
    os.makedirs(directory, exist_ok=True)

    def read(name, url):
        path = os.path.join(directory, name)
        if os.path.exists(path):
            with open(path, "rb") as f:
                return f.read()
        data = get(url)
        json.loads(data)
        with open(path, "wb") as f:
            f.write(data)
        time.sleep(pause)
        return data

    seen = {t.lower() for t in START_TERMS}
    queue = list(START_TERMS)
    for start in range(0, LIST_ROWS, PAGE):
        lists = (
            (f"holders-usdt-{start:05d}.json",
             f"{API}/token_trc20/holders?contract_address={USDT}&start={start}&limit={PAGE}"),
            (f"accounts-trx-{start:05d}.json", f"{API}/account/list?sort=-balance&limit={PAGE}&start={start}"),
        )
        for name, url in lists:
            queue += next_terms("", _rows(name, read(name, url)), seen)
    done = 0
    while queue:
        term = queue.pop(0)
        url = f"{API}/search/v2?type=address&start=0&limit={SEARCH_FULL}&term={urllib.parse.quote(term)}"
        name = search_file(term)
        queue += next_terms(term, _rows(name, read(name, url)), seen)
        done += 1
        if done % 50 == 0:
            print(f"{done} searches, {len(queue)} to go", flush=True)


def main():
    argv = sys.argv[1:]

    def option(flag, value=True):
        if flag not in argv:
            return None
        i = argv.index(flag)
        v = argv[i + 1] if value else True
        del argv[i:i + (2 if value else 1)]
        return v

    date = option("--date") or datetime.date.today().isoformat()
    fetch_dir, from_dir, show = option("--fetch"), option("--from"), option("--unclassified", value=False)
    if len(argv) != 1 or bool(fetch_dir) == bool(from_dir):
        sys.exit(__doc__)
    if fetch_dir:
        fetch(fetch_dir)
    directory = fetch_dir or from_dir
    files = {}
    for path in sorted(glob.glob(os.path.join(directory, "*.json"))):
        with open(path, "rb") as f:
            files[os.path.basename(path)] = f.read()
    rows, report = select(parse(files), other_packs(argv[0]))
    if report["differ"]:
        for address, tag, own in report["differ"]:
            print(f"differs: {address} tagged {tag!r}, listed by {own}")
    write(rows, report, date, argv[0])
    measured = report["agree"] + len(report["differ"])
    print(f"{PACK}: {len(rows)} addresses of {len({r[0] for r in rows})} services; "
          f"{report['agree']} of {measured} tags agree with an exchange's own list; left out: "
          f"{report['elsewhere']} another pack names, {report['not_taken']} of no custodial service, "
          f"{sum(report['unknown'].values())} unknown tags in {len(report['unknown'])} families")
    if show:
        for name, n in sorted(report["unknown"].items()):
            print(f"  unknown: {name} ({n})")


if __name__ == "__main__":
    main()
