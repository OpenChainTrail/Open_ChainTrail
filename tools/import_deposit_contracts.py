#!/usr/bin/env python3
"""Write the pack `deposit-contracts.toml`: codes that services make their customers' deposit contracts with (ADR-0127).

    python3 -B tools/import_deposit_contracts.py <families.json> <families-unnamed.json> \
        tools/fixtures/deposit_contracts/seen-since.json data/labels --as-of YYYY-MM-DD

Many services give each customer a small contract on Ethereum as their deposit address, and make all of them with
one code. The files are the linking study's count of every contract on Ethereum by its code, from the open copy of
the ledger at https://registry.opendata.aws/aws-public-blockchain/: for each code how many contracts hold it, how
many of those were seen paying (USDT, USDC, DAI and WETH, on one day of each month of 2023 to 2025) and which wallet
most of them paid. A code is in the first file when at least 5 of its contracts were seen paying and 95% or more of
those paid wallets labelled as one company, in the second when 20 or more were seen paying and 95% or more paid one
wallet no label named.

`seen-since.json`, kept in the repository, holds codes that came into use after the count: read from a node as the
senders of USDT and USDC to a service's wallet and each sender's code (SideShift's, the 14 days to 2026-12-22: 1,195
of the 1,220 senders held it, and the code itself names the one wallet it pays). Its `contracts` are those seen, not
all there are.

The pack holds no name: a contract is named by the label of the wallet its kind pays, so a new label for a wallet
names all of its contracts, and one withdrawn takes the name away. The names in the pack's comments are the study's,
for a reader. Left out: contracts of protocols (PROTOCOLS), which are no customer's deposit address. A code that
several companies use (SHARED, BitGo's forwarders) can name none of them: the study's rule refuses it, and so does
this tool.

No request is made. Standard library only.
"""
import argparse
import json
import os
import re
import sys

import import_official as official
import label_addresses as la

TOOL = "tools/import_deposit_contracts.py"
PACK = "deposit-contracts"
SOURCE = "https://registry.opendata.aws/aws-public-blockchain/"
MIN_PAYING = 5
# Contracts a protocol makes for its own use, by the study's name of the wallet they pay or by that wallet.
PROTOCOLS = {"0xsplits", "across", "axelar", "beefy", "polygonposbridge"}
PROTOCOL_WALLETS = {
    "0xbbbbbbbbbb9cc5e90e3b3af64bdaf62c37eeffcb": "Morpho",
    "0x9008d19f58aabd9ed0d60971565aa8510560ab41": "CoW Protocol",
    "0x8d6ce71ab8c98299c1956247ca9aaec080dd2df3": "Beefy",
}
# BitGo's forwarders, which its many customers share: the code says BitGo's software, never whose. Each is a small
# contract that hands every call on to one of these (BitGoJS, modules/abstract-eth and modules/statics).
SHARED_TARGETS = (
    "059ffafdc6ef594230de44f824e2bd0a51ca5ded",
    "5397d0869aba0d55e96d5716d383f6e1d8695ed7",
    "d5fe1c1f216b775dfd30638fa7164d41321ef79b",
)


def forwarder_code(target):
    """The keccak-256 of the code of a minimal proxy (EIP-1167) that hands its calls on to `target`."""
    return "0x" + la.keccak256(bytes.fromhex(f"363d3d373d3d3d363d73{target}5af43d82803e903d91602b57fd5bf3")).hex()


SHARED = {forwarder_code(t) for t in SHARED_TARGETS}


def address(text, where):
    a = text.lower()
    if not re.fullmatch(r"0x[0-9a-f]{40}", a):
        raise ValueError(f"{where}: {text!r} is not an address")
    return a


def row(f):
    """One family as the pack writes it, checked."""
    keccak = "0x" + f["code_keccak256"].lower().removeprefix("0x")
    if not re.fullmatch(r"0x[0-9a-f]{64}", keccak):
        raise ValueError(f"{f['code_keccak256']!r} is not a code hash")
    paying, contracts = int(f["paying_contracts_seen"]), int(f["contracts"])
    if not MIN_PAYING <= paying <= contracts:
        raise ValueError(f"{keccak}: {paying} of {contracts} contracts seen paying")
    return {
        "name": f.get("company"),
        "keccak256": keccak,
        "pays": address(f["main_receiver"], keccak),
        "contracts": contracts,
        "paying": paying,
        "example": address(f["sample"], keccak),
    }


