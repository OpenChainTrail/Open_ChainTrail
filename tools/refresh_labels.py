#!/usr/bin/env python3
"""Read the label sources again and keep only what is sound (ADR-0106): the weekly label refresh.

    python3 -B tools/refresh_labels.py data/labels --work DIR --stage own|others [--only ID,ID]
        [--chaintrail PATH]
    python3 -B tools/refresh_labels.py --list

Runs the import tools as they are, one source after another, on a clean checkout (`data/labels` must
hold no uncommitted change), and judges what each did to the packs before keeping it:

- a source that fails, or times out, leaves its packs exactly as they were, and is reported;
- a source that would take away or rename more than MAX_LOSS of a pack's labels at once, or whose list is
  that much shorter than it was, is refused the same way: a list cut short looks like that, and never
  removes a label. A list that is as long as before with other addresses in it is not cut short: some
  exchanges replace a quarter of theirs between two reads, and the old ones stay with their last date;
- a source where only the date or the commit read changed is left alone, so a week without news
  changes nothing, until the pack's date is STALE_DAYS old: then the new date is kept, which says the
  list was read again.

Two stages, each to be committed on its own. `own`: what a service states about its own addresses, and
official acts. What passes there may merge on green checks, unless it takes a label away, changes whose
an address is, names an address another pack or an address set gives to somebody else, lists clearly fewer
addresses than before, or replaces or adds unusually many at once: such a source is put back and
handed to the second stage, for a person or an agent to read. `others`: everybody else's lists, and
what the first stage handed over.

DIR keeps the downloads, `state.json` (what the stages did), `<stage>.md` (the report for the pull
request) and `problems.md` (the sources that did not answer). No key is used or read. The sources that
cannot run unattended are listed in LEFT_OUT with the reason. Standard library only, but for what the tools themselves need (PyYAML, git, pdftotext, and the
`chaintrail` program for the OFAC list).
"""
import argparse
import datetime
import json
import os
import re
import subprocess
import sys
import tomllib

TOOLS = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(TOOLS)
sys.path.insert(0, TOOLS)
import import_address_sets as sets  # noqa: E402
import import_defillama_cex as defillama  # noqa: E402
import import_exchanges as ex  # noqa: E402
import import_ofac_dates as ofac_dates  # noqa: E402
import import_official as official  # noqa: E402
import plain_words  # noqa: E402

CHAINS = ex.CHAINS
# More of a pack than this taken away or renamed at once, or a list that much shorter than before, is
# refused (a pack of a few addresses may lose MIN_LOSS whatever its size: that goes to the second stage).
MAX_LOSS = 0.25
MIN_LOSS = 3
# A list shorter by more than this is read by someone before it is kept.
LOOK_LOSS = 0.05
# So is a list of which more than this was replaced at once, however many came in their place. Bitstamp's
# is replaced by the quarter: 187 of 653 addresses, 191 of 684 and 157 of 612 between the reads of
# 2026-12-20, 22, 23 and 27, while the list stayed as long as it was.
LOOK_REPLACED = 0.5
# More new labels at once than this share of the pack, and than this many, is read by someone.
LOOK_ADDED = 0.25
LOOK_ADDED_MIN = 100
# A pack whose list was read again without news takes the new date once its own is this old.
STALE_DAYS = 28
UK_LIST = "https://sanctionslist.fcdo.gov.uk/docs/UK-Sanctions-List.xml"
OFAC_CHANGES = "https://www.treasury.gov/ofac/downloads/sdnnew{:02}.pdf"

