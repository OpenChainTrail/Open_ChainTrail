#!/usr/bin/env python3
"""Regenerate `forfeiture-notices.toml`: addresses in the US government's official forfeiture notices.

    python3 -B tools/import_forfeiture_notices.py data/labels --eth-rpc URL [--save DIR | --from DIR]

forfeiture.gov posts, for each federal agency, one PDF of the notices now running ("Official
Notification"): property seized for forfeiture, or a forfeiture action filed in court, so that a
person with a claim can file it. Where the property is crypto in a wallet, the notice prints the
address ("8,582.18 Tether seized from wallet address T..."). A notice runs for some weeks and is then
gone, so this tool adds to the pack and never removes a notice by itself: run it often. What happened
to a notice afterwards is kept by hand in `tools/forfeiture_outcomes.toml` (docs/LABEL_CORRECTIONS.md):
a notice withdrawn, dismissed or whose property was returned is taken out of the pack at the next run
and listed in SOURCES.md; a notice whose property was forfeited keeps its label, with the order noted.

What is taken, and what is not:

- an address only by its form and checksum; a masked one ("XXXX...w5Li") is not an address;
- an EVM address only where a node shows it has sent a transaction on Ethereum (`--eth-rpc`); the
  notices name no chain. Without the option, or where the node shows none, it is left out;
- of the notice: the agency, the asset or court case number and the day it was seen. Never a
  person's name, an exchange account number or anything else in it.

A notice says the property was seized or is sought for forfeiture, and under which law. It states
no crime of the address's holder and is no judgment, so the category is `forfeiture` (followed
through by a trace) and each label carries that caution. US government work, public domain.
Needs `pdftotext` (poppler). Standard library otherwise.
"""
import argparse
import os
import re
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.request

import import_official as official
import label_addresses as la
import plain_words

TOOL = "tools/import_forfeiture_notices.py"
PACK = "forfeiture-notices"
SITE = "https://www.forfeiture.gov/"
AGENCIES = {
    "ATF": "Bureau of Alcohol, Tobacco, Firearms and Explosives", "CBP": "Customs and Border Protection",
    "DEA": "Drug Enforcement Administration", "FBI": "FBI", "IRS": "IRS Criminal Investigation",
    "USAO": "US Attorney's Offices", "USPS": "Postal Inspection Service", "USSS": "Secret Service",
}
ADDRESS = re.compile(r"0x[0-9a-fA-F]{40}(?![0-9a-fA-F])|\b(?:bc1[0-9a-z]{25,70}|[13T][1-9A-HJ-NP-Za-km-z]{25,34})\b")
POSTED = re.compile(r"POSTED ON ([A-Z]+) (\d{1,2}), (\d{4})")
MONTHS = ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER",
          "NOVEMBER", "DECEMBER"]
# An agency's own number for a seized asset, as it opens the asset's line.
ASSET = re.compile(r"\b(\d{2}-[A-Z]{2,5}-\d{6}|\d{3}-\d{4}-\d{3}-\d{4})[:,] ")
# What a notice gives as its court case number: all of it, up to the semicolon (`case_number`).
COURT_CASE = re.compile(r"COURT CASE NUMBER: ?([^;]{0,60})(;?)")
# The chain a notice states after an EVM address ("0x… on the Base Network"). An address a notice
# places on a chain the app does not read is not taken; one with no chain stated is tried on Ethereum.
STATED = re.compile(r"\s*on the ([A-Za-z0-9 ]{2,30}?) ?Network\b")
NETWORKS = {"Ethereum": "ethereum", "Arbitrum One": "arbitrum", "OP Mainnet": "optimism", "Base": "base"}
CHAINS = ("bitcoin", "ethereum", "tron", "arbitrum", "optimism", "base")
# Whose wallets hold many people's money: a notice that names one is about what one customer had there.
SERVICES = {"exchange", "swap_service", "wallet_service", "payment_processor", "gambling", "mining_pool",
            "bridge", "dex", "defi", "token_issuer"}
CAUTION = ("A US government forfeiture notice names this address as where seized funds were held, or as "
           "property it seeks to forfeit. A notice states no crime of the holder and is not a judgment: "
           "anyone with a claim may still contest it, and a person who held or received these funds may "
           "have done nothing wrong.")


