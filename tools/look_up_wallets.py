#!/usr/bin/env python3
"""Look up the wallets a name would help most in a fixed list of sources, once a week (ADR-0168).

    python3 -B tools/look_up_wallets.py ask data/labels --work DIR [--only ID,ID] [--week N]
    python3 -B tools/look_up_wallets.py propose data/labels --work DIR [--date YYYY-MM-DD]
    python3 -B tools/look_up_wallets.py keys      # one request a key: does it work?
    python3 -B tools/look_up_wallets.py --list

The wallets come from `data/wanted-wallets.tsv` (chain, address; the most wanted first) and nowhere else. One
that a built-in label names already is passed over. `ask` reads the sources in SOURCES, writes what
they say to DIR/finds.json and never touches the labels. `propose` makes no request: it writes the finds
that may become a label into `data/labels/weekly-look-ups.toml`, and everything into DIR/report.md, for a
reader. Nothing here merges anything.

What a source says is a word to read, never an instruction. It is cut short, stripped of anything but
plain characters, and becomes a label only where a table in this repository knows the service it names:
an unknown name is a lead. So a page cannot bring a name of its own into the program.

- `names` sources (an explorer's name tag, a published grouping) can give a label, Medium at most.
- `leads` sources (a court filing or an open list that prints the address) only say where to read on:
  a document that names an address does not say whose it is.

Each source has a most of requests a run (MOST) and a pause between them, and is dropped for the week at its
third refusal in a row. The first half of what a run may ask is always the top of the list; the other half
moves on every week, so that the whole list is seen in turn. A find a reader turned down stands in
`data/look-ups-left-out.tsv` (address, source, why) and is not proposed again.

Two keys are used, from the environment, each sent to its own service only: CT_TRONSCAN_KEY and CT_BLOCKSCOUT_KEY. Standard library, git and
the import tools beside this file.
"""
import argparse
import datetime
import json
import os
import re
import sys
import time
import tomllib
import unicodedata
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from concurrent.futures import ThreadPoolExecutor

TOOLS = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(TOOLS)
sys.path.insert(0, TOOLS)
import import_address_sets as sets  # noqa: E402
import import_defillama_cex as defillama  # noqa: E402
import import_israel_elliptic as lists  # noqa: E402
import import_official as official  # noqa: E402
import import_tronscan_tags as tronscan  # noqa: E402
import label_addresses as la  # noqa: E402
import refresh_labels as refresh  # noqa: E402

TOOL = "tools/look_up_wallets.py"
PACK = "weekly-look-ups"
WANTED = os.path.join(ROOT, "data", "wanted-wallets.tsv")
LEFT_OUT = os.path.join(ROOT, "data", "look-ups-left-out.tsv")
CHAINS = ("bitcoin", "ethereum", "tron")
# A source that refuses this often in a row is not asked again this week.
REFUSALS = 3
# Characters kept of what a source says, and of one answer in bytes.
WORDS, ANSWER = 160, 4_000_000
# Labels one run may propose: more at once means that something is wrong with a source.
PROPOSED = 60
AGENT = "OpenChainTrail-label-look-up"
BLOCKSCOUT = "https://api.blockscout.com/services/metadata/api/v1/metadata"
COURT = "https://www.courtlistener.com/feed/search/?type=r&q="
ATOM = "{http://www.w3.org/2005/Atom}"
# The open lists the weekly label refresh reads (ADR-0106), looked through for what their import tools leave
# out: a row on another chain's page, a name no table knows, a file that is not imported.
COPIES = [
    ("dawsbot/eth-labels", None),
    ("graphsense/graphsense-tagpacks", None),
    ("DefiLlama/DefiLlama-Adapters", ["/cex/", "/projects/helper/bitcoin-book/"]
     + [f"/projects/{p}/" for p in defillama.PROJECTS]),
    ("opensource-observer/oss-directory", None),
    # Its pictures are 2 GB: only its text.
    ("tayvano/lazarus-bluenoroff-research", ["*.md", "*.csv", "*.txt", "*.json"]),
    ("bitcoin-data/mining-pools", None),
]
# Lists whose licence or terms do not let their content be passed on. The owner's rule of 2026-12-28: such a source is a
# lead, never ignored and never built in on its word. What it says is not published, so the job on GitHub, whose reports
# anyone can read, never asks these: a person runs them by name (`--only held-lists,cryptolabel`), see docs/UPKEEP.md.
HELD = [
    ("duneanalytics/spellbook", ["*addresses*", "*cex*", "*labels*"]),
    ("scamsniffer/scam-database", None),
    ("openlabelsinitiative/OLI", None),
]
ADDRESS = re.compile(r"(?<![0-9A-Za-z])(?:0x[0-9a-fA-F]{40}|[Bb][Cc]1[0-9A-Za-z]{11,71}|[13T][1-9A-HJ-NP-Za-km-z]{25,34})"
                     r"(?![0-9A-Za-z])")


