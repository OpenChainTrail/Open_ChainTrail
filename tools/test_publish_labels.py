#!/usr/bin/env python3
"""Tests of tools/publish_labels.py (ADR-0130) on a small repository made here, with GitHub's answers made up.
No request. Run: python3 -B tools/test_publish_labels.py

CT_WRITE_LABEL_FIXTURE=1 writes the label file a Rust test reads (ct-service, `label_update/tests.rs`)."""

import base64
import datetime
import functools
import glob
import gzip
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import publish_labels as pl  # noqa: E402

NOW = datetime.datetime(2026, 12, 27, 9, 17, tzinfo=datetime.timezone.utc)
FIXTURE = os.path.join(ROOT, "crates", "ct-service", "tests", "fixtures", "label_file")
# Passwords of these tests: they sign nothing that is published.
PASSWORD = "a password made for tests only, never for labels"
OTHER = "another password made for tests only: 0123456789"
# Working a key out from its password takes half a second, on purpose: once is enough here.
pl.Key = functools.lru_cache(pl.Key)


def pack(id, *addresses):
    listed = ", ".join(f'"{a}"' for a in addresses)
    return (f'[pack]\nid = "{id}"\ntitle = "Test pack"\nsource = "https://example.org"\nlicence = "CC0"\n'
            f'category = "exchange"\nconfidence = "high"\n\n[[group]]\nentity = "Example"\nbitcoin = [{listed}]\n')


def correction(id, on="2026-12-26", why="An address was not theirs (issue 1)."):
    return f'\n[[correction]]\npack = "{id}"\non = "{on}"\nwhy = "{why}"\n'


class Repo(pl.Repository):
    """A repository with one commit a day on main."""

    def __init__(self):
        super().__init__(tempfile.mkdtemp())
        self.git("init", "-q", "-b", "main")

    def commit(self, days_ago, files, side=False):
        """A commit with these files (None: taken away); its name."""
        for path, text in files.items():
            whole = os.path.join(self.folder, path)
            if text is None:
                os.remove(whole)
                continue
            os.makedirs(os.path.dirname(whole), exist_ok=True)
            with open(whole, "w", encoding="utf-8", newline="") as f:
                f.write(text)
        self.git("add", "-A")
        at = (NOW - datetime.timedelta(days=days_ago)).isoformat()
        done = subprocess.run(
            ["git", "-C", self.folder, "-c", "user.name=t", "-c", "user.email=t@example.invalid",
             "commit", "-q", "--allow-empty", "-m", f"{days_ago} days ago"],
            env={**os.environ, "GIT_COMMITTER_DATE": at, "GIT_AUTHOR_DATE": at}, capture_output=True, text=True)
        assert done.returncode == 0, done.stderr
        name = self.git("rev-parse", "HEAD").decode().strip()
        if side:
            self.git("reset", "-q", "--hard", "HEAD~1")
        return name


class Hub:
    """GitHub's answers: `runs` are (commit, days ago, passed)."""

    repo = "Example/Repo"

    def __init__(self, runs=(), releases=(), tags=None, published=None):
        self.runs, self._releases, self.tags = list(runs), list(releases), tags or {}
        self.assets = published  # {file name: bytes}, or None: no such release yet

    def passed(self, query=""):
        found = [(c, days) for c, days, passed in sorted(self.runs, key=lambda r: r[1]) if passed]
        if "created=%3C%3D" in query:
            before = datetime.datetime.fromisoformat(query.split("%3C%3D")[1].replace("Z", "+00:00"))
            found = [(c, d) for c, d in found if NOW - datetime.timedelta(days=d) <= before]
        if "head_sha=" in query:
            found = [(c, d) for c, d in found if c == query.split("head_sha=")[1]]
        return [c for c, _ in found]

    def releases(self):
        return self._releases

    def commit(self, name):
        return self.tags.get(name)

    def label_release(self):
        return None if self.assets is None else {"assets": [{"name": n, "id": n} for n in self.assets]}

    def asset(self, id):
        return self.assets[id]


def release(tag, published="2026-12-20T10:00:00Z", draft=False):
    return {"tag_name": tag, "published_at": published, "draft": draft, "prerelease": True}


