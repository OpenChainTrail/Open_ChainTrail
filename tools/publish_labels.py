#!/usr/bin/env python3
"""Makes, checks, signs and publishes the file of labels that installed copies of ChainTrail fetch once a
week (ADR-0130). .github/workflows/publish-labels.yml runs it every day, in this order:

  publish_labels.py plan DIR                   of which commits, and whether anything changed since the last file
  publish_labels.py check DIR --program P      asks the program itself (ct-service's example check_label_file)
  publish_labels.py sign DIR                   makes the file again from the repository and signs it (PLAN)
  publish_labels.py publish DIR                puts it in the release tagged "labels"

`plan` and `check` hold a token that can only read, and `check` runs the build. `sign` and `publish` take from
them two commits, a digest and a count (the variable PLAN) and run nothing they made.

Needs git and openssl; `plan` and `publish` also the `gh` command with GH_TOKEN, and GITHUB_REPOSITORY
(owner/name). `sign` reads the password in LABELS_SIGNING_KEY; the key is worked out from it and kept nowhere."""

import collections
import argparse
import base64
import datetime
import gzip
import hashlib
import json
import os
import re
import secrets
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.request

# How long labels are on main, with their checks passed, before they go out. Corrections do not wait.
WAIT = datetime.timedelta(days=3)
# A file with fewer than this part of the last one's labels is not published.
LEAST = 0.75
# Older files stay a while: a copy may have read the last description a moment before the new one came.
KEPT_FILES = 5

TAG = "labels"
DESCRIPTION = "labels.json"
FILE = re.compile(r"labels-\d{8}-\d{6}\.json\.gz")
PACKS = "data/labels/"
CORRECTIONS = "data/label-corrections.toml"
TRUSTED_KEYS = "crates/ct-service/src/label_update.rs"

# The password, and a second one while a key is changed: the file then carries both signatures.
PASSWORDS = ("LABELS_SIGNING_KEY", "LABELS_SIGNING_KEY_NEXT")
SHORTEST_PASSWORD = 40
SALT = b"ChainTrail label file, signing key 1"
# What stands before the 32 bytes of an Ed25519 private key in its standard form (RFC 8410).
KEY_HEADER = bytes.fromhex("302e020100300506032b657004220420")


class Stop(Exception):
    """Why nothing is published."""


# ---- GitHub and git ----


class GitHub:
    """What has to be known from GitHub."""

    def __init__(self, repo):
        self.repo = repo

    def read(self, path, *more):
        """The bytes `gh api` gives for a path of the repository; None where there is nothing."""
        done = subprocess.run(["gh", "api", f"repos/{self.repo}/{path}", *more], capture_output=True)
        if done.returncode != 0:
            if b"HTTP 404" in done.stderr:
                return None
            raise Stop(f"gh api {path}: {done.stderr.decode(errors='replace').strip()}")
        return done.stdout

    def get(self, path):
        answer = self.read(path)
        return None if answer is None else json.loads(answer)

    def passed(self, query=""):
        """Commits of main whose checks passed (ci.yml), the latest 100 for this query."""
        runs = self.get(f"actions/workflows/ci.yml/runs?branch=main&status=success&per_page=100{query}")
        # A fork's branch may be called main too: its pull request's runs are not main's.
        return [r["head_sha"] for r in runs["workflow_runs"] if r["event"] in ("push", "workflow_dispatch")]

    def releases(self):
        return self.get("releases?per_page=100")

    def label_release(self):
        return self.get(f"releases/tags/{TAG}")

    def commit(self, name):
        found = self.get(f"commits/{name}")
        return found and found["sha"]

    def asset(self, id):
        return self.read(f"releases/assets/{id}", "-H", "Accept: application/octet-stream")


