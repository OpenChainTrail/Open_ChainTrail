#!/usr/bin/env python3
"""Regenerate `etherscan-tags.toml`: the name tags Etherscan and its sister explorers show on
wallets of exchanges and other custodial services, from an open copy of 2026 (ADR-0099 point 7).

    git clone --depth 1 https://github.com/dawsbot/eth-labels /tmp/eth-labels
    python3 -B tools/import_etherscan_tags.py /tmp/eth-labels data/labels [--date YYYY-MM-DD]

`gs-etherscan-exchanges` is GraphSense's copy of Etherscan's exchange tags of September 2022.
The repository dawsbot/eth-labels (MIT) keeps a newer copy of the explorers' label pages:
`data/csv/accounts.csv`, one row per address, chain and label page, with the name tag the
explorer shows ("Kraken 55", "Coinbase: Deposit Funder 9", "Bitget Dep: 0x…"). This tool reads
that file and nothing else: no request.

Taken, on Ethereum, Arbitrum One, OP Mainnet and Base: tags of a service that holds its
customers' funds, by the table `SERVICES` (the name in the tag, as written before a colon or a
number), and of those only the tags that name a wallet, by `WALLET_ROLE`: the bare name with or
without a number, a hot, cold or warm wallet, a multi-signature wallet, a deposit funder (the
wallet that pays the fees of deposit addresses), and "<name> Dep: <address>", a customer's
deposit address. The tag's own words are kept as the role. Not taken: a token's contract, a
deployer, a staking depositor, anything else that carries the name, every name the table does
not hold (funds, traders, protocols, exploiters), and the file's label column, which is the page
a row was read from and not always the service (Binance's deposit tags sit under another
exchange's page).

An address another built-in pack already names on that chain is left out, and the run counts how
often the tag and an exchange's own publication name the same exchange there: the measurement
behind the wallets' confidence. Deposit tags cannot be measured that way (no exchange but OKX
publishes its deposit addresses); ADR-0099 says how they were checked.

Etherscan's terms of service restrict reuse of its content; its tags are built in by the owner's
decision (ADR-0063), as facts with their source named. Basis `third_party`. Standard library only.
"""
import csv
import glob
import io
import os
import re
import subprocess
import sys
import tomllib

import import_official as official
import label_addresses as la