class Case(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()
        self.addCleanup(shutil.rmtree, self.repo.folder)
        self.out = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.out)
        for name in ("GITHUB_OUTPUT", "GITHUB_STEP_SUMMARY"):
            path = os.path.join(self.out, name)
            before = os.environ.get(name)
            os.environ[name] = path
            self.addCleanup(lambda n=name, b=before: os.environ.pop(n) if b is None else os.environ.update({n: b}))
        self.addCleanup(setattr, sys, "stdout", sys.stdout)
        sys.stdout = open(os.devnull, "w", encoding="utf-8")
        self.addCleanup(sys.stdout.close)

    def said(self, name="GITHUB_STEP_SUMMARY"):
        path = os.path.join(self.out, name)
        if not os.path.exists(path):
            return ""
        with open(path, encoding="utf-8") as f:
            return f.read()

    def stops(self, words, of, *args, **more):
        with self.assertRaises(pl.Stop) as caught:
            of(*args, **more)
        self.assertIn(words, str(caught.exception))


class Versions(Case):
    def test_as_the_app_reads_them(self):
        for text, read in [("v0.3.0", [0, 3, 0, 0]), ("0.3.0+run.12", [0, 3, 0, 0]), ("0.3.0-rc.1", [0, 3, 0, 0]),
                           ("1.2", [1, 2, 0, 0]), ("newest", None), ("", None), ("1.2.3.4.5", None), ("1..2", None)]:
            self.assertEqual(pl.numbers(text), read, text)

    def test_the_newest_published_one_by_its_number(self):
        found = pl.newest_version([
            release("v0.1.1", "2027-03-01T00:00:00Z"),  # an older line, published later
            release("v0.10.0", "2027-02-01T09:00:00Z"),
            release("v0.9.0"),
            release("v0.11.0", draft=True),
            release("v0.12.0", published=None),
            release("labels"),
            release("nightly"),
        ])
        self.assertEqual(found, {"tag": "v0.10.0", "version": "0.10.0", "published": "2027-02-01"})
        self.assertIsNone(pl.newest_version([release("labels"), release("v0.1.0", draft=True)]))


class Choose(Case):
    def setUp(self):
        super().setUp()
        self.c = {days: self.repo.commit(days, {}) for days in (9, 5, 4, 2, 1)}

    def choose(self, runs, version=None, **more):
        hub = Hub([(self.c.get(c, c), days, passed) for c, days, passed in runs], **more)
        return pl.choose(self.repo, hub, version, NOW)

    def test_three_days_on_main_with_its_checks_passed(self):
        all_passed = [(d, d, True) for d in self.c]
        self.assertEqual(self.choose(all_passed), (self.c[4], self.c[1]))
        # One that failed, or was never checked, is not taken: the one before it is.
        self.assertEqual(self.choose([(9, 9, True), (5, 5, True), (4, 4, False)]), (self.c[5], self.c[5]))
        self.assertEqual(self.choose([(9, 9, True), (1, 1, False), (2, 2, True)]), (self.c[9], self.c[2]))

    def test_the_time_is_the_checks_own(self):
        # Merged with an old date, checked an hour ago: not three days in public.
        late = [(9, 9, True), (4, 0.05, True)]
        self.assertEqual(self.choose(late), (self.c[9], self.c[4]))

    def test_only_commits_main_has_been_at(self):
        elsewhere = self.repo.commit(4, {"a": "b"}, side=True)
        self.assertEqual(self.choose([(9, 9, True), (elsewhere, 4, True)]), (self.c[9], self.c[9]))
        self.stops("no commit of main", self.choose, [(elsewhere, 4, True), (1, 1, True)])

    def test_the_newest_version_does_not_wait(self):
        """Its copies take no labels older than their own, so a correction would not reach them."""
        version = {"tag": "v0.2.0"}
        runs = [(d, d, True) for d in self.c]
        tags = {"v0.2.0": self.c[2]}
        self.assertEqual(self.choose(runs, version, tags=tags), (self.c[2], self.c[1]))
        # An older one than the labels that have waited changes nothing.
        self.assertEqual(self.choose(runs, version, tags={"v0.2.0": self.c[9]}), (self.c[4], self.c[1]))
        # A tag on something main never was, or whose checks did not pass, is not followed.
        for tags, runs in [({}, runs), ({"v0.2.0": "0" * 40}, runs),
                           ({"v0.2.0": self.c[2]}, [(d, d, d != 2) for d in self.c])]:
            self.assertEqual(self.choose(runs, version, tags=tags)[0], self.c[4])


