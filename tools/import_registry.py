#!/usr/bin/env python3
"""Regenerate `data/labels/ledger-clear-signing.toml` from Ledger's clear-signing registry.

    git clone --depth 1 https://github.com/LedgerHQ/clear-signing-erc7730-registry <clone>
    python3 -B tools/import_registry.py <clone> data/labels [--check-chain]
        [--eth-rpc URL] [--rpc arbitrum|optimism|base=URL]

The registry (CC0-1.0) holds one description per contract, written so that hardware wallets can
show what a transaction does: the contract's addresses per chain, its name and its owner. Entries
are proposed by the projects and reviewed by Ledger. Only contracts are taken (`context.contract`;
an `eip712` entry names the contract that verifies a signature, often a token), only entries that
state an owner, and only the projects listed in PROJECTS below with the category given there: the
registry states no category, so each project is placed by hand, and a project not listed is
skipped and printed. `--check-chain` asks a node for the code at every address (ADR-0008): an
address without code on its chain is left out and printed.

Standard library only. See ADR-0008, ADR-0044 and docs/LABEL_SOURCES.md.
"""

import glob
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_official as official  # noqa: E402  (the node requests and the SOURCES.md section)
import label_addresses as la  # noqa: E402

TOOL = "tools/import_registry.py"
REPO = "https://github.com/LedgerHQ/clear-signing-erc7730-registry"
PACK_ID = "ledger-clear-signing"
CHAIN_IDS = {1: "ethereum", 42161: "arbitrum", 10: "optimism", 8453: "base"}
CHAINS = ("ethereum", "arbitrum", "optimism", "base")
ZERO = "0x" + "0" * 40

# Registry folder -> (entity, category). The category is ours: what the project's contracts do in
# a trace. Left out on purpose: token contracts and issuers (circle, tether, permit, weth: labelled
# from the ledger elsewhere), wallets and tools (safe, disperse, walletconnect, ens, tally, porto),
# NFT markets and collections (no category of ours fits), and projects whose kind was not checked.
PROJECTS = {
    # lending, staking, yield
    "morpho": ("Morpho", "defi"),
    "symbiotic": ("Symbiotic", "defi"),
    "midas": ("Midas", "defi"),
    "kiln": ("Kiln", "defi"),
    "yieldxyz": ("Yield.xyz", "defi"),
    "rocketpool": ("Rocket Pool", "defi"),
    "aave": ("Aave", "defi"),
    "bedrock": ("Bedrock", "defi"),
    "lido": ("Lido", "defi"),
    "p2p": ("P2P.org", "defi"),
    "ondo-finance": ("Ondo Finance", "defi"),
    "pendle": ("Pendle", "defi"),
    "swell": ("Swell", "defi"),
    "ethena": ("Ethena", "defi"),
    "sky": ("Sky", "defi"),
    "figment": ("Figment", "defi"),
    "stakedotlink": ("stake.link", "defi"),
    "lombard": ("Lombard", "defi"),
    "metamask": ("MetaMask", "defi"),
    "gondi": ("Gondi", "defi"),
    # swaps
    "1inch": ("1inch", "dex"),
    "paraswap": ("Velora (ParaSwap)", "dex"),
    "uniswap": ("Uniswap", "dex"),
    "ekubo": ("Ekubo", "dex"),
    "kyberswap": ("KyberSwap", "dex"),
    "cow-protocol": ("CoW Protocol", "dex"),
    "sushi": ("Sushi", "dex"),
    "okx": ("OKX DEX", "dex"),
    "transit": ("Transit Swap", "dex"),
    "propeller-heads": ("Propeller Heads", "dex"),
    # bridges and cross-chain swaps
    "wormhole": ("Wormhole", "bridge"),
    "socket": ("Socket", "bridge"),
    "layerswap": ("Layerswap", "bridge"),
    "lifi": ("LI.FI", "bridge"),
    "across": ("Across", "bridge"),
    "relay": ("Relay", "bridge"),
    "starkgate": ("StarkGate", "bridge"),
    "zksync": ("ZKsync", "bridge"),
    "arbitrum": ("Arbitrum", "bridge"),
    "base": ("Base", "bridge"),
    "polygon": ("Polygon", "bridge"),
    "blast": ("Blast", "bridge"),
    "threshold": ("Threshold (tBTC)", "bridge"),
    "thorchain": ("THORChain", "bridge"),
    "maya": ("Maya Protocol", "bridge"),
    "swft": ("SWFT", "swap_service"),
    # privacy
    "railgun": ("RAILGUN", "mixer"),
}


def read_registry(clone):
    """[(folder, file, chain, address, name, owner)], and the folders skipped with a count."""
    rows, skipped = [], {}
    for path in sorted(glob.glob(os.path.join(clone, "registry", "*", "*.json"))):
        folder, file = path.split(os.sep)[-2:]
        with open(path, encoding="utf-8") as f:
            d = json.load(f)
        contract = (d.get("context") or {}).get("contract")
        if not contract:
            continue
        meta = d.get("metadata") or {}
        owner = (meta.get("owner") or "").strip()
        name = (meta.get("contractName") or (d.get("context") or {}).get("$id") or "").strip()
        for dep in contract.get("deployments") or []:
            chain = CHAIN_IDS.get(dep.get("chainId"))
            if chain is None:
                continue
            if folder not in PROJECTS:
                skipped[folder] = skipped.get(folder, 0) + 1
                continue
            if not owner:
                skipped[folder + " (no owner stated)"] = skipped.get(folder + " (no owner stated)", 0) + 1
                continue
            address = la.ethereum(dep.get("address", ""))
            if address is None or address.lower() == ZERO:
                skipped[folder + " (invalid address)"] = skipped.get(folder + " (invalid address)", 0) + 1
                continue
            rows.append((folder, file, chain, address, name, owner))
    return rows, skipped


