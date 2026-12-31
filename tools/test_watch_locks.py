#!/usr/bin/env python3
"""Tests of tools/watch_locks.py, without a request. Run: python3 -B tools/test_watch_locks.py"""

import base64
import contextlib
import copy
import datetime
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import watch_locks as locks

NOW = datetime.datetime(2026, 12, 24, 14, 11, tzinfo=datetime.timezone.utc)
TOP = ["on:", "  push:", "permissions:", "  contents: read", "jobs:"]
PIN = "0123456789abcdef0123456789abcdef01234567"


def rights(*lines, top=TOP):
    return locks.rights_of("\n".join([*top, *lines]))


def packed(text):
    return {"content": base64.b64encode(text.encode()).decode()}


class Rights(unittest.TestCase):
    def test_every_file_of_ours_can_be_read_and_does_nothing_loose(self):
        files = locks.files_of(locks.ROOT)
        self.assertGreater(len(files), 14)
        self.assertIn(".github/actions/rust/action.yml", files)
        for path, text in files.items():
            for job in re.split(r"(?m)^  (?=[\w-]+:$)", text):
                if set(re.findall(r"secrets\.(\w+)", job)) - {"GITHUB_TOKEN"}:
                    self.assertRegex(job, r"\n    environment:\n      name: (keys|labels)\n", f"{path}: {job[:40]}")
            said = locks.rights_of(text)
            self.assertEqual([one for one in said["unclear"] if one.startswith("line ")], [], path)
            self.assertEqual(said["loose"], [], path)

    def test_the_list_says_what_each_workflow_may_do(self):
        wanted = locks.lines_to_change(locks.files_of(locks.ROOT), locks.read_list()["workflows"])
        if wanted:
            self.fail("\n\ntools/locks.json does not say what the workflows may do. If their rights are as wanted, "
                      "change it under \"workflows\", or run: python3 -B tools/watch_locks.py accept workflows\n"
                      + "\n".join(wanted))

    def test_what_a_plain_file_may_do(self):
        said = locks.rights_of(f"""name: Example
on:
  # Every night.
  schedule:
    - cron: "3 4 * * *" # 04:03 UTC
  push: # and after a merge
    branches: [main]
  workflow_dispatch:
permissions:
  contents: read
jobs:
  a:
    permissions:
      issues: write # the notice

      # and the runs
      actions: write
      checks: none
    steps:
      - uses: actions/checkout@{PIN} # v7
      - uses: ./.github/actions/rust
      - run: |
          echo "a: b" 'c
        env:
          KEY: ${{{{ secrets.CT_ONE }}}}
          TOKEN: ${{{{ secrets.GITHUB_TOKEN }}}}
          TWO: ${{{{ secrets.ct_two || secrets.CT_ONE }}}}
  b:
    permissions: {{}}
    uses: ./.github/workflows/build.yml
  c:
    permissions: read-all
""")
        self.assertEqual(said, {
            "starts": ["push", "schedule", "workflow_dispatch"], "write": ["actions", "issues"],
            "secrets": ["CT_ONE", "CT_TWO"], "unclear": [], "loose": [],
        })
        self.assertEqual(locks.in_words(said), "starts on push, schedule, workflow_dispatch; it may write actions, "
                         "issues; it reads the secrets CT_ONE, CT_TWO")

    def test_rights_in_any_other_form_are_said(self):
        for line in (
            "permissions: write-all", "    permissions: write-all", "    permissions: *all", "    permissions: &all",
            '    "permissions": {}', "    'permissions': {}", "    permissions : {}", "    permissions:\t{}",
            "    permissions: { contents: write }", "    Permissions:", "    ? permissions", "    ?",
            '    "\\x70ermissions": write-all', '    "\\u0070ermissions": write-all',
            "    job: { permissions: write-all }", "    a: {? permissions : write-all}",
            "    name: &word permissions", "    *word : write-all", "    <<: *all", "    !!str permissions: {}",
        ):
            self.assertTrue(rights(line)["unclear"], line)
        for scope in ("contents: Write", "contents: &a write", '"contents": write', "contents:", "contents:  write",
                      "contents: ${{ 'write' }}", "write-all"):
            self.assertTrue(rights("    permissions:", f"      {scope}")["unclear"], scope)
        # What follows less far in is not a scope any more.
        self.assertEqual(rights("    permissions:", "      issues: write", "    name: contents")["write"], ["issues"])

    def test_a_file_without_plain_rights_or_starts_at_its_top_is_said(self):
        self.assertEqual(rights(top=TOP[:2])["unclear"],
                         ["no `permissions:` at the top, so a setting decides that no job can read"])
        self.assertEqual(rights("    permissions: {}", top=TOP[:2])["unclear"], rights(top=TOP[:2])["unclear"])
        self.assertEqual(rights(top=TOP[2:])["unclear"], ["no `on:` at the top"])
        for start in (["on: push"], ["on: [push, issues]"], ['"on":', "  push:"], ["on:", "  - push"],
                      ["on:", '  "push":'], ["on:", "    push:", "  issues:"]):
            self.assertTrue(rights(top=[*start, *TOP[2:]])["unclear"], start)

    def test_a_right_that_is_only_words_of_a_longer_value_does_not_count(self):
        # Each would make the line `permissions: {}` part of a value, and leave the rights to the settings.
        for before, after in (
            ('name: "a', 'b"'), ("name: 'a", "b'"), ("env: {A: b,", "}"), ("env: { A: b,", "}"), ("list: [a,", "]"),
            ("name: >2", "  b"), ("---", ""), ("...", ""), ("%YAML 1.1", ""),
        ):
            said = rights(before, "permissions: {}", after, top=TOP[:2])
            self.assertTrue(said["unclear"], before)
        self.assertTrue(rights("    name: a" + "b" * 1000)["unclear"])
        # A text that ends is a plain form, and what stands in it is not read as one.
        self.assertEqual(rights("    run: |", "      a: {", "      'b", "    name: c")["unclear"], [])
        self.assertEqual(rights("    - run: |", "      a: {")["unclear"], ["line 7: a: {"])

    def test_secrets(self):
        for line, names in (
            ("    a: ${{ secrets.ONE }}", ["ONE"]), ("    a: ${{secrets.one}} ${{ SECRETS.TWO }}", ["ONE", "TWO"]),
            ("    # ${{ secrets.ONE }}", []), ("    a: the secrets of this repository", []),
            ("    a: ${{ secrets.GITHUB_TOKEN }}", []), ("    a: no_secrets_here", []),
        ):
            said = rights(line)
            self.assertEqual((said["secrets"], said["unclear"]), (names, []), line)
        # GitHub fills it in there as well.
        self.assertEqual(rights("    run: |", "      # ${{ secrets.ONE }}")["secrets"], ["ONE"])
        for line in ("    a: ${{ secrets['ONE'] }}", "    a: ${{ toJSON(secrets) }}", "    secrets: inherit",
                     "    a: ${{ secrets }}", "    a: ${{ secrets", "    a: ${{ secrets == b }}", "    secrets:"):
            self.assertTrue(rights(line)["unclear"], line)

    def test_code_that_is_not_pinned(self):
        for line in (f"      - uses: a/b@{PIN}", f"    uses: a/b/c.d/e@{PIN} # v1",
                     "      - uses: ./.github/actions/rust", "    uses: ./.github/workflows/test-build.yml"):
            self.assertEqual(rights(line)["loose"], [], line)
        for line in ("      - uses: a/b@v1", f"      - uses: a/b@{PIN[:-1]}", f"      - uses: a/b@{PIN}0",
                     "    uses: a/b", "      - uses: docker://alpine:3", "      - uses: ./tools",
                     "      - uses: ./.github/actions/../x",
                     f'      - "uses": a/b@{PIN}', f"      - uses : a/b@{PIN}", "      - { uses: a/b@v1 }"):
            self.assertEqual(rights(line)["loose"], [f"line 6: {line.strip()}"], line)

    def test_a_start_that_strangers_can_cause(self):
        for event in ("pull_request_target", "issue_comment", "issues", "discussion", "discussion_comment", "fork",
                      "watch", "gollum"):
            said = locks.rights_of("\n".join(["on:", "  push:", f"  {event}:", "    types: [created]", *TOP[2:]]))
            self.assertEqual(said["loose"], [f"starts on {event}"])
            self.assertEqual(said["starts"], sorted(["push", event]))
        # The right to write issues is no start.
        self.assertEqual(rights("    permissions:", "      issues: write")["loose"], [])

    def test_words_of_others_in_a_script(self):
        for inside in (
            "github.event.issue.title", "github.event.comment.body", "github.event.pull_request.head.ref",
            "github.head_ref", "github.ref_name", "github.actor", "github['event']['issue']['title']",
            "format('{0}', github.event.issue.body)", "toJSON(github)", "inputs.text", "github.event.inputs.text",
            "env.TITLE", "GitHub.Event.issue.title", "github.shared",
        ):
            for lines in ([f"      - run: echo ${{{{ {inside} }}}}"], [f"        run: echo ${{{{{inside}}}}}"],
                          ["      - run: |", "          # fine", f"          echo '${{{{ {inside} }}}}'"],
                          ["        run: >-", f"          echo ${{{{ github.sha }}}} ${{{{ {inside} }}}}"],
                          ["      - run: |", f"          # ${{{{ {inside} }}}}"],
                          ["          script: |", f"            const a = `${{{{ {inside} }}}}`"],
                          ["        run: |", f"          echo ${{{{ {inside}"]):
                self.assertEqual(rights(*lines)["loose"], [f"line {5 + len(lines)}: {lines[-1].strip()}"], lines)
            # Through the environment they are only words, and where no shell runs they do nothing.
            for lines in ([f"          TITLE: ${{{{ {inside} }}}}"], [f"    if: {inside} == 'a'"],
                          ["          path: |", f"            ${{{{ {inside} }}}}/a"],
                          ["      - run: |", "          echo a", f"        name: ${{{{ {inside} }}}}"],
                          ["      - run: |", f"          echo {inside} # ${{TITLE}}"]):
                self.assertEqual(rights(*lines)["loose"], [], lines)
        for fine in ("github.sha", "github.run_id", "matrix.name", "steps.a.outputs.b", "needs.a.outputs.b",
                     "runner.temp", "github.repository"):
            self.assertEqual(rights(f"      - run: echo ${{{{ {fine} }}}}")["loose"], [], fine)

    def test_a_line_break_of_any_kind_is_one(self):
        said = locks.rights_of("\r".join([*TOP, "permissions: write-all"]))
        self.assertEqual(said["unclear"], ["line 6: permissions: write-all"])
        self.assertEqual(said["starts"], ["push"])

    def test_a_long_line_is_not_repeated(self):
        said = rights("      - uses: " + "a" * 100)
        self.assertEqual(said["loose"], [f"line 6: - uses: {'a' * 92} …"])
        self.assertEqual(rights("      - uses: " + "a" * 92)["loose"], [f"line 6: - uses: {'a' * 92}"])