class Runs(unittest.TestCase):
    def test_a_forks_run_is_not_mains(self):
        """A fork's branch can be called main too, and its pull request's checks can pass."""
        class Answers(pl.GitHub):
            def get(self, path):
                self.asked = path
                return {"workflow_runs": [
                    {"event": "push", "head_sha": "a"}, {"event": "pull_request", "head_sha": "b"},
                    {"event": "workflow_dispatch", "head_sha": "c"}, {"event": "pull_request_target", "head_sha": "d"}]}

        hub = Answers("Example/Repo")
        self.assertEqual(hub.passed("&head_sha=a"), ["a", "c"])
        self.assertEqual(hub.asked, "actions/workflows/ci.yml/runs?branch=main&status=success&per_page=100&head_sha=a")


class Assemble(Case):
    A, B, C = "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2", "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", "1dice8EMZmqKvrGE4Qc9bUFf9PX3xaYDp"

    def test_the_packs_of_the_day_byte_for_byte(self):
        text = pack("a", self.A) + '# "é", a tab\t and no newline at the end'
        base = self.repo.commit(5, {"data/labels/a.toml": text, "data/labels/SOURCES.md": "x",
                                    "data/labels/sets/s.bin": "x", "data/other.toml": "x"})
        self.repo.commit(1, {"data/labels/a.toml": pack("a", self.B), "data/labels/b.toml": pack("b", self.C)})
        self.assertEqual(pl.assemble(self.repo, base, base), ({"a.toml": text}, [], 0))
        made = json.loads(pl.packs_text({"b.toml": "2", "a.toml": text}))
        self.assertEqual(made, {"format": 1, "packs": [{"file": "a.toml", "text": text}, {"file": "b.toml", "text": "2"}]})

    def test_a_corrected_pack_is_taken_as_it_is_now(self):
        base = self.repo.commit(5, {"data/labels/a.toml": pack("a", self.A, self.B), "data/labels/b.toml": pack("b", self.C),
                                    pl.CORRECTIONS: "# none yet\n"})
        newest = self.repo.commit(1, {"data/labels/a.toml": pack("a", self.A), "data/labels/b.toml": pack("b"),
                                      pl.CORRECTIONS: correction("a")})
        files, corrected, waits = pl.assemble(self.repo, base, newest)
        self.assertEqual((files, corrected, waits), ({"a.toml": pack("a", self.A), "b.toml": pack("b", self.C)}, ["a"], 0))
        # Three days later the base holds the correction itself.
        self.assertEqual(pl.assemble(self.repo, newest, newest)[1], [])
        # Corrected a second time: another day, another entry.
        again = self.repo.commit(0, {pl.CORRECTIONS: correction("a") + correction("a", on="2026-12-27")})
        self.assertEqual(pl.assemble(self.repo, newest, again)[1], ["a"])
        # Twice on one day: two entries that read the same are still two.
        twice = self.repo.commit(0, {pl.CORRECTIONS: correction("a") + correction("a"),
                                     "data/labels/a.toml": pack("a")})
        files, corrected, _ = pl.assemble(self.repo, newest, twice)
        self.assertEqual((files["a.toml"], corrected), (pack("a"), ["a"]))

    def test_a_correction_adds_nothing_before_its_time(self):
        """Named in the corrections, a pack skipped the three days as a whole, whatever else had changed in it."""
        def at(sure, *addresses):
            return pack("a", *addresses).replace('confidence = "high"', f'confidence = "{sure}"')

        old = at("medium", self.A, self.B)
        base = self.repo.commit(5, {"data/labels/a.toml": old})
        for text, left, waits in [
            (at("medium", self.A, self.C), {self.A}, 1),  # one out, another in
            (old.replace('"Example"', '"Another"'), set(), 2),  # called something else
            (at("high", self.A, self.B), set(), 2),  # said with more certainty
            (at("low", self.A, self.B), {self.A, self.B}, 0),  # with less
        ]:
            made, n = pl.only_less(old, text)
            self.assertEqual(({a for _, a in pl.labels_in(made)}, n), (left, waits), text)
        # A pack that is itself new waits whole.
        newest = self.repo.commit(1, {"data/labels/n.toml": pack("n", self.C), pl.CORRECTIONS: correction("n")})
        self.assertEqual(pl.assemble(self.repo, base, newest), ({"a.toml": old}, [], 0))

    def test_every_real_pack_can_be_cut(self):
        """Against itself nothing waits; against a pack with one label less, exactly that one does."""
        for path in sorted(glob.glob(os.path.join(ROOT, "data", "labels", "*.toml"))):
            with open(path, encoding="utf-8") as f:
                text = f.read()
            self.assertEqual(pl.only_less(text, text), (text, 0))
            first = next(iter(pl.labels_in(text)), None)
            if first and len(text) < 200_000:
                less = re.sub(rf'^ *"{re.escape(first[1])}",?\n', "", text, flags=re.M)
                if less != text:
                    made, n = pl.only_less(less, text)
                    self.assertGreaterEqual(n, 1, path)
                    self.assertNotIn(first, pl.labels_in(made), path)

    def test_a_whole_pack_can_be_taken_out(self):
        base = self.repo.commit(5, {"data/labels/a.toml": pack("a", self.A), "data/labels/b.toml": pack("b", self.C)})
        newest = self.repo.commit(1, {"data/labels/b.toml": None, pl.CORRECTIONS: correction("b")})
        self.assertEqual(pl.assemble(self.repo, base, newest), ({"a.toml": pack("a", self.A)}, [], 0))
        wrong = self.repo.commit(0, {pl.CORRECTIONS: correction("c")})
        self.stops("no such pack", pl.assemble, self.repo, base, wrong)

    def test_an_entry_is_whole(self):
        for text in ['[[correction]]\npack = "a"\n', correction("a", why=" "), correction("../a"),
                     correction("a", on="yesterday"), correction("a") + 'who = "me"\n']:
            self.stops("each correction has", pl.read_corrections, text)
        self.assertEqual(pl.read_corrections("# nothing\n"), [])