def plain(text, most=WORDS):
    """A source's words as one short line of printable characters, without direction marks."""
    text = unicodedata.normalize("NFC", str(text))
    text = "".join(c if unicodedata.category(c)[0] not in "CZ" else " " for c in text)
    text = " ".join(text.split())
    return text if len(text) <= most else text[:most - 1].rstrip() + "…"


def quoted(text):
    """The same for a report on GitHub: as code, so that no link, mention or markup in it works."""
    return "`" + plain(text).replace("`", "'").replace("|", "/") + "`"


# ---- the list ------------------------------------------------------------------------------

def rows_of(path, columns):
    """The rows of a tab-separated file; `#` starts a comment line. A malformed row stops the run."""
    rows = []
    with open(path, encoding="utf-8") as f:
        for number, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if not line.strip() or line.startswith("#"):
                continue
            row = line.split("\t")
            if len(row) != columns:
                raise ValueError(f"{os.path.basename(path)}, line {number}: {columns} columns expected")
            rows.append(row)
    return rows


def wanted(path=WANTED):
    """[(chain, address)] in the list's order. Every address must be one of its chain."""
    found = []
    for chain, address in rows_of(path, 2):
        if chain not in CHAINS or la.classify(address) != (chain, address):
            raise ValueError(f"{os.path.basename(path)}: {plain(address, 80)} is no {plain(chain, 20)} address as we write it")
        found.append((chain, address))
    if len(set(found)) != len(found):
        raise ValueError(f"{os.path.basename(path)}: an address stands twice")
    return found


def unnamed(wallets, out):
    """The wallets no built-in label names, in order. An order or a theft list that holds an address does not say
    whose it is, so those two packs name nobody."""
    named = set(refresh.other_names(out, {(c, a, "") for c, a in wallets}, ("israel-seizure-orders", "elliptic-theft-list")))
    named |= {(h[3][0], h[0]) for h in refresh.in_sets(out, [(c, a, "") for c, a in wallets]) if h[2] != lists.ELLIPTIC_NAME}
    return [w for w in wallets if w not in named]


def turn(wallets, most, week):
    """Those of the list to ask about this week: its top, then a part of the rest that moves on."""
    if len(wallets) <= most:
        return wallets
    top = most // 2
    rest, room = wallets[top:], most - top
    at = week * room % len(rest)
    return wallets[:top] + (rest[at:] + rest[:at])[:room]


# ---- the sources ---------------------------------------------------------------------------

def http_get(url, headers=None):
    request = urllib.request.Request(url, headers={"User-Agent": AGENT, **(headers or {})})
    with urllib.request.urlopen(request, timeout=60) as r:
        body = r.read(ANSWER + 1)
    if len(body) > ANSWER:
        raise ValueError("an answer longer than expected")
    return body


def find(words, link, entity=None, category=None):
    return {"words": plain(words), "link": link, "entity": entity, "category": category}


def ask_tronscan(address, get):
    """The public name tag (ADR-0101). The import tool's table says which service a tag names."""
    key = os.environ.get("CT_TRONSCAN_KEY", "").strip()
    d = json.loads(get(f"{tronscan.API}/accountv2?address={address}", {"TRON-PRO-API-KEY": key}))
    if d.get("address", address) != address or "redTag" not in d:
        raise ValueError("not the answer expected")
    link = f"https://tronscan.org/#/address/{address}"
    found = []
    tag = d.get("publicTag") or d.get("addressTag")
    if tag:
        entity, category = tronscan.classify(tag) or ("", "")
        found.append(find(tag, link, entity or None, category or None))
    # Tronscan's warning marks are its own judgement of a wallet, never a name.
    found += [find(f"warning mark: {d[k]}", link) for k in ("redTag", "greyTag") if d.get(k)]
    return found


