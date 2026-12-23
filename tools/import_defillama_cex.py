#!/usr/bin/env python3
"""Regenerate `defillama-cex-wallets.toml`: the wallets DefiLlama lists for each exchange it tracks
(ADR-0110).

    git clone --depth 1 --filter=blob:none --sparse https://github.com/DefiLlama/DefiLlama-Adapters
    git -C DefiLlama-Adapters sparse-checkout set --no-cone /cex/ /projects/helper/bitcoin-book/ \\
        /projects/binance/ /projects/bitfinex/ /projects/bitget/ /projects/bitrue-cex/ /projects/bitstamp/ \\
        /projects/coinex/ /projects/gate-io/ /projects/gemini/ /projects/huobi/ /projects/kucoin/ /projects/okex/
    python3 -B tools/import_defillama_cex.py DefiLlama-Adapters data/labels [--as-of YYYY-MM-DD]
    python3 -B tools/test_import_defillama_cex.py

DefiLlama counts what exchanges hold from lists of their wallets kept in its adapters repository:
`cex/index.js` and the files beside it, a dozen older files under `projects/`, and the Bitcoin
addresses in `projects/helper/bitcoin-book`. Exchanges and readers send those lists in; the files
state no source for a single address.

The files are read as text and never run. Taken: an address under an exchange's `owners` on
Bitcoin, Ethereum, Tron, Arbitrum One, OP Mainnet or Base, for the exchanges named in EXCHANGES.
Left out, and counted: an address that is not well formed; one listed under two different
exchanges; one in a built-in address set; and one another built-in pack labels at Medium or High
(that pack says more about it). For those last ones the tool counts how many the other pack also
gives to an exchange, and whether it is the same exchange: that count is the measurement the pack's
confidence rests on, it is written into the pack, and the tool refuses to write a pack where more
than MAX_OTHER of them name another exchange. No request.
"""
import argparse
import datetime
import os
import re
import subprocess
import sys
import tomllib

import import_address_sets as sets
import label_addresses as la

TOOL = "tools/import_defillama_cex.py"
PACK = "defillama-cex-wallets"
SOURCE = "https://github.com/DefiLlama/DefiLlama-Adapters"
CHAINS = ("bitcoin", "ethereum", "tron", "arbitrum", "optimism", "base")
EVM = ("ethereum", "arbitrum", "optimism", "base")
CHAIN_WORDS = {"bitcoin": "Bitcoin", "ethereum": "Ethereum", "tron": "Tron", "arbitrum": "Arbitrum One",
               "optimism": "OP Mainnet", "base": "Base"}
# The older adapters, one folder each under projects/.
PROJECTS = ("binance", "bitfinex", "bitget", "bitrue-cex", "bitstamp", "coinex", "gate-io", "gemini",
            "huobi", "kucoin", "okex")