class OnMain(unittest.TestCase):
    TEXT = "\n".join([*TOP, "  a:", "    permissions:", "      issues: write"])
    LINE = {"secrets": [], "starts": ["push"], "write": ["issues"]}

    def files(self, files):
        return {f".github/{name}": text for name, text in files.items()}

    def look(self, files, listed):
        found, notes = locks.look_at_workflows(self.files(files), listed)
        self.assertEqual(notes, [])
        return found

    def test_what_is_listed_is_silent(self):
        self.assertEqual(self.look({"workflows/a.yml": self.TEXT}, {"a.yml": self.LINE}), [])
        self.assertEqual(self.look({"actions/x/action.yml": "runs:\n  using: composite"}, {}), [])
        files = locks.files_of(locks.ROOT)
        self.assertEqual(locks.look_at_workflows(files, locks.read_list()["workflows"])[0], [])

    def test_what_is_not_listed_is_said(self):
        self.assertEqual(self.look({"workflows/a.yml": self.TEXT}, {}), [
            "**A workflow that nobody listed is on `main`:** `a.yml` starts on push; it may write issues.",
        ])
        other = {**self.LINE, "write": [], "secrets": ["ONE"]}
        self.assertEqual(self.look({"workflows/a.yml": self.TEXT}, {"a.yml": other}), [
            "**The workflow `a.yml` has other rights than listed:** it starts on push; it may write issues. "
            "Listed: it starts on push; it reads the secrets ONE.",
        ])
        for kind in locks.RIGHTS:
            self.assertEqual(len(self.look({"workflows/a.yml": self.TEXT}, {"a.yml": {**self.LINE, kind: ["x"]}})), 1)
        self.assertEqual(self.look({}, {"a.yml": self.LINE}), [
            "**The workflow `a.yml` is listed and no longer on `main`.**",
        ])

    def test_a_workflow_that_another_pull_request_brings(self):
        coming = {"a.yml": {"coming": "ADR-0130", **self.LINE}}
        there = self.files({"workflows/a.yml": self.TEXT})
        self.assertEqual(locks.look_at_workflows({}, coming), ([], ["`a.yml` (ADR-0130) is listed and still to come"]))
        self.assertEqual(locks.look_at_workflows(there, coming), (
            [], ["`a.yml` (ADR-0130) is on `main` now: its `coming` mark in the list can go"]))
        # Neither order of the two merges fails a check, unless it came with other rights.
        self.assertEqual(locks.lines_to_change({}, coming), [])
        self.assertEqual(locks.lines_to_change(there, coming), [])
        coming["a.yml"]["write"] = []
        self.assertEqual(len(locks.look_at_workflows(there, coming)[0]), 1)
        self.assertEqual(len(locks.lines_to_change(there, coming)), 1)

    def test_a_missing_line_is_named(self):
        there = self.files({"workflows/a.yml": self.TEXT, "workflows/b.yml": self.TEXT, "actions/c/action.yml": ""})
        line = '"a.yml": {"secrets": [], "starts": ["push"], "write": ["issues"]}'
        self.assertEqual(locks.lines_to_change(there, {"b.yml": self.LINE}), [f"A line is missing: {line}"])
        self.assertEqual(locks.lines_to_change(there, {"a.yml": {**self.LINE, "write": []}, "b.yml": self.LINE,
                                                       "gone.yml": self.LINE}), [
            f"A line is out of date, it must be: {line}",
            'The line of "gone.yml" must go: there is no such workflow',
        ])
        # The line can be put in as it is printed.
        self.assertEqual(json.loads("{" + line + "}"), {"a.yml": self.LINE})

    def test_what_nobody_may_do_is_said_of_a_listed_one_too(self):
        text = self.TEXT + "\n    steps:\n      - uses: a/`b`@v1\n    name: *x"
        loose = ("does what no workflow here should: code that is not pinned, a start for strangers with our rights, "
                 "or words of others in a script")
        self.assertEqual(self.look({"workflows/a.yml": text, "actions/x/action.yml": "    uses: a/b@v2"},
                                   {"a.yml": self.LINE}), [
            f"**`.github/actions/x/action.yml` {loose}:** `line 1: uses: a/b@v2`.",
            "**`.github/workflows/a.yml` may do more than the watch can tell:** `line 11: name: *x`.",
            f"**`.github/workflows/a.yml` {loose}:** `line 10: - uses: a/ b @v1`.",
        ])

    def test_a_long_list_is_cut_and_says_so(self):
        self.assertEqual(locks.details([str(i) for i in range(8)]), "; ".join(f"`{i}`" for i in range(8)))
        self.assertEqual(locks.details([str(i) for i in range(10)]),
                         "; ".join(f"`{i}`" for i in range(8)) + "; and 2 more")
        rights = {"starts": ["push"], "write": ["x" * 99], "secrets": [f"S{i}" for i in range(10)]}
        self.assertEqual(locks.in_words(rights), f"starts on push; it may write {'x' * 60}; it reads the secrets "
                         "S0, S1, S2, S3, S4, S5, S6, S7, and 2 more")

    def test_only_what_lies_in_the_folder_itself_is_a_workflow(self):
        ours = [".github/workflows/a.yml", ".github/workflows/b.yaml", ".github/actions/x/y/action.yml"]
        with tempfile.TemporaryDirectory() as root:
            for path in (*ours, ".github/workflows/z/a.yml", ".github/workflows/README.md", ".github/a.yml"):
                os.makedirs(os.path.dirname(os.path.join(root, path)), exist_ok=True)
                with open(os.path.join(root, path), "w", encoding="utf-8") as file:
                    file.write(path)
            self.assertEqual(locks.files_of(root), {path: path for path in ours})