def ask_blockscout(address, get):
    """Blockscout's public name tags. They say no more than a lead: some are copied from lists that state no origin."""
    key = os.environ.get("CT_BLOCKSCOUT_KEY", "").strip()
    query = urllib.parse.urlencode({"addresses": address, "chainId": 1, "tagsLimit": 5})
    d = json.loads(get(f"{BLOCKSCOUT}?{query}", {"Authorization": f"Bearer {key}"}))
    if not isinstance(d["addresses"], dict):
        raise ValueError("not the answer expected")
    tags = next((v["tags"] for a, v in d["addresses"].items() if a.lower() == address), [])
    names = [t["name"] for t in tags if t.get("tagType") == "name"]
    return [find(name, f"https://eth.blockscout.com/address/{address}") for name in dict.fromkeys(names)]


def ask_cryptolabel(address, get):
    """An aggregate of other lists, which it does not name."""
    chain = {"0x": "ethereum", "T": "tron"}.get(address[:2] if address[:2] == "0x" else address[0], "bitcoin")
    d = json.loads(get(f"https://cryptolabel.io/api/v1/address/{chain}/{address}", {}))
    if "address" not in d:
        raise ValueError("not the answer expected")
    name = (d.get("entity") or {}).get("name")
    return [find(name, f"https://cryptolabel.io/address/{chain}/{address}")] if name and name != "Unknown" else []


def ask_walletexplorer(address, get, known):
    """The name of the wallet the site groups the address into (ADR-0063)."""
    d = json.loads(get(sets.WG_LOOKUP.format(address), {}))
    if "found" not in d:
        raise ValueError("not the answer expected")
    if not d["found"] or not d.get("label"):
        return []
    entity, base = sets.we_entity(str(d["label"])), sets.we_base(str(d["label"]))
    category = known.get(entity) or known.get(base)
    return [find(d["label"], f"{sets.WE_SITE}/address/{address}", entity if category else None, category)]


def ask_courts(address, get):
    """US federal court filings that print the address (the RECAP archive's search feed)."""
    text = get(COURT + urllib.parse.quote(f'"{address}"'), {})
    if b"<!DOCTYPE" in text or b"<!ENTITY" in text:
        raise ValueError("not the answer expected")
    found = []
    for entry in ET.fromstring(text).iter(f"{ATOM}entry"):
        link = entry.find(f"{ATOM}link")
        href = link.get("href", "") if link is not None else ""
        path = urllib.parse.urlsplit(urllib.parse.urljoin(COURT, href))
        if path.scheme == "https" and path.netloc == "www.courtlistener.com":
            found.append(find(entry.findtext(f"{ATOM}title") or "a filing", path.geturl()))
    return found[:5]


class Asked:
    """A source asked one address at a time. `most`: requests a run; `pause`: seconds after each."""

    def __init__(self, id, title, kind, chains, ask, most, pause, key=None, held=False):
        self.id, self.title, self.kind, self.chains, self.held = id, title, kind, chains, held
        self.ask, self.most, self.pause, self.key = ask, most, pause, key

    def run(self, wallets, week, ctx):
        if self.key and not os.environ.get(self.key, "").strip():
            raise RuntimeError(f"{self.key} is not set")
        found, refused, asked = [], 0, 0
        for chain, address in turn([w for w in wallets if w[0] in self.chains], self.most, week):
            asked += 1
            try:
                got = self.ask(address, ctx.get, *ctx.extra(self.id))
                refused = 0
            # The address or its answer never decides whether the others are asked; a refusing host does. Only the
            # kind of failure is kept: its words could hold the request, and with it the key.
            except (OSError, ValueError, KeyError, TypeError, AttributeError, ET.ParseError) as e:
                refused += 1
                if refused >= REFUSALS:
                    code = f" {e.code}" if isinstance(e, urllib.error.HTTPError) else ""
                    return found, asked, f"stopped after {REFUSALS} failures in a row ({type(e).__name__}{code})"
                got = []
            found += [{"chain": chain, "address": address, "source": self.id, **g} for g in got]
            ctx.sleep(self.pause)
        return found, asked, "" if asked else "no wallet of its chains is on the list"


