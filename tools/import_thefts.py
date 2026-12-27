#!/usr/bin/env python3
"""Write the packs `tayvano-thefts.toml` and `tayvano-service-deposits.toml` from tayvano/lazarus-bluenoroff-research.

    git clone --depth 1 https://github.com/tayvano/lazarus-bluenoroff-research <clone>
    python3 -B tools/import_thefts.py <clone> data/labels --eth-rpc URL

The repository (CC0-1.0) is one researcher's notes on thefts, most of them attributed to North
Korean groups: one file per theft, with a date and a list of addresses, each followed by a word for
its part ("Victim", "Direct Theft", "Laundry", "Exch depo" …). Only the folder `hacks-and-thefts`
is read, and only addresses whose part is one of THEFT_ROLES: the addresses the notes say took the
stolen funds. Victims, exchange deposits, mixer withdrawals and laundering paths are not taken:
victims must never be labelled, and the others are the author's inferences about services. An address
that a line of any note calls the victim's own is not taken from another line either: a thief sometimes
gathers what a victim held in one of the victim's own wallets, and the notes then mark that wallet as
both (three such wallets stood in the pack until 2026-12-27).

No victim is named: a group is called by the theft's date, never by the file's title. An EVM
address is written without its chain in the notes, so it is labelled on Ethereum only, and only if
a node shows it has sent a transaction there. A contract is not taken: its count of transactions
starts at one without its ever sending any, and it is a service the funds went through (the notes
mark Wanchain's bridge as the theft of 2021-05-17). Low confidence, worded as research, with a caution
beside every label; built in since the owner read and approved the set (2026-12-13, ADR-0044).

A second pack, `tayvano-service-deposits.toml`, takes the addresses a line of the notes
calls a named service's deposit address (see SERVICES): low confidence, of that service.

Standard library only.
"""

import glob
import os
import re
import subprocess
import sys
import time
import tomllib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_official as official  # noqa: E402
import label_addresses as la  # noqa: E402

TOOL = "tools/import_thefts.py"
REPO = "https://github.com/tayvano/lazarus-bluenoroff-research"
PACK_ID = "tayvano-thefts"
FOLDER = "hacks-and-thefts"
THEFT_ROLES = ("theft", "direct theft", "primary theft")
# Words in a part that say the address is on another chain than Ethereum.
OTHER_CHAIN = re.compile(r"\b(bsc|bnb|polygon|matic|avax|avalanche|arbitrum|optimism|base|fantom|heco|"
                         r"tron|solana|gnosis|linea|blast|scroll|zksync|mantle)\b", re.I)
LINE = re.compile(r"^\s*[-*]\s*`?((?:0x[0-9a-fA-F]{40})|(?:T[1-9A-HJ-NP-Za-km-z]{33})|"
                  r"(?:bc1[0-9a-z]{20,80})|(?:[13][1-9A-HJ-NP-Za-km-z]{25,34}))`?\s*[-–—:|]\s*(.+?)\s*$")
DATE = re.compile(r"^Date::\s*(\d{4}-\d{2}-\d{2})\s*$", re.M)


def role_of(text):
    """The theft role a part states, or None. "Theft 2" and "Direct Theft" count; "Theft/Laundry",
    "Victim / Theft" and anything longer do not."""
    r = re.sub(r"\s+", " ", text.strip().lower())
    r = re.sub(r"\s*#?\d+$", "", r)
    return r if r in THEFT_ROLES else None


def calls_victim(text):
    """Whether a part says that the address itself is a victim's: "Victim", "Victim's Safe", "Deployer
    (Victim)". "Sends to victim for gas" and "Theft from Victim 2" speak of a victim, not of the address."""
    before = set()
    for word in re.findall(r"[a-z]+", text.lower()):
        if word in ("victim", "victims"):
            return not before & {"to", "from", "for", "of"}
        before.add(word)
    return False


def read_victims(clone):
    """The addresses, in lower case, that a line of any note calls the victim's own."""
    found = set()
    for path in glob.glob(os.path.join(clone, "**", "*.md"), recursive=True):
        with open(path, encoding="utf-8", errors="replace") as f:
            found.update(m.group(1).lower() for m in map(LINE.match, f) if m and calls_victim(m.group(2)))
    return found


def read_notes(clone):
    """[(date, chain or "evm", address, role)], one per address and theft."""
    out, seen, victims = [], set(), read_victims(clone)
    for path in sorted(glob.glob(os.path.join(clone, FOLDER, "*.md"))):
        with open(path, encoding="utf-8", errors="replace") as f:
            text = f.read()
        dates = DATE.findall(text)
        if len(dates) != 1:
            continue  # no date, or several thefts in one file: which is meant is not clear
        for line in text.splitlines():
            m = LINE.match(line)
            if not m:
                continue
            role = role_of(m.group(2))
            if role is None or OTHER_CHAIN.search(m.group(2)) or m.group(1).lower() in victims:
                continue
            got = la.classify(m.group(1))
            if got is None:
                continue
            chain, address = got
            chain = "evm" if chain == "ethereum" else chain
            if (chain, address.lower()) not in seen:
                seen.add((chain, address.lower()))
                out.append((dates[0], chain, address, role))
    return out