# DefiLlama's name of the adapter -> the exchange's name as the other packs write it.
EXCHANGES = {
    "TradeOgre": "TradeOgre", "arkham-exchange": "Arkham Exchange", "biconomy-cex": "Biconomy",
    "bigone": "BigONE", "binance": "Binance", "binance-us": "Binance US", "bing-cex": "BingX",
    "bitcointry": "Bitcointry", "bitfinex": "Bitfinex", "bitget": "Bitget", "bitkan": "BitKan",
    "bitkub-cex": "Bitkub", "bitlo-cex": "Bitlo", "bitmark": "BitMart", "bitmex": "BitMEX",
    "bitrue-cex": "Bitrue", "bitstamp": "Bitstamp", "bitunix-cex": "Bitunix", "bitvavo": "Bitvavo",
    "bitvenus": "BitVenus", "blofin-cex": "BloFin", "brasil-bitcoin": "Brasil Bitcoin", "btse": "BTSE",
    "bybit": "Bybit", "bydfi": "BYDFi", "cex-io": "CEX.IO", "coindcx": "CoinDCX", "coinex": "CoinEx",
    "coinsquare": "Coinsquare", "coinstore": "Coinstore", "coinw": "CoinW", "crypto-com": "Crypto.com",
    "deribit": "Deribit", "exmo": "EXMO", "fastex": "Fastex", "fire": "Firi", "flipster": "Flipster",
    "gate-io": "Gate", "gate-us": "Gate US", "gemini": "Gemini", "hashkey": "HashKey",
    "hashkey-exchange": "HashKey Exchange", "hibt": "HiBT", "hotbit": "Hotbit", "hotcoin": "Hotcoin",
    "huobi": "Huobi (HTX)", "indodax": "Indodax", "klever-exchange": "Klever Exchange", "korbit": "Korbit",
    "kraken": "Kraken", "kucoin": "KuCoin", "latoken": "LAToken", "lbank-exchange": "LBank",
    "maskex": "MaskEX", "mexc-cex": "MEXC", "nbx": "NBX", "nonkyc": "NonKYC", "okcoin": "OKCoin",
    "okex": "OKX", "orangex-cex": "OrangeX", "osl": "OSL", "osl-hk": "OSL", "ourbit": "OURBIT",
    "p2pb2b": "P2B", "phemex": "Phemex", "pionex-cex": "Pionex", "poloniex-cex": "Poloniex",
    "probit": "ProBit", "robinhood": "Robinhood", "swissborg": "SwissBorg", "tapbit-cex": "Tapbit",
    "toobit": "Toobit", "tothemoon": "Tothemoon", "valr-cex": "VALR", "websea": "Websea",
    "weex-cex": "WEEX", "woo-cex": "Woo X", "zoomex-cex": "Zoomex",
}
# Adapters in the same files that are not an exchange a trace ends at, or whose name this project
# could not settle: read past, and said in the run's output with any adapter the tool does not know.
NOT_TAKEN = {
    "21-co": "an issuer of exchange-traded products, not an exchange",
    "cake-defi": "a lending and staking platform, not an exchange",
    "cygnus-btc": "a staking protocol's Bitcoin reserve",
    "mt-gox": "a closed exchange's trustee: not where a payment arrives today",
    "nexo-cex": "a lender, already labelled as a wallet service",
    "silkroad-fbifunds": "seized funds, not an exchange",
    "bitmake": "name not settled", "bitomato": "name not settled", "bytedex-cex": "name not settled",
    "coin8-cex": "name not settled", "grovex": "name not settled", "levex": "name not settled",
    "niza": "name not settled", "sclite": "name not settled", "webot": "name not settled",
    "backpack": "its file lists no address, it asks the exchange",
}
# No pack is written where more than this share of the compared addresses names another exchange,
# or where fewer than this many could be compared at all.
MAX_OTHER = 0.02
MIN_COMPARED = 200
MIN_EXCHANGES = 40
CAUTION = ("DefiLlama, a public dashboard, lists this address among the exchange's wallets to count what the "
           "exchange holds. Its file gives no source for a single address, and this project has not checked "
           "this address itself. Such a list can also hold a wallet the exchange keeps for a client or shares "
           "with a partner.")

ADDRESS = re.compile(r"""['"`]((?:0x[0-9a-fA-F]{40})|(?:T[1-9A-HJ-NP-Za-km-z]{33})|(?:bc1[0-9a-zA-Z]{20,80})|"""
                     r"""(?:[13][1-9A-HJ-NP-Za-km-z]{25,34}))['"`]""")
KEY = re.compile(r"""^\s*(?:['"]([\w.\- ]+)['"]|([A-Za-z_]\w*))\s*:""")
BOOK_REF = re.compile(r"""bitcoin\s*:\s*(?:\{\s*(?:key|owners)\s*:\s*)?(?:['"](\w+)['"]|bitcoinAddressBook\.(\w+))""")
BOOK_NAMED = re.compile(r"""owners\s*:\s*bitcoinAddressBook\.(\w+)""")
BOOK_FILE = re.compile(r"""\[\s*['"]([\w-]+)['"]\s*,\s*['"]\./([\w.-]+)['"]\s*\]""")


def toml_str(s):
    return sets.toml_str(s)