def without_code(rows, rpcs):
    """The (chain, address) pairs a node reports no code for."""
    missing = set()
    for chain in CHAINS:
        addresses = sorted({r[3] for r in rows if r[2] == chain})
        if not addresses:
            continue
        for i in range(0, len(addresses), 50):
            part = addresses[i:i + 50]
            got = official.batch(rpcs[chain], "eth_getCode", [[a, "latest"] for a in part])
            missing |= {(chain, a) for a, code in zip(part, got) if code in (None, "", "0x", "0x0")}
    return missing


def build(rows, commit, date, out_dir):
    groups, seen = {}, {}
    for folder, file, chain, address, name, owner in rows:
        entity, category = PROJECTS[folder]
        key = (chain, address.lower())
        if key in seen:
            if seen[key] != entity:
                raise ValueError(f"{address} on {chain}: listed for {seen[key]} and {entity}")
            continue
        seen[key] = entity
        role = name or file[:-5]
        if owner.lower() not in (entity.lower(), folder.lower()) and owner.lower() not in entity.lower():
            role = f"{role}; owner per the registry: {owner}"
        groups.setdefault((entity, category, role), {}).setdefault(chain, []).append(address)
    q = official.toml_str
    lines = [
        f"# Generated by {TOOL} from Ledger's clear-signing registry; do not edit.",
        "[pack]",
        f"id = {q(PACK_ID)}",
        f"title = {q('Contracts described in the clear-signing registry (ERC-7730)')}",
        f"source = {q(REPO + '/tree/' + commit + '/registry')}",
        f"publisher = {q('Ledger and the projects that describe their contracts there')}",
        f"licence = {q('CC0-1.0')}",
        f"as_of = {q(date)}",
        f"description = {q('Contract addresses with the name and owner their registry entry states. Entries are proposed by the projects and reviewed by Ledger; the category is ChainTrail' + chr(39) + 's.')}",
        'category = "defi"',
        'confidence = "medium"',
        'basis = "third_party"',
    ]
    for (entity, category, role), chains in sorted(groups.items()):
        lines += ["", "[[group]]", f"entity = {q(entity)}"]
        if category != "defi":
            lines.append(f"category = {q(category)}")
        lines.append(f"role = {q(role)}")
        for chain in CHAINS:
            if chains.get(chain):
                lines.append(f"{chain} = [")
                lines += [f"    {q(a)}," for a in sorted(chains[chain])]
                lines.append("]")
    with open(os.path.join(out_dir, PACK_ID + ".toml"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    return seen


def write_sources(out_dir, seen, skipped, missing, commit, date, checked):
    per = {}
    for (chain, _a), entity in seen.items():
        per.setdefault(entity, {c: 0 for c in CHAINS})[chain] += 1
    md = [
        "## Contracts from the clear-signing registry",
        "",
        f"Generated by `{TOOL}` (ADR-0044) from {REPO} at commit `{commit[:12]}` ({date}),",
        "CC0-1.0. Each entry is a contract with the name and owner its registry entry states;",
        "entries are proposed by the projects and reviewed by Ledger, so confidence is medium and the",
        "label is worded as a third party's. The category is ours, set per project in the tool.",
        ("Every address had contract code on its chain when the pack was made."
         if checked else "The addresses were not checked on their chains in this run."),
        "",
        "| Entity | Ethereum | Arbitrum | OP Mainnet | Base |",
        "|---|---:|---:|---:|---:|",
    ]
    md += [f"| {e} | {n['ethereum']} | {n['arbitrum']} | {n['optimism']} | {n['base']} |"
           for e, n in sorted(per.items(), key=lambda x: x[0].lower())]
    md += ["", "Not taken (contracts on our chains): "
           + "; ".join(f"`{k}` {v}" for k, v in sorted(skipped.items())) + "."]
    if missing:
        md += ["", "Left out, no code on the chain: "
               + ", ".join(f"{a} ({c})" for c, a in sorted(missing)) + "."]
    official.replace_section(os.path.join(out_dir, "SOURCES.md"), TOOL, "\n".join(md))


def main():
    argv = sys.argv[1:]
    check = "--check-chain" in argv
    rpcs = {"ethereum": official.ETH_RPC, **official.L2_RPC}
    args, i = [], 0
    while i < len(argv):
        if argv[i] == "--eth-rpc":
            rpcs["ethereum"] = argv[i + 1]
            i += 2
        elif argv[i] == "--rpc":
            chain, url = argv[i + 1].split("=", 1)
            if chain not in rpcs:
                sys.exit(f"--rpc: not a chain this tool checks: {chain}")
            rpcs[chain] = url
            i += 2
        elif argv[i] == "--check-chain":
            i += 1
        else:
            args.append(argv[i])
            i += 1
    if len(args) != 2:
        sys.exit(__doc__)
    clone, out_dir = args
    git = ["git", "-C", clone, "log", "-1"]
    commit = subprocess.check_output(git + ["--format=%H"], text=True).strip()
    date = subprocess.check_output(git + ["--format=%cs"], text=True).strip()
    rows, skipped = read_registry(clone)
    missing = without_code(rows, rpcs) if check else set()
    rows = [r for r in rows if (r[2], r[3]) not in missing]
    seen = build(rows, commit, date, out_dir)
    write_sources(out_dir, seen, skipped, missing, commit, date, check)
    print(f"{PACK_ID}: {len(seen)} contracts of {len({e for e in seen.values()})} entities; "
          f"{len(missing)} without code left out; skipped: {sum(skipped.values())}")


if __name__ == "__main__":
    main()
