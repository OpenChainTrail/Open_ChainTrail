#!/usr/bin/env python3
"""Regenerate `relay.toml`, `meson.toml`, `rhino.toml`, `debridge.toml` and `wanchain.toml`: the addresses five cross-chain
services state through their own public interfaces or documentation.

    python3 -B tools/import_bridge_apis.py data/labels [--only relay,meson,rhino,debridge,wanchain] [--save DIR | --from DIR] [--date YYYY-MM-DD]
        [--allow-shrink]

- Relay (https://api.relay.link/chains, its documented "chains" request, no key): for each chain its
  solver addresses (the wallets that fill its orders: they receive what a user sends and pay out on
  the other chain), its depository and its router contracts. On Bitcoin and Tron these are plain
  addresses. Contracts the answer lists that are not Relay's (Multicall3, the shared multicaller)
  are not taken.
- Meson (https://relayer.meson.fi/api/v1/list, the request its own app and documentation use, no
  key): the address swaps are paid into on each chain.
- rhino.fi (https://api.rhino.fi/bridge/configs, its documented bridge configuration, no key): its
  bridge contract on each chain.
- deBridge (https://docs.debridge.com/dln-details/overview/deployed-contracts, the "deployed contracts"
  page of its documentation): the table of its order contracts per chain, each with the documentation's
  own description. A table of another shape stops the run.
- Wanchain (https://bridge-api.wanchain.org/api/tvl, the "asset lock address" request its documentation
  describes, no key): the address on each chain where its bridge holds the tokens sent across.

Only Bitcoin, Ethereum, Tron, Arbitrum, OP Mainnet and Base are taken. The services change these
addresses over time, so the packs keep history as the exchange packs do (ADR-0044 point 2): an
address listed no more stays with the last date it was listed, at medium confidence. Basis
`entity_published`: the statement is the service's own. One request a service. As for the exchange
packs, an answer that would end more than half of a pack's listed addresses at once is refused (a
cut-off answer or a changed format looks like that); --allow-shrink overrides it after a look.
Standard library only.
"""
import datetime
import html
import json
import os
import re
import sys
import time

import import_exchanges as ex
import import_official as official
import label_addresses as la  # noqa: E402

TOOL = "tools/import_bridge_apis.py"
SOLVER = "solver address (a wallet that fills the service's orders: receives what is sent in, pays out on the other chain)"
DEPOSITORY = "depository (deposits are paid into it)"
CONTRACT = "router contract (payments go through it)"
MESON = "swap address (swaps on this chain are paid into it)"
RELAY_CHAINS = {"bitcoin": "bitcoin", "ethereum": "ethereum", "tron": "tron", "arbitrum": "arbitrum",
                "optimism": "optimism", "base": "base"}
RELAY_CONTRACTS = ("relayReceiver", "erc20Router", "approvalProxy")
RHINO = "bridge contract (deposits are paid into it)"
RHINO_CHAINS = {"ETHEREUM": "ethereum", "TRON": "tron", "ARBITRUM": "arbitrum", "OPTIMISM": "optimism", "BASE": "base"}
WANCHAIN = "asset lock address (tokens sent across the bridge are held here)"
WANCHAIN_CHAINS = {"btc": "bitcoin", "ethereum": "ethereum", "tron": "tron", "arbitrum": "arbitrum",
                   "optimism": "optimism", "base": "base"}
MESON_CHAINS = {"bitcoin": "bitcoin", "eth": "ethereum", "tron": "tron", "arb": "arbitrum", "opt": "optimism",
                "base": "base"}


def parse_relay(data):
    chains = json.loads(data).get("chains")
    if not isinstance(chains, list) or not chains:
        raise ValueError("relay: no list of chains (format changed?)")
    parsed = ex.Parsed()
    for c in chains:
        chain = RELAY_CHAINS.get(c["name"])
        if chain is None:
            continue
        for address in c.get("solverAddresses") or []:
            parsed.add(chain, address, SOLVER)
        depository = ((c.get("protocol") or {}).get("v2") or {}).get("depository")
        if depository:
            parsed.add(chain, depository, DEPOSITORY)
        contracts = c.get("contracts") or {}
        for group in (contracts, *(v for v in contracts.values() if isinstance(v, dict))):
            for name in RELAY_CONTRACTS:
                if group.get(name):
                    parsed.add(chain, group[name], CONTRACT)
    if not any(r.role == SOLVER and r.chain == "ethereum" for r in parsed.rows):
        raise ValueError("relay: no solver address on Ethereum (format changed?)")
    return parsed


def parse_meson(data):
    result = json.loads(data).get("result")
    if not isinstance(result, list) or not result:
        raise ValueError("meson: no list of chains (format changed?)")
    parsed = ex.Parsed()
    for c in result:
        chain = MESON_CHAINS.get(c["id"])
        if chain is not None:
            parsed.add(chain, c["address"], MESON)
    if not any(r.chain == "ethereum" for r in parsed.rows):
        raise ValueError("meson: no address on Ethereum (format changed?)")
    return parsed