def last(pattern, text, end):
    found = None
    for found in pattern.finditer(text, 0, end):
        pass
    return found


def case_number(mark):
    """The number in a COURT_CASE match, without a judge's initials or name behind it. Each district
    writes it in its own way: "1:26-CV-04150", "CV 26-15037-PGL", "26 CR. 269 (JAV)", "2:26CR34 DBB"."""
    said, end = mark.groups()
    if not end:
        raise ValueError(f"USAO: a court case number without an end (format changed?): {said[:20]}")
    number = re.sub(r"\s*\([A-Z/ -]+\)$| [A-Z]{2,3}$|-[A-Z]{4,}$", "", said.strip()).replace(" -", "-").rstrip("- ")
    return number if len(re.findall(r"\d", number)) > 2 else "without a number in the notice"


def parse(agency, text, passed=None):
    """(posted day, [(chain, address, reference)]) of one agency's notification, as pdftotext gives it.
    An address the PDF wraps over lines is joined when the joined string passes its checksum and
    no piece does alone; words of an address's form that fail their checksum are appended to
    `passed` when given."""
    text, _joined = la.join_wrapped(re.sub(r"\s+", " ", text))
    m = POSTED.search(text)
    if not m or "OFFICIAL NOTIFICATION" not in text:
        raise ValueError(f"{agency}: not an official notification (format changed?)")
    posted = f"{m.group(3)}-{MONTHS.index(m.group(1)) + 1:02d}-{int(m.group(2)):02d}"
    rows = []
    for a in ADDRESS.finditer(text):
        raw = a.group(0)
        if raw.startswith("0x"):
            chain, address = "ethereum", la.ethereum(raw)
        elif raw.startswith("T"):
            chain, address = "tron", la.tron(raw)
        else:
            chain, address = "bitcoin", la.bitcoin(raw)
        if address is None:
            # A word of the right letters occurs in these files (serial numbers, names); a notice
            # is no place to stop a run, so what fails its checksum is not an address; it is
            # counted, so a person sees how many were passed over.
            if passed is not None:
                passed.append(raw)
            continue
        if chain == "ethereum" and (stated := STATED.match(text, a.end())):
            chain = NETWORKS.get(stated.group(1).strip())
            if chain is None:
                continue
        if agency == "USAO":
            ref = last(COURT_CASE, text, a.start())
            reference = f"court case {case_number(ref)}" if ref else None
        else:
            ref = last(ASSET, text, a.start())
            reference = f"asset {ref.group(1)}" if ref else None
        if reference is None:
            raise ValueError(f"{agency}: no notice number before {address}")
        rows.append((chain, address, reference))
    return posted, rows


def has_sent(url, addresses):
    """The addresses a node shows have sent at least one transaction on Ethereum."""
    sent = set()
    for i in range(0, len(addresses), 50):
        part = addresses[i:i + 50]
        counts = official.batch(url, "eth_getTransactionCount", [[a, "latest"] for a in part])
        sent |= {a for a, n in zip(part, counts) if int(n, 16) > 0}
        time.sleep(0.5)
    return sent


def read_pack(out_dir):
    """The groups the pack already has, by entity: a notice no longer posted stays."""
    try:
        with open(os.path.join(out_dir, PACK + ".toml"), "rb") as f:
            return {g["entity"]: g for g in map(plain_words.restore, tomllib.load(f).get("group", []))}
    except FileNotFoundError:
        return {}


OUTCOMES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "forfeiture_outcomes.toml")
REMOVING = {"withdrawn", "dismissed", "returned"}


def read_outcomes(path=OUTCOMES):
    """What happened to notices later, by entity: {entity: {outcome, date, source}}."""
    try:
        with open(path, "rb") as f:
            rows = tomllib.load(f).get("outcome", [])
    except FileNotFoundError:
        return {}
    out = {}
    for r in rows:
        if r.get("outcome") not in REMOVING | {"forfeited"} or not r.get("entity") or not r.get("date"):
            raise ValueError(f"{path}: each outcome needs entity, date and outcome (one of "
                             f"{sorted(REMOVING | {'forfeited'})}): {r}")
        out[r["entity"]] = r
    return out