class Repository:
    """The checkout this runs in, with its whole history."""

    def __init__(self, folder="."):
        self.folder = folder

    def git(self, *args, given=None):
        done = subprocess.run(["git", "-C", self.folder, *args], input=given, capture_output=True)
        if done.returncode != 0:
            raise Stop(f"git {args[0]}: {done.stderr.decode(errors='replace').strip()}")
        return done.stdout

    def main_line(self):
        """The commits main has been at, newest first: {commit: its place}."""
        commits = self.git("rev-list", "--first-parent", "HEAD").decode().split()
        return {commit: place for place, commit in enumerate(commits)}

    def time_of(self, commit):
        return int(self.git("show", "-s", "--format=%ct", commit))

    def files(self, commit, paths):
        """The files of a commit, {path: text}, byte for byte."""
        given = "".join(f"{commit}:{path}\n" for path in paths).encode()
        out, files = self.git("cat-file", "--batch", given=given), {}
        for path in paths:
            head, _, out = out.partition(b"\n")
            size = int(head.split()[2])
            files[path], out = out[:size].decode("utf-8"), out[size + 1:]
        return files

    def names(self, commit, path):
        return self.git("ls-tree", "--name-only", commit, path).decode().split()

    def packs(self, commit):
        """The label packs of a commit: {file name: text}."""
        paths = [p for p in self.names(commit, PACKS) if p.endswith(".toml")]
        return {p.removeprefix(PACKS): text for p, text in self.files(commit, paths).items()}

    def corrections(self, commit):
        if not self.names(commit, CORRECTIONS):
            return []
        return read_corrections(self.files(commit, [CORRECTIONS])[CORRECTIONS])


def read_corrections(text):
    """The entries of data/label-corrections.toml, each with its pack, day and reason."""
    entries = tomllib.loads(text).get("correction", [])
    for e in entries:
        sound = set(e) == {"pack", "on", "why"} and all(isinstance(v, str) and v.strip() for v in e.values())
        if not sound or not re.fullmatch(r"[a-z0-9-]+", e["pack"]) or not re.fullmatch(r"\d{4}-\d\d-\d\d", e["on"]):
            raise Stop(f"{CORRECTIONS}: each correction has a pack (its id), a day and a reason: {e}")
    return entries


# ---- what goes into the file ----


def numbers(version):
    """A version's numbers as the app reads them (`ct-service/src/update.rs`); None for no version."""
    core = re.split(r"[+-]", version.strip().removeprefix("v"))[0]
    parts = core.split(".")
    if len(parts) > 4 or not all(re.fullmatch(r"[0-9]+", p) for p in parts):
        return None
    return [int(p) for p in parts] + [0] * (4 - len(parts))


def newest_version(releases):
    """The newest published version: {tag, version, published}, or None."""
    versions = [
        r for r in releases
        if not r["draft"] and r["published_at"] and r["tag_name"] != TAG and numbers(r["tag_name"])
    ]
    if not versions:
        return None
    newest = max(versions, key=lambda r: numbers(r["tag_name"]))
    tag = newest["tag_name"].strip()
    return {"tag": tag, "version": tag.removeprefix("v"), "published": newest["published_at"][:10]}


def choose(repository, github, version, now):
    """The commit whose labels go out, and the newest one, which corrections are taken from. Only commits main
    has been at and whose checks passed count."""
    line = repository.main_line()

    def newest_of(commits):
        return min((c for c in commits if c in line), key=line.get, default=None)

    before = (now - WAIT).strftime("%Y-%m-%dT%H:%M:%SZ")
    base = newest_of(github.passed(f"&created=%3C%3D{before}"))
    # A copy of the newest version takes no labels older than its own, so a correction would not reach it.
    if version:
        released = github.commit(version["tag"])
        if released in line and github.passed(f"&head_sha={released}"):
            base = newest_of([released] + ([base] if base else []))
    if base is None:
        raise Stop(f"no commit of main from before {before} passed its checks")
    return base, newest_of([base, *github.passed()])


CHAINS = ("bitcoin", "ethereum", "tron", "arbitrum", "optimism", "base")
SURE = {"low": 0, "medium": 1, "high": 2}


def said(pack, row):
    """What a row of a pack says of its addresses: (name, kind) and how sure that is."""
    return (row["entity"], row.get("category", pack["category"])), SURE[row.get("confidence", pack["confidence"])]


def labels_in(text):
    """Every label a pack states of a single address: {(chain, address): {(name, kind): how sure}}."""
    data, labels = tomllib.loads(text), {}
    for group in data.get("group", []):
        what, sure = said(data["pack"], group)
        for chain in CHAINS:
            for address in group.get(chain, []):
                held = labels.setdefault((chain, address), {})
                held[what] = max(sure, held.get(what, -1))
    return labels