def parse_rhino(data):
    chains = json.loads(data)
    if not isinstance(chains, dict) or "ETHEREUM" not in chains:
        raise ValueError("rhino: no configuration of Ethereum (format changed?)")
    parsed = ex.Parsed()
    for name, chain in RHINO_CHAINS.items():
        address = (chains.get(name) or {}).get("contractAddress")
        if address:
            parsed.add(chain, address, RHINO)
    if not any(r.chain == "ethereum" for r in parsed.rows):
        raise ValueError("rhino: no contract on Ethereum (format changed?)")
    return parsed


def parse_wanchain(data):
    addresses = (json.loads(data).get("data") or {}).get("address")
    if not isinstance(addresses, dict) or not addresses.get("ethereum"):
        raise ValueError("wanchain: no asset lock address on Ethereum (format changed?)")
    parsed = ex.Parsed()
    for name, chain in WANCHAIN_CHAINS.items():
        if addresses.get(name):
            parsed.add(chain, addresses[name], WANCHAIN)
    return parsed


DEBRIDGE_CHAINS = {"Ethereum": "ethereum", "TRON": "tron", "Arbitrum": "arbitrum", "Optimism": "optimism",
                   "Base": "base"}
DEBRIDGE_CONTRACTS = ["DlnSource", "DlnDestination", "DeBridgeRouter", "DlnExternalCallAdapter", "ExternalCallExecutor"]


def parse_debridge(data):
    """The EVM-and-Tron table of the page: a header row of contract names, a row of descriptions, a row a
    chain. The names must be the five the tool knows, in order."""
    def cells(row):
        return [re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", c))).strip()
                for c in re.findall(r"<t[hd][^>]*>(.*?)</t[hd]>", row, re.S)]

    for table in re.findall(r"<table.*?</table>", data.decode("utf-8"), re.S):
        rows = [cells(r) for r in re.findall(r"<tr.*?</tr>", table, re.S)]
        if rows and rows[0][1:] == DEBRIDGE_CONTRACTS:
            break
    else:
        raise ValueError("debridge: no table of the five order contracts (format changed?)")
    by_first = {r[0]: r[1:] for r in rows[1:] if r}
    described = by_first.get("Description")
    if not described or len(described) != len(DEBRIDGE_CONTRACTS) or not all(described):
        raise ValueError("debridge: no description row (format changed?)")
    parsed = ex.Parsed()
    for name, chain in DEBRIDGE_CHAINS.items():
        row = by_first.get(name)
        if not row or len(row) != len(DEBRIDGE_CONTRACTS):
            raise ValueError(f"debridge: no row of five addresses for {name} (format changed?)")
        for contract, text, address in zip(DEBRIDGE_CONTRACTS, described, row):
            parsed.add(chain, address, f"{contract} contract (deBridge's documentation: {text[0].lower() + text[1:]})")
    return parsed


SOURCES = {
    "relay": {
        "name": "Relay", "url": "https://api.relay.link/chains", "docs": "https://docs.relay.link/",
        "parse": parse_relay, "what": "its solver addresses, depositories and router contracts",
    },
    "meson": {
        "name": "Meson", "url": "https://relayer.meson.fi/api/v1/list", "docs": "https://docs.meson.fi/",
        "parse": parse_meson, "what": "the address swaps are paid into on each chain",
    },
    "rhino": {
        "name": "rhino.fi", "url": "https://api.rhino.fi/bridge/configs", "docs": "https://docs.rhino.fi/",
        "parse": parse_rhino, "what": "its bridge contract on each chain",
    },
    "debridge": {
        "name": "deBridge", "url": "https://docs.debridge.com/dln-details/overview/deployed-contracts",
        "docs": "https://docs.debridge.com/", "parse": parse_debridge, "ext": "html",
        "what": "the order contracts of its liquidity network (orders placed, filled, routed) on each chain",
    },
    "wanchain": {
        "name": "Wanchain", "url": "https://bridge-api.wanchain.org/api/tvl", "docs": "https://docs.wanchain.org/",
        "parse": parse_wanchain, "what": "the address on each chain where its bridge holds the tokens sent across",
    },
}