def rows(files):
    """The rows of all files, each code once: named ones first, larger ones first. Returns them and what was left out."""
    out, left = {}, 0
    for data in files:
        for f in data:
            r = row(f)
            if r["keccak256"] in SHARED:
                raise ValueError(f"{r['keccak256']}: BitGo's forwarder, which many companies share")
            if r["name"] in PROTOCOLS or r["pays"] in PROTOCOL_WALLETS:
                left += 1
            elif r["keccak256"] in out:
                raise ValueError(f"{r['keccak256']}: in two families")
            else:
                out[r["keccak256"]] = r
    totals = {}
    for r in out.values():
        totals[r["name"]] = totals.get(r["name"], 0) + r["contracts"]
    order = sorted(out.values(), key=lambda r: (r["name"] is None, -totals[r["name"]], r["name"] or "", -r["contracts"], r["keccak256"]))
    return order, left


def write(found, left, as_of, out_dir):
    q = official.toml_str
    named = [r for r in found if r["name"]]
    companies = len({r["name"] for r in named})
    held = sum(r["contracts"] for r in named)
    lines = [
        f"# Generated by {TOOL} from the linking study's count of contract codes; do not edit.",
        "[pack]",
        f"id = {q(PACK)}",
        f"title = {q('Deposit contracts on Ethereum, known by their code')}",
        f"source = {q(SOURCE)}",
        f"publisher = {q('Counted on the Ethereum ledger by the OpenChainTrail project')}",
        f"licence = {q('Ledger facts')}",
        f"as_of = {q(as_of)}",
        "description = " + q(
            "Codes that a service makes its customers' deposit contracts with: each contract that holds one is another "
            f"of that service's deposit addresses. {len(named)} codes of {companies} companies, held by {held} contracts, and "
            f"{len(found) - len(named)} codes whose wallet no label named when they were counted. No row names anyone: the "
            "name is the label of the wallet the contracts pay."),
        'category = "unknown_service"',
        'confidence = "medium"',
        'basis = "derived"',
        "caution = " + q(
            "Inferred: contracts with the same code were seen paying this service's wallets. The service has not "
            "confirmed that this contract is one of its own."),
    ]
    for r in found:
        lines += [
            "",
            f"# {r['name'] or 'no name yet'}",
            "[[code]]",
            f"keccak256 = {q(r['keccak256'])}",
            f"pays = {q(r['pays'])}",
            f"contracts = {r['contracts']}",
            f"paying = {r['paying']}",
            f"example = {q(r['example'])}",
        ]
    la.write_text(os.path.join(out_dir, PACK + ".toml"), "\n".join(lines) + "\n")
    body = "\n".join([
        "## Deposit contracts on Ethereum, known by their code",
        "",
        f"`{PACK}.toml`, written by `{TOOL}` (ADR-0127) from the linking study's count of every contract on",
        f"Ethereum by its code, on the open copy of the ledger at {SOURCE}.",
        "It labels no address: a contract is named by the label of the wallet that contracts with its code pay, at",
        "that label's level and at most Medium. The project's own match, with a caution. Ledger facts, no licence needed.",
        "",
        f"As of {as_of}: {len(named)} codes of {companies} companies, held by {held} contracts, and {len(found) - len(named)} codes",
        f"whose wallet had no label. Left out: {left} codes of protocols' own contracts.",
    ])
    official.replace_section(os.path.join(out_dir, "SOURCES.md"), TOOL, body)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("families", nargs="+")
    ap.add_argument("out_dir")
    ap.add_argument("--as-of", required=True)
    a = ap.parse_args()
    if not re.fullmatch(r"\d{4}-\d\d-\d\d", a.as_of):
        ap.error("--as-of is a date, YYYY-MM-DD")
    files = []
    for p in a.families:
        with open(p, encoding="utf-8") as f:
            files.append(json.load(f))
    found, left = rows(files)
    write(found, left, a.as_of, a.out_dir)
    print(f"{PACK}: {len(found)} codes, {sum(1 for r in found if r['name'])} of them named by the study, {left} left out")


if __name__ == "__main__":
    sys.exit(main())