class Plan(Case):
    def setUp(self):
        super().setUp()
        self.base = self.repo.commit(5, {"data/labels/a.toml": pack("a", Assemble.A)})
        self.newest = self.repo.commit(1, {"data/labels/a.toml": pack("a", Assemble.B)})
        self.runs = [(self.base, 5, True), (self.newest, 1, True)]

    def plan(self, **more):
        return pl.plan(self.out, self.repo, Hub(self.runs, **more), NOW)

    def published(self, app=None):
        text = pl.packs_text({"a.toml": pack("a", Assemble.A)})
        description = {"file": "labels-20261226-091700.json.gz", "app": app}
        return {"labels.json": json.dumps({"signed": json.dumps(description)}).encode(),
                "labels-20261226-091700.json.gz": pl.packed(text)}

    def test_the_first_one(self):
        self.assertTrue(self.plan())
        made = json.loads(pl.read(self.out, "plan.json"))
        self.assertEqual((made["base"], made["newest"], made["app"], made["may_go"]), (self.base, self.newest, None, []))
        self.assertEqual(gzip.decompress(pl.read(self.out, "packs.json.gz")), pl.packs_text({"a.toml": pack("a", Assemble.A)}))
        self.assertIn("new=true", self.said("GITHUB_OUTPUT"))
        self.assertIn("Labels of 2026-12-22", self.said())
        self.assertFalse(os.path.exists(os.path.join(self.out, "last.json.gz")))

    def test_nothing_goes_out_where_nothing_changed(self):
        self.assertFalse(self.plan(published=self.published()))
        self.assertIn("new=false", self.said("GITHUB_OUTPUT"))

    def test_a_new_version_is_news_of_its_own(self):
        app = {"version": "0.1.0", "published": "2026-12-20"}
        versions = {"releases": [release("v0.1.0")], "tags": {"v0.1.0": self.base}}
        self.assertTrue(self.plan(published=self.published(), **versions))
        self.assertEqual(json.loads(pl.read(self.out, "plan.json"))["app"], app)
        self.assertFalse(self.plan(published=self.published(app), **versions))

    def test_changed_labels_go_out(self):
        self.runs.append((self.newest, 3.5, True))
        self.assertTrue(self.plan(published=self.published()))

    def test_a_description_that_went_missing_is_made_again(self):
        """Its file is still what the next one is compared with."""
        published = self.published()
        del published["labels.json"]
        published["labels-20261225-000000.json.gz"] = b"an older one"
        self.assertTrue(self.plan(published=published))
        self.assertEqual(pl.read(self.out, "last.json.gz"), published["labels-20261226-091700.json.gz"])