# Not read by this job, and why. Printed in every report, so nobody takes them for fresh.
LEFT_OUT = [
    ("OKX's customer deposit addresses", "each refresh adds about 11 MB to the repository: before a release"),
    ("WalletExplorer's wallets", "about 380 paced requests and 306 MB added: before a release"),
    ("Tronscan's name tags", "about 600 requests with the owner's key: before a release"),
    ("Bitcoin wallets spent with published addresses", "about 630 paced requests: before a release"),
    ("Bitcoin wallets that labelled exchange addresses are swept into", "over 1,300 paced requests: before a release"),
    ("Bitcoin addresses emptied together with labelled exchange addresses", "made from the read above, no request of its own: after that read"),
    ("WalletExplorer's unnamed wallets named from published addresses", "a read of about three hours, one request an address: before a release"),
    ("The codes of deposit contracts on Ethereum", "a count over every contract of the open copy of the ledger: by hand"),
    ("The keys companies put into shared-signature Bitcoin addresses", "a count over the open copy of the ledger: by hand"),
    ("The Bitcoin addresses that a wallet's change comes back to", "a count over the open copy of the ledger: by hand"),
    ("Services' Bitcoin wallets from the whole ledger", "made from a regrouping of the whole ledger, about 12 GB of working data: with each regrouping"),
    ("Tron deposit addresses by who pays their fees", "a photograph of six days read by the linking study: with each study"),
    ("Tron wallets that pay one company's fees only", "judged over every period the linking study read: with each study"),
    ("Elliptic's theft list", "one theft, a list of 43,000 kept as address sets: before a release"),
    ("Codatta's public sample", "a fixed file of 2025-12-08: nothing to read again"),
    ("ShapeShift's deposit addresses of 2019 and 2020", "a fixed file of 2021: nothing to read again"),
    ("Mining pools read from the chain", "tens of thousands of requests: before a release"),
    ("The EU sanctions list", "the download asks for an EU Login account: by hand"),
    ("Court records, exchanges' theft notices, hand-written packs", "a person reads each document"),
]


def tool(name, *args):
    return [sys.executable, "-B", os.path.join(TOOLS, name), *args]


def run(cmd, timeout, cwd=ROOT):
    """Run one command; its output. A failure raises with the last words it said."""
    try:
        done = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=timeout,
                              errors="replace")
    except subprocess.TimeoutExpired:
        raise RuntimeError(f"no answer within {timeout // 60} minutes") from None
    print(done.stdout[-4000:], done.stderr[-4000:], sep="", flush=True)
    if done.returncode:
        said = [line for line in (done.stderr.strip() or done.stdout.strip()).splitlines() if line.strip()]
        # A tool that names the pack's failure on its own line says it better than its last line.
        why = next((line for line in said if "FAILED" in line), said[-1] if said else "no message")
        raise RuntimeError(why)
    return done.stdout


# ---- the sources ---------------------------------------------------------------------------