# The notes on one theft also carry addresses marked "FBI List": the author's copy of a list the
# FBI published for that theft (the FBI's own page is not read here). Taken as a role of their
# own, worded as second-hand; an address a built-in pack already labels is left to that pack.
FBI_ROLE = "fbi list"
LONG_DATE = re.compile(r"^Date::\s*(January|February|March|April|May|June|July|August|September|October|"
                       r"November|December) (\d{1,2})(?:st|nd|rd|th)?,? (\d{4})\s*$", re.M)
MONTHS = ("january february march april may june july august september october november december").split()


def read_fbi_lists(clone):
    """[(date, "evm", address, FBI_ROLE)] for lines whose part is exactly "FBI List"."""
    out, seen, victims = [], set(), read_victims(clone)
    for path in sorted(glob.glob(os.path.join(clone, FOLDER, "*.md"))):
        with open(path, encoding="utf-8", errors="replace") as f:
            text = f.read()
        dates = DATE.findall(text) + [f"{y}-{MONTHS.index(m.lower()) + 1:02d}-{int(d):02d}"
                                      for m, d, y in LONG_DATE.findall(text)]
        if len(dates) != 1:
            continue
        for line in text.splitlines():
            m = LINE.match(line)
            if not m or m.group(2).strip().lower() != FBI_ROLE or not m.group(1).startswith("0x"):
                continue
            address = la.ethereum(m.group(1))
            if address is not None and address not in seen and address not in victims:
                seen.add(address)
                out.append((dates[0], "evm", address, FBI_ROLE))
    return out


# ---- service deposit addresses -----------------------------------------------------------------
# The notes also mark addresses as a service's deposit address ("Binance Deposit", "eXch Deposit
# Addresses"): the address at that service to which the funds were sent. That is the author's
# reading of the ledger, so these are a second pack, at low confidence, of the service
# the note names. Only a line whose own text names one of these services right before "deposit".
DEPOSIT_PACK = "tayvano-service-deposits"
DEPOSIT_FOLDERS = ("hacks-and-thefts", "more-hacks-and-thefts")
SERVICES = {  # the note's word -> (entity as our packs spell it, category)
    "binance": ("Binance", "exchange"), "huobi": ("Huobi (HTX)", "exchange"), "htx": ("Huobi (HTX)", "exchange"),
    "kraken": ("Kraken", "exchange"), "okx": ("OKX", "exchange"), "kucoin": ("KuCoin", "exchange"),
    "polo": ("Poloniex", "exchange"), "poloniex": ("Poloniex", "exchange"), "mexc": ("MEXC", "exchange"),
    "gate": ("Gate.io", "exchange"), "ftx": ("FTX", "exchange"), "cryptocom": ("Crypto.com", "exchange"),
    "bybit": ("Bybit", "exchange"), "bixin": ("Bixin", "exchange"), "paxful": ("Paxful", "exchange"),
    "noones": ("Noones", "exchange"), "exch": ("eXch", "swap_service"),
    "fixedfloat": ("FixedFloat", "swap_service"), "simpleswap": ("SimpleSwap", "swap_service"),
    "changenow": ("ChangeNOW", "swap_service"),
}
DEPOSIT = re.compile(r"\b(" + "|".join(SERVICES) + r")\s+depos?it\s*(?:address(?:es)?|addr)?\b(?!\s*bridge)", re.I)


def read_deposits(clone):
    """[(entity, category, chain or "evm", address)] for lines that call the address a named
    service's deposit address. An address the notes give to two services is left out."""
    found = {}
    for folder in DEPOSIT_FOLDERS:
        for path in sorted(glob.glob(os.path.join(clone, folder, "*.md"))):
            with open(path, encoding="utf-8", errors="replace") as f:
                for line in f:
                    m = LINE.match(line)
                    d = DEPOSIT.search(m.group(2)) if m else None
                    if not d or OTHER_CHAIN.search(m.group(2)):
                        continue
                    raw = m.group(1)
                    if raw.startswith("0x"):
                        chain, address = "evm", la.ethereum(raw)
                    elif raw.startswith("T"):
                        chain, address = "tron", la.tron(raw)
                    else:
                        chain, address = "bitcoin", la.bitcoin(raw)
                    if address is None:
                        continue
                    found.setdefault((chain, address), set()).add(SERVICES[d.group(1).lower()])
    return sorted((e, c, chain, address) for (chain, address), s in found.items()
                  if len(s) == 1 for e, c in s)