TOOL = "tools/import_etherscan_tags.py"
PACK = "etherscan-tags"
REPO = "https://github.com/dawsbot/eth-labels"
FILE = os.path.join("data", "csv", "accounts.csv")
# chainId -> (our chain, the explorer whose page shows the tag)
CHAINS = {
    "1": ("ethereum", "https://etherscan.io/address/"),
    "42161": ("arbitrum", "https://arbiscan.io/address/"),
    "10": ("optimism", "https://optimistic.etherscan.io/address/"),
    "8453": ("base", "https://basescan.org/address/"),
}
E, P, S, W = "exchange", "payment_processor", "swap_service", "wallet_service"
# The name in a tag (lower case) -> (the entity as the packs write it, its category). A person
# extends it: a name is added only when it is a service that holds its customers' funds.
SERVICES = {
    "allbit": ("Allbit", E), "altcointrader": ("AltCoinTrader", E), "anycoin direct": ("Anycoin Direct", E),
    "ascendex": ("AscendEX", E), "azbit": ("Azbit", E), "bgogo": ("Bgogo", E), "bigone": ("BigONE", E),
    "bilaxy": ("Bilaxy", E), "binance": ("Binance", E), "binance hot wallet": ("Binance", E),
    "bitbank": ("Bitbank", E), "bitcoin suisse": ("Bitcoin Suisse", E), "bitcoin.de": ("Bitcoin.de", E),
    "bitfinex": ("Bitfinex", E), "bitflyer": ("bitFlyer", E), "bitget": ("Bitget", E), "bithumb": ("Bithumb", E),
    "bitkan": ("Bitkan", E), "bitkub": ("Bitkub", E), "bitmart": ("BitMart", E), "bitmex": ("BitMEX", E),
    "bitstamp": ("Bitstamp", E), "bittrex": ("Bittrex", E), "bitvavo": ("Bitvavo", E), "bitvenus": ("BitVenus", E),
    "bity.com": ("Bity.com", E), "blofin": ("BloFin", E), "btc turk": ("BtcTurk", E), "btcturk": ("BtcTurk", E),
    "btse": ("BTSE", E), "bullish": ("Bullish", E), "catex exchange": ("Catex Exchange", E), "cex.io": ("CEX.IO", E),
    "cobinhood": ("Cobinhood", E), "coinbase": ("Coinbase", E), "coinbase cold": ("Coinbase", E),
    "coinbase prime": ("Coinbase Prime", E), "coinbene": ("Coinbene", E), "coincheck": ("Coincheck", E),
    "coincheck cold": ("Coincheck", E), "coindcx": ("CoinDCX", E), "coinex": ("CoinEx", E),
    "coinhako": ("Coinhako", E), "coinjar": ("Coinjar", E), "coinlist": ("CoinList", E),
    "coinmetro": ("Coinmetro", E), "coinone": ("Coinone", E), "coinsbit": ("Coinsbit", E),
    "coinspot": ("CoinSpot", E), "coinsquare": ("Coinsquare", E), "coinstore": ("Coinstore", E),
    "coinw": ("CoinW", E), "crypto.com": ("Crypto.com", E), "deribit": ("Deribit", E), "difx": ("DIFX", E),
    "digifinex": ("DigiFinex", E), "fairdesk": ("Fairdesk", E), "fastex": ("Fastex", E), "firi": ("Firi", E),
    "ftx": ("FTX", E), "ftx us": ("FTX US", E), "gate": ("Gate", E), "gate.io": ("Gate", E),
    "gemini": ("Gemini", E), "gmo coin": ("GMO Coin", E), "hashkey": ("HashKey", E), "hitbtc": ("HitBTC", E),
    "hoo.com": ("Hoo.com", E), "hotbit": ("Hotbit", E), "htx": ("Huobi (HTX)", E), "indodax": ("Indodax", E),
    "kanga exchange": ("Kanga Exchange", E), "korbit": ("Korbit", E), "kraken": ("Kraken", E),
    "kryptono": ("Kryptono", E), "kucoin": ("KuCoin", E), "latoken": ("LAToken", E), "lcx": ("LCX", E),
    "liquid": ("Liquid", E), "luno": ("Luno", E), "maskex": ("MaskEX", E), "mexc": ("MEXC", E),
    "okx": ("OKX", E), "paribu": ("Paribu", E), "phemex": ("Phemex", E), "poloniex": ("Poloniex", E),
    "quadrigacx": ("QuadrigaCX", E), "remitano": ("Remitano", E), "shakepay": ("Shakepay", E),
    "tidex": ("Tidex", E), "upbit": ("Upbit", E), "uphold": ("Uphold", E), "uphold.com": ("Uphold", E),
    "yunbi": ("Yunbi", E), "zb.com": ("ZB.com", E),
    "alphapo": ("AlphaPo", P), "b2binpay": ("B2BinPay", P), "bitpay": ("BitPay", P), "coinspaid": ("CoinsPaid", P),
    "paykassa inc.": ("Paykassa", P), "transak": ("Transak", P), "upay": ("UPay", P),
    "changenow": ("ChangeNOW", S),
    "anchorage digital": ("Anchorage Digital", W), "blockfi": ("BlockFi", W), "celsius": ("Celsius Network", W),
    "celsius network": ("Celsius Network", W), "cobo": ("Cobo", W), "copper": ("Copper", W),
    "nexo": ("Nexo", W), "paxos": ("Paxos", W), "revolut": ("Revolut", W),
}
# What comes after the name's colon in a tag that names a wallet (its number already taken off).
WALLET_ROLE = re.compile(
    r"^(|hot wallets?|cold wallets?|warm wallet|hot|cold|cold storage|multisig|wallet|main wallet|"
    r"withdrawals?|deposit funder|[A-Z]{2,6} hot)$", re.IGNORECASE)
DEPOSIT = re.compile(r"^(.+?) Dep: (0x[0-9a-fA-F]{40})$")
NAMED = re.compile(r"^([^:(]+?)(?:: ([^:]*?))?(?: \d+)?$")
# Packs in which an exchange states its own wallets: what the tags are measured against.
OWN_LISTS = re.compile(r"^(ex-[a-z]+|gs-[a-z]+-reserves|court-exchange-statements|kucoin-rollup-wallets-2022)$")
SAME = {"Huobi": "Huobi (HTX)", "HTX": "Huobi (HTX)", "OKEx": "OKX", "Gate.io": "Gate"}

CAUTION = (
    "Etherscan, a block explorer (on a rollup: its sister explorer for that chain), showed this name tag by "
    "{date}, when an open copy of its label pages was made; Etherscan does not say how it knows, and the "
    "service has not confirmed the tag to this project. A tag can be out of date."
)
DEPOSIT_CAUTION = (
    "Etherscan, a block explorer, tags this address as a customer's deposit address at the exchange, by "
    "{date}; it does not say how it knows. The address is one customer's: a payment into it went to that "
    "customer's account at the exchange, and the exchange alone knows whose."
)