def only_less(old, new):
    """The pack `new` without what it adds to `old`: a correction takes a wrong label out, or lowers it, the same
    day; an address, a name or a kind that was not there, or a surer word for one, waits its three days like any
    other label. So a line in the corrections is no way round the wait. Returns the text and how many labels (a list
    kept in a file of its own counts as one) wait."""
    held, was, now = labels_in(old), tomllib.loads(old), tomllib.loads(new)
    waits, kept = 0, []

    def stays(row, chain, address):
        what, sure = said(now["pack"], row)
        return sure <= held.get((chain, address), {}).get(what, -1)

    def narrowed(row, block):
        nonlocal waits
        for chain in CHAINS:
            mine = row.get(chain, [])
            left = [a for a in mine if stays(row, chain, a)]
            waits += len(mine) - len(left)
            if len(left) < len(mine):
                written = f"{chain} = [\n" + "".join(f'    "{a}",\n' for a in left) + "]"
                block = re.sub(rf"^{chain} = \[[^\]]*\]", written if left else "", block, count=1, flags=re.M)
        return block

    head, *blocks = re.split(r"^(?=\[\[\w+\]\][ \t]*$)", new, flags=re.M)
    rows = {kind: iter(now.get(kind, [])) for kind in now if kind != "pack"}
    for block in blocks:
        kind = re.match(r"\[\[(\w+)\]\]", block)[1]
        row = next(rows[kind])
        if kind == "group":
            block = narrowed(row, block)
            if not any(stays(row, chain, a) for chain in CHAINS for a in row.get(chain, [])):
                continue
        elif kind == "set":
            # Its addresses are in a file of the program: a copy that has another passes the pack over.
            what, sure = said(now["pack"], row)
            if not any(s["chain"] == row["chain"] and row["count"] <= s["count"] and said(was["pack"], s)[0] == what
                       and sure <= said(was["pack"], s)[1] for s in was.get("set", [])):
                waits += 1
                continue
        elif row not in was.get(kind, []):
            waits += 1
            continue
        kept.append(block)
    text = head + "".join(kept)
    if not waits:
        return new, 0
    # The text was cut by its lines: what is left must be exactly the labels meant.
    left = {(at, what, sure) for at, names in labels_in(new).items() for what, sure in names.items()
            if sure <= held.get(at, {}).get(what, -1)}
    if {(at, what, sure) for at, names in labels_in(text).items() for what, sure in names.items()} != left:
        raise Stop(f"the correction to {now['pack']['id']} also adds labels, and they could not be told apart")
    return text, waits


def assemble(repository, base, newest):
    """The packs of `base`, those with a correction since then without what it took out: {file name: text}, the ids
    of the corrected ones, and how many labels those packs added since, which wait like any other."""
    files = repository.packs(base)
    # Counted, not only looked for: two corrections of one pack on one day read the same.
    count = lambda commit: collections.Counter(tuple(sorted(c.items())) for c in repository.corrections(commit))
    since = sorted({dict(c)["pack"] for c in count(newest) - count(base)})
    waits = 0
    if since:
        now = repository.packs(newest)
        for pack in since:
            file = f"{pack}.toml"
            if file not in now and file not in files:
                raise Stop(f"{CORRECTIONS} names {pack}, and there is no such pack")
            old = files.pop(file, None)
            if file in now and old is not None:
                files[file], more = only_less(old, now[file])
                waits += more
    return files, [pack for pack in since if f"{pack}.toml" in files], waits


def packs_text(files):
    packs = [{"file": name, "text": files[name]} for name in sorted(files)]
    return json.dumps({"format": 1, "packs": packs}, ensure_ascii=False, separators=(",", ":")).encode()


def packed(text):
    return gzip.compress(text, 9, mtime=0)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def last_published(github):
    """The last file and its description, each None where it is not there."""
    release = github.label_release()
    assets = {a["name"]: a["id"] for a in release["assets"]} if release else {}
    description = None
    if DESCRIPTION in assets:
        description = json.loads(json.loads(github.asset(assets[DESCRIPTION]))["signed"])
    named = description["file"] if description else None
    file = named if named in assets else max(filter(FILE.fullmatch, assets), default=None)
    return description, github.asset(assets[file]) if file else None