class Branches(unittest.TestCase):
    """On a repository of git's own, which `look_at_branches` reads as it reads GitHub's."""

    READS = "\n".join(TOP)
    WRITES = READS + "\n  a:\n    permissions:\n      contents: write\n"
    SECRET = READS + "\n  a:\n    env:\n      KEY: ${{ secrets.KEY }}\n"

    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.folder.cleanup)
        cls.at = os.path.join(cls.folder.name, "o", "r")
        os.makedirs(os.path.join(cls.at, ".github", "workflows"))
        cls.git("init", "--quiet", "--initial-branch=main")
        # As GitHub does.
        cls.git("config", "uploadpack.allowAnySHA1InWant", "true")
        cls.git("config", "uploadpack.allowFilter", "true")
        cls.old = cls.commit(a=cls.WRITES + "# old")
        cls.main = cls.commit(a=cls.WRITES, b=cls.READS, **{"label-take": cls.SECRET})
        cls.git("checkout", "--quiet", "-b", "side")
        cls.reads = cls.commit(b=cls.READS + "\n# changed")
        cls.writes = cls.commit(b=cls.WRITES)
        cls.secret = cls.commit(b=cls.SECRET)
        cls.changed = cls.commit(**{"label-take": cls.SECRET + "\n# changed"})
        cls.git("checkout", "--quiet", "main")
        # Gone from every branch, as after a push by force.
        cls.git("branch", "--quiet", "-D", "side")

    @classmethod
    def git(cls, *words):
        return subprocess.run(["git", "-C", cls.at, "-c", "user.name=a", "-c", "user.email=a@example.org", *words],
                              check=True, capture_output=True, encoding="utf-8").stdout.strip()

    @classmethod
    def commit(cls, **files):
        for name, text in files.items():
            with open(os.path.join(cls.at, ".github", "workflows", f"{name}.yml"), "w", encoding="utf-8") as file:
                file.write(text)
        cls.git("add", ".")
        cls.git("commit", "--quiet", "-m", "x")
        return cls.git("rev-parse", "HEAD")

    def run_of(self, commit, branch="side", name="b", day=24, repo="o/r", path=None):
        return {"path": path or f".github/workflows/{name}.yml", "head_sha": commit, "head_branch": branch,
                "created_at": f"2026-12-{day}T01:00:00Z", "html_url": f"https://example.org/{day}",
                "head_repository": repo and {"full_name": repo}}

    def look(self, *runs, since="2026-01-01", notes=()):
        """What the owner is told. The notes must be `notes`."""
        found, noted = self.both(*runs, since=since)
        self.assertEqual(noted, list(notes))
        return found

    def both(self, *runs, since="2026-01-01"):
        def every(path, key):
            self.assertEqual(key, "workflow_runs")
            day = re.fullmatch(r"repos/o/r/actions/runs\?created=(\d{4}-\d\d-\d\d)", path)[1]
            self.days.append(day)
            return [run for run in runs if run["created_at"][:10] == day]

        def gh(path):
            name = re.fullmatch(r"repos/o/r/git/blobs/([0-9a-f]{40})", path)[1]
            self.asked.append(name)
            return packed(self.git("cat-file", "blob", name))

        self.days, self.asked = [], []
        with (mock.patch.object(locks, "GITHUB", f"file://{self.folder.name}"), mock.patch.object(locks, "gh", gh),
              mock.patch.object(locks, "every", every)):
            return locks.look_at_branches("o/r", NOW, since)

    def said(self, branch, day, name="b", can="reads the secrets KEY"):
        return (f"**A workflow with rights of its own ran from the branch `{branch}`** on 2026-12-{day}: `{name}.yml` "
                f"starts on push; it {can}. [The run](https://example.org/{day}).")

    def test_a_delivery_of_labels_is_no_news_while_its_job_is_that_of_main(self):
        def told(commit, branch, name="label-take"):
            return len(self.look(self.run_of(commit, branch, name)))

        self.assertEqual(told(self.secret, "labels/incoming"), 0)
        self.assertEqual(told(self.changed, "labels/incoming"), 1)
        self.assertEqual(told(self.secret, "labels/other"), 1)
        self.assertEqual(told(self.secret, "labels/incoming", "b"), 1)

    def test_a_run_with_rights_from_a_branch_is_said_once(self):
        found = self.look(self.run_of(self.secret, day=23), self.run_of(self.secret, day=22),
                          self.run_of(self.secret, day=24, branch="other"))
        self.assertEqual(found, [self.said("other", 24), self.said("side", 23)])
        self.assertEqual(self.days, ["2026-12-24", "2026-12-23", "2026-12-22", "2026-12-21"])
        self.assertEqual(len(self.asked), 1)

    def test_a_newer_run_without_rights_does_not_hide_an_older_one(self):
        found = self.look(self.run_of(self.reads, day=24), self.run_of(self.secret, day=23))
        self.assertEqual(found, [self.said("side", 23)])

    def test_the_text_of_main_can_do_other_things_on_a_branch(self):
        # It runs the tools of that branch.
        self.assertEqual(self.look(self.run_of(self.reads, name="a"), notes=[
            self.said("side", 24, "a", "may write contents")]), [])

    def test_a_run_that_can_only_write_is_a_note(self):
        note = self.said("side", 24, can="may write contents")
        self.assertEqual(self.look(self.run_of(self.writes), notes=[note]), [])

    def test_runs_before_the_first_day_do_not_count(self):
        runs = [self.run_of(self.secret, day=22), self.run_of(self.secret, day=24, branch="other")]
        self.assertEqual(self.look(*runs, since="2026-12-23"), [self.said("other", 24)])
        self.assertEqual(self.days, ["2026-12-24", "2026-12-23"])

    def test_mains_own_runs_are_silent(self):
        self.assertEqual(self.look(self.run_of(self.main, "main", "a"), self.run_of(self.old, "main", "a", day=22),
                                   self.run_of(self.main, "new-branch", "a")), [])
        self.assertEqual(self.asked, [])

    def test_a_tag_called_main_is_not_main(self):
        self.assertEqual(self.look(self.run_of(self.secret, "main")), [self.said("main", 24)])

    def test_a_branchs_name_is_only_words(self):
        found = self.look(self.run_of(self.secret, "a`](https://example.org)\u202e" + "b" * 100))
        self.assertIn(f"from the branch `a ](https://example.org) {'b' * 55} …`** on ", found[0])

    def test_who_has_no_rights_is_silent(self):
        self.assertEqual(self.look(
            self.run_of(self.reads), self.run_of(self.writes, repo="stranger/r"), self.run_of(self.writes, repo=None),
            self.run_of(self.writes, path="dynamic/dependabot/dependabot-updates"),
            self.run_of(self.reads, name="gone"),
        ), [])
        self.assertEqual(self.look(), [])

    def test_more_runs_than_github_shows_are_said(self):
        found = self.look(*[self.run_of(self.main, "main", "a")] * locks.MOST_RUNS)
        self.assertEqual(found, ["**On 2026-12-24 so many workflows ran that GitHub does not show them all:** the runs "
                                 "from branches could not all be looked at."])
        self.assertEqual(self.look(*[self.run_of(self.main, "main", "a")] * (locks.MOST_RUNS - 1)), [])

    def test_a_commit_that_is_not_there_fails_the_look(self):
        with self.assertRaisesRegex(SystemExit, "::error::git fetch: "):
            self.look(self.run_of(PIN))


