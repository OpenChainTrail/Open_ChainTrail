#!/usr/bin/env python3
"""Tests of tools/save_sideshift_swaps.py and its workflow, without a request.
Run: python3 -B tools/test_save_sideshift_swaps.py

The two answers in tools/fixtures/sideshift_swaps are real ones, read ten minutes apart."""

import base64
import csv
import gzip
import json
import os
import subprocess
import tempfile
import unittest
from unittest import mock

import yaml

import save_sideshift_swaps as save

HERE = os.path.dirname(os.path.abspath(__file__))
FIXTURES = os.path.join(HERE, "fixtures", "sideshift_swaps")
WORKFLOW = os.path.join(HERE, "..", ".github", "workflows", "sideshift-swaps.yml")
FIRST, SECOND = "2026-12-24T15:08:27Z", "2026-12-24T15:18:47Z"


def answer(when):
    with open(os.path.join(FIXTURES, when.replace(":", "") + ".json"), "rb") as file:
        return file.read()


def swap(minute, deposit="1.5", **other):
    return {"createdAt": f"2027-01-02T03:{minute:02}:00.000Z", "depositCoin": "BTC", "depositNetwork": "bitcoin",
            "depositAmount": deposit, "settleCoin": "ETH", "settleNetwork": "ethereum", "settleAmount": "40", **other}


def packed(swaps):
    return base64.b64encode(gzip.compress(json.dumps(swaps).encode())).decode()


def quiet(function, *arguments):
    """The function's result without its messages, and the messages."""
    with mock.patch("builtins.print") as printed:
        result = function(*arguments)
    return result, "\n".join(str(call.args[0]) for call in printed.call_args_list)


class Folder(unittest.TestCase):
    def setUp(self):
        place = tempfile.TemporaryDirectory()
        self.addCleanup(place.cleanup)
        self.folder = os.path.join(place.name, "saved")

    def read(self, given, now, rows=""):
        text = given if isinstance(given, bytes) else json.dumps(given).encode()
        return quiet(save.run, self.folder, now, lambda: text, rows)

    def table(self, name):
        with open(os.path.join(self.folder, name), newline="", encoding="utf-8") as file:
            return list(csv.reader(file))

    def saved(self):
        rows = []
        for place, _, files in os.walk(self.folder):
            for name in files:
                if name.startswith("20"):
                    path = os.path.join(place, name)
                    lines = self.table(path)
                    self.assertEqual(lines[0], save.FIELDS)
                    self.assertEqual(lines[1:], sorted(lines[1:]))
                    # Each swap stands in the file of the day it was created on.
                    self.assertEqual({line[0][:10] for line in lines[1:]}, {name[:10]})
                    self.assertEqual(os.path.basename(place), name[:4])
                    rows += lines[1:]
        return rows


class Reading(Folder):
    def test_two_real_answers_become_one_list_word_for_word(self):
        self.assertEqual(self.read(answer(FIRST), FIRST), (0, "100 swaps listed, 100 of them new."))
        code, words = self.read(answer(SECOND), SECOND)
        self.assertEqual(code, 0)
        told = [[swap[field] for field in save.FIELDS]
                for when in (FIRST, SECOND) for swap in json.loads(answer(when))]
        wanted = sorted({tuple(row) for row in told})
        self.assertEqual([tuple(row) for row in sorted(self.saved())], wanted)
        self.assertIn(f"100 swaps listed, {len(wanted) - 100} of them new.", words)
        self.assertGreater(len(wanted), 100)
        # The second answer goes on where the first ended: one stretch without a hole.
        self.assertEqual(self.table("periods.csv"), [save.PERIOD_FIELDS, [FIRST, SECOND, "2"]])
        self.assertFalse(os.path.exists(os.path.join(self.folder, "unread.jsonl")))

    def test_the_real_list_puts_what_finished_last_on_top(self):
        # What "no overlap" rests on: a new answer is some new swaps, then the old list as it was.
        first, second = (save.sort_out(answer(when))[0] for when in (FIRST, SECOND))
        new = next(at for at, row in enumerate(second) if row in first)
        self.assertGreater(new, 0)
        self.assertEqual(second[new:], first[:len(second) - new])

    def test_a_hole_is_said_and_nothing_held_is_taken_away(self):
        self.read([swap(5), swap(4)], "2027-01-02T03:10:00Z")
        self.read([swap(6), swap(5)], "2027-01-02T03:20:00Z")
        code, words = self.read([swap(40), swap(39)], "2027-01-02T03:50:00Z")
        self.assertEqual(code, 0)
        self.assertIn("::warning::No overlap with the reading of 2027-01-02T03:20:00Z", words)
        self.assertEqual(self.table("periods.csv")[1:], [["2027-01-02T03:10:00Z", "2027-01-02T03:20:00Z", "2"],
                                                         ["2027-01-02T03:50:00Z", "2027-01-02T03:50:00Z", "1"]])
        self.assertEqual([row[0][14:16] for row in self.saved()], ["04", "05", "06", "39", "40"])

    def test_two_starts_close_together_ask_once(self):
        self.read([swap(5)], "2027-01-02T03:10:00Z")
        asked = mock.Mock(side_effect=AssertionError("asked again"))
        code, words = quiet(save.run, self.folder, "2027-01-02T03:14:59Z", asked)
        self.assertEqual((code, words), (0, "The last reading was at 2027-01-02T03:10:00Z: nothing to do yet."))
        self.assertEqual(self.read([swap(6), swap(5)], "2027-01-02T03:15:00Z")[0], 0)

    def test_a_swap_over_midnight_goes_to_its_own_day(self):
        late = swap(5, createdAt="2026-12-31T23:59:59.999Z")
        self.read([swap(5), late], "2027-01-02T03:10:00Z")
        self.assertEqual(len(self.table("2026/2026-12-31.csv")), 2)
        self.assertEqual(len(self.table("2027/2027-01-02.csv")), 2)