def classify(tag):
    """(entity, category, role, kind) for a tag the pack takes, else None. `role` is the tag
    without its number; `kind` is "wallet" or "deposit"."""
    tag = " ".join(str(tag).split())
    m = DEPOSIT.match(tag)
    if m:
        service = SERVICES.get(m.group(1).lower())
        return (service[0], service[1], m.group(1) + " Dep", "deposit") if service else None
    m = NAMED.match(tag)
    if not m:
        return None
    name, role = m.group(1).strip(), re.sub(r" \d+$", "", m.group(2) or "").strip()
    service = SERVICES.get(name.lower())
    if not service or not WALLET_ROLE.match(role):
        return None
    return service[0], service[1], name + (": " + role if role else ""), "wallet"


def parse(text):
    """({(chain, address): tag}, two) of the file's rows on the chains the app reads. An
    address must be a well-formed EVM address, and a deposit tag must name the address it
    stands on. The copy can hold an older tag beside the one the explorer shows now: an address
    with two tags the pack would take for different services is left out, never guessed, and
    counted in `two`."""
    tags, bad, two = {}, 0, set()
    for row in csv.DictReader(io.StringIO(text)):
        chain = CHAINS.get(str(row.get("chainId", "")).strip())
        tag = " ".join(str(row.get("nameTag") or "").split())
        if not chain or not tag or tag == "null":
            continue
        address = la.ethereum(str(row.get("address", "")).strip())
        if address is None:
            bad += 1
            continue
        address = address.lower()
        m = DEPOSIT.match(tag)
        if m and m.group(2).lower() != address:
            bad += 1
            continue
        key = (chain[0], address)
        before = tags.get(key)
        if before is None or before == tag:
            tags[key] = tag
            continue
        a, b = classify(before), classify(tag)
        if a and b and a[0] != b[0]:
            two.add(key)
        if b and not a:
            tags[key] = tag
    if bad > max(20, len(tags) * 0.01):
        raise ValueError(f"{bad} rows with a malformed address or a deposit tag of another address (format changed?)")
    for key in two:
        del tags[key]
    return tags, len(two)


def other_packs(out_dir):
    """{(chain, address): [(pack id, entity)]} of every other pack's lists in the folder."""
    known = {}
    chains = [c for c, _ in CHAINS.values()]
    for path in sorted(glob.glob(os.path.join(out_dir, "*.toml"))):
        with open(path, "rb") as f:
            d = tomllib.load(f)
        if d["pack"]["id"] == PACK:
            continue
        for g in d.get("group", []):
            for chain in chains:
                for a in g.get(chain, []):
                    known.setdefault((chain, a.lower()), []).append((d["pack"]["id"], g.get("entity", "")))
    return known


def select(tags, known):
    """What the pack takes, and the counts the run reports.

    Returns (groups, report). groups: {(entity, category, role, kind): {chain: [addresses]}}.
    report: `agree` and `differ` (wallet tags on addresses an exchange lists itself, by whether
    both name the same exchange; `differ` holds the cases), `elsewhere` (left out: another pack
    names the address), `wallets`, `deposits` (addresses taken) and `not_taken`."""
    groups, agree, differ, elsewhere, not_taken = {}, 0, [], 0, 0
    for key in sorted(tags):
        chain, address = key
        c = classify(tags[key])
        if c is None:
            not_taken += 1
            continue
        own = [(p, SAME.get(e, e)) for p, e in known.get(key, []) if OWN_LISTS.match(p)]
        if own and c[3] == "wallet":
            if all(e.split(":")[0].split(" (")[0] == c[0].split(" (")[0] or e == c[0] for _p, e in own):
                agree += 1
            else:
                differ.append((chain, address, tags[key], own))
        if key in known:
            elsewhere += 1
            continue
        groups.setdefault(c, {}).setdefault(chain, []).append(address)
    count = lambda kind: sum(len(a) for g, by in groups.items() if g[3] == kind for a in by.values())  # noqa: E731
    return groups, {"agree": agree, "differ": differ, "elsewhere": elsewhere, "not_taken": not_taken,
                    "wallets": count("wallet"), "deposits": count("deposit")}