class Rules(unittest.TestCase):
    def setUp(self):
        self.listed = locks.read_list()
        self.number = "30072852"
        self.rule = self.listed["rules"][self.number]

    def answer(self, rule, number):
        """A listed rule as GitHub answers it to a token that can only read."""
        return {
            "id": int(number), "name": rule["name"], "target": rule["target"], "enforcement": rule["enforcement"],
            "conditions": rule["conditions"], "updated_at": rule["changed"],
            "rules": [{"type": kind} if one is True else {"type": kind, "parameters": one}
                      for kind, one in rule["rules"].items()],
        }

    def look(self, rules=None, repository=None):
        there = {number: self.answer(rule, number) for number, rule in (rules or self.listed["rules"]).items()}

        def gh(path):
            if path == "repos/o/r":
                return {**(repository or self.listed["repository"]), "id": 5}
            return there[path.removeprefix("repos/o/r/rulesets/")]

        with mock.patch.object(locks, "gh", gh), mock.patch.object(locks, "every", return_value=list(there.values())):
            return locks.look_at_rules("o/r", self.listed)

    def test_the_list_itself_is_a_lock(self):
        """Whoever loosens the rules in the list has to loosen them here as well."""
        self.assertEqual(self.listed["repository"], {"archived": False, "default_branch": "main", "homepage": None,
                                                     "visibility": "public"})
        self.assertEqual(self.rule["enforcement"], "active")
        self.assertEqual(self.rule["bypass_actors"], [])
        self.assertEqual(self.rule["target"], "branch")
        self.assertEqual(self.rule["conditions"], {"ref_name": {"exclude": [], "include": ["~DEFAULT_BRANCH"]}})
        rules = self.rule["rules"]
        self.assertIn("pull_request", rules)
        self.assertIs(rules["deletion"], True)
        self.assertIs(rules["non_fast_forward"], True)
        names = {one["context"] for one in rules["required_status_checks"]["required_status_checks"]}
        self.assertGreaterEqual(len(names), 6)
        # Each is a job of these workflows, or nobody could merge anything.
        jobs = "".join(locks.files_of(locks.ROOT)[f".github/workflows/{name}.yml"] for name in ("ci", "macos"))
        for name in names:
            plain = re.sub(r"(?<=\()(ubuntu|windows)-latest", "${{ matrix.os }}", name)
            self.assertIn(f"    name: {plain}\n", jobs)

    def test_the_rule_for_versions_is_a_lock_too(self):
        """Only who may pass it by, the owner, can make, move or take away a version's tag."""
        (versions,) = [rule for rule in self.listed["rules"].values() if rule["target"] == "tag"]
        self.assertEqual(versions["enforcement"], "active")
        self.assertEqual(versions["conditions"], {"ref_name": {"exclude": [], "include": ["refs/tags/v*"]}})
        for kind in ("creation", "deletion", "update"):
            self.assertIs(versions["rules"][kind], True)

    def test_the_rules_as_listed_are_silent(self):
        self.assertEqual(self.look(), [])

    def test_each_change_of_the_rule_is_said(self):
        def without(kind):
            return lambda rule: rule["rules"].pop(kind)

        def fewer(rule):
            rule["rules"]["required_status_checks"]["required_status_checks"].pop()

        def left_out(rule):
            rule["conditions"]["ref_name"]["exclude"].append("refs/heads/main")

        for change, start, end in (
            (without("deletion"), "rules.deletion: true stored, ", "null now"),
            (without("non_fast_forward"), "rules.non_fast_forward: true stored, ", "null now"),
            (without("pull_request"), "rules.pull_request: {", " … stored, null now"),
            (without("required_status_checks"), "rules.required_status_checks: {", " … stored, null now"),
            (fewer, "rules.required_status_checks.required_status_checks: 6 stored, ", "5 now"),
            (left_out, "conditions.ref_name.exclude: 0 stored, ", "1 now"),
            (lambda rule: rule.update(enforcement="disabled"), 'enforcement: "active" stored, ', '"disabled" now'),
            (lambda rule: rule.update(target="tag"), 'target: "branch" stored, ', '"tag" now'),
            (lambda rule: rule.update(name="x"), 'name: "main: ', '"x" now'),
            # All that a token without rights sees when somebody may pass the rule by.
            (lambda rule: rule.update(changed="2026-12-25T00:00:00Z"), "changed: ", '"2026-12-25T00:00:00Z" now'),
        ):
            rules = copy.deepcopy(self.listed["rules"])
            change(rules[self.number])
            found = self.look(rules)
            self.assertEqual(len(found), 1, start)
            self.assertTrue(found[0].startswith(f"**The rule `{self.rule['name']}` was changed:** `{start}"), found[0])
            self.assertTrue(found[0].endswith(f"{end}`. [The rule](https://github.com/o/r/rules/{self.number}) also "
                                              "shows who may pass it by."), found[0])

    def test_a_rule_that_is_gone_or_new_is_said(self):
        name = self.rule["name"]
        there = {number: rule for number, rule in self.listed["rules"].items() if number != self.number}
        self.assertEqual(self.look({**there, "7": {**self.rule, "name": "other"}}), [
            f"**A rule that protects the repository is gone:** `{name}`.",
            "**There is a rule that nobody listed:** `other`.",
        ])

    def test_two_rules_of_one_kind_are_both_kept(self):
        with mock.patch.object(locks, "every", return_value=[{"id": 1}]), mock.patch.object(locks, "gh", return_value={
            **self.answer(self.rule, "1"), "bypass_actors": [{"actor_id": 5}],
            "rules": [{"type": "a", "parameters": {"x": 1}}, {"type": "a", "parameters": {"x": 2}}, {"type": "b"}],
        }):
            rule = locks.rules_of("o/r")["1"]
        self.assertEqual(rule["rules"], {"a": [{"x": 1}, {"x": 2}], "b": True})
        # The owner's own token is shown who may pass it by.
        self.assertEqual(rule["bypass_actors"], [{"actor_id": 5}])

    def test_the_repository_itself(self):
        found = self.look(repository={**self.listed["repository"], "homepage": "https://example.org"})
        self.assertEqual(found, ["**The repository itself is not as listed:** "
                                 '`homepage: null stored, "https://example.org" now`.'])