def without_comments(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return [re.sub(r"(^|\s)//.*$", "", line) for line in text.split("\n")]


def walk(text):
    """Every quoted address of a JavaScript file with the keys of the objects it stands in:
    (keys from the outside in, address). The file is read by its braces, line by line; it is not run."""
    stack, depth = [], 0
    for line in without_comments(text):
        m = KEY.match(line)
        key = (m.group(1) or m.group(2)) if m else None
        inline = [key] if key else []
        # `ethereum: { owners: ["0x…"] }` on one line: both keys are on it.
        if key and re.search(r"\bowners\s*:", line[m.end():]):
            inline.append("owners")
        for a in ADDRESS.findall(line):
            yield [k for _, k in stack] + inline, a
        opens = line.count("{") + line.count("[")
        closes = line.count("}") + line.count("]")
        if key and opens > closes:
            stack.append((depth, key))
        depth += opens - closes
        while stack and depth <= stack[-1][0]:
            stack.pop()


def book_references(text):
    """{adapter: Bitcoin address book key} from `bitcoin: "key"` lines of cex/index.js, by the
    adapter each stands in."""
    stack, depth, found = [], 0, {}
    for line in without_comments(text):
        m = KEY.match(line)
        key = (m.group(1) or m.group(2)) if m else None
        ref = BOOK_REF.search(line)
        if ref and key == "bitcoin" and len(stack) >= 1:
            found[stack[0][1]] = ref.group(1) or ref.group(2)
        opens = line.count("{") + line.count("[")
        closes = line.count("}") + line.count("]")
        if key and opens > closes:
            stack.append((depth, key))
        depth += opens - closes
        while stack and depth <= stack[-1][0]:
            stack.pop()
    return found


def owners_of(text, top=None):
    """{adapter: {chain: [address]}} of a file of adapter configurations. `top` names the adapter
    of a file that holds one; otherwise the adapters are the outermost keys (cex/index.js)."""
    found = {}
    for path, address in walk(text):
        if "owners" not in path:
            continue
        if top is None:
            if len(path) < 3:
                continue
            adapter, rest = path[0], path[1:]
        else:
            adapter, rest = top, path
        chain = next((k for k in rest if k in CHAINS), None)
        # The chain is the key right above `owners`: an address under `bitcoincash` or
        # `ethereumclassic` is not one of ours, whatever it looks like.
        if chain is None or rest[rest.index("owners") - 1] != chain:
            continue
        found.setdefault(adapter, {}).setdefault(chain, []).append(address)
    return found


def read_book(folder):
    """{key: [Bitcoin address]} of DefiLlama's Bitcoin address book: the lists in its index and the
    files the index names."""
    with open(os.path.join(folder, "index.js"), encoding="utf-8") as f:
        index = f.read()
    book = {}
    for path, address in walk(index):
        if path:
            book.setdefault(path[0], []).append(address)
    # `const p2pb2b = ["bc1…"];` lists stand outside the object.
    for name, body in re.findall(r"const\s+(\w+)\s*=\s*\[([^\]]*)\]", index):
        for address in ADDRESS.findall(body):
            book.setdefault(name, []).append(address)
    for key, name in BOOK_FILE.findall(index):
        path = os.path.join(folder, name)
        if os.path.isfile(path):
            with open(path, encoding="utf-8") as f:
                book.setdefault(key, []).extend(a for _, a in walk(f.read()))
    return book


def read_clone(clone):
    """{adapter: {chain: [address as written]}} from a clone of DefiLlama-Adapters."""
    with open(os.path.join(clone, "cex", "index.js"), encoding="utf-8") as f:
        index = f.read()
    found = owners_of(index)
    refs = book_references(index)
    for name in sorted(os.listdir(os.path.join(clone, "cex"))):
        if name == "index.js" or not name.endswith(".js"):
            continue
        with open(os.path.join(clone, "cex", name), encoding="utf-8") as f:
            text = f.read()
        adapter = name[:-3]
        for chain, rows in owners_of(text, adapter).get(adapter, {}).items():
            found.setdefault(adapter, {}).setdefault(chain, []).extend(rows)
        ref = re.search(r"""^\s*bitcoin\s*:\s*['"](\w+)['"]""", text, flags=re.M)
        if ref:
            refs[adapter] = ref.group(1)
    for adapter in PROJECTS:
        path = os.path.join(clone, "projects", adapter, "index.js")
        if not os.path.isfile(path):
            continue
        with open(path, encoding="utf-8") as f:
            text = f.read()
        for chain, rows in owners_of(text, adapter).get(adapter, {}).items():
            found.setdefault(adapter, {}).setdefault(chain, []).extend(rows)
        ref = BOOK_NAMED.search(text)
        if ref:
            refs[adapter] = ref.group(1)
    book = read_book(os.path.join(clone, "projects", "helper", "bitcoin-book"))
    for adapter, key in refs.items():
        if book.get(key):
            found.setdefault(adapter, {}).setdefault("bitcoin", []).extend(book[key])
    return found


def well_formed(chain, raw):
    """The address as packs write it, or None."""
    if chain in EVM:
        return la.ethereum(raw) if raw.startswith("0x") else None
    if chain == "tron":
        return la.tron(raw)
    a = la.bitcoin(raw)
    return a if a and sets.bitcoin_program(a) else None


def same_name(a, b):
    """Whether two packs' names are one exchange: letters and digits only, a wallet number at the
    end left out, either inside the other ("Huobi" and "Huobi (HTX)", "Gate" and "Gate.io")."""
    def norm(s):
        s = re.sub(r"[^a-z0-9]", "", re.sub(r"(\s+\d+)+$", "", s.strip()).lower())
        return s.replace("okex", "okx")  # the exchange's name before 2022
    x, y = norm(a), norm(b)
    return bool(x) and bool(y) and (x in y or y in x)


def labelled_elsewhere(out_dir):
    """What the other built-in packs say: ({(chain, address): [(entity, category, confidence, pack)]},
    [(chain, form, key bytes, set of keys)]) from their lists and their address sets."""
    listed, in_sets = {}, []
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name == PACK + ".toml":
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        pack = d.get("pack", {})
        for g in d.get("group", []):
            said = (g.get("entity", ""), g.get("category", pack.get("category", "")),
                    g.get("confidence", pack.get("confidence", "")), pack.get("id", name[:-5]))
            for chain in CHAINS:
                for a in g.get(chain, []):
                    a = a if isinstance(a, str) else a.get("address", "")
                    listed.setdefault((chain, a.lower() if chain in EVM else a), []).append(said)
        for s in d.get("set", []):
            if s.get("chain") not in CHAINS:
                continue
            with open(os.path.join(out_dir, "sets", s["file"]), "rb") as f:
                data = f.read()
            width = s.get("key_bytes") or (32 if s.get("form") in ("p2wsh", "p2tr") else 20)
            in_sets.append((s["chain"], s.get("form"), width, {data[i:i + width] for i in range(0, len(data), width)}))
    return listed, in_sets


def in_a_set(chain, address, in_sets):
    if chain in EVM:
        form, record = None, bytes.fromhex(address[2:])
    elif chain == "tron":
        form, record = None, bytes.fromhex(la.tron_to_hex(address))
    else:
        form, record = sets.bitcoin_program(address)
    return any(c == chain and f == form and record[:width] in keys for c, f, width, keys in in_sets)


def build(found, listed=None, in_sets=()):
    """({entity: {chain: [address]}}, counts, agreement, adapters not taken) from what the files list."""
    listed = listed or {}
    counts = {"listed": 0, "taken": 0, "invalid": 0, "two_exchanges": 0, "in_a_set": 0, "labelled_elsewhere": 0}
    agreement = {"same": 0, "other": 0, "others": []}
    unknown = sorted(a for a in found if a not in EXCHANGES and a not in NOT_TAKEN)
    claims = {}
    for adapter in sorted(found):
        entity = EXCHANGES.get(adapter)
        if entity is None:
            continue
        for chain, rows in found[adapter].items():
            for raw in rows:
                address = well_formed(chain, raw)
                if address is None:
                    counts["invalid"] += 1
                    continue
                claims.setdefault((chain, address), [])
                if entity not in claims[(chain, address)]:
                    claims[(chain, address)].append(entity)
    counts["listed"] = len(claims)
    groups = {}
    for (chain, address), entities in sorted(claims.items()):
        if any(not same_name(entities[0], e) for e in entities[1:]):
            counts["two_exchanges"] += 1
            continue
        entity = entities[0]
        if in_a_set(chain, address, in_sets):
            counts["in_a_set"] += 1
            continue
        said = listed.get((chain, address), [])
        strong = [s for s in said if s[2] in ("medium", "high")]
        if strong:
            counts["labelled_elsewhere"] += 1
            theirs = sorted({s[0] for s in strong if s[1] == "exchange"})
            if theirs:
                if any(same_name(entity, t) for t in theirs):
                    agreement["same"] += 1
                else:
                    agreement["other"] += 1
                    agreement["others"].append((chain, address, entity, theirs))
            continue
        groups.setdefault(entity, {}).setdefault(chain, []).append(address)
        counts["taken"] += 1
    return groups, counts, agreement, unknown


def commit_day(clone):
    done = subprocess.run(["git", "-C", clone, "log", "-1", "--format=%cs"], capture_output=True, text=True)
    day = done.stdout.strip()
    return day if re.fullmatch(r"\d{4}-\d{2}-\d{2}", day) else None


def pack_text(groups, counts, agreement, as_of):
    compared = agreement["same"] + agreement["other"]
    per_chain = {c: sum(len(g.get(c, [])) for g in groups.values()) for c in CHAINS}
    chains = ", ".join(f"{per_chain[c]:,} on {CHAIN_WORDS[c]}" for c in CHAINS if per_chain[c])
    description = (
        f"The wallets DefiLlama lists for the exchanges it tracks, read from its adapters repository as text: "
        f"{counts['taken']:,} addresses of {len(groups):,} exchanges ({chains}). Left out are "
        f"{counts['labelled_elsewhere']:,} addresses another built-in pack labels at Medium or High, "
        f"{counts['in_a_set']:,} in a built-in address set, {counts['two_exchanges']:,} listed under two exchanges "
        f"and {counts['invalid']:,} not well formed. Of the addresses another pack also gives to an exchange, "
        f"{agreement['same']:,} of {compared:,} name the same exchange and {agreement['other']:,} another: "
        f"that agreement, on addresses the exchanges publish themselves or an explorer tags, is what Medium "
        f"rests on. The addresses in this pack are the ones nothing else names, so none of them is checked singly.")
    lines = [
        f"# Generated by {TOOL} from a clone of DefiLlama/DefiLlama-Adapters; do not edit.",
        "[pack]",
        f'id = "{PACK}"',
        'title = "DefiLlama: the wallets it lists for each exchange"',
        f"source = {toml_str(SOURCE)}",
        'publisher = "DefiLlama (lists sent in by exchanges and readers)"',
        'licence = "The repository states no licence; only addresses and the exchange each is listed under are '
        'taken (facts). Built in under ADR-0110; kept by the owner\'s decision of 2026-12-23"',
        f'as_of = "{as_of}"',
        f"description = {toml_str(description)}",
        'category = "exchange"',
        'confidence = "medium"',
        'basis = "third_party"',
        f"caution = {toml_str(CAUTION)}",
    ]
    for entity in sorted(groups, key=str.lower):
        role = f"listed among {entity}'s wallets in DefiLlama's adapter for the exchange"
        lines += ["", "[[group]]", f"entity = {toml_str(entity)}", f"role = {toml_str(role)}"]
        for chain in CHAINS:
            if groups[entity].get(chain):
                lines.append(f"{chain} = [")
                lines += [f"    {toml_str(a)}," for a in sorted(groups[entity][chain])]
                lines.append("]")
    return "\n".join(lines) + "\n"


def write(clone, out_dir, as_of):
    found = read_clone(clone)
    listed, in_sets = labelled_elsewhere(out_dir)
    groups, counts, agreement, unknown = build(found, listed, in_sets)
    compared = agreement["same"] + agreement["other"]
    if len(groups) < MIN_EXCHANGES:
        raise ValueError(f"defillama: only {len(groups)} exchanges read (the files' form changed?)")
    if compared < MIN_COMPARED:
        raise ValueError(f"defillama: only {compared} addresses could be compared with other packs")
    if agreement["other"] > MAX_OTHER * compared:
        raise ValueError(f"defillama: {agreement['other']} of {compared} compared addresses name another exchange")
    la.write_text(os.path.join(out_dir, PACK + ".toml"), pack_text(groups, counts, agreement, as_of))
    return counts, agreement, unknown


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("clone")
    p.add_argument("out_dir")
    p.add_argument("--as-of", help="the day of the files (default: the clone's last commit, else today)")
    a = p.parse_args()
    as_of = a.as_of or commit_day(a.clone) or datetime.date.today().isoformat()
    try:
        counts, agreement, unknown = write(a.clone, a.out_dir, as_of)
    except (OSError, ValueError) as e:
        sys.exit(f"{PACK} FAILED: {e}")
    print(PACK, counts, {k: v for k, v in agreement.items() if k != "others"})
    for row in agreement["others"]:
        print("  named otherwise:", *row, file=sys.stderr)
    if unknown:
        print("  adapters the tool does not know (add to EXCHANGES or NOT_TAKEN):", ", ".join(unknown), file=sys.stderr)


if __name__ == "__main__":
    main()