class Ctx:
    """What a source's reader needs: the packs' folder, a folder of its own, the CLI."""

    def __init__(self, out, work, chaintrail):
        self.out, self.work, self.chaintrail = out, work, chaintrail

    def clone(self, repo, paths=None):
        d = os.path.join(self.work, "clones", repo.replace("/", "_"))
        if os.path.isdir(d):
            return d
        sparse = ["--filter=blob:none", "--sparse"] if paths else []
        run(["git", "clone", "--quiet", "--depth", "1", *sparse, f"https://github.com/{repo}", d], 900)
        if paths:
            run(["git", "-C", d, "sparse-checkout", "set", "--no-cone", *paths], 900)
        return d

    def fetch(self, url, name):
        path = os.path.join(self.work, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        body = ex.http_get(url)
        with open(path, "wb") as f:
            f.write(body)
        return path


def exchange(one):
    return lambda c: run(tool("import_exchanges.py", c.out, "--only", one), 1800)


def bridge(one):
    return lambda c: run(tool("import_bridge_apis.py", c.out, "--only", one), 300)


def vaults(network):
    return lambda c: run(tool("import_thorchain.py", c.out, "--network", network), 300)


def ofac(c):
    """The list, then each address's date from OFAC's yearly change files. A year's first change
    file can be missing in its first weeks: the dates of the years before stand."""
    pack = os.path.join(c.out, "ofac-sdn.toml")
    run([c.chaintrail, "labels", "update-ofac", "--out", pack], 600)
    if os.path.exists(pack + ".bak"):  # the program keeps the pack it replaced; git does here
        os.remove(pack + ".bak")
    this_year = datetime.datetime.now(datetime.timezone.utc).year % 100
    for year in range(ofac_dates.FIRST_YEAR, this_year + 1):
        try:
            path = c.fetch(OFAC_CHANGES.format(year), f"ofac/sdnnew{year:02}.pdf")
        except Exception:
            if year == this_year and datetime.datetime.now(datetime.timezone.utc).month == 1:
                break
            raise
    run(tool("import_ofac_dates.py", os.path.dirname(path), c.out), 900)


def uk(c):
    run(tool("import_uk_sanctions.py", c.fetch(UK_LIST, "uk.xml"), c.out), 300)


def protocols(c):
    root = os.path.join(c.work, "clones")
    for repo, (_licence, paths) in official.REPOS.items():
        c.clone(repo, paths)
    run(tool("import_official.py", root, c.out, "--check-chain"), 1800)


def cloned(repo, script, *args, paths=None):
    return lambda c: run(tool(script, c.clone(repo, paths), c.out, *args), 1800)


ETH = ("--eth-rpc", official.ETH_RPC)
RPCS = [x for chain, url in {"ethereum": official.ETH_RPC, **official.L2_RPC}.items()
        for x in ("--rpc", f"{chain}={url}")]


class Source:
    """`keeps`: what the source lists no more stays with the date it was last listed (`keep_ended`)."""

    def __init__(self, id, title, packs, read, own, keeps=False):
        self.id, self.title, self.packs, self.read, self.own, self.keeps = id, title, packs, read, own, keeps


def _packs_with_header(tool_name):
    """The packs a tool wrote, by their first line."""
    def find(out):
        found = []
        for name in sorted(os.listdir(out)):
            if name.endswith(".toml"):
                with open(os.path.join(out, name), encoding="utf-8") as f:
                    if tool_name in f.readline():
                        found.append(name[:-5])
        return found
    return find


SOURCES = [
    *(Source(f"ex-{s['id']}", f"{s['entity']}'s own wallet list", [f"ex-{s['id']}"], exchange(s["id"]), True)
      for s in ex.SOURCES),
    Source("ofac-sdn", "US sanctions list (OFAC)", ["ofac-sdn"], ofac, True),
    Source("uk-sanctions", "UK sanctions list", ["uk-sanctions"], uk, True),
    Source("forfeiture-notices", "US forfeiture notices", ["forfeiture-notices"],
           lambda c: run(tool("import_forfeiture_notices.py", c.out, *ETH), 900), False),
    Source("thorchain", "THORChain's vaults", ["thorchain"], vaults("thorchain"), True),
    Source("mayachain", "Maya's vaults", ["mayachain"], vaults("maya"), True),
    Source("relay", "Relay's addresses", ["relay"], bridge("relay"), True),
    Source("meson", "Meson's addresses", ["meson"], bridge("meson"), True),
    Source("rhino", "rhino.fi's contracts", ["rhino"], bridge("rhino"), True),
    Source("debridge", "deBridge's contracts", ["debridge"], bridge("debridge"), True),
    Source("wanchain", "Wanchain's asset lock addresses", ["wanchain"], bridge("wanchain"), True),
    Source("justlend", "JustLend's contracts", ["justlend"],
           lambda c: run(tool("import_justlend.py", c.out), 300), True),
    Source("wbtc-custody", "WBTC's deposit addresses, from its contract", ["wbtc-custody"],
           lambda c: run(tool("import_wbtc.py", c.out), 600), True, keeps=True),
    Source("official", "Protocols' own documentation", _packs_with_header("tools/import_official.py"),
           protocols, True, keeps=True),
    Source("shapeshift", "ShapeShift DAO's treasury", ["shapeshift-dao-treasury"],
           cloned("shapeshift/web", "import_shapeshift.py", "--check-chain", paths=["packages/utils/src"]), True),
    Source("ledger-clear-signing", "Ledger's contract registry", ["ledger-clear-signing"],
           cloned("LedgerHQ/clear-signing-erc7730-registry", "import_registry.py", "--check-chain"), False),
    Source("l2beat-escrows", "L2BEAT's bridge escrows", ["l2beat-escrows"],
           cloned("l2beat/l2beat", "import_l2beat.py", "--check-chain",
                  paths=["packages/config/src/projects/*/", "/LICENSE"]), False, keeps=True),
    Source("mining-pools", "Mining pools' payout addresses", ["mining-pools"],
           cloned("bitcoin-data/mining-pools", "import_pools.py"), False),
    Source("graphsense", "GraphSense's tag packs", _packs_with_header("tools/import_graphsense.py"),
           cloned("graphsense/graphsense-tagpacks", "import_graphsense.py"), False),
    Source("etherscan-tags", "Etherscan's tags, from an open copy", ["etherscan-tags"],
           cloned("dawsbot/eth-labels", "import_etherscan_tags.py", "--check-chain"), False),
    Source("defillama-cex", "DefiLlama's exchange wallet lists", ["defillama-cex-wallets"],
           cloned("DefiLlama/DefiLlama-Adapters", "import_defillama_cex.py",
                  paths=["/cex/", "/projects/helper/bitcoin-book/"]
                  + [f"/projects/{p}/" for p in defillama.PROJECTS]), False),
    Source("oss-directory", "OSS Directory", ["oss-directory"],
           cloned("opensource-observer/oss-directory", "import_oss_directory.py"), False, keeps=True),
    Source("defihacklabs", "DeFiHackLabs' incidents", ["defihacklabs-attackers"],
           cloned("SunWeb3Sec/DeFiHackLabs", "import_incidents.py", *RPCS), False),
    Source("israel-seizure-orders", "Israel's seizure orders, from OpenSanctions", ["israel-seizure-orders"],
           lambda c: run(tool("import_israel_elliptic.py", c.out, "--only", "israel"), 600), False),
    Source("tayvano", "One researcher's theft notes", ["tayvano-thefts", "tayvano-service-deposits"],
           cloned("tayvano/lazarus-bluenoroff-research", "import_thefts.py", *ETH), False),
]


# ---- what a run did to a pack --------------------------------------------------------------

def labels(text):
    """{(chain, address, entity): (category, confidence, ended)} of a pack's groups, and the
    pack's date. What a reader of the label sees change; the source links and notes are not it."""
    d = tomllib.loads(text)
    p, found = d["pack"], {}
    for g in d.get("group", []):
        for chain in CHAINS:
            for a in g.get(chain, []):
                found[(chain, a, g["entity"])] = (
                    g.get("category", p.get("category")), g.get("confidence", p.get("confidence")),
                    bool(g.get("listed_to")))
    return found, p.get("as_of")


class Change:
    """One pack before and after a run."""

    def __init__(self, before, after):
        self.old, self.old_date = labels(before) if before else ({}, None)
        self.new, self.new_date = labels(after) if after else ({}, None)
        old_at = {k[:2] for k in self.old}
        new_at = {k[:2] for k in self.new}
        self.added = sorted(k for k in self.new if k[:2] not in old_at)
        self.gone = sorted(k for k in self.old if k[:2] not in new_at)
        self.moved = []
        self.renamed = sorted(k for k in self.new if k[:2] in old_at and k not in self.old)
        both = [k for k in self.new if k in self.old]
        self.ended = sorted(k for k in both if self.new[k][2] and not self.old[k][2])
        self.back = sorted(k for k in both if self.old[k][2] and not self.new[k][2]
                           and self.new[k][0] == self.old[k][0])
        # An ended listing drops its confidence by rule, and has it again once it is listed again:
        # that is not a second change.
        self.other = sorted(k for k in both if self.new[k][:2] != self.old[k][:2]
                            and k not in self.ended and k not in self.back)

    def settle(self, elsewhere):
        """What went from this pack while another still says the same name is moved, not lost (a tool
        leaves out what another pack already labels)."""
        self.moved = [k for k in self.gone if any(same_name(k[2], e) for e in elsewhere.get(k[:2], ()))]
        self.gone = [k for k in self.gone if k not in self.moved]

    def news(self):
        return bool(self.added or self.gone or self.moved or self.renamed or self.ended or self.back
                    or self.other)

    def current(self):
        return sum(1 for v in self.old.values() if not v[2])

    def shorter(self):
        """By how many addresses the source's list is shorter than it was. A service that replaces its
        addresses lists as many as ever; a list cut short does not. What another pack took over with the
        same name is not missing."""
        moved = sum(1 for k in self.moved if not self.old[k][2])
        return self.current() - moved - sum(1 for v in self.new.values() if not v[2])

    def refused(self):
        """Why the run is not kept at all, or None."""
        most = max(MIN_LOSS, MAX_LOSS * self.current())
        lost = len(self.gone) + len(self.renamed)
        if self.old and not self.new:
            return "the pack would be empty"
        if lost > most:
            return (f"{lost} of {self.current()} labels would be lost or renamed at once: the list may "
                    "be cut short")
        if self.shorter() > most:
            return (f"the list has {self.shorter()} addresses fewer than the {self.current()} it had: it may "
                    "be cut short")
        return None

    def look(self):
        """Why someone reads it before it merges, or None."""
        if self.gone:
            return f"{len(self.gone)} label(s) taken away"
        if self.renamed or self.other:
            return f"{len(self.renamed) + len(self.other)} label(s) say something else now"
        if self.shorter() > max(MIN_LOSS, LOOK_LOSS * self.current()):
            return f"the list has {self.shorter()} addresses fewer than before"
        if len(self.ended) > max(MIN_LOSS, LOOK_REPLACED * self.current()):
            return f"{len(self.ended)} of {self.current()} addresses replaced at once"
        if len(self.added) > max(LOOK_ADDED_MIN, LOOK_ADDED * len(self.old)):
            return f"{len(self.added)} new labels at once"
        return None


def keep_ended(before, after, gone):
    """The new pack's text with the labels it lost written back as ended: a bridge that closed or a
    deposit address that was replaced is still what old payments went to. As with an exchange's
    list (ADR-0044 point 2), `listed_to` is the date of the pack that last had it, at most medium."""
    d, q = tomllib.loads(before), json.dumps
    lost, lines = {k[:2] for k in gone}, []
    for g in d.get("group", []):
        mine = {c: [a for a in g.get(c, []) if (c, a) in lost] for c in CHAINS}
        if not any(mine.values()):
            continue
        fields = {k: v for k, v in g.items() if isinstance(v, str)}
        if not fields.get("listed_to"):
            fields["listed_to"] = d["pack"]["as_of"]
            if fields.get("confidence", d["pack"].get("confidence")) == "high":
                fields["confidence"] = "medium"
        lines += ["", "[[group]]"] + [f"{k} = {q(v, ensure_ascii=False)}" for k, v in fields.items()]
        lines += [f"{c} = {q(a)}" for c, a in mine.items() if a]
    return after.rstrip("\n") + "\n" + "\n".join(lines) + "\n"


def age(date, today):
    try:
        return (today - datetime.date.fromisoformat(date)).days
    except (TypeError, ValueError):
        return STALE_DAYS


def read(path):
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as f:
        return f.read()


def in_sets(out, added):
    """The added addresses an address set holds already: [(address, entity here, entity there,
    (chain, form, bytes) as the set compares it)]."""
    want = set()
    for chain, a, entity in added:
        if chain == "bitcoin":
            got = sets.bitcoin_program(a)
            if got:
                want.add((chain, got[0], got[1], a, entity))
        elif chain == "tron":
            want.add((chain, None, bytes.fromhex(sets.la.tron_to_hex(a)), a, entity))
        else:
            want.add((chain, None, bytes.fromhex(a[2:].lower()), a, entity))
    held = []
    for name in sorted(os.listdir(out)) if want else []:
        text = read(os.path.join(out, name)) if name.endswith(".toml") else None
        if not text or "[[set]]" not in text:
            continue
        for s in tomllib.loads(text)["set"]:
            mine = [w for w in want if w[0] == s["chain"] and w[1] == s.get("form")]
            if not mine:
                continue
            with open(os.path.join(out, "sets", s["file"]), "rb") as f:
                data = f.read()
            width = s.get("key_bytes") or (32 if s.get("form") in ("p2wsh", "p2tr") else sets.RECORD)
            held += [(w[3], w[4], s["entity"], w[:3]) for w in mine if holds(data, width, w[2][:width])]
    return sorted(held, key=lambda h: h[0])


def words(name):
    return [w for w in re.split(r"[^a-z0-9]+", name.lower()) if w]


def same_name(a, b):
    """Whether two labels may mean one holder: a name's first word stands in the other
    ("Binance" and "Binance 14", "Huobi (HTX)" and "HTX")."""
    x, y = words(a), words(b)
    return bool(x and y) and (x[0] in y or y[0] in x)


def other_names(out, keys, own):
    """{(chain, address): entities} that packs other than `own` give these labels' addresses."""
    want = {k[:2] for k in keys}
    found = {}
    for name in sorted(os.listdir(out)) if want else []:
        if not name.endswith(".toml") or name[:-5] in own:
            continue
        for g in tomllib.loads(read(os.path.join(out, name))).get("group", []):
            for chain in CHAINS:
                for a in g.get(chain, []):
                    if (chain, a) in want:
                        found.setdefault((chain, a), []).append(g["entity"])
    return found


def named_otherwise(out, added, own):
    """The added addresses another pack's list gives to somebody else: [(address, entity, entity)]."""
    names = other_names(out, added, own)
    return sorted({k[1]: (k[1], k[2], e) for k in added for e in names.get(k[:2], ())
                   if not same_name(k[2], e)}.values())


def holds(data, width, key):
    """Whether the sorted records hold the key."""
    lo, hi = 0, len(data) // width
    while lo < hi:
        mid = (lo + hi) // 2
        if data[mid * width:(mid + 1) * width] < key:
            lo = mid + 1
        else:
            hi = mid
    return data[lo * width:(lo + 1) * width] == key


# ---- the run -------------------------------------------------------------------------------

class Folder:
    """`data/labels` in the checkout, with git's index as the last state kept."""

    def __init__(self, out):
        self.out = os.path.abspath(out)

    def git(self, *args):
        return subprocess.run(["git", "-C", self.out, *args], check=True, capture_output=True,
                              text=True).stdout

    def clean(self):
        return not self.git("status", "--porcelain", "--", ".").strip()

    def touched(self):
        """Files changed since the last state kept, relative to the folder."""
        root = self.git("rev-parse", "--show-toplevel").strip()
        names = self.git("-c", "core.quotePath=false", "diff", "--name-only", "--", ".").splitlines()
        names = [os.path.relpath(os.path.join(root, n), self.out) for n in names]
        return sorted(names + self.git("ls-files", "--others", "--", ".").splitlines())

    def kept(self, name):
        done = subprocess.run(["git", "-C", self.out, "show", f":./{name}"], capture_output=True)
        return done.stdout.decode("utf-8") if done.returncode == 0 else None

    def keep(self):
        self.git("add", "-A", "--", ".")

    def put_back(self):
        self.git("checkout", "--", ".")
        self.git("clean", "-fdq", "--", ".")


def refresh(source, ctx, folder, stage, today, prune=None):
    """Run one source and keep or put back what it did. Returns its row of the report."""
    row = {"id": source.id, "title": source.title, "outcome": "failed", "why": "", "changes": {}}
    try:
        own = set(source.packs(folder.out) if callable(source.packs) else source.packs)
        source.read(ctx)
        # A pack the tool newly writes carries its name: found again by the same rule.
        if callable(source.packs):
            own |= set(source.packs(folder.out))
        touched = folder.touched()
        # The app says what an address is thought to be, never who said so (ADR-0169).
        plain_words.apply(folder.out, {n for n in touched if n.endswith(".toml")})
        strange = [n for n in touched if n != "SOURCES.md" and n.removesuffix(".toml") not in own]
        if strange:
            raise RuntimeError(f"it changed files that are not its own: {', '.join(strange[:3])}")
        changes = {n[:-5]: Change(folder.kept(n), read(os.path.join(folder.out, n)))
                   for n in touched if n.endswith(".toml")}
        elsewhere = other_names(folder.out, [k for c in changes.values() for k in c.gone], own)
        for pack, c in list(changes.items()):
            c.settle(elsewhere)
            # An empty or cut list is refused below, as ever: what is written back counts as lost.
            if source.keeps and c.gone and c.new:
                path = os.path.join(folder.out, pack + ".toml")
                text = keep_ended(folder.kept(pack + ".toml"), read(path), c.gone)
                with open(path, "w", encoding="utf-8") as f:
                    f.write(text)
                c = changes[pack] = Change(folder.kept(pack + ".toml"), text)
                c.settle(elsewhere)
            if c.refused():
                raise RuntimeError(f"{pack}: {c.refused()}")
    except Exception as e:  # one source failing never stops the others, and never touches a label
        folder.put_back()
        row["why"] = " ".join(str(e).split())[:300]
        return row
    news = {p: c for p, c in changes.items() if c.news()}
    if not news:
        stale = [c for c in changes.values()
                 if age(c.old_date, today) >= STALE_DAYS and (c.new_date or "") > (c.old_date or "")]
        row["outcome"] = "read again" if stale else "unchanged"
        folder.keep() if stale else folder.put_back()
        return row
    row["changes"] = {p: {k: [list(x) for x in getattr(c, k)] for k in
                          ("added", "gone", "moved", "renamed", "ended", "back", "other")} for p, c in news.items()}
    why = [f"{p}: {c.look()}" for p, c in news.items() if c.look()]
    added = [k for c in news.values() for k in c.added]
    others = named_otherwise(folder.out, added, own)
    if others:
        why.append(f"{len(others)} new address(es) that another pack gives to somebody else, "
                   f"such as {others[0][0]}: {others[0][1]} here, {others[0][2]} there")
    # An address a set holds under the same name stays in the set too (ADR-0062, addendum): a set's file is
    # written again as a whole, and an installed copy no longer takes news of a pack whose set changed.
    held = [h for h in in_sets(folder.out, added) if not same_name(h[1], h[2])]
    if held:
        why.append(f"{len(held)} new address(es) that an address set gives to somebody else, "
                   f"such as {held[0][0]}: {held[0][1]} here, {held[0][2]} there")
    if why and stage == "own":
        folder.put_back()
        row.update(outcome="handed over", why="; ".join(why), changes={})
        return row
    if held:
        (prune or sets.prune_sets)(folder.out, {h[3] for h in held})
        sets.write_sources(folder.out)
    folder.keep()
    row.update(outcome="changed", why="; ".join(why))
    return row


# ---- the report ----------------------------------------------------------------------------

def plain(text):
    """Text from outside, safe inside a line of Markdown."""
    text = "".join(ch for ch in str(text) if ch.isprintable())
    return re.sub(r"([\\`*_\[\]<>|#@])", r"\\\1", text).replace("://", ":\u200b//")


def count_words(changes):
    words = {"added": "added", "ended": "no longer listed (kept, with the last date)", "back": "listed again",
             "gone": "taken away",
             "moved": "left to another pack with the same name",
             "renamed": "named differently", "other": "with another category or confidence"}
    n = {k: sum(len(c[k]) for c in changes.values()) for k in words}
    return ", ".join(f"{n[k]:,} {w}" for k, w in words.items() if n[k])


def report(rows, stage):
    changed = [r for r in rows if r["outcome"] == "changed"]
    lines = [
        ("Lists that services publish about their own addresses, and official acts. Nothing here takes a "
         "label away or changes whose an address is, so it merges by itself once the checks pass."
         if stage == "own" else
         "These wait for someone to read them: other people's lists, and changes to a service's own list "
         "that take labels away, rename them or add unusually many at once."), ""]
    if changed:
        lines += ["| Source | What changed | Read first |", "|---|---|---|"]
        lines += [f"| {plain(r['title'])} | {count_words(r['changes'])} | {plain(r['why'])} |" for r in changed]
        lines.append("")
        for r in changed:
            per = {}
            for c in r["changes"].values():
                for kind, keys in c.items():
                    for _chain, address, entity in keys:
                        per.setdefault((kind, entity), []).append(address)
            lines += ["<details><summary>" + plain(r["title"]) + "</summary>", ""]
            for (kind, entity), addresses in sorted(per.items(), key=lambda x: (-len(x[1]), x[0]))[:25]:
                shown = ", ".join(f"`{a}`" for a in addresses[:3]) + (" …" if len(addresses) > 3 else "")
                word = {"other": "changed", "gone": "taken away", "ended": "no longer listed",
                        "back": "listed again"}.get(kind, kind)
                lines.append(f"- {plain(entity)}: {len(addresses):,} {word}: {shown}")
            if len(per) > 25:
                lines.append(f"- and {len(per) - 25} more names")
            lines += ["", "</details>", ""]
    for outcome, title in (("failed", "Not read this week (their labels stay as they were)"),
                           ("handed over", "Handed to the pull request that waits for a look")):
        some = [r for r in rows if r["outcome"] == outcome]
        if some:
            lines += [f"**{title}**", ""]
            lines += [f"- {plain(r['title'])}: {plain(r['why'])}" for r in some] + [""]
    same = [plain(r["title"]) for r in rows if r["outcome"] in ("unchanged", "read again")]
    if same:
        lines += ["**Read, nothing new:** " + ", ".join(same), ""]
    return "\n".join(lines)


def left_out():
    return "\n".join(["**Never part of this job:**", ""] + [f"- {what}: {why}" for what, why in LEFT_OUT]) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out_dir", nargs="?")
    ap.add_argument("--work")
    ap.add_argument("--stage", choices=("own", "others"))
    ap.add_argument("--only")
    ap.add_argument("--chaintrail", default="chaintrail")
    ap.add_argument("--list", action="store_true")
    a = ap.parse_args()
    if a.list:
        for s in SOURCES:
            print(f"{'own   ' if s.own else 'others'} {s.id:<22} {s.title}")
        return print("\n" + left_out())
    if not (a.out_dir and a.work and a.stage):
        ap.error("the packs' folder, --work and --stage are needed")
    only = set(a.only.split(",")) if a.only else None
    if only and only - {s.id for s in SOURCES}:
        ap.error(f"unknown: {sorted(only - {s.id for s in SOURCES})}")
    folder, work = Folder(a.out_dir), os.path.abspath(a.work)
    if not folder.clean():
        sys.exit(f"{a.out_dir} has uncommitted changes: commit or drop them first")
    os.makedirs(work, exist_ok=True)
    state_path = os.path.join(work, "state.json")
    state = json.loads(read(state_path) or "{}")
    handed = {r["id"] for r in state.get("own", []) if r["outcome"] == "handed over"}
    ctx = Ctx(folder.out, work, os.path.abspath(a.chaintrail) if os.sep in a.chaintrail else a.chaintrail)
    today = datetime.datetime.now(datetime.timezone.utc).date()
    rows = []
    for s in SOURCES:
        if (only and s.id not in only) or (not s.own and a.stage == "own"):
            continue
        if s.own and a.stage == "others" and s.id not in handed:
            continue
        print(f"== {s.id}", flush=True)
        rows.append(refresh(s, ctx, folder, a.stage, today))
        print(f"-> {rows[-1]['outcome']}: {rows[-1]['why'] or count_words(rows[-1]['changes'])}", flush=True)
    state[a.stage] = rows
    with open(state_path, "w", encoding="utf-8") as f:
        json.dump(state, f, indent=1)
    with open(os.path.join(work, f"{a.stage}.md"), "w", encoding="utf-8") as f:
        f.write(report(rows, a.stage) + "\n" + left_out())
    failed = [r for stage in state.values() for r in stage if r["outcome"] == "failed"]
    with open(os.path.join(work, "problems.md"), "w", encoding="utf-8") as f:
        f.write("".join(f"- {plain(r['title'])}: {plain(r['why'])}\n" for r in failed))


if __name__ == "__main__":
    main()