def sha(content):
    return hashlib.sha256(content).hexdigest()


class Releases(unittest.TestCase):
    FILES = {"OpenChainTrail_0.1.0_amd64.deb": b"linux", "OpenChainTrail_0.1.0_x64.msi": b"windows",
             "OpenChainTrail_x64.app.tar.gz": b"mac"}
    COMMIT = "c" * 40

    def release(self, tag="v0.1.0", **more):
        sums = "".join(f"{sha(content)}  {name}\n" for name, content in self.FILES.items()).encode()
        self.contents = dict(enumerate([*self.FILES.values(), sums]))
        return {
            "tag_name": tag, "name": "ChainTrail v0.1.0", "body": "Early release.\r\n", "draft": False,
            "prerelease": True, "published_at": "2026-12-24T10:00:00Z", "author": {"login": locks.BOT},
            "assets": [{"id": i, "name": name, "digest": f"sha256:{sha(self.contents[i])}",
                        "uploader": {"login": locks.BOT}, "created_at": "2026-12-24T09:00:00Z"}
                       for i, name in enumerate([*self.FILES, locks.SUMS])],
            **more,
        }

    def look(self, *releases, listed=None, other=(), tags=None, version="0.1.0", status="ahead", gate=True, proof=0):
        """What is said, with GitHub answering like this."""
        self.proofs = []
        tags = {one["tag_name"]: self.COMMIT for one in releases} if tags is None else tags

        def every(path):
            if path == "repos/o/r/tags":
                return [{"name": tag, "commit": {"sha": commit}} for tag, commit in tags.items()]
            self.assertEqual(path, "repos/o/r/releases")
            return list(releases)

        def gh(path):
            if path == f"repos/o/r/contents/app/src-tauri/tauri.conf.json?ref={self.COMMIT}":
                return packed(json.dumps({"version": version})) if version else None
            if path == f"repos/o/r/compare/{self.COMMIT}...main":
                return {"status": status}
            self.assertEqual(path, "repos/o/r/actions/workflows/accuracy-gate.yml/runs?head_sha="
                             f"{self.COMMIT}&status=success&per_page=1")
            return {"workflow_runs": [{}] if gate else []}

        def file(*words):
            self.assertEqual(words[:2], ("-H", "Accept: application/octet-stream"))
            return self.contents[int(words[2].removeprefix("repos/o/r/releases/assets/"))]

        def run(command, stdout=None, check=False, capture_output=False):
            if command[1] == "api":
                self.assertTrue(check)
                stdout.write(file(*command[2:]))
                return None
            self.assertEqual(command[:3], ["gh", "attestation", "verify"])
            self.assertTrue(capture_output)
            with open(command[3], "rb") as made:
                self.proofs.append((made.read(), command[4:]))
            return mock.Mock(returncode=proof)

        with (mock.patch.object(locks, "every", every), mock.patch.object(locks, "gh", gh),
              mock.patch.object(locks, "gh_or_none", gh), mock.patch.object(locks, "gh_bytes", file),
              mock.patch.object(locks.subprocess, "run", run)):
            return locks.look_at_releases("o/r", {"releases": listed or {}, "other_releases": list(other)})

    def line(self, release):
        return locks.line_of(release, self.COMMIT)

    def test_nothing_published_is_silent(self):
        self.assertEqual(self.look(), [])

    def test_a_listed_version_is_silent(self):
        release = self.release()
        self.assertEqual(self.look(release, listed={"v0.1.0": self.line(release)}), [])
        # Its origin was asked for when it was new.
        self.assertEqual(self.proofs, [])

    def test_a_new_version_in_order_is_said_with_its_line(self):
        release = self.release()
        found = self.look(release)
        self.assertEqual(len(found), 1)
        self.assertTrue(found[0].startswith("**A new version was published:** `v0.1.0` (published on 2026-12-24), by "
                                            "`github-actions[bot]`. Its files, its commit and their origin are in "
                                            "order. It is not in the list yet: "), found[0])
        line = re.search(r'`("v0\.1\.0": \{.*\})`\.$', found[0])[1]
        self.assertEqual(json.loads("{" + line + "}"), {"v0.1.0": self.line(release)})
        # Asked for each installer, and for nothing that the release job signs no proof of.
        self.assertEqual([content for content, _ in self.proofs], [b"linux", b"windows"])
        self.assertEqual(self.proofs[0][1], [
            "--repo", "o/r", "--source-digest", self.COMMIT, "--signer-workflow", "o/r/.github/workflows/release.yml",
            "--deny-self-hosted-runners"])

    def test_a_version_from_elsewhere_is_said(self):
        for given, words in (
            ({"version": "0.2.0"}, "the version at its commit is 0.2.0"),
            ({"version": None}, "the version at its commit is None"),
            ({"status": "diverged"}, "its commit is not on main"), ({"status": "behind"}, "its commit is not on main"),
            ({"gate": False}, "the accuracy gate has not passed on its commit"),
            ({"proof": 1}, "nothing proves that the release job built OpenChainTrail_0.1.0_amd64.deb from its commit"),
            ({"tags": {}}, "it has no tag"),
        ):
            found = self.look(self.release(author={"login": "somebody"}), **given)
            self.assertEqual(len(found), 1, words)
            self.assertTrue(found[0].startswith("**A version was published that did not come from our release job as "
                                                "it should:** `v0.1.0` (published on 2026-12-24), by `somebody`: "),
                            found[0])
            self.assertIn(f"`{words}`", found[0])
        self.assertIn("**A new version was published:**", self.look(self.release(), status="identical")[0])

    def changed(self, change):
        """What is said of a listed version after somebody changed its page."""
        release = self.release()
        listed = {"v0.1.0": self.line(release)}
        change(release)
        return self.look(release, listed=listed)

    def test_each_change_of_a_listed_version_is_said(self):
        def swap(release):
            """Another installer under the same name."""
            release["assets"][0]["digest"] = f"sha256:{sha(b'evil')}"

        def swap_all(release):
            """And another SHA256SUMS that names it."""
            swap(release)
            self.contents[3] = self.contents[3].replace(sha(b"linux").encode(), sha(b"evil").encode())
            release["assets"][3]["digest"] = f"sha256:{sha(self.contents[3])}"

        def drop(at):
            return lambda release: release["assets"].pop(at)

        def add(release):
            release["assets"].append({**release["assets"][0], "name": "OpenChainTrail_new.exe"})

        for change, words in (
            (swap, "OpenChainTrail_0.1.0_amd64.deb is not the file that SHA256SUMS names"),
            (swap_all, "sums: "),
            (drop(0), "OpenChainTrail_0.1.0_amd64.deb is in SHA256SUMS and gone from the page"),
            (drop(3), "it has no SHA256SUMS"),
            (add, "OpenChainTrail_new.exe is not the file that SHA256SUMS names"),
            (lambda release: release["assets"][0].update(name="a.zip"),
             "a.zip is not a file that the release job makes"),
            (lambda release: release["assets"][1].update(uploader={"login": "x"}),
             "OpenChainTrail_0.1.0_x64.msi was put there by x, not by the release job"),
            (lambda release: release["assets"][1].update(created_at="2026-12-25T00:00:00Z"),
             "OpenChainTrail_0.1.0_x64.msi was put there on 2026-12-25, after the version was published"),
            (lambda release: release.update(body="Get it from example.org"), "notes: "),
            (lambda release: release.update(name="x"), "notes: "),
            (lambda release: self.contents.update({3: b"x"}), "SHA256SUMS is not what GitHub says it is"),
            (lambda release: self.contents.update({3: b"x"}), "a line of SHA256SUMS that cannot be read: x"),
        ):
            found = self.changed(change)
            self.assertEqual(len(found), 1, words)
            self.assertTrue(found[0].startswith("**The version `v0.1.0` (published on 2026-12-24) is not as it was "
                                                "published:** "), found[0])
            self.assertIn(f"`{words}", found[0])

    def test_a_tag_that_moved_is_said(self):
        release = self.release()
        found = self.look(release, listed={"v0.1.0": self.line(release)}, tags={"v0.1.0": "d" * 40})
        self.assertIn('`commit: "cccc', found[0])

    def test_what_is_gone_or_nobody_expects_is_said(self):
        self.assertEqual(self.look(listed={"v0.1.0": {}}), ["**A published version is gone:** `v0.1.0`."])
        self.assertEqual(self.look(tags={"v9": "d" * 40}), ["**There is a tag without a release:** `v9`, at the commit "
                                                            "ddddddd."])
        for tag in ("nightly", "v0.1", "v0.1.0 ", "0.1.0", "v0.1.0x"):
            found = self.look(self.release(tag))
            self.assertEqual(len(found), 1, tag)
            self.assertTrue(found[0].startswith("**A release that nobody expects:** "), found[0])

    def test_a_release_that_a_job_keeps_changing(self):
        release = self.release("labels", body="new every day")
        self.assertIn("labels", locks.read_list()["other_releases"])
        self.assertEqual(self.look(release, other=["labels"]), [])
        self.assertIn("nobody expects", self.look(release)[0])
        found = self.look({**release, "prerelease": False}, other=["labels"])
        self.assertEqual(found, ["**The release `labels` (published on 2026-12-24) is not as its job makes it:** "
                                 "`it is no longer marked as a pre-release`."])
        release["assets"][0]["uploader"] = {"login": "x"}
        self.assertIn("`OpenChainTrail_0.1.0_amd64.deb was put there by x`", self.look(release, other=["labels"])[0])

    def test_a_draft_is_nothing_yet(self):
        self.assertEqual(self.look(self.release(draft=True), tags={}), [])

    def test_what_is_proven_and_made_is_what_the_release_job_signs_and_uploads(self):
        text = locks.files_of(locks.ROOT)[".github/workflows/release.yml"]
        signed = text.split("subject-path: |\n")[1].split("      - name:")[0].split()
        self.assertEqual(sorted(signed), sorted(f"dist/*{ending}" for ending in locks.PROVEN))
        uploaded = re.findall(r"env\.OUT \}\}/bundle/\w+/\*(\S+)", text)
        self.assertEqual(sorted([*uploaded, locks.SUMS]), sorted(locks.MADE))