def write_pack(key, state, as_of, out_dir):
    q, src = ex.toml_str, SOURCES[key]
    lines = [
        f"# Generated by {TOOL} from what {src['name']} states itself; do not edit.",
        "[pack]",
        f"id = {q(key)}",
        f"title = {q(src['name'] + ': addresses the service states for itself')}",
        f"source = {q(src['docs'])}",
        f"publisher = {q(src['name'])}",
        f"licence = {q('Stated by the service so that anyone can pay into it; only the addresses and what the service calls them are taken (facts)')}",
        f"as_of = {q(as_of)}",
        "description = " + q(
            f"Read from {src['url']}: {src['what']}. Funds paid in are paid out on another chain. An address "
            "no longer listed is kept with the date it was last listed (medium confidence)."),
        'category = "bridge"',
        'confidence = "high"',
        'basis = "entity_published"',
    ]
    groups = {}
    for (chain, address), s in state.items():
        k = (bool(s["listed_to"]), s["listed_to"] or "", s["listed_from"] or "", s["role"])
        groups.setdefault(k, {}).setdefault(chain, []).append(address)
    for k in sorted(groups):
        ended, listed_to, listed_from, role = k
        lines += ["", "[[group]]", f"entity = {q(src['name'])}"]
        if ended:
            lines.append('confidence = "medium"')
        lines.append(f"role = {q(role)}")
        if listed_from:
            lines.append(f"listed_from = {q(listed_from)}")
        if listed_to:
            lines.append(f"listed_to = {q(listed_to)}")
        for chain in ex.CHAINS:
            addresses = sorted(groups[k].get(chain, []))
            if addresses:
                lines.append(f"{chain} = [")
                lines += [f"    {q(a)}," for a in addresses]
                lines.append("]")
    la.write_text(os.path.join(out_dir, key + ".toml"), "\n".join(lines) + "\n")


def counts(out_dir, key):
    state, as_of = ex.read_state(os.path.join(out_dir, key + ".toml"))
    if not state:
        return None
    now = [k for k, s in state.items() if not s["listed_to"]]
    return as_of, {c: sum(1 for k in now if k[0] == c) for c in ex.CHAINS}, len(state) - len(now)


def write_sources(out_dir):
    body = [
        "## Cross-chain services' own interfaces (Relay, Meson, rhino.fi, deBridge, Wanchain)",
        "",
        f"`relay.toml`, `meson.toml`, `rhino.toml`, `debridge.toml` and `wanchain.toml`, written by `{TOOL}`, each from one request to the",
        "service's own public interface or documentation page (no key). Basis: the service's own statement. Only the chains the app reads are taken; an",
        "address no longer listed is kept with the date it was last listed, at medium confidence.",
        "",
    ]
    for key, src in SOURCES.items():
        got = counts(out_dir, key)
        if got:
            as_of, per, before = got
            body.append(f"- {src['name']} ({src['url']}), as of {as_of}: {sum(per.values())} listed ("
                        + ", ".join(f"{n} {c}" for c, n in per.items() if n) + f"), {before} listed before: "
                        + src["what"] + ".")
    official.replace_section(os.path.join(out_dir, "SOURCES.md"), TOOL, "\n".join(body))


def run(out_dir, date, only=None, src_dir=None, save_dir=None, allow_shrink=False):
    out = []
    for i, (key, src) in enumerate((k, s) for k, s in SOURCES.items() if not only or k in only):
        if src_dir:
            with open(os.path.join(src_dir, key + "." + src.get("ext", "json")), "rb") as f:
                data = f.read()
        else:
            if i:
                time.sleep(ex.PAUSE_SECONDS)
            data = ex.http_get(src["url"])
            if save_dir:
                os.makedirs(save_dir, exist_ok=True)
                with open(os.path.join(save_dir, key + "." + src.get("ext", "json")), "wb") as f:
                    f.write(data)
        parsed = src["parse"](data)
        if parsed.invalid:
            raise ValueError(f"{key}: addresses that fail their checksum: {parsed.invalid[:3]}")
        state, previous = ex.read_state(os.path.join(out_dir, key + ".toml"))
        new_state, ended = ex.merge(state, previous, parsed, date)
        current = sum(1 for s in state.values() if not s.get("listed_to"))
        if current and ended > ex.MAX_ENDED_SHARE * current and not allow_shrink:
            raise ValueError(f"{key}: {ended} of {current} listed addresses would end at once; "
                             "check the source, then pass --allow-shrink")
        write_pack(key, new_state, date, out_dir)
        _as_of, per, before = counts(out_dir, key)
        out.append(f"{key}: {sum(per.values())} listed { {c: n for c, n in per.items() if n} }, {before} ended ({ended} newly)")
    write_sources(out_dir)
    return out


def main():
    argv = sys.argv[1:]
    opts = {"--only": None, "--from": None, "--save": None, "--date": None}
    args = []
    allow_shrink = "--allow-shrink" in argv
    argv = [a for a in argv if a != "--allow-shrink"]
    i = 0
    while i < len(argv):
        if argv[i] in opts:
            opts[argv[i]] = argv[i + 1]
            i += 2
        else:
            args.append(argv[i])
            i += 1
    only = opts["--only"].split(",") if opts["--only"] else None
    if len(args) != 1 or (only and not set(only) <= set(SOURCES)):
        sys.exit(__doc__)
    date = opts["--date"] or datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d")
    print("\n".join(run(args[0], date, only, opts["--from"], opts["--save"], allow_shrink)))


if __name__ == "__main__":
    main()