class AnotherForm(Folder):
    def test_what_is_not_known_is_kept_as_received_and_fails_the_run_once(self):
        odd = swap(7, deposit="1e-7")
        code, words = self.read([swap(8), odd, swap(5)], "2027-01-02T03:10:00Z")
        self.assertEqual(code, 1)
        self.assertIn("::error::SideShift gave entries in a form this tool does not know", words)
        self.assertEqual(len(self.saved()), 2)
        with open(os.path.join(self.folder, "unread.jsonl"), encoding="utf-8") as file:
            self.assertEqual([json.loads(line) for line in file], [odd])
        self.assertEqual(self.read([swap(8), odd, swap(5)], "2027-01-02T03:20:00Z")[0], 0)

    def test_a_field_more_loses_nothing(self):
        more = swap(5, orderId="abc")
        self.assertEqual(self.read([more], "2027-01-02T03:10:00Z")[0], 1)
        self.assertEqual(len(self.saved()), 1)
        with open(os.path.join(self.folder, "unread.jsonl"), encoding="utf-8") as file:
            self.assertEqual(json.loads(file.read()), more)

    def test_a_whole_answer_in_another_form_is_kept(self):
        self.assertEqual(self.read({"data": [swap(5)]}, "2027-01-02T03:10:00Z")[0], 1)
        self.assertEqual(self.saved(), [])
        self.assertFalse(os.path.exists(os.path.join(self.folder, "periods.csv")))

    def test_what_is_kept_as_received_has_a_limit(self):
        with mock.patch.object(save, "MAX_UNREAD", 100):
            self.assertEqual(self.read([swap(5, orderId="a")], "2027-01-02T03:10:00Z")[0], 1)
            size = os.path.getsize(os.path.join(self.folder, "unread.jsonl"))
            self.assertEqual(self.read([swap(5, orderId="b")], "2027-01-02T03:20:00Z")[0], 1)
            self.assertEqual(os.path.getsize(os.path.join(self.folder, "unread.jsonl")), size)

    def test_no_list_writes_nothing(self):
        for given in (b"<!doctype html><title>Just a moment...</title>", b"", b"[]", b"\xff\xfe"):
            with self.assertRaises(SystemExit) as stop:
                self.read(given, "2027-01-02T03:10:00Z")
            self.assertTrue(str(stop.exception).startswith("::error::SideShift"))
            self.assertFalse(os.path.exists(self.folder))

    def test_a_table_somebody_changed_stops_the_run(self):
        self.read([swap(5)], "2027-01-02T03:10:00Z")
        path = os.path.join(self.folder, "2027", "2027-01-02.csv")
        for damage in ("", "something else\n", ",".join(save.FIELDS) + "\n2027-01-02T03:05:00.000Z,BTC\n"):
            with open(path, "w", encoding="utf-8") as file:
                file.write(damage)
            with self.assertRaises(SystemExit):
                self.read([swap(6), swap(5)], "2027-01-02T03:20:00Z")
            with open(path, encoding="utf-8") as file:
                self.assertEqual(file.read(), damage)