class TheWatchItself(unittest.TestCase):
    def look(self, runs, changed=()):
        self.asked = []

        def gh_or_none(path):
            if path.startswith("repos/o/r/actions/workflows/job-watch.yml/runs?branch=main&status=success"):
                return runs if runs is None else {"workflow_runs": runs}
            file, commit = re.fullmatch(r"repos/o/r/contents/(.+)\?ref=(.+)", path).groups()
            self.asked.append((file, commit))
            return {"sha": "new" if file in changed and commit == "main" else "old"}

        with mock.patch.object(locks, "gh_or_none", gh_or_none):
            return locks.look_at_itself("o/r", NOW)

    def run_of(self, day, commit, event="schedule"):
        return {"created_at": f"2026-12-{day}T02:11:00Z", "head_sha": commit, "event": event}

    def test_before_its_first_run_there_is_nothing_to_compare(self):
        self.assertEqual(self.look(None), [])
        self.assertEqual(self.look([]), [])
        self.assertEqual(self.look([self.run_of(20, "x", "pull_request")]), [])
        self.assertEqual(self.asked, [])

    def test_its_files_are_compared_with_those_of_three_days_ago(self):
        runs = [self.run_of(24, "new"), self.run_of(22, "young"), self.run_of(21, "then"), self.run_of(20, "older")]
        self.assertEqual(self.look(runs), [])
        self.assertEqual({commit for _, commit in self.asked}, {"then", "main"})
        self.assertEqual({file for file, _ in self.asked}, set(locks.OWN))
        # A young watch is compared with its first run.
        self.look(runs[:2])
        self.assertEqual({commit for _, commit in self.asked}, {"young", "main"})

    def test_a_change_is_said_with_a_link(self):
        found = self.look([self.run_of(21, "then")], changed=["tools/locks.json", "tools/watch_jobs.py"])
        self.assertEqual(found, [
            "**The list of locks, or the watch itself, was changed in the last days:** "
            "[tools/locks.json](https://github.com/o/r/commits/main/tools/locks.json), "
            "[tools/watch_jobs.py](https://github.com/o/r/commits/main/tools/watch_jobs.py)."])

    def test_its_files_are_there_and_use_no_other(self):
        for path in locks.OWN:
            self.assertTrue(os.path.exists(os.path.join(locks.ROOT, path)), path)
        tools = {path for path in locks.OWN if path.endswith(".py")}
        for path in tools:
            with open(os.path.join(locks.ROOT, path), encoding="utf-8") as file:
                used = {f"tools/{name}.py" for name in re.findall(r"^(?:from|import) (\w+)", file.read(), re.M)}
            ours = {one for one in used if os.path.exists(os.path.join(locks.ROOT, one))}
            self.assertLessEqual(ours, tools, path)