def apply_outcomes(groups, outcomes):
    """Take out the notices that ended without forfeiture, and note the forfeiture orders; returns
    [(entity, outcome row)] of the notices taken out."""
    removed = []
    for entity, r in sorted(outcomes.items()):
        g = groups.get(entity)
        if g is None:
            continue
        if r["outcome"] in REMOVING:
            removed.append((entity, r))
            del groups[entity]
        else:
            mark = f" Forfeited by order of {r['date']}"
            if mark not in g["note"]:
                g["note"] += mark + (f" ({r['source']})." if r.get("source") else ".")
    return removed


def service_wallets(out_dir):
    """{(chain, address)} the other built-in packs name as a service's: a notice about money held
    there says nothing of the wallet, which is not the property (Binance's main wallet stands in a
    notice of December 2026). A service's 0x address on one chain is left out on every EVM chain:
    the same key holds it."""
    found = set()
    for name in sorted(os.listdir(out_dir)):
        if not name.endswith(".toml") or name == PACK + ".toml":
            continue
        with open(os.path.join(out_dir, name), "rb") as f:
            d = tomllib.load(f)
        for g in d.get("group", []):
            if g.get("category", d["pack"].get("category")) in SERVICES:
                for c in CHAINS:
                    on = [c] if c in ("bitcoin", "tron") else [x for x in CHAINS if x not in ("bitcoin", "tron")]
                    found |= {(x, a) for a in g.get(c, []) for x in on}
    return found


def merge(groups, notices, sent, ending=(), services=frozenset()):
    """Add what the notifications name to the groups; (addresses added, EVM addresses left out).
    `ending` are the entities an outcome is about to take out: their addresses do not count as
    labelled (another notice naming one still gets it), and a notice of theirs still posted is
    not added again."""
    labelled = {(c, a) for e, g in groups.items() if e not in ending for c in CHAINS for a in g.get(c, [])}
    added, left_out = 0, set()
    for agency, (posted, rows) in sorted(notices.items()):
        for chain, address, reference in rows:
            if chain == "ethereum" and address not in sent:
                left_out.add(address)
                continue
            if (chain, address) in labelled or (chain, address) in services:
                continue
            entity = f"Property in a US forfeiture notice ({AGENCIES[agency]}, {reference})"
            if entity in ending:
                continue
            g = groups.setdefault(entity, {
                "entity": entity, "role": "named in an official forfeiture notice",
                "note": f"Official notification of the {AGENCIES[agency]} on forfeiture.gov, seen {posted}; "
                        f"{reference}. Names of persons in the notice are not kept."})
            g.setdefault(chain, []).append(address)
            labelled.add((chain, address))
            added += 1
    return added, left_out


def write(groups, as_of, left_out, out_dir, removed=()):
    q = official.toml_str
    lines = [
        f"# Generated by {TOOL} from forfeiture.gov's official notifications; do not edit.",
        "# Notices come and go; the tool adds to this file and removes only what tools/forfeiture_outcomes.toml says ended.",
        "[pack]",
        f"id = {q(PACK)}",
        f"title = {q('Addresses named in US official forfeiture notices')}",
        f"source = {q(SITE)}",
        f"publisher = {q('US Department of Justice (forfeiture.gov), for the federal agencies')}",
        f"licence = {q('US government work (public domain); the address and the notice number only')}",
        f"as_of = {q(as_of)}",
        "description = " + q(
            "Addresses the federal agencies' official forfeiture notifications name as holding seized funds or "
            "as property sought for forfeiture. A notice says that and under which law; it states no crime of "
            "the holder. An EVM address is taken only where a node shows it has sent a transaction on Ethereum."),
        'category = "forfeiture"',
        'confidence = "low"',
        f"caution = {q(CAUTION)}",
        'basis = "official_act"',
    ]
    n = dict.fromkeys(CHAINS, 0)
    for entity in sorted(groups):
        g = groups[entity]
        lines += ["", "[[group]]", f"entity = {q(entity)}", f"role = {q(g['role'])}", f"note = {q(g['note'])}"]
        for chain in n:
            if g.get(chain):
                n[chain] += len(g[chain])
                lines.append(f"{chain} = [" + ", ".join(q(a) for a in g[chain]) + "]")
    la.write_text(os.path.join(out_dir, PACK + ".toml"), "\n".join(lines) + "\n")
    on_rollups = n["arbitrum"] + n["optimism"] + n["base"]
    rollups = f", {on_rollups} rollups" if on_rollups else ""
    body = "\n".join([
        "## US official forfeiture notices",
        "",
        f"`{PACK}.toml`, written by `{TOOL}` from the agencies' official notifications on forfeiture.gov",
        "(one PDF an agency, the notices now running; US government work). Taken: the address, by its checksum,",
        "with the agency and the asset or court case number. Not taken: persons' names, account numbers, and",
        "EVM addresses a node does not show to have sent a transaction on Ethereum (or that the notice places on",
        "a chain the app does not read), and wallets another pack names as a service's. Category `forfeiture`,",
        "low confidence, with a caution: a notice states no crime of the holder.",
        "",
        f"As of {as_of}: {sum(n.values())} addresses ({n['bitcoin']} Bitcoin, {n['ethereum']} Ethereum, "
        f"{n['tron']} Tron{rollups}) of {len(groups)} notices; {len(left_out)} EVM addresses left out at the last run.",
        "Notices are taken down after some weeks: the pack keeps what it has, and grows only if the tool is run.",
    ] + ([
        "",
        "Taken out because the notice ended without forfeiture (`tools/forfeiture_outcomes.toml`):",
        "",
    ] + [f"- {e}: {r['outcome']} on {r['date']}" + (f" ({r['source']})" if r.get("source") else "")
         for e, r in removed] if removed else []))
    official.replace_section(os.path.join(out_dir, "SOURCES.md"), TOOL, body)
    return n