class Guard(Case):
    def holds(self, labels, packs, passed_over=()):
        return {"labels": labels, "packs": list(packs), "passed_over": list(passed_over)}

    def test_what_stops_a_file(self):
        last = self.holds(1000, "abc")

        def why(new, may_go=(), allow=False, before=last):
            return pl.guard(new, before, may_go, allow)

        self.assertIsNone(why(self.holds(1000, "abc")))
        self.assertIsNone(why(self.holds(750, "abcd")))
        self.assertIn("lists 749 addresses", why(self.holds(749, "abc")))
        self.assertIsNone(why(self.holds(749, "abc"), allow=True))
        self.assertIn("are gone", why(self.holds(1000, "ab")))
        self.assertIn(": c", why(self.holds(1000, "ab"), allow=True))
        self.assertIsNone(pl.guard(self.holds(1000, "ab"), last, (), False, True))
        self.assertIsNone(why(self.holds(1000, "ab"), may_go=["c"]))
        self.assertIsNone(why(self.holds(1, "z"), before=None))

    def test_a_pack_the_program_cannot_read_stops_it(self):
        unread = {"file": "a.toml", "other_sets": False, "why": "unknown field"}
        self.assertIn("a.toml: unknown field", pl.guard(self.holds(1000, "abc", [unread]), None, [], True))
        # Its address set changed since: the program keeps its own pack, as it should.
        self.assertIsNone(pl.guard(self.holds(1000, "abc", [{**unread, "other_sets": True}]), None, [], False))


class Check(Case):
    PROGRAM = """#!/usr/bin/env python3
import gzip, json, sys
if sys.argv[1] == "count":
    packs = json.loads(gzip.open(sys.argv[2]).read())["packs"]
    print(json.dumps({"labels": 7, "packs": [p["file"] for p in packs], "passed_over": []}))
else:
    signed = json.loads(json.load(open(sys.argv[2] + "/labels.json"))["signed"])
    if len(sys.argv[3]) != 64: sys.exit("no key")
    print(json.dumps({"labels": LABELS, "commit": signed["commit"]}))
"""

    def program(self, labels="signed['labels']"):
        path = os.path.join(self.out, "program")
        with open(path, "w", encoding="utf-8") as f:
            f.write(self.PROGRAM.replace("LABELS", labels))
        os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)
        return path

    def setUp(self):
        super().setUp()
        base = self.repo.commit(5, {"data/labels/a.toml": pack("a", Assemble.A)})
        pl.plan(self.out, self.repo, Hub([(base, 5, True)]), NOW)

    def test_the_program_reads_it_first(self):
        pl.check(self.out, self.program(), False, False, NOW)
        handed_on = [line for line in self.said("GITHUB_OUTPUT").splitlines() if line.startswith("plan=")]
        self.assertEqual(json.loads(handed_on[-1].removeprefix("plan="))["labels"], 7)

    def test_a_program_that_says_no_stops_it(self):
        self.stops("something else", pl.check, self.out, self.program("8"), False, False, NOW)
        self.stops("does not read", pl.check, self.out, self.program("sys.exit('no')"), False, False, NOW)