class TheList(unittest.TestCase):
    def test_a_wanted_change_is_one_line(self):
        with open(locks.LIST, encoding="utf-8") as file:
            text = file.read()
        listed = json.loads(text)
        self.assertEqual(locks.list_text(listed), text)
        lines = text.splitlines()
        for name, line in listed["workflows"].items():
            self.assertIn(f"  {json.dumps(name)}: {json.dumps(line)}", [one.removesuffix(",") for one in lines])
        for kind, one in listed["rules"]["30072852"]["rules"].items():
            self.assertIn(f"    {json.dumps(kind)}: {json.dumps(one)}", [one.removesuffix(",") for one in lines])
        listed["releases"] = {"v0.1.0": {"commit": "a", "notes": "b"}, "v0.2.0": {"commit": "d", "notes": "é"}}
        after = locks.list_text(listed)
        self.assertIn(' "releases": {\n  "v0.1.0": {"commit": "a", "notes": "b"},\n'
                      '  "v0.2.0": {"commit": "d", "notes": "é"}\n },\n', after)
        self.assertEqual(json.loads(after), listed)

    def accept(self, part, listed, **given):
        there = {name: mock.Mock(return_value=value) for name, value in given.items()}
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "locks.json")
            with open(path, "w", encoding="utf-8") as file:
                json.dump(listed, file)
            with (mock.patch.multiple(locks, LIST=path, **there), mock.patch.dict(os.environ, GITHUB_REPOSITORY="o/r")):
                locks.accept(part)
            with open(path, encoding="utf-8") as file:
                return json.load(file)

    def test_each_part_is_written_alone(self):
        coming = {"coming": "ADR-0999", "secrets": [], "starts": [], "write": []}
        listed = {"about": "x", "repository": {}, "rules": {}, "releases": {}, "other_releases": ["labels"],
                  "workflows": {"z.yml": coming, "ci.yml": coming, "gone.yml": {}}}
        now = locks.workflow_lines(locks.files_of(locks.ROOT))
        after = self.accept("workflows", listed)
        # A mark stays until its workflow is there.
        self.assertEqual(after, {**listed, "workflows": {**now, "z.yml": coming}})
        self.assertEqual(list(after["workflows"]), sorted(after["workflows"]))
        self.assertEqual(self.accept("rules", listed, repository_of={"archived": False}, rules_of={"1": {}}),
                         {**listed, "repository": {"archived": False}, "rules": {"1": {}}})
        made = Releases()
        two, one = made.release("v0.2.0", published_at="2026-12-25T00:00:00Z"), made.release()
        releases = {"v0.2.0": two, "v0.1.0": one, "labels": made.release("labels")}
        after = self.accept("releases", listed, published=(releases, {tag: made.COMMIT for tag in releases}),
                            look_at_files=[], look_at_origin=[])
        self.assertEqual(list(after["releases"].items()), [("v0.1.0", made.line(one)), ("v0.2.0", made.line(two))])
        self.assertEqual({**after, "releases": {}}, listed)

    def test_a_version_that_is_not_in_order_is_not_listed(self):
        listed = {"releases": {}, "other_releases": []}
        for tag, wrong in (("v0.1.0", ["its commit is not on main"]), ("nightly", [])):
            why = (wrong or ["not a version"])[0]
            with self.assertRaisesRegex(SystemExit, f"^::error::{tag} is not listed: {why}$"):
                self.accept("releases", listed, published=({tag: Releases().release(tag)}, {tag: "c"}),
                            look_at_files=[], look_at_origin=wrong)