class Copies:
    """The open lists, each cloned once and searched for every wallet: no request about any wallet."""
    kind, chains, most = "leads", CHAINS, 0

    def __init__(self, id, title, repos, held=False):
        self.id, self.title, self.repos, self.held = id, title, repos, held

    def run(self, wallets, _week, ctx):
        want = {a: c for c, a in wallets}
        found, failed = [], []
        for repo, paths in self.repos:
            try:
                root = ctx.clone(repo, paths)
            except RuntimeError as e:
                failed.append(f"{repo}: {plain(e)}")
                continue
            found += [{"chain": want[a], "address": a, "source": self.id, **f} for a, f in search(root, repo, want)]
        return found, len(wallets), "; ".join(failed)


def search(root, repo, want, most=3):
    """[(address, find)]: the lines of a checkout that hold a wanted address, `most` an address."""
    found, count, heard = [], {}, set()
    for folder, dirs, files in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d != ".git")
        for name in sorted(files):
            path = os.path.join(folder, name)
            if os.path.islink(path):
                continue
            with open(path, encoding="utf-8", errors="replace") as f:
                for number, line in enumerate(f, 1):
                    for m in ADDRESS.finditer(line):
                        a = m.group(0)
                        a = a.lower() if a[:2] == "0x" or a[:3].lower() == "bc1" else a
                        if a not in want or count.get(a, 0) >= most:
                            continue
                        # What stands around the address: a line can be a whole file.
                        before, after = line[max(0, m.start() - 70):m.start()], line[m.end():m.end() + 70]
                        said = " ".join(refresh.words(re.sub(r"[0-9]", " ", before + " " + after)))
                        # A line that only holds the address says nothing, and one said twice says it once. Whose
                        # wallet was robbed is nobody's business here (ADR-0063).
                        if said in ("", "address") or "victim" in said or (a, said) in heard:
                            continue
                        heard.add((a, said))
                        count[a] = count.get(a, 0) + 1
                        inside = os.path.relpath(path, root)
                        link = f"https://github.com/{repo}/blob/HEAD/{urllib.parse.quote(inside)}#L{number}"
                        found.append((a, find(before + m.group(0) + after, link)))
    return found


SOURCES = [
    Asked("tronscan", "Tronscan's name tag", "names", ("tron",), ask_tronscan, 200, 3.5, "CT_TRONSCAN_KEY"),
    Asked("walletexplorer", "WalletExplorer's wallet name", "names", ("bitcoin",), ask_walletexplorer, 150, 6),
    Asked("courts", "US court filings", "leads", CHAINS, ask_courts, 200, 6),
    Asked("blockscout", "Blockscout's name tag", "leads", ("ethereum",), ask_blockscout, 300, 2, "CT_BLOCKSCOUT_KEY"),
    Copies("open-lists", "The open lists the label refresh reads", COPIES),
    Copies("held-lists", "Lists that may not be passed on", HELD, held=True),
    Asked("cryptolabel", "CryptoLabel's name", "leads", CHAINS, ask_cryptolabel, 700, 1.5, held=True),
]


class Ctx:
    def __init__(self, out, work, get=http_get, sleep=time.sleep):
        self.out, self.get, self.sleep = out, get, sleep
        self.clone = refresh.Ctx(out, work, None).clone

    def extra(self, id):
        return (sets.we_known_categories(self.out),) if id == "walletexplorer" else ()


def ask(wallets, ctx, week, sources=SOURCES):
    """Asks every source, the hosts side by side and each host one request at a time."""
    def one(source):
        try:
            found, asked, why = source.run(wallets, week, ctx)
        except Exception as e:  # one source never stops the others
            # Our own message for a missing key; of anything else the kind only.
            found, asked, why = [], 0, str(e) if isinstance(e, RuntimeError) else type(e).__name__
        return {"source": source.id, "asked": asked, "why": why, "finds": found}

    with ThreadPoolExecutor(max_workers=len(sources)) as pool:
        return list(pool.map(one, sources))