def plan(folder, repository, github, now):
    """What to publish, as plan.json, with the packs beside it and those of the last file."""
    version = newest_version(github.releases())
    base, newest = choose(repository, github, version, now)
    files, corrected, waits = assemble(repository, base, newest)
    text = packs_text(files)
    app = version and {"version": version["version"], "published": version["published"]}
    description, last = last_published(github)
    new = last is None or description is None or description.get("app") != app or gzip.decompress(last) != text
    made = {"base": base, "newest": newest, "digest": digest(text), "app": app,
            "may_go": sorted({c["pack"] for c in repository.corrections(newest)})}
    os.makedirs(folder, exist_ok=True)
    write(folder, "plan.json", json.dumps(made).encode())
    write(folder, "packs.json.gz", packed(text))
    if last is not None:
        write(folder, "last.json.gz", last)
    summary(f"Labels of {day(repository.time_of(base))}, commit `{base}`: {len(files)} packs"
            + (f", corrected since: {', '.join(corrected)}" if corrected else "")
            + (f" ({waits} labels added or renamed there wait their three days)" if waits else "") + ". "
            + ("They go out if they pass." if new else "The last file holds the same: nothing to publish."))
    output("new", "true" if new else "false")
    return new


# ---- whether it may go out ----


def ask(program, *args):
    done = subprocess.run([program, *args], capture_output=True, text=True)
    if done.returncode != 0:
        raise Stop(f"ChainTrail does not read the file: {done.stderr.strip()}")
    return json.loads(done.stdout)


def guard(new, last, may_go, allow_shrink, allow_gone=False):
    """Why this file must not follow the last one, or None."""
    unread = [p for p in new["passed_over"] if not p["other_sets"]]
    if unread:
        return "ChainTrail cannot read these packs: " + "; ".join(f"{p['file']}: {p['why']}" for p in unread)
    if last is None:
        return None
    gone = sorted(set(last["packs"]) - set(new["packs"]) - set(may_go))
    if gone and not allow_gone:
        return (f"these packs are gone and {CORRECTIONS} does not name them: {', '.join(gone)}. "
                "Start the workflow by hand with \"allow_gone\" if that is right")
    if new["labels"] < LEAST * last["labels"] and not allow_shrink:
        return (f"it lists {new['labels']} addresses, the last one {last['labels']}. Start the workflow by hand "
                "with \"allow_shrink\" if that is right")
    return None


def check(folder, program, allow_shrink, allow_gone, now):
    """The program reads the packs and, signed with a key made for this question, the whole file."""
    made = json.loads(read(folder, "plan.json"))
    last_file = os.path.join(folder, "last.json.gz")
    new = ask(program, "count", os.path.join(folder, "packs.json.gz"))
    last = ask(program, "count", last_file) if os.path.exists(last_file) else None
    why = guard(new, last, made["may_go"], allow_shrink, allow_gone)
    if why:
        raise Stop(why)
    made["labels"] = new["labels"]
    text = gzip.decompress(read(folder, "packs.json.gz"))
    with tempfile.TemporaryDirectory() as trial:
        pair = Key(secrets.token_urlsafe(48))
        write_files(trial, made, text, [], int(now.timestamp()), int(now.timestamp()), [pair])
        said = ask(program, "signed", trial, pair.public)
    if (said["labels"], said["commit"]) != (new["labels"], made["base"]):
        raise Stop(f"ChainTrail read something else than was written: {said}")
    summary(f"{new['labels']} addresses in {len(new['packs'])} packs"
            + (f" (the last file: {last['labels']} in {len(last['packs'])})" if last else "") + ".")
    output("plan", json.dumps(made))


# ---- the signature ----


def openssl(*args):
    done = subprocess.run(["openssl", *args], capture_output=True)
    if done.returncode != 0:
        raise Stop(f"openssl {args[0]}: {done.stderr.decode(errors='replace').strip()}")
    return done.stdout