class Look(unittest.TestCase):
    PARTS = {"look_at_rules": [], "look_at_releases": [], "look_at_workflows": ([], []), "look_at_branches": ([], []),
             "look_at_itself": []}

    def look(self, **given):
        parts = {name: mock.Mock(return_value=nothing) for name, nothing in self.PARTS.items()}
        parts.update((name, mock.Mock(**one)) for name, one in given.items())
        with mock.patch.multiple(locks, **parts):
            return locks.look("o/r", NOW)

    def test_all_in_order(self):
        self.assertEqual(self.look(), {"found": [], "failed": [], "notes": []})

    def test_a_look_that_fails_hides_nothing(self):
        said = self.look(look_at_rules={"side_effect": SystemExit("::error::gh api x: (HTTP `403`)")},
                         look_at_releases={"return_value": ["one", "two"]},
                         look_at_workflows={"return_value": (["three"], ["a note"])},
                         look_at_branches={"side_effect": KeyError("path")},
                         look_at_itself={"return_value": ["four"]})
        self.assertEqual(said, {"found": ["one", "two", "three", "four"], "failed": [
            "the rules on main: `SystemExit: ::error::gh api x: (HTTP 403 )`",
            "the runs from branches: `KeyError: 'path'`",
        ], "notes": ["a note"]})

    def main(self, *words, said=None):
        out = io.StringIO()
        with (mock.patch.object(sys, "argv", ["watch_locks.py", *words]), contextlib.redirect_stdout(out),
              mock.patch.object(locks, "look", return_value=said), mock.patch.object(locks, "accept") as accept,
              mock.patch.dict(os.environ, GITHUB_REPOSITORY="o/r")):
            locks.main()
        return out.getvalue(), accept

    def test_the_result_is_printed_and_left_in_a_file(self):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "new", "locks.json")
            said = {"found": ["one"], "failed": ["two"], "notes": ["three"]}
            self.assertEqual(self.main("look", path, said=said)[0],
                             "The locks:\n- one\n- not looked at: two\n- three\n")
            with open(path, encoding="utf-8") as file:
                self.assertEqual(json.load(file), said)
            said = {"found": [], "failed": [], "notes": ["three"]}
            self.assertEqual(self.main("look", path, said=said)[0], "The locks are as listed.\n- three\n")

    def test_other_words_print_the_help(self):
        for part in ("rules", "releases", "workflows"):
            self.main("accept", part)[1].assert_called_once_with(part)
        for words in ([], ["look"], ["accept"], ["accept", "all"], ["look", "a", "b"]):
            with self.assertRaisesRegex(SystemExit, "watch_locks.py look FILE"):
                self.main(*words)


if __name__ == "__main__":
    unittest.main()