CAUTION = "From one researcher's public notes. Not confirmed by a court or by any service named."
DEPOSIT_CAUTION = ("From one researcher's public notes: the researcher's reading of the ledger, "
                   "not the service's statement.")


def built_in(labels_dir):
    """Every address another built-in pack labels (lower case for EVM); this tool's own two
    packs are left out, so a new run does not drop what the last one wrote."""
    have = set()
    for path in glob.glob(os.path.join(labels_dir, "*.toml")):
        if os.path.basename(path) in (PACK_ID + ".toml", DEPOSIT_PACK + ".toml"):
            continue
        with open(path, "rb") as f:
            d = tomllib.load(f)
        for g in d.get("group", []):
            for chain in ("bitcoin", "ethereum", "tron"):
                have.update(g.get(chain, []))
    return have


def is_used(url, addresses):
    """The addresses that, on Ethereum, have sent a transaction or hold code (a deposit address
    is often a small contract the service sweeps)."""
    used = has_sent(url, addresses)
    rest = [a for a in addresses if a not in used]
    for i in range(0, len(rest), 40):
        part = rest[i:i + 40]
        used |= {a for a, code in zip(part, official.codes(url, part)) if code and code != "0x"}
    return used


def write_deposits(rows, commit, date, out_dir):
    q = official.toml_str
    lines = [
        f"# Generated by {TOOL}; edit the tool, not this file.",
        "[pack]",
        f"id = {q(DEPOSIT_PACK)}",
        f"title = {q('Deposit addresses at services, as a public research notebook names them')}",
        f"source = {q(REPO + '/tree/' + commit)}",
        f"publisher = {q('tayvano (lazarus-bluenoroff-research)')}",
        f"licence = {q('CC0-1.0')}",
        f"as_of = {q(date)}",
        "description = " + q(
            "Addresses one researcher's notes on thefts call a deposit address at a named exchange or "
            "swap service: where the funds followed were paid in. The researcher's reading of the "
            "ledger, not the service's statement; a deposit address belongs to the service, whoever "
            "its customer was."),
        'category = "exchange"',
        'confidence = "low"',
        f"caution = {q(DEPOSIT_CAUTION)}",
        'basis = "research"',
    ]
    groups = {}
    for entity, category, chain, address in rows:
        groups.setdefault((entity, category), {}).setdefault(chain, []).append(address)
    for (entity, category), chains in sorted(groups.items()):
        lines += ["", "[[group]]", f"entity = {q(entity)}", f"category = {q(category)}",
                  'role = "deposit address"',
                  f"source = {q(REPO + '/tree/' + commit)}",
                  f"note = {q('Called a ' + entity + ' deposit address in public research notes on thefts; one researcher' + chr(39) + 's attribution. Checked only: the address is well formed, and an Ethereum address has sent a transaction or holds code there.')}"]
        for chain in ("bitcoin", "ethereum", "tron"):
            if chains.get(chain):
                lines.append(f"{chain} = [")
                lines += [f"    {q(a)}," for a in sorted(chains[chain])]
                lines.append("]")
    la.write_text(os.path.join(out_dir, DEPOSIT_PACK + ".toml"), "\n".join(lines) + "\n")


def has_sent(url, addresses):
    """The addresses a node shows have sent at least one transaction on Ethereum."""
    sent = set()
    for i in range(0, len(addresses), 50):
        part = addresses[i:i + 50]
        counts = official.batch(url, "eth_getTransactionCount", [[a, "latest"] for a in part])
        sent |= {a for a, n in zip(part, counts) if int(n, 16) > 0}
        time.sleep(0.5)
    return sent


def contracts(url, addresses):
    """The addresses that hold a contract on Ethereum. An account that hands its calls to a contract
    (EIP-7702: code that is 0xef0100 and an address) is still a person's account, not one of these."""
    out = set()
    for i in range(0, len(addresses), 40):
        part = addresses[i:i + 40]
        out |= {a for a, code in zip(part, official.codes(url, part))
                if code and code != "0x" and not code.lower().startswith("0xef0100")}
    return out