def pdf_text(data):
    with tempfile.NamedTemporaryFile(suffix=".pdf") as f:
        f.write(data)
        f.flush()
        return subprocess.run(["pdftotext", f.name, "-"], check=True, capture_output=True).stdout.decode("utf-8")


def fetch(agency):
    req = urllib.request.Request(f"{SITE}pdf/{agency}/OfficialNotification.pdf",
                                 headers={"User-Agent": "chaintrail-label-import"})
    with urllib.request.urlopen(req, timeout=180) as r:
        return r.read()


def load(args):
    """{agency: text}: from a folder of saved files (`AGENCY.pdf` or `AGENCY.txt`), or live, one
    request an agency with a pause between."""
    texts = {}
    for i, agency in enumerate(AGENCIES):
        if args.from_dir:
            base = os.path.join(args.from_dir, agency)
            if os.path.exists(base + ".txt"):
                with open(base + ".txt", encoding="utf-8") as f:
                    texts[agency] = f.read()
            elif os.path.exists(base + ".pdf"):
                with open(base + ".pdf", "rb") as f:
                    texts[agency] = pdf_text(f.read())
            continue
        if i:
            time.sleep(3)
        data = fetch(agency)
        if args.save:
            os.makedirs(args.save, exist_ok=True)
            with open(os.path.join(args.save, agency + ".pdf"), "wb") as f:
                f.write(data)
        texts[agency] = pdf_text(data)
    if not texts:
        sys.exit("no notification read")
    return texts


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("out_dir")
    p.add_argument("--eth-rpc", help="an Ethereum node; without it every EVM address is left out")
    p.add_argument("--save", help="keep the PDFs read in this folder")
    p.add_argument("--from", dest="from_dir", help="read saved AGENCY.pdf or AGENCY.txt files, not the site")
    args = p.parse_args()
    passed = []
    notices = {agency: parse(agency, text, passed) for agency, text in load(args).items()}
    if passed:
        print(f"{len(passed)} address-like word(s) failed their checksum and were passed over",
              file=sys.stderr)
    evm = sorted({a for _p, rows in notices.values() for c, a, _r in rows if c == "ethereum"})
    sent = has_sent(args.eth_rpc, evm) if args.eth_rpc and evm else set()
    groups = read_pack(args.out_dir)
    outcomes = read_outcomes()
    ending = {e for e, r in outcomes.items() if r["outcome"] in REMOVING}
    added, left_out = merge(groups, notices, sent, ending, service_wallets(args.out_dir))
    removed = apply_outcomes(groups, outcomes)
    as_of = max(posted for posted, _rows in notices.values())
    n = write(groups, as_of, left_out, args.out_dir, removed)
    print(f"{PACK}: {sum(n.values())} addresses {n} of {len(groups)} notices, {added} new, as of {as_of}; "
          f"{len(left_out)} EVM addresses left out")


if __name__ == "__main__":
    main()