class Sign(Case):
    def setUp(self):
        super().setUp()
        self.base = self.repo.commit(5, {"data/labels/a.toml": pack("a", Assemble.A), "data/labels/b.toml": pack("b", Assemble.B, Assemble.C)})
        self.newest = self.repo.commit(1, {"data/labels/b.toml": pack("b", Assemble.B), pl.CORRECTIONS: correction("b")})
        files, _, _ = pl.assemble(self.repo, self.base, self.newest)
        self.made = {"base": self.base, "newest": self.newest, "digest": pl.digest(pl.packs_text(files)),
                     "app": {"version": "0.1.0", "published": "2026-12-20"}, "labels": 2, "may_go": ["b"]}
        self.key = pl.Key(PASSWORD)

    def sign(self, passwords=(PASSWORD,), trusted=None, **changed):
        trusted = [self.key.public] if trusted is None else trusted
        pl.sign(self.out, {**self.made, **changed}, list(passwords), self.repo, trusted, NOW)

    def test_the_file_and_its_description(self):
        self.sign()
        self.assertIn("signed=true", self.said("GITHUB_OUTPUT"))
        envelope = json.loads(pl.read(self.out, "labels.json"))
        d = json.loads(envelope["signed"])
        data = pl.read(self.out, "labels-20261227-091700.json.gz")
        self.assertEqual(d, {
            "for": "chaintrail-labels", "format": 1, "edition": int(NOW.timestamp()),
            "labels_of": int((NOW - datetime.timedelta(days=5)).timestamp()), "commit": self.base,
            "corrected": {"commit": self.newest, "packs": ["b"]}, "file": "labels-20261227-091700.json.gz",
            "bytes": len(data), "sha256": pl.digest(data), "packs": 2, "labels": 2, "app": self.made["app"],
        })
        text = json.loads(gzip.decompress(data))["packs"][1]["text"]
        self.assertIn(Assemble.B, text)
        self.assertNotIn(Assemble.C, text)
        self.assertEqual(envelope["signatures"], [self.key.sign(envelope["signed"].encode())])
        self.assertEqual(len(base64.b64decode(envelope["signatures"][0])), 64)

    def test_two_keys_while_one_is_changed(self):
        self.sign([PASSWORD, OTHER])
        self.assertEqual(len(json.loads(pl.read(self.out, "labels.json"))["signatures"]), 2)

    def test_nothing_before_there_is_a_key_the_app_knows(self):
        self.sign([])
        self.assertIn("no password yet", self.said())
        self.sign(trusted=[])
        self.assertIn(self.key.public, self.said())
        self.assertIn("PUBLIC_KEYS", self.said())
        self.assertNotIn("signed=true", self.said("GITHUB_OUTPUT"))
        self.assertFalse(os.path.exists(os.path.join(self.out, "labels.json")))
        # A key no copy knows, where one is known: the password was changed, and somebody has to look.
        self.stops("not in", self.sign, [OTHER])

    def test_only_what_was_checked_and_only_from_main(self):
        self.stops("not the ones that were checked", self.sign, digest="0" * 64)
        elsewhere = self.repo.commit(0, {"data/labels/a.toml": pack("a")}, side=True)
        self.stops("main has been at", self.sign, base=elsewhere)
        self.stops("main has been at", self.sign, newest="0" * 40)

    def test_the_password(self):
        for weak in ["short", "x" * 60, "abc" * 20]:
            self.stops("random characters", pl.Key, weak)
        # As pasted, with a line break at its end.
        self.assertEqual(pl.Key(PASSWORD + "\n").public, self.key.public)
        self.assertNotEqual(pl.Key(OTHER).public, self.key.public)