# ---- what becomes of a find ----------------------------------------------------------------

# A wallet each source with a key names for certain: asked to see whether the key works.
TRY = {"tronscan": "TNF5wyWSmmAo4GxMd2NXZBtSHw47D2JnU4", "blockscout": "0x28c6c06298d514db089934071355e5743bf21d60"}


def try_keys(get, sources=SOURCES):
    """One request for each source that needs a key: {source: what came of it}, never the key or an answer's words."""
    said = {}
    for s in sources:
        if not getattr(s, "key", None):
            continue
        if not os.environ.get(s.key, "").strip():
            said[s.id] = f"{s.key} is not set"
            continue
        try:
            said[s.id] = "works" if s.ask(TRY[s.id], get) else "answers, but names nothing"
        except urllib.error.HTTPError as e:
            said[s.id] = f"refused ({e.code})"
        except (OSError, ValueError, KeyError, TypeError, AttributeError) as e:
            said[s.id] = f"no answer to read ({type(e).__name__})"
    return said


def sort_finds(results, left_out):
    """(labels, leads): a label where a `names` source names one known service and no other source a
    different one; everything else is read as a lead."""
    kinds = {s.id: s.kind for s in SOURCES}
    finds = [f for r in results for f in r["finds"] if (f["address"], f["source"]) not in left_out]
    says = {}
    for f in finds:
        if kinds[f["source"]] == "names" and f["entity"]:
            says.setdefault((f["chain"], f["address"]), []).append(f)
    labels = [fs[0] for fs in says.values() if all(refresh.same_name(fs[0]["entity"], f["entity"]) for f in fs)]
    leads = [f for f in finds if not any(f is x for x in labels)]
    return labels, leads


BY = {"tronscan": "tagged {} by Tronscan", "walletexplorer": "in the wallet {} of WalletExplorer.com"}
# What a person reads of these labels names no source (the owner, 2026-12-28); the group's note and link keep it.
CAUTION = "The service has not confirmed that this wallet is its own. The name can be wrong or out of date."


def groups(path):
    if not os.path.exists(path):
        return []
    with open(path, "rb") as f:
        return tomllib.load(f).get("group", [])


def write_pack(labels, out, as_of):
    """Adds the labels to the pack; what it holds already stays as it is."""
    path = os.path.join(out, PACK + ".toml")
    kept = groups(path)
    for f in labels:
        kept.append({"entity": f["entity"], "category": f["category"],
                     "source": f["link"],
                     "note": f"{BY[f['source']].format(json.dumps(f['words'], ensure_ascii=False))}, read on {as_of}.", f["chain"]: [f["address"]]})
    kept.sort(key=lambda g: (g["entity"].lower(), next(g[c][0] for c in CHAINS if c in g)))
    q = official.toml_str
    lines = [
        f"# Written by {TOOL} (ADR-0168). A wrong group is taken out by hand, with a line in data/look-ups-left-out.tsv.",
        "[pack]", f"id = {q(PACK)}", 'title = "Wallets named one by one in the weekly look-up"',
        'source = "https://github.com/OpenChainTrail/Open_ChainTrail/blob/main/data/wanted-wallets.tsv"',
        'publisher = "OpenChainTrail"',
        "licence = " + q("Addresses and the name only (facts), each with its source, taken from sources that are "
                         "built in already by the owner's decisions (ADR-0063, ADR-0101)"),
        f"as_of = {q(as_of)}",
        "description = " + q("Busy wallets that no other list named, looked up one by one in public sources: "
                             "Tronscan's name tags and WalletExplorer.com's wallet names. Each was read by a person or "
                             "an agent before it was built in."),
        'category = "exchange"', 'confidence = "medium"', 'basis = "third_party"', f"caution = {q(CAUTION)}",
    ]
    for g in kept:
        lines += ["", "[[group]]"]
        for k in ("entity", "category", "source", "note"):
            if k in g:
                lines.append(f"{k} = {q(g[k])}")
        lines += [f"{c} = [{', '.join(q(a) for a in g[c])}]" for c in CHAINS if c in g]
    la.write_text(path, "\n".join(lines) + "\n")
    official.replace_section(os.path.join(out, "SOURCES.md"), TOOL, "\n".join([
        "## Wallets named in the weekly look-up", "",
        f"`{PACK}.toml`, written by `{TOOL}` (ADR-0168): busy wallets of `data/wanted-wallets.tsv` that a source",
        "already used here names when it is asked about that one wallet. Medium at most, third party, with a caution;",
        f"each name was read before it was merged. As of {as_of}: {len(kept)} wallets."]))