def write(rows, commit, date, out_dir):
    q = official.toml_str
    lines = [
        f"# Generated by {TOOL}; edit the tool, not this file.",
        "[pack]",
        f"id = {q(PACK_ID)}",
        f"title = {q('Addresses a public research notebook says took stolen funds')}",
        f"source = {q(REPO + '/tree/' + commit + '/' + FOLDER)}",
        f"publisher = {q('tayvano (lazarus-bluenoroff-research)')}",
        f"licence = {q('CC0-1.0')}",
        f"as_of = {q(date)}",
        f"description = {q('One researcher' + chr(39) + 's notes on thefts, most attributed to North Korean groups. Only addresses the notes mark as the theft itself; victims, exchange deposits, mixer withdrawals and laundering paths are left out. Groups are named by date, never by victim.')}",
        'category = "hack"',
        'confidence = "low"',
        f"caution = {q(CAUTION)}",
        'basis = "research"',
    ]
    groups = {}
    for day, chain, address, role in rows:
        groups.setdefault((day, role), {}).setdefault(chain, []).append(address)
    for (day, role), chains in sorted(groups.items()):
        lines += ["", "[[group]]", f"entity = {q('Theft of ' + day + ' (per public research notes)')}",
                  f"role = {q(role)}",
                  f"source = {q(REPO + '/tree/' + commit + '/' + FOLDER)}",
                  "note = " + q(
                      ('On the list the FBI published for the theft dated ' + day + ', as copied in the notes; the '
                       'FBI page itself was not read. ' if role == FBI_ROLE else
                       'Marked as ' + chr(34) + role + chr(34) + ' in the notes on the theft dated ' + day +
                       '; an attribution by one researcher. ') +
                      'Checked only: the address is well formed, and an Ethereum address has sent a transaction there.')]
        for chain in ("bitcoin", "ethereum", "tron"):
            if chains.get(chain):
                lines.append(f"{chain} = [")
                lines += [f"    {q(a)}," for a in sorted(chains[chain])]
                lines.append("]")
    la.write_text(os.path.join(out_dir, PACK_ID + ".toml"), "\n".join(lines) + "\n")


def main():
    argv = sys.argv[1:]
    if len(argv) != 4 or argv[2] != "--eth-rpc":
        sys.exit(__doc__)
    clone, out_dir, url = argv[0], argv[1], argv[3]
    # The other built-in packs, whose labels this tool leaves to them: beside the out folder
    # (data/labels for data/labels or data/label-candidates). Never silently none.
    labels_dir = os.path.join(os.path.dirname(os.path.abspath(out_dir)), "labels")
    if not glob.glob(os.path.join(labels_dir, "*.toml")):
        sys.exit(f"{labels_dir}: no built-in packs there; write the packs into data/labels or "
                 "data/label-candidates")
    git = ["git", "-C", clone, "log", "-1"]
    commit = subprocess.check_output(git + ["--format=%H"], text=True).strip()
    date = subprocess.check_output(git + ["--format=%cs"], text=True).strip()
    notes = read_notes(clone)
    have = built_in(labels_dir)
    taken = {(c, a) for _d, c, a, _r in notes}
    fbi = [r for r in read_fbi_lists(clone) if (r[1], r[2]) not in taken]
    fbi_labelled = sum(1 for r in fbi if r[2] in have)
    notes += [r for r in fbi if r[2] not in have]
    evm = sorted({a for _d, c, a, _r in notes if c == "evm"})
    held = contracts(url, evm)
    sent = has_sent(url, [a for a in evm if a not in held])
    rows = [(d, "ethereum" if c == "evm" else c, a, r) for d, c, a, r in notes if c != "evm" or a in sent]
    write(rows, commit, date, out_dir)
    n = {c: sum(1 for r in rows if r[1] == c) for c in ("bitcoin", "ethereum", "tron")}
    print(f"{PACK_ID}: {len(rows)} addresses {n} of {len({r[0] for r in rows})} thefts; "
          f"{len(held)} contracts left out {sorted(held)}; "
          f"{len(evm) - len(held) - len(sent)} EVM addresses left out: no transaction sent on Ethereum; "
          f"{sum(1 for r in rows if r[3] == FBI_ROLE)} are from a copied FBI list "
          f"({fbi_labelled} more left to the built-in pack that labels them)")
    deposits = read_deposits(clone)
    evm = sorted({a for _e, _c, chain, a in deposits if chain == "evm"})
    used = is_used(url, evm)
    # An address a built-in pack already labels stays with that label (the same service, or
    # another reading of the address, such as a sanctions listing).
    labelled = sum(1 for _e, _c, _chain, a in deposits if a in have)
    kept = [(e, c, "ethereum" if chain == "evm" else chain, a) for e, c, chain, a in deposits
            if (chain != "evm" or a in used) and a not in have]
    write_deposits(kept, commit, date, out_dir)
    per = {}
    for e, _c, _chain, _a in kept:
        per[e] = per.get(e, 0) + 1
    print(f"{DEPOSIT_PACK}: {len(kept)} addresses {per}; {len(evm) - len(used)} EVM addresses left out: "
          f"not used on Ethereum; {labelled} left out: already labelled by a built-in pack")


if __name__ == "__main__":
    main()