def write(groups, report, as_of, out_dir, deposit_confidence="medium"):
    q = official.toml_str
    measured = report["agree"] + len(report["differ"])
    caution = CAUTION.format(date=as_of)
    lines = [
        f"# Generated by {TOOL} from an open copy of Etherscan's name tags; do not edit.",
        "[pack]",
        f"id = {q(PACK)}",
        f"title = {q('Etherscan: name tags of exchange and service wallets (2026 copy)')}",
        f"source = {q('https://etherscan.io/labelcloud')}",
        f"publisher = {q('Etherscan')}",
        "licence = " + q(
            "MIT (the copy, dawsbot/eth-labels); the tags are Etherscan's, whose terms of service restrict reuse "
            "of its content (built in by the owner's decision, ADR-0063, ADR-0099)"),
        f"as_of = {q(as_of)}",
        f"via = {q('eth-labels (MIT licence), ' + REPO)}",
        "description = " + q(
            "The name tag Etherscan (and Arbiscan, Optimistic Etherscan and Basescan) shows on wallets of "
            "exchanges, payment processors and custodians, and on customers' deposit addresses at exchanges, as "
            f"an open copy of its label pages held them on {as_of}. Only tags that name a wallet are taken. Where "
            f"an exchange also publishes the address itself, the tag named the same exchange in {report['agree']} "
            f"of {measured} cases; those addresses are left to the exchange's own pack."),
        'category = "exchange"',
        'confidence = "medium"',
        'basis = "third_party"',
        f"caution = {q(caution)}",
    ]
    for (entity, category, role, kind), by_chain in sorted(
            groups.items(), key=lambda kv: (kv[0][0].lower(), kv[0][3], kv[0][2].lower())):
        lines += ["", "[[group]]", f"entity = {q(entity)}"]
        if category != "exchange":
            lines.append(f"category = {q(category)}")
        if kind == "deposit":
            if deposit_confidence != "medium":
                lines.append(f"confidence = {q(deposit_confidence)}")
            lines += [f"role = {q('deposit address of a customer, tagged ' + chr(34) + role + ': <address>' + chr(34) + ' by Etherscan')}",
                      f"caution = {q(DEPOSIT_CAUTION.format(date=as_of))}"]
        else:
            lines.append(f"role = {q('tagged ' + chr(34) + role + chr(34) + ' by Etherscan')}")
        for chain, _ in CHAINS.values():
            if by_chain.get(chain):
                lines.append(f"{chain} = [")
                lines += [f"    {q(a)}," for a in sorted(by_chain[chain])]
                lines.append("]")
    la.write_text(os.path.join(out_dir, PACK + ".toml"), "\n".join(lines) + "\n")
    services = len({g[0] for g in groups})
    body = "\n".join([
        "## Etherscan's name tags of exchange and service wallets (2026 copy)",
        "",
        f"`{PACK}.toml`, written by `{TOOL}` (ADR-0099) from `data/csv/accounts.csv` of",
        f"{REPO} (MIT), an open copy of the label pages of Etherscan and its sister explorers. Only tags",
        "that name a wallet of a service holding customers' funds are taken, by two tables in the tool; an",
        "address another pack names is left out. Third party, with a caution. Etherscan's terms restrict reuse",
        "of its content: built in by the owner's decision (ADR-0063).",
        "",
        f"As of {as_of}: {report['wallets']} wallets and {report['deposits']} customers' deposit addresses of",
        f"{services} services. Tagged wallets an exchange also lists itself: {measured}, the same exchange named in",
        f"{report['agree']}. Left out: {report['elsewhere']} another pack names.",
    ])
    official.replace_section(os.path.join(out_dir, "SOURCES.md"), TOOL, body)


def copy_date(clone):
    """The day the copy's file last changed, from the clone's history."""
    out = subprocess.run(["git", "-C", clone, "log", "-1", "--format=%cs", "--", FILE],
                         capture_output=True, text=True, check=False).stdout.strip()
    if not re.match(r"^\d{4}-\d{2}-\d{2}$", out):
        sys.exit("the clone's history does not date the file: give --date YYYY-MM-DD")
    return out


def main():
    argv = sys.argv[1:]

    def option(name):
        if name in argv:
            i = argv.index(name)
            value = argv[i + 1] if i + 1 < len(argv) else sys.exit(__doc__)
            del argv[i:i + 2]
            return value
        return None

    as_of, deposits = option("--date"), option("--deposits") or "medium"
    if len(argv) != 2 or deposits not in ("low", "medium"):
        sys.exit(__doc__)
    clone, out_dir = argv
    with open(os.path.join(clone, FILE), encoding="utf-8") as f:
        tags, two = parse(f.read())
    groups, report = select(tags, other_packs(out_dir))
    if report["wallets"] < 100:
        sys.exit(f"only {report['wallets']} wallets taken (format changed?): nothing written")
    write(groups, report, as_of or copy_date(clone), out_dir, deposits)
    measured = report["agree"] + len(report["differ"])
    print(f"{PACK}: {report['wallets']} wallets and {report['deposits']} deposit addresses of "
          f"{len({g[0] for g in groups})} services; {report['agree']} of {measured} wallet tags agree with an "
          f"exchange's own list; left out: {report['elsewhere']} another pack names, {two} with tags of two services")
    for chain, address, tag, own in report["differ"]:
        print(f"  differs: {address} on {chain}: {tag!r} against {own}")


if __name__ == "__main__":
    main()