def report(results, labels, leads, wallets):
    lines = [f"{wallets} unnamed wallets on the list.", "", "| Source | Wallets looked up | Finds | Trouble |",
             "|---|---:|---:|---|"]
    titles = {s.id: s.title for s in SOURCES}
    lines += [f"| {titles[r['source']]} | {r['asked']} | {len(r['finds'])} | {quoted(r['why']) if r['why'] else ''} |"
              for r in results]
    for title, rows in (("Proposed as labels, each to be read first", labels), ("Leads, not proposed", leads)):
        lines += ["", f"**{title}: {len(rows)}**", ""]
        for f in rows[:200]:
            name = f"{f['entity']}, " if f["entity"] else ""
            lines.append(f"- {f['chain']} `{f['address']}`: {name}{quoted(f['words'])} ([{titles[f['source']]}]({f['link']}))")
        if len(rows) > 200:
            lines.append(f"- and {len(rows) - 200} more in finds.json")
    return "\n".join(lines) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("step", nargs="?", choices=("ask", "propose", "keys"))
    ap.add_argument("out_dir", nargs="?")
    ap.add_argument("--work")
    ap.add_argument("--only")
    ap.add_argument("--week", type=int)
    ap.add_argument("--date")
    ap.add_argument("--list", action="store_true")
    a = ap.parse_args()
    if a.list:
        for s in SOURCES:
            print(f"{s.id:<15} {s.kind:<6} {s.most or 'no':>4} requests a week  {s.title}{' (held: only by name)' if s.held else ''}")
        return
    if a.step == "keys":
        said = try_keys(http_get)
        for id, what in said.items():
            print(f"{id}: {what}")
        sys.exit(any(what != "works" for what in said.values()))
    if not (a.step and a.out_dir and a.work):
        ap.error("a step, the packs' folder and --work are needed")
    os.makedirs(a.work, exist_ok=True)
    today = datetime.datetime.now(datetime.timezone.utc).date()
    saved = os.path.join(a.work, "finds.json")
    if a.step == "ask":
        only = set(a.only.split(",")) if a.only else {s.id for s in SOURCES if not s.held}
        if only - {s.id for s in SOURCES}:
            ap.error("--only names a source that is not in --list")
        wallets = unnamed(wanted(), a.out_dir)
        week = a.week if a.week is not None else today.toordinal() // 7
        results = ask(wallets, Ctx(a.out_dir, os.path.abspath(a.work)), week, [s for s in SOURCES if s.id in only])
        with open(saved, "w", encoding="utf-8") as f:
            json.dump({"wallets": len(wallets), "results": results}, f, indent=1, ensure_ascii=False)
        for r in results:
            print(f"{r['source']}: {r['asked']} looked up, {len(r['finds'])} finds{'; ' + plain(r['why']) if r['why'] else ''}")
        return
    with open(saved, encoding="utf-8") as f:
        d = json.load(f)
    if any(s.held and s.id == r["source"] for s in SOURCES for r in d["results"]):
        sys.exit("these finds hold leads that may not be published: read finds.json, nothing is written from it")
    labels, leads = sort_finds(d["results"], {(r[0], r[1]) for r in rows_of(LEFT_OUT, 3)})
    if len(labels) > PROPOSED:
        sys.exit(f"{len(labels)} labels at once, more than {PROPOSED}: read finds.json first")
    if labels:
        write_pack(labels, a.out_dir, a.date or today.isoformat())
    with open(os.path.join(a.work, "report.md"), "w", encoding="utf-8") as f:
        f.write(report(d["results"], labels, leads, d["wallets"]))
    print(f"{len(labels)} labels proposed, {len(leads)} leads")


if __name__ == "__main__":
    main()