class Publish(Case):
    def setUp(self):
        super().setUp()
        text = pl.packs_text({"a.toml": pack("a", Assemble.A)})
        made = {"base": "1" * 40, "newest": "2" * 40, "app": None, "labels": 1}
        pl.write_files(self.out, made, text, [], 1_798_070_400, int(NOW.timestamp()), [pl.Key(PASSWORD)])
        self.calls = []

    def publish(self, hub, fetched=None):
        def release(*args):
            self.calls.append(args[:3])
            if args[0] == "create":
                hub.assets = {}
            if args[0] == "upload":
                hub.assets[os.path.basename(args[2])] = pl.read(self.out, os.path.basename(args[2]))
            if args[0] == "delete-asset":
                del hub.assets[args[2]]

        pl.publish(self.out, hub, lambda _repo, name: (fetched or hub.assets)[name], release)

    def test_the_first_one_makes_the_release(self):
        hub = Hub()
        self.publish(hub)
        self.assertEqual([c[0] for c in self.calls], ["create", "upload", "upload", "edit"])
        # The file before the description that names it.
        self.assertEqual(list(hub.assets), ["labels-20261227-091700.json.gz", "labels.json"])
        notes = pl.read(self.out, "notes.md").decode()
        self.assertIn("not a version of the program", notes)
        self.assertIn("Labels of 2026-12-24: 1 addresses in 1 packs", notes)

    def test_older_files_go_after_a_while(self):
        old = {f"labels-202612{d:02}-091700.json.gz": b"old" for d in range(10, 20)}
        hub = Hub(published={**old, "labels.json": b"old", "something-else.txt": b"kept"})
        self.publish(hub)
        self.assertEqual(sorted(hub.assets), [
            "labels-20261216-091700.json.gz", "labels-20261217-091700.json.gz", "labels-20261218-091700.json.gz",
            "labels-20261219-091700.json.gz", "labels-20261227-091700.json.gz", "labels.json", "something-else.txt"])
        self.assertNotIn("create", [c[0] for c in self.calls])

    def test_what_is_handed_out_is_looked_at(self):
        wrong = {"labels.json": b"old", "labels-20261227-091700.json.gz": b"old"}
        self.stops("not what was published", self.publish, Hub(published={}), wrong)


class ThisRepository(Case):
    """What the tool relies on in this checkout."""

    def test_the_corrections_can_be_read(self):
        with open(os.path.join(ROOT, pl.CORRECTIONS), encoding="utf-8") as f:
            pl.read_corrections(f.read())

    def test_the_keys_the_app_trusts_are_found(self):
        with open(os.path.join(ROOT, pl.TRUSTED_KEYS), encoding="utf-8") as f:
            source = f.read()
        pl.trusted_keys(source)
        one = source.replace("const PUBLIC_KEYS: &[&str] = &[", f'const PUBLIC_KEYS: &[&str] = &[\n    "{"0a" * 32}",', 1)
        self.assertIn("0a" * 32, pl.trusted_keys(one))
        self.stops("no longer says", pl.trusted_keys, "nothing here")

    def test_a_pack_is_named_by_its_id(self):
        for name in os.listdir(os.path.join(ROOT, pl.PACKS)):
            if name.endswith(".toml"):
                with open(os.path.join(ROOT, pl.PACKS, name), encoding="utf-8") as f:
                    self.assertIn(f'\nid = "{name.removesuffix(".toml")}"\n', f.read(), name)

    def test_the_file_the_rust_test_reads_is_what_this_makes(self):
        """The same key, signature and packs: a change here that installed copies would not follow shows."""
        key = pl.Key(PASSWORD)
        if os.environ.get("CT_WRITE_LABEL_FIXTURE"):
            os.makedirs(FIXTURE, exist_ok=True)
            made = {"base": "0123456789abcdef0123456789abcdef01234567", "labels": 1,
                    "newest": "89abcdef0123456789abcdef0123456789abcdef",
                    "app": {"version": "0.1.0", "published": "2027-01-10"}}
            text = pl.packs_text({"example.toml": pack("example", Assemble.A)})
            pl.write_files(FIXTURE, made, text, ["example"], 1_798_070_400, 1_798_329_600, [key])
            pl.write(FIXTURE, "key.txt", (key.public + "\n").encode())
        envelope = json.loads(pl.read(FIXTURE, "labels.json"))
        d = json.loads(envelope["signed"])
        self.assertEqual(pl.read(FIXTURE, "key.txt").decode().strip(), key.public)
        self.assertEqual(envelope["signatures"], [key.sign(envelope["signed"].encode())])
        self.assertEqual(d["file"], pl.file_name(d["edition"]))
        self.assertEqual(gzip.decompress(pl.read(FIXTURE, d["file"])), pl.packs_text({"example.toml": pack("example", Assemble.A)}))


if __name__ == "__main__":
    unittest.main()