class Key:
    """The Ed25519 key worked out from a password. It is on disk only while it signs."""

    def __init__(self, password):
        password = password.strip()
        if len(password) < SHORTEST_PASSWORD or len(set(password)) < 10:
            raise Stop(f"the password must have {SHORTEST_PASSWORD} random characters or more: let a password "
                       "manager make one")
        self._private = KEY_HEADER + hashlib.scrypt(
            password.encode(), salt=SALT, n=2**17, r=8, p=1, maxmem=2**28, dklen=32)
        with self._file() as key:
            self._public = openssl("pkey", "-inform", "DER", "-in", key, "-pubout", "-outform", "DER")
        self.public = self._public[-32:].hex()

    def _file(self):
        key = self

        class File:
            def __enter__(self):
                self.folder = tempfile.TemporaryDirectory()
                path = os.path.join(self.folder.name, "key")
                with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as f:
                    f.write(key._private)
                return path

            def __exit__(self, *_):
                self.folder.cleanup()

        return File()

    def sign(self, text):
        """The signature over `text`, checked with the public half."""
        with self._file() as key:
            folder = os.path.dirname(key)
            write(folder, "text", text)
            write(folder, "public", self._public)
            of = ["-rawin", "-keyform", "DER", "-in", os.path.join(folder, "text")]
            signature = openssl("pkeyutl", "-sign", "-inkey", key, *of)
            write(folder, "signature", signature)
            openssl("pkeyutl", "-verify", "-pubin", "-inkey", os.path.join(folder, "public"),
                    "-sigfile", os.path.join(folder, "signature"), *of)
        if len(signature) != 64:
            raise Stop("openssl gave no Ed25519 signature")
        return base64.b64encode(signature).decode()


def file_name(edition):
    return time.strftime("labels-%Y%m%d-%H%M%S.json.gz", time.gmtime(edition))


def write_files(folder, made, text, corrected, labels_of, edition, keys):
    """The file and its signed description, format 1 (ADR-0130)."""
    data = packed(text)
    description = json.dumps({
        "for": "chaintrail-labels",
        "format": 1,
        "edition": edition,
        "labels_of": labels_of,
        "commit": made["base"],
        "corrected": {"commit": made["newest"], "packs": corrected} if corrected else None,
        "file": file_name(edition),
        "bytes": len(data),
        "sha256": digest(data),
        "packs": len(json.loads(text)["packs"]),
        "labels": made["labels"],
        "app": made["app"],
    })
    signatures = [key.sign(description.encode()) for key in keys]
    write(folder, file_name(edition), data)
    write(folder, DESCRIPTION, (json.dumps({"signed": description, "signatures": signatures}, indent=1) + "\n").encode())


def trusted_keys(source):
    """The public keys the app of this checkout holds."""
    found = re.search(r"const PUBLIC_KEYS: &\[&str\] = &\[(.*?)\];", source, re.DOTALL)
    if not found:
        raise Stop(f"{TRUSTED_KEYS} no longer says which keys it trusts where this looks")
    return re.findall(r'"([0-9a-f]{64})"', found.group(1))


def sign(folder, made, passwords, repository, trusted, now):
    """The file made again from the repository, and signed. Nothing where there is no password yet, or where no
    build of ChainTrail trusts its key yet."""
    if not passwords:
        summary(f"There is no password yet (the secret {PASSWORDS[0]} of the environment \"labels\", ADR-0130): "
                "nothing is published.")
        return output("signed", "false")
    keys = [Key(p) for p in passwords]
    summary("Public key: " + ", ".join(f"`{k.public}`" for k in keys))
    if not trusted:
        summary(f"ChainTrail does not hold it yet: add it to `PUBLIC_KEYS` in {TRUSTED_KEYS}. "
                "Until then nothing is published.")
        return output("signed", "false")
    if not any(k.public in trusted for k in keys):
        raise Stop(f"no copy of ChainTrail would take a file signed with this key: it is not in {TRUSTED_KEYS}. "
                   "Has the password been changed?")
    line = repository.main_line()
    if not all(made[c] in line for c in ("base", "newest")):
        raise Stop("the labels are not of a commit main has been at")
    files, corrected, _ = assemble(repository, made["base"], made["newest"])
    text = packs_text(files)
    if digest(text) != made["digest"]:
        raise Stop("the packs made here are not the ones that were checked")
    os.makedirs(folder, exist_ok=True)
    write_files(folder, made, text, corrected, repository.time_of(made["base"]), int(now.timestamp()), keys)
    return output("signed", "true")


# ---- the release ----


def notes(repo, description):
    page = f"https://github.com/{repo}"
    corrected = description["corrected"]
    return (
        "**This is not a version of the program.** To install ChainTrail, take the newest version from "
        f"[the list of releases]({page}/releases).\n\n"
        "These files are its address labels. An installed ChainTrail looks here once a week, by itself unless that is "
        "switched off in Settings, so that it knows new exchange wallets between two versions. It checks the "
        "signature of every file before it uses one.\n\n"
        f"Labels of {day(description['labels_of'])}: {description['labels']:,} addresses in {description['packs']} "
        f"packs, as in [`data/labels`]({page}/tree/{description['commit']}/data/labels) of that day"
        + (f", with [corrections]({page}/tree/{corrected['commit']}/data/labels) to {', '.join(corrected['packs'])}"
           if corrected else "")
        + ". A label is what a wallet is thought to be, not proof. "
        f"How the file is made: [ADR-0130]({page}/blob/main/docs/decisions/0130-weekly-label-file.md).\n"
    )