class SavedElsewhere(Folder):
    def test_rows_saved_by_hand_fill_a_hole_and_do_not_say_it_is_closed(self):
        self.read([swap(5)], "2027-01-02T03:10:00Z")
        code, words = self.read([swap(40)], "2027-01-02T03:41:00Z", packed([swap(20), swap(5)]))
        self.assertEqual(code, 0)
        self.assertIn("2 swaps saved elsewhere, 1 of them new.", words)
        self.assertEqual(len(self.saved()), 3)
        self.assertEqual(len(self.table("periods.csv")), 3)

    def test_anything_else_is_refused_before_a_request(self):
        for given in ("not base64!", base64.b64encode(b"not gzip").decode(), packed({"a": 1}), packed([]),
                      packed([swap(5, deposit="-1")])):
            asked = mock.Mock(side_effect=AssertionError("asked"))
            with self.assertRaises(SystemExit) as stop:
                quiet(save.run, self.folder, "2027-01-02T03:10:00Z", asked, given)
            self.assertTrue(str(stop.exception).startswith("::error::ROWS"))


class Workflow(Folder):
    """The workflow's own shell, on a repository made for the test."""

    def setUp(self):
        super().setUp()
        with open(WORKFLOW, encoding="utf-8") as file:
            self.jobs = yaml.safe_load(file)["jobs"]
        self.job = self.jobs["save"]
        self.top = os.path.dirname(self.folder)
        tools = os.path.join(self.top, "bin")
        os.makedirs(tools)
        # `gh` only lends git the token; the day is the test's.
        for name, text in (("gh", "exit 0"), ("date", 'echo "$TEST_DAY"')):
            path = os.path.join(tools, name)
            with open(path, "w", encoding="utf-8") as file:
                file.write(f"#!/bin/sh\n{text}\n")
            os.chmod(path, 0o755)
        self.env = {"PATH": tools + os.pathsep + os.environ["PATH"], "HOME": self.top, "GIT_CONFIG_NOSYSTEM": "1",
                    "BRANCH": self.job["env"]["BRANCH"], "GH_TOKEN": "none"}
        self.git(self.top, "init", "--quiet", "--bare", "--initial-branch=main", "origin.git")
        self.git(self.top, "init", "--quiet", "--initial-branch=main", "first")
        first = os.path.join(self.top, "first")
        self.git(first, "-c", "user.name=t", "-c", "user.email=t@example.org", "commit", "--quiet",
                 "--allow-empty", "-m", "main")
        self.git(first, "push", "--quiet", f"file://{self.top}/origin.git", "main")
        self.runs = 0

    def git(self, folder, *arguments):
        done = subprocess.run(["git", *arguments], cwd=folder, env=self.env, capture_output=True, text=True, check=True)
        return done.stdout.strip()

    def step(self, name, folder, **env):
        script = next(step["run"] for step in self.job["steps"] if step.get("name") == name)
        return subprocess.run(["bash", "-e", "-c", script], cwd=folder, env={**self.env, **env}, capture_output=True,
                              text=True)

    def start(self, day, swaps, now, between=None):
        """One run on `day`; `between` happens after the branch was read. Returns the push step's result."""
        self.runs += 1
        clone = os.path.join(self.top, f"run{self.runs}")
        self.git(self.top, "clone", "--quiet", "--depth=1", f"file://{self.top}/origin.git", clone)
        temp = os.path.join(self.top, f"temp{self.runs}")
        os.makedirs(temp)
        noted = os.path.join(temp, "env")
        done = self.step("What is saved so far", clone, RUNNER_TEMP=temp, GITHUB_ENV=noted)
        self.assertEqual(done.returncode, 0, done.stderr)
        with open(noted, encoding="utf-8") as file:
            env = dict(line.rstrip("\n").split("=", 1) for line in file)
        self.folder = env["SAVED"]
        self.read(swaps, now)
        if between:
            between()
        return self.step("Keep it", clone, TEST_DAY=day, **env)

    def history(self):
        return self.git(os.path.join(self.top, "origin.git"), "log", "--format=%s", self.env["BRANCH"]).splitlines()

    def test_one_commit_a_day_and_every_row_kept(self):
        done = self.start("2027-01-02", [swap(5)], "2027-01-02T03:10:00Z")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.start("2027-01-02", [swap(6), swap(5)], "2027-01-02T03:20:00Z")
        self.assertEqual(self.history(), ["Swaps read on 2027-01-02"])
        for minute in (7, 8, 9):
            done = self.start("2027-01-03", [swap(minute), swap(minute - 1)], f"2027-01-03T0{minute}:00:00Z")
            self.assertEqual(done.returncode, 0, done.stderr)
        self.start("2027-01-04", [swap(10), swap(9)], "2027-01-04T01:00:00Z")
        self.assertEqual(self.history(), [f"Swaps read on 2027-01-0{day}" for day in (4, 3, 2)])
        self.assertEqual([row[0][14:16] for row in self.saved()], ["05", "06", "07", "08", "09", "10"])
        self.assertEqual(self.table("periods.csv")[1:], [["2027-01-02T03:10:00Z", "2027-01-04T01:00:00Z", "6"]])
        # Nothing of the program is on that branch.
        listed = self.git(os.path.join(self.top, "origin.git"), "ls-tree", "-r", "--name-only", self.env["BRANCH"])
        self.assertEqual(listed.splitlines(), ["2027/2027-01-02.csv", "README.md", "periods.csv"])

    def test_nothing_is_pushed_over_what_another_run_saved(self):
        self.start("2027-01-02", [swap(5)], "2027-01-02T03:10:00Z")
        mine = self.folder

        def another():
            done = self.start("2027-01-02", [swap(7), swap(5)], "2027-01-02T03:20:00Z")
            self.assertEqual(done.returncode, 0, done.stderr)
            self.folder = mine

        done = self.start("2027-01-02", [swap(6), swap(5)], "2027-01-02T03:21:00Z", another)
        self.assertNotEqual(done.returncode, 0)
        kept = self.git(os.path.join(self.top, "origin.git"), "show", f"{self.env['BRANCH']}:2027/2027-01-02.csv")
        self.assertIn("T03:07:00.000Z", kept)

    def test_no_change_and_no_first_answer_push_nothing(self):
        clone = os.path.join(self.top, "empty")
        self.git(self.top, "clone", "--quiet", "--depth=1", f"file://{self.top}/origin.git", clone)
        noted = os.path.join(self.top, "env")
        self.step("What is saved so far", clone, RUNNER_TEMP=self.top, GITHUB_ENV=noted)
        saved = os.path.join(self.top, "saved")
        done = self.step("Keep it", clone, SAVED=saved, OLD="", TEST_DAY="2027-01-02")
        self.assertEqual((done.returncode, done.stdout.strip()), (0, "Nothing to keep."), done.stderr)
        self.assertEqual(self.git(self.top, "ls-remote", "--heads", "origin.git").count("\n"), 0)

    def test_it_runs_the_tool_without_a_token(self):
        steps = {step.get("name"): step for step in self.job["steps"]}
        self.assertIn('tools/save_sideshift_swaps.py "$SAVED"', steps["Read the list"]["run"])
        self.assertEqual([name for name, step in steps.items() if "GITHUB_TOKEN" in str(step)],
                         ["Keep it", "Does this run start the next one?"])
        self.assertIs(self.job["steps"][0]["with"]["persist-credentials"], False)

    def starts_the_next(self, environment, waiting):
        """What the step says when `gh` answers this for the environment (None: there is none) and the waiting runs."""
        answer = f"echo '{environment}' | jq -r \"$4\"" if environment is not None else "echo '{}'; exit 1"
        with open(os.path.join(self.top, "bin", "gh"), "w", encoding="utf-8") as file:
            file.write(f'#!/bin/sh\ncase "$2" in\n*/environments/sideshift-timer) {answer};;\n'
                       f'*status=waiting) echo {waiting};;\n*) exit 9;;\nesac\n')
        said = os.path.join(self.top, "said")
        open(said, "w", encoding="utf-8").close()
        done = self.step("Does this run start the next one?", self.top, GITHUB_REPOSITORY="a/b", GITHUB_OUTPUT=said)
        self.assertEqual(done.returncode, 0, done.stderr)
        with open(said, encoding="utf-8") as file:
            return file.read().strip() == "next=yes"

    def test_the_next_run_is_started_only_after_a_waiting_time_and_once(self):
        timer = '{"protection_rules": [{"type": "branch_policy"}, {"type": "wait_timer", "wait_timer": %d}]}'
        self.assertTrue(self.starts_the_next(timer % 30, 0))
        self.assertFalse(self.starts_the_next(timer % 30, 1))
        # Without a waiting time the runs would start one another without end.
        for none in (timer % 1, '{"protection_rules": []}', "{}", None):
            self.assertFalse(self.starts_the_next(none, 0), none)

    def test_the_job_that_starts_the_next_run_waits_and_can_do_nothing_else(self):
        job = self.jobs["next"]
        self.assertEqual(job["environment"], {"name": "sideshift-timer", "deployment": False})
        self.assertIn("needs.save.outputs.next == 'yes'", job["if"])
        self.assertEqual(job["permissions"], {"actions": "write"})
        # A run that waits must not hold up another run's reading.
        self.assertNotIn("concurrency", job)
        self.assertIn("concurrency", self.job)


if __name__ == "__main__":
    unittest.main()