def gh_release(*args):
    for last in (False, False, True):
        done = subprocess.run(["gh", "release", *args], capture_output=True, text=True)
        if done.returncode == 0:
            return
        if last:
            raise Stop(f"gh release {args[0]}: {done.stderr.strip()}")
        time.sleep(10)


def fetched(repo, name):
    """A file as an installed copy gets it; None where it does not come."""
    for wait in (0, 10, 30):
        time.sleep(wait)
        try:
            with urllib.request.urlopen(f"https://github.com/{repo}/releases/download/{TAG}/{name}", timeout=60) as answer:
                return answer.read()
        except OSError as error:
            print(f"{name}: {error}")
    return None


def publish(folder, github, fetch=fetched, release=gh_release):
    envelope = read(folder, DESCRIPTION)
    description = json.loads(json.loads(envelope)["signed"])
    file = description["file"]
    data = read(folder, file)
    write(folder, "notes.md", notes(github.repo, description).encode())
    to = ["--repo", github.repo]
    about = ["--title", "Address labels (not a version of ChainTrail)", "--notes-file", os.path.join(folder, "notes.md"),
             "--prerelease"]
    if github.label_release() is None:
        # On main as it is: GitHub lets no job tag a commit whose workflows are not main's.
        release("create", TAG, "--target", "main", "--latest=false", *about, *to)
    # The file first: a copy that reads the new description finds what it names.
    for name in (file, DESCRIPTION):
        release("upload", TAG, os.path.join(folder, name), "--clobber", *to)
    release("edit", TAG, *about, *to)
    if (fetch(github.repo, DESCRIPTION), fetch(github.repo, file)) != (envelope, data):
        raise Stop("what GitHub hands out is not what was published")
    there = sorted(a["name"] for a in github.label_release()["assets"] if FILE.fullmatch(a["name"]))
    for old in there[:-KEPT_FILES]:
        release("delete-asset", TAG, old, "--yes", *to)
    summary(f"Published: {file}, {len(data):,} bytes.")


# ---- small things ----


def day(seconds):
    return time.strftime("%Y-%m-%d", time.gmtime(seconds))


def write(folder, name, data):
    with open(os.path.join(folder, name), "wb") as f:
        f.write(data)


def read(folder, name):
    with open(os.path.join(folder, name), "rb") as f:
        return f.read()


def say_in(variable, text):
    if os.environ.get(variable):
        with open(os.environ[variable], "a", encoding="utf-8") as f:
            f.write(text + "\n")


def output(name, value):
    print(f"{name}={value}")
    say_in("GITHUB_OUTPUT", f"{name}={value}")


def summary(text):
    print(text)
    say_in("GITHUB_STEP_SUMMARY", text + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("step", choices=["plan", "check", "sign", "publish"])
    parser.add_argument("folder")
    parser.add_argument("--program", help="ct-service's example check_label_file, built")
    parser.add_argument("--allow-shrink", action="store_true", help="publish also a much smaller file")
    parser.add_argument("--allow-gone", action="store_true", help="publish although lists of the last file are gone, as when they got new names")
    args = parser.parse_args()
    now = datetime.datetime.now(datetime.timezone.utc)
    repository = Repository()
    try:
        if args.step == "plan":
            plan(args.folder, repository, GitHub(os.environ["GITHUB_REPOSITORY"]), now)
        elif args.step == "check":
            check(args.folder, args.program, args.allow_shrink, args.allow_gone, now)
        elif args.step == "sign":
            with open(TRUSTED_KEYS, encoding="utf-8") as f:
                trusted = trusted_keys(f.read())
            passwords = [os.environ[name] for name in PASSWORDS if os.environ.get(name, "").strip()]
            sign(args.folder, json.loads(os.environ["PLAN"]), passwords, repository, trusted, now)
        else:
            publish(args.folder, GitHub(os.environ["GITHUB_REPOSITORY"]))
    except Stop as why:
        print(f"::error::{why}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
