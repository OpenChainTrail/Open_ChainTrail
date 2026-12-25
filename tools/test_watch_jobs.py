#!/usr/bin/env python3
"""Tests of tools/watch_jobs.py, without a request. Run: python3 -B tools/test_watch_jobs.py"""

import contextlib
import datetime
import io
import json
import os
import re
import tempfile
import unittest
from unittest import mock
from urllib.parse import parse_qs, urlsplit

import watch_jobs as jobs
import watch_locks as locks
import watch_shared as shared

NOW = datetime.datetime(2026, 12, 24, 14, 11, tzinfo=datetime.timezone.utc)
HOUR, DAY = datetime.timedelta(hours=1), datetime.timedelta(days=1)
REPO, OWNER = "o/r", "o"
MADE = "2026-12-01T00:00:00Z"
DAILY, WEEKLY = "37 3 * * *", "47 4 * * 0"
ALL_WELL = {"found": [], "failed": [], "notes": []}


def written(moment):
    return moment.strftime("%Y-%m-%dT%H:%M:%SZ")


def run(ago, conclusion="success", number=None, repo=REPO):
    """A run that started `ago`; a conclusion of None is one that has not ended."""
    began = NOW - ago
    number = number or int(began.timestamp())
    return {"id": number, "run_started_at": written(began), "conclusion": conclusion,
            "status": "completed" if conclusion else "in_progress",
            "head_repository": {"full_name": repo} if repo else None, "html_url": f"https://x/{number}"}


def workflow(cron, *starts):
    lines = [f'    - cron: "{cron}" # some words'] if cron else []
    return "\n".join(["on:", *(["  schedule:", *lines] if cron else []), *(f"  {one}:" for one in starts),
                      "permissions:", "  contents: read", "jobs:"])


class GitHub:
    """A repository that answers as GitHub does, and keeps what is sent to it."""

    def __init__(self):
        self.workflows, self.runs, self.issues, self.sent = {}, {}, [], []
        self.comes = True  # whether a start brings a run
        self.refuse = {}  # words of a path, or of a method and a path: what `gh` says then

    def add(self, name, *runs, state="active", made=MADE):
        self.workflows[name] = {"state": state, "created_at": made}
        self.runs[name] = list(runs)

    def issue(self, title, body, by=jobs.BOT, labels=(), **more):
        self.issues.append({"number": len(self.issues) + 1, "title": title, "body": body, "user": {"login": by},
                            "labels": list(labels), "state": "open", "html_url": f"https://i/{len(self.issues) + 1}",
                            **more})
        return self.issues[-1]

    def __call__(self, *args, body=None):
        method, path = (args[1], args[2]) if args[0] == "-X" else ("GET", args[0])
        for words, said in self.refuse.items():
            if words in f"{method} {path}":
                raise SystemExit(f"::error::gh api {path}: {said}")
        if method != "GET":
            self.sent.append((method, path.removeprefix(f"repos/{REPO}/"), body))
        parts = urlsplit(path)
        asked = {name: one[0] for name, one in parse_qs(parts.query).items()}
        words = parts.path.removeprefix(f"repos/{REPO}/").split("/")
        if words[:2] == ["actions", "workflows"]:
            return self.about(words[2], words[3:], asked)
        if words == ["issues"] and method == "GET":
            assert asked.pop("state") == "open" and asked.pop("per_page") == "100"
            found = [one for one in self.issues if one["state"] == "open"
                     and one["user"]["login"] == asked.get("creator", one["user"]["login"])
                     and asked.get("labels") in (None, *one["labels"])]
            return json.loads(json.dumps(found[::-1]))
        if words == ["issues"]:
            return self.issue(**body)
        if words[2:] in (["comments"], ["assignees"]):
            return {}
        self.issues[int(words[1]) - 1].update(body)
        return None

    def about(self, name, more, asked):
        if name not in self.workflows:
            raise SystemExit(f"::error::gh api {name}: gh: Not Found (HTTP 404)")
        if more == ["dispatches"]:
            if self.comes:
                self.runs[name].insert(0, run(datetime.timedelta(), None))
            return None
        if not more:
            return self.workflows[name]
        assert more == ["runs"] and asked.pop("branch") == "main" and asked.pop("per_page") == "100", (more, asked)
        found = [one for one in self.runs[name] if asked.get("status", one["conclusion"]) == one["conclusion"]]
        return {"workflow_runs": found[:100]}


class WithGitHub(unittest.TestCase):
    def setUp(self):
        self.github = GitHub()
        self.waits = []
        self.files, self.coming = {}, []
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name
        for one in (
            mock.patch.object(jobs, "gh", self.github), mock.patch.object(shared, "gh", self.github),
            mock.patch.object(jobs, "time", mock.Mock(sleep=self.waits.append)),
            mock.patch.object(jobs, "JOBS", {}),
            mock.patch.object(jobs, "files_of", lambda root: self.files),
            mock.patch.object(jobs, "read_list", lambda: {
                "workflows": {"a.yml": {}, "b.yml": {}, **dict.fromkeys(self.coming, {"coming": "x"})},
            }),
            mock.patch.dict(os.environ, {"GITHUB_STEP_SUMMARY": os.path.join(self.folder, "summary.md")}),
        ):
            one.start()
            self.addCleanup(one.stop)

    def job(self, name, cron, *runs, listed=None, **more):
        """A workflow on main with a schedule, and its runs, newest first."""
        self.files[f"{jobs.WORKFLOWS}/{name}"] = workflow(cron, "workflow_dispatch")
        self.github.add(name, *runs, **more)
        if listed is not None:
            jobs.JOBS[name] = listed

    def watch(self, said=ALL_WELL, now=NOW, dry=False, refused=0):
        """One look. Returns the summary; what was sent is in `self.github.sent`."""
        path = os.path.join(self.folder, "locks.json")
        if said is None:
            path += ".missing"
        else:
            with open(path, "w", encoding="utf-8") as file:
                json.dump(said, file)
        self.github.sent.clear()
        with contextlib.suppress(FileNotFoundError, KeyError):
            os.remove(os.environ["GITHUB_STEP_SUMMARY"])
        self.output = io.StringIO()
        with contextlib.redirect_stdout(self.output):
            self.assertEqual(jobs.watch(REPO, path, now, dry), refused)
        if "GITHUB_STEP_SUMMARY" not in os.environ:
            return None
        with open(os.environ["GITHUB_STEP_SUMMARY"], encoding="utf-8") as file:
            return file.read()

    def open_issue(self, title):
        bodies = [one["body"] for one in self.github.issues if (one["title"], one["state"]) == (title, "open")]
        return bodies[0] if bodies else None


class Schedules(unittest.TestCase):
    def test_every_schedule_of_ours_can_be_read(self):
        read = {}
        for path, text in locks.files_of(locks.ROOT).items():
            name = os.path.basename(path)
            if "schedule" in locks.rights_of(text)["starts"]:
                read[name] = jobs.patience(name, jobs.crons_of(text))
        self.assertGreater(len(read), 7)
        self.assertEqual((read["coverage.yml"], read["live-check.yml"], read["mac-check.yml"], read[jobs.ITSELF]),
                         (10 * DAY, 2 * DAY, 25 * HOUR, 36 * HOUR))
        self.assertEqual(read["sideshift-swaps.yml"], 6 * HOUR)

    def test_the_lines_of_a_workflow(self):
        self.assertEqual(jobs.crons_of("""on:
  schedule:
    # - cron: "1 1 * * *"
    - cron: "37 3 * * *" # 03:37 UTC
    - cron: '5 4 * * 0'
  push:
    # cron: is not started by this
"""), ["37 3 * * *", "5 4 * * 0"])
        self.assertEqual(jobs.crons_of("on:\n  push:\n"), [])
        for line in ("- cron: 5 4 * * *", '- {cron: "5 4 * * *"}', 'cron: "5 4 * * *"', '- "cron": "5 4 * * *"',
                     '- cron: "5 4 * * *" "x"', "- cron:", '- cron: "5 4 * * *", '):
            with self.assertRaises(ValueError, msg=line):
                jobs.crons_of(f"on:\n  schedule:\n    {line}\n")

    def test_the_fields_of_a_line(self):
        for text, low, high, names, wanted in (
            ("*", 1, 4, (), {1, 2, 3, 4}), ("7", 0, 59, (), {7}), ("3,13,23", 0, 59, (), {3, 13, 23}),
            ("*/20", 0, 59, (), {0, 20, 40}), ("5/20", 0, 59, (), {5, 25, 45}), ("2-9/3", 0, 59, (), {2, 5, 8}),
            ("1-3,7", 0, 59, (), {1, 2, 3, 7}), ("mon-WED", 0, 6, jobs.DAYS, {1, 2, 3}), ("SUN", 0, 6, jobs.DAYS, {0}),
            ("DEC", 1, 12, jobs.MONTHS, {12}), ("JAN-3", 1, 12, jobs.MONTHS, {1, 2, 3}),
        ):
            self.assertEqual(jobs.values(text, low, high, names), wanted, text)
        for text in ("", "60", "-1", "a", "1-", "1--2", "*/0", "*-5", "1,,2", "5-1", "1.5", "MON", "@daily", "1-60"):
            with self.assertRaises(ValueError, msg=text):
                jobs.values(text, 0, 59)
        with self.assertRaises(ValueError):
            jobs.values("7", 0, 6, jobs.DAYS)

    def test_the_longest_time_between_two_starts(self):
        for crons, wanted in (
            (["23 * * * *"], HOUR), (["3,13,23,33,43,53 * * * *"], HOUR / 6), (["11 2,14 * * *"], 12 * HOUR),
            (["0 1,2 * * *"], 23 * HOUR), ([DAILY], DAY), ([WEEKLY], 7 * DAY), (["0 9 * * 1-5"], 3 * DAY),
            (["0 0 1 * *"], 31 * DAY), (["0 0 31 * *"], 61 * DAY), (["0 0 1 JAN *"], 365 * DAY),
            # Where a line names both, either day will do, but a field that begins with `*` names none.
            (["0 0 1 * 1"], 7 * DAY), (["0 0 */2 * 1"], 21 * DAY),
            # Two lines fill each other's gaps.
            (["0 0 * * 1", "0 0 * * 4"], 4 * DAY),
        ):
            self.assertEqual(jobs.longest_gap(crons), wanted, crons)
        for cron in ("0 0 29 2 *", "0 0 30 2 *", "0 0 * *", "0 0 * * * *", "@daily", "60 0 * * *", "0 24 * * *",
                     "0 0 32 * *", "0 0 * 13 *", "0 0 * * 7"):
            with self.assertRaises(ValueError, msg=cron) as refused:
                jobs.longest_gap([cron])
            self.assertEqual(str(refused.exception), cron)
        with self.assertRaises(ValueError):
            jobs.longest_gap([])

    def test_how_old_the_last_good_run_may_be(self):
        for crons, wanted, words in (
            (["23 * * * *"], 25 * HOUR, "25 hours"), ([DAILY], 2 * DAY, "2 days"), ([WEEKLY], 10 * DAY, "10 days"),
            (["11 2,14 * * *"], 36 * HOUR, "36 hours"), (["0 0 1 * *"], 31 * DAY * 10 / 7, "44 days"),
        ):
            limit = jobs.patience("a.yml", crons)
            self.assertEqual((limit, jobs.in_words(limit)), (wanted, words))


class TheTable(unittest.TestCase):
    def test_what_only_a_person_starts_is_never_started(self):
        for name in ("release.yml", "accuracy-gate.yml"):
            self.assertNotIn(name, jobs.JOBS)
            self.assertIn(f"{jobs.WORKFLOWS}/{name}", locks.files_of(locks.ROOT))

    def test_it_names_jobs_that_there_are_or_that_come(self):
        listed, files = locks.read_list()["workflows"], locks.files_of(locks.ROOT)
        for name, line in jobs.JOBS.items():
            text = files.get(f"{jobs.WORKFLOWS}/{name}")
            self.assertTrue(text or "coming" in listed[name], name)
            starts = locks.rights_of(text)["starts"] if text else listed[name]["starts"]
            self.assertIn("schedule", starts, name)
            if "start" in line:
                self.assertIn("workflow_dispatch", starts, name)
                self.assertTrue(line["start"], name)
        self.assertNotIn("start", jobs.JOBS["sideshift-swaps.yml"])

    def test_every_scheduled_job_can_be_started_by_hand(self):
        for path, text in locks.files_of(locks.ROOT).items():
            starts = locks.rights_of(text)["starts"]
            self.assertTrue("schedule" not in starts or "workflow_dispatch" in starts, path)


class Judging(unittest.TestCase):
    def judge(self, *runs, limit=2 * DAY, made=NOW - 30 * DAY):
        what, since, shown = jobs.judge({"created_at": written(made)}, runs, NOW, limit)
        return what, NOW - since, shown

    def test_a_job_that_passed_lately_is_fine(self):
        good = run(2 * DAY)
        self.assertEqual(self.judge(good), ("fine", 2 * DAY, good))
        self.assertEqual(self.judge(run(HOUR, None), run(2 * HOUR, "cancelled"), good)[0], "fine")

    def test_a_new_job_gets_the_same_time(self):
        self.assertEqual(self.judge(made=NOW - 2 * DAY), ("fine", 2 * DAY, None))
        self.assertEqual(self.judge(made=NOW - 2 * DAY - HOUR), ("missed", 2 * DAY + HOUR, None))

    def test_a_job_that_did_not_run_was_missed(self):
        self.assertEqual(self.judge(run(2 * DAY + HOUR)), ("missed", 2 * DAY + HOUR, None))
        self.assertEqual(self.judge(run(5 * DAY, "skipped"), run(6 * DAY))[0], "missed")

    def test_the_newest_run_that_ended_counts(self):
        for how in ("failure", "timed_out", "startup_failure", "action_required"):
            bad = run(HOUR, how)
            self.assertEqual(self.judge(run(HOUR / 2, None), run(HOUR / 2, "cancelled"), bad, run(DAY)),
                             ("failed", DAY, bad), how)
        self.assertEqual(self.judge(run(HOUR), run(2 * HOUR, "failure"))[0], "fine")
        # However long ago it was: nothing has passed since.
        self.assertEqual(self.judge(run(9 * DAY, "failure"), run(10 * DAY))[0], "failed")

    def test_a_job_that_runs_now_is_waited_for(self):
        now = run(HOUR, None)
        self.assertEqual(self.judge(now, run(3 * DAY)), ("waiting", 3 * DAY, now))
        # But not for ever.
        self.assertEqual(self.judge(run(4 * DAY, None), run(5 * DAY))[0], "missed")

    def test_a_job_that_was_only_stopped_is_said(self):
        for how in jobs.STOPPED:
            off = run(HOUR, how)
            self.assertEqual(self.judge(off, run(3 * DAY)), ("stopped", 3 * DAY, off))


class TheJobs(WithGitHub):
    START = {"start": "cheap"}
    LATE = "**`a.yml` has not passed since 2026-12-04 14:11 UTC**, and it should at least every 10 days."

    def test_all_well(self):
        self.job("a.yml", WEEKLY, run(9 * DAY), listed=self.START)
        self.job("b.yml", DAILY, run(DAY))
        self.job("c.yml", DAILY, run(HOUR, None), run(3 * DAY), listed=self.START)
        self.job(jobs.ITSELF, DAILY)
        self.files[f"{jobs.WORKFLOWS}/d.yml"] = workflow(None, "push")
        self.files[".github/actions/rust/action.yml"] = workflow(DAILY)
        text = self.watch()
        self.assertEqual(text, f"""| Scheduled job | Starts (UTC) | |
|---|---|---|
| `a.yml` | `{WEEKLY}` | last passed 2026-12-15 14:11 UTC |
| `b.yml` | `{DAILY}` | last passed 2026-12-23 14:11 UTC |
| `c.yml` | `{DAILY}` | last passed 2026-12-21 14:11 UTC, runs now |

Claude's scheduled runs: no mark yet.

### The locks
As listed.
""")
        self.assertEqual((self.github.sent, self.waits), ([], []))
        self.assertIn(text, self.output.getvalue())

    def test_a_job_that_github_left_out_is_started_once(self):
        self.job("a.yml", WEEKLY, run(20 * DAY), listed=self.START)
        self.job("b.yml", DAILY, listed=self.START)
        text = self.watch()
        self.assertEqual(self.github.sent, [("POST", f"actions/workflows/{name}/dispatches", {"ref": "main"})
                                            for name in ("a.yml", "b.yml")])
        self.assertEqual(text.count("| started again |"), 2)
        self.assertEqual((self.waits, self.github.issues), ([jobs.PAUSE] * 2, []))
        # The next look sees it run, and starts nothing.
        self.assertIn("never passed, runs now", self.watch())
        self.assertEqual(self.github.sent, [])

    def test_a_start_that_does_not_help_is_said(self):
        self.job("a.yml", WEEKLY, run(20 * DAY), listed=self.START)
        self.github.comes = False
        self.assertIn("| does not start |", self.watch())
        self.assertEqual(self.waits, [jobs.PAUSE] * jobs.LOOKS)
        said = self.open_issue(jobs.TITLE)
        self.assertIn(f"- {self.LATE} It was asked to start again, and no run came.\n", said)
        self.github.refuse = {"dispatches": "gh: `Actions` has been disabled for this user (HTTP 422)"}
        self.watch()
        self.assertIn(f"- {self.LATE} GitHub refused to start it again: `::error::gh api ", self.open_issue(jobs.TITLE))
        self.assertIn("gh: Actions has been disabled for this user (HTTP 422)`.\n", self.open_issue(jobs.TITLE))
        # Once it has run, the issue closes.
        self.github.refuse = {}
        self.github.runs["a.yml"].insert(0, run(HOUR))
        self.watch()
        self.assertIsNone(self.open_issue(jobs.TITLE))

    def test_a_job_that_nobody_listed_is_watched_and_never_started(self):
        self.job("a.yml", WEEKLY, run(20 * DAY))
        self.job("b.yml", DAILY)
        self.watch()
        said = self.open_issue(jobs.TITLE)
        self.assertIn(f"- {self.LATE} The watch does not start this one.\n", said)
        self.assertIn("- **`b.yml` has never passed**, and it has been there since 2026-12-01 00:00 UTC. The watch "
                      "does not start this one.\n", said)
        self.assertEqual([one[:2] for one in self.github.sent], [("POST", "issues")])

    def test_a_job_that_failed_or_was_stopped_is_said_and_not_started(self):
        self.job("a.yml", WEEKLY, run(DAY, "failure", 7), run(20 * DAY), listed=self.START)
        self.job("b.yml", WEEKLY, run(DAY, "cancelled", 8), run(20 * DAY), listed=self.START)
        text = self.watch()
        said = self.open_issue(jobs.TITLE)
        self.assertIn("- **`a.yml` failed** on 2026-12-23: [the run](https://x/7).\n", said)
        self.assertIn("\n\n### For Claude to look at\n- **`a.yml` failed** on 2026-12-23: ", text)
        self.assertIn(f"- {self.LATE.replace('a.yml', 'b.yml')} It ran, and was stopped: [the newest run]"
                      "(https://x/8).\n", said)
        self.assertEqual(re.findall(r"\| (failed|stopped) \|", text), ["failed", "stopped"])
        self.assertNotIn("dispatches", str(self.github.sent))
        # The text is the same at the next look: nothing is sent.
        self.watch(now=NOW + 12 * HOUR)
        self.assertEqual(self.github.sent, [])

    def test_a_job_that_is_judged_by_its_last_good_run_alone(self):
        rule = {"hours": 6}
        stopped = [run(HOUR * part, "cancelled") for part in (1, 2, 3)]
        self.job("a.yml", "*/10 * * * *", *stopped, run(6 * HOUR), listed=rule)
        self.assertIn("| last passed 2026-12-24 08:11 UTC |", self.watch())
        self.assertEqual(self.github.issues, [])
        self.job("a.yml", "*/10 * * * *", run(7 * HOUR), listed=rule)
        self.watch()
        self.assertIn("- **`a.yml` has not passed since 2026-12-24 07:11 UTC**, and it should at least every 6 hours. "
                      "The watch does not start this one.\n", self.open_issue(jobs.TITLE))
        self.job("a.yml", "*/10 * * * *", run(HOUR, "failure"), run(2 * HOUR), listed=rule)
        self.watch()
        self.assertIn("**`a.yml` failed**", self.open_issue(jobs.TITLE))
        self.assertNotIn("dispatches", str(self.github.sent))

    def test_the_last_good_run_is_found_behind_many_others(self):
        others = [run(HOUR * part / 100, "cancelled") for part in range(150)]
        self.job("a.yml", WEEKLY, *others, run(20 * DAY), listed=self.START)
        self.watch()
        self.assertIn(f"- {self.LATE} It ran, and was stopped", self.open_issue(jobs.TITLE))

    def test_runs_from_other_repositories_do_not_count(self):
        self.job("a.yml", DAILY, run(HOUR, repo="stranger/r"), run(HOUR, repo=None), run(5 * DAY))
        self.watch()
        self.assertIn("has not passed since 2026-12-19", self.open_issue(jobs.TITLE))

    def test_a_job_that_is_switched_off_or_unknown_is_said(self):
        self.job("a.yml", DAILY, run(HOUR), state="disabled_inactivity", listed=self.START)
        self.job("b.yml", DAILY, listed=self.START)
        del self.github.workflows["b.yml"]
        self.watch()
        said = self.open_issue(jobs.TITLE)
        self.assertIn("- **`a.yml` is switched off** (`disabled_inactivity`), so its schedule does nothing. [Its page]"
                      "(https://github.com/o/r/actions/workflows/a.yml) has the button that switches it on.\n", said)
        self.assertIn("- **GitHub does not know `b.yml`**, a workflow on `main` with a schedule.\n", said)
        self.assertNotIn("dispatches", str(self.github.sent))

    def test_only_a_job_marked_as_coming_may_be_missing(self):
        jobs.JOBS.update({"a.yml": self.START, "b.yml": self.START})
        self.coming = ["a.yml"]
        text = self.watch()
        self.assertIn("| `a.yml` |  | still to come: not on main yet |\n| `b.yml` |  | gone |\n", text)
        said = self.open_issue(jobs.TITLE)
        self.assertIn("- **`b.yml` is in the table of the watch, and `main` has no such scheduled job.**\n", said)
        self.assertNotIn("a.yml", said)
        # Once it is there it is watched like any other, with the mark or without.
        self.job("a.yml", DAILY)
        self.assertIn("| started again |", self.watch())

    def test_a_schedule_that_cannot_be_read_is_said(self):
        self.job("a.yml", "5 4 * * MOO", run(HOUR), listed=self.START)
        self.job("b.yml", DAILY, run(5 * DAY), listed=self.START)
        self.files[f"{jobs.WORKFLOWS}/c.yml"] = workflow(DAILY).replace('"', "")
        text = self.watch()
        said = self.open_issue(jobs.TITLE)
        self.assertIn("- **The schedule of `a.yml` cannot be read:** `5 4 * * MOO`.\n", said)
        self.assertIn(f"- **The schedule of `c.yml` cannot be read:** `- cron: {DAILY} # some words`.\n", said)
        # The others are looked at all the same.
        self.assertIn(f"| `b.yml` | `{DAILY}` | started again |", text)

    def test_what_goes_wrong_with_one_does_not_hide_the_others(self):
        self.job("a.yml", DAILY, run(HOUR))
        self.job("b.yml", DAILY, run(HOUR, "failure"))
        self.job("c.yml", DAILY, {"status": "completed"})
        self.github.refuse = {"a.yml/runs": "gh: Bad `Gateway` (HTTP 502)"}
        self.watch()
        said = self.open_issue(jobs.TITLE)
        self.assertIn("- **`a.yml` could not be looked at:** `SystemExit: ::error::gh api repos/o/r/actions/workflows/"
                      "a.yml/runs?branch=main&per_page=100: gh: Bad Gateway (HTTP 502)`.\n", said)
        self.assertIn("**`b.yml` failed**", said)
        self.assertIn("- **`c.yml` could not be looked at:** `KeyError: 'conclusion'`.\n", said)

    def test_a_dry_run_changes_nothing(self):
        self.job("a.yml", WEEKLY, run(20 * DAY), listed=self.START)
        self.job("b.yml", DAILY, run(HOUR, "failure"))
        self.github.issue(jobs.TO_THE_OWNER, "old")
        self.github.issue(jobs.LOG, "<!-- next-run-due: 2026-12-01 -->", labels=[jobs.LOG_LABEL])
        with mock.patch.dict(os.environ):
            del os.environ["GITHUB_STEP_SUMMARY"]
            self.watch({**ALL_WELL, "found": ["**A**"]}, dry=True)
        self.assertEqual((self.github.sent, self.waits), ([], []))
        self.assertIn("opening an issue", self.output.getvalue())
        self.assertIn("updating issue #1", self.output.getvalue())
        self.assertIn("new in issue #1", self.output.getvalue())


class ClaudesRuns(WithGitHub):
    def log(self, body, by=OWNER, title=jobs.LOG, labels=(jobs.LOG_LABEL,), **more):
        self.github.issues.clear()
        return self.github.issue(title, body, by=by, labels=labels, **more)

    def test_no_log_or_no_mark_is_no_alarm(self):
        self.assertIn("runs: no mark yet.", self.watch())
        for body in (None, "", "Last run: 2026-12-01"):
            self.log(body)
            self.assertIn("runs: no mark yet.", self.watch())
        old = "<!-- next-run-due: 2026-12-01 -->"
        for more in ({"title": "Upkeep log 2"}, {"title": "upkeep log"}, {"labels": ()}, {"state": "closed"},
                     {"pull_request": {}}):
            self.log(old, **more)
            self.assertIn("runs: no mark yet.", self.watch(), more)
            self.assertEqual(self.github.sent, [])

    def test_a_mark_that_is_due_or_a_little_late_is_fine(self):
        for by in (OWNER, jobs.BOT):
            for day in ("2026-12-21", "2026-12-24", "2027-02-07"):
                self.log(f"What was done:\r\n\r\n<!-- next-run-due: {day} -->\r\nThanks", by=by)
                self.assertIn(f"runs: next due {day}.", self.watch())
                self.assertEqual(self.github.sent, [])

    def test_the_owner_is_told_when_the_runs_are_silent(self):
        log = self.log("<!-- next-run-due: 2026-12-20 -->")
        self.assertIn("runs: silent since 2026-12-20.", self.watch())
        said = self.open_issue(jobs.TO_THE_OWNER)
        self.assertIn("## Claude's scheduled runs have been silent since 2026-12-20\n", said)
        self.assertIn("([the log](https://i/1))", said)
        self.assertNotIn("Security", said)
        self.assertEqual([one[:2] for one in self.github.sent], [("POST", "issues"), ("POST", "issues/2/assignees")])
        self.assertEqual(self.github.sent[1][2], {"assignees": [OWNER]})
        self.assertIsNone(self.open_issue(jobs.TITLE))
        # It is said once, and closes itself when the date moves on.
        self.watch(now=NOW + 5 * DAY)
        self.assertEqual(self.github.sent, [])
        log["body"] = "<!-- next-run-due: 2026-12-30 -->"
        self.watch(now=NOW + 5 * DAY)
        self.assertEqual(self.github.sent, [("PATCH", "issues/2", {"state": "closed"})])

    def test_of_several_marks_the_last_day_counts(self):
        self.log("\n".join(f"<!-- next-run-due: {day} -->" for day in ("2026-12-01", "2026-12-26", "2026-12-19")))
        self.assertIn("runs: next due 2026-12-26.", self.watch())
        self.github.issue(jobs.LOG, "a second one, without a mark", labels=[jobs.LOG_LABEL])
        self.assertIn("runs: next due 2026-12-26.", self.watch())

    def test_a_mark_that_cannot_be_read_is_said_and_not_repeated(self):
        for mark in ("<!-- next-run-due: soon @o -->", "<!-- next-run-due: 2026-13-01 -->",
                     "<!--next-run-due: 2026-12-26-->",
                     "<!-- next-run-due: 2026-12-26 --> x", "x <!-- next-run-due: 2026-12-26 -->",
                     "<!-- next-run-due: 2026-12-26", "next-run-due: 2026-12-26", "<!-- next-run-due: 2027-02-08 -->",
                     "<!-- next-run-due: 9999-12-31 -->", " <!-- next-run-due: 2026-12-26 -->"):
            self.log(mark)
            self.assertIn("runs: not read.", self.watch(), mark)
            said = self.open_issue(jobs.TITLE)
            self.assertIn("- **The mark in [the Upkeep log](https://i/1) cannot be read.** It is a line of its own, "
                          "with a day at most 45 days ahead: `<!-- next-run-due: 2026-12-31 -->`.\n", said)
            self.assertNotIn("soon", said)
            self.assertIsNone(self.open_issue(jobs.TO_THE_OWNER))

    def test_a_log_by_somebody_else_is_not_believed(self):
        self.log("<!-- next-run-due: 2027-01-01 -->", by="stranger`s")
        self.assertIn("runs: not read.", self.watch())
        said = self.open_issue(jobs.TITLE)
        self.assertIn('- **The open issue "Upkeep log" is not read:** `stranger s` opened it, and the watch reads only '
                      "one by the owner, the AIs' account or the workflows.\n", said)
        # Beside ours it changes nothing.
        self.github.issue(jobs.LOG, "<!-- next-run-due: 2026-12-01 -->", by=OWNER, labels=[jobs.LOG_LABEL])
        self.assertIn("runs: silent since 2026-12-01.", self.watch())


class TheOwner(WithGitHub):
    def locks(self, *found, failed=(), notes=()):
        return {"found": list(found), "failed": list(failed), "notes": list(notes)}

    def test_a_finding_opens_the_issue_and_assigns_it(self):
        text = self.watch(self.locks("**A rule is gone:** `main`.", notes=["`x.yml` is still to come"]))
        self.assertIn("### The locks\n- **A rule is gone:** `main`.\n- `x.yml` is still to come\n", text)
        said = self.open_issue(jobs.TO_THE_OWNER)
        self.assertIn("## Security of the repository: something is not as expected\n- **A rule is gone:** `main`.\n\n"
                      "What to do: ", said)
        self.assertNotIn("silent", said)
        self.assertNotIn("x.yml", said)
        self.assertEqual([one[:2] for one in self.github.sent], [("POST", "issues"), ("POST", "issues/1/assignees")])
        self.assertIsNone(self.open_issue(jobs.TITLE))

    def test_a_refused_assignment_is_only_a_warning(self):
        self.github.refuse = {"assignees": "gh: Validation Failed (HTTP 422)"}
        self.watch(self.locks("**A**"))
        self.assertIn("::warning::the issue is open, but could not be assigned: gh api", self.output.getvalue())
        self.assertIsNotNone(self.open_issue(jobs.TO_THE_OWNER))

    def test_only_what_is_new_is_mailed_again(self):
        self.watch(self.locks("**A**", "**B**"))
        self.watch(self.locks("**A**", "**B**"))
        self.assertEqual(self.github.sent, [])
        # The comment goes first: when it is refused, the next look finds the same thing new.
        self.watch(self.locks("**A**", "**B**", "**C**"))
        self.assertEqual([one[:2] for one in self.github.sent], [("POST", "issues/1/comments"), ("PATCH", "issues/1")])
        self.assertEqual(self.github.sent[0][2]["body"],
                         "New since the last look:\n\n- **C**\n\nWhat to do stands in the text above.")
        self.watch(self.locks("**B**"))
        self.assertEqual([one[:2] for one in self.github.sent], [("PATCH", "issues/1")])
        self.assertNotIn("**A**", self.open_issue(jobs.TO_THE_OWNER))
        self.watch()
        self.assertEqual(self.github.sent, [("PATCH", "issues/1", {"state": "closed"})])

    def test_silent_runs_are_mailed_into_an_open_issue(self):
        self.watch(self.locks("**A**"))
        self.github.issue(jobs.LOG, "<!-- next-run-due: 2026-12-01 -->", labels=[jobs.LOG_LABEL])
        self.watch(self.locks("**A**"))
        self.assertEqual(self.github.sent[0][1:], ("issues/1/comments", {
            "body": "New since the last look:\n\n- **Claude's scheduled runs have been silent since 2026-12-01.**\n\n"
                    "What to do stands in the text above."}))
        self.watch(self.locks("**A**"))
        self.assertEqual(self.github.sent, [])

    def test_a_look_that_failed_does_not_take_back_what_was_found(self):
        self.watch(self.locks("**A**", "**C**"))
        text = self.watch(self.locks("**B**", "**C**", failed=["the releases: `HTTP 502`"], notes=["a note"]))
        self.assertIn("### The locks\n- **B**\n- **C**\n- Not looked at: the releases: `HTTP 502`\n- a note\n", text)
        said = self.open_issue(jobs.TO_THE_OWNER)
        self.assertIn("\n- **B**\n- **C**\n- **A**\n\n", said)
        self.assertNotIn("502", said)
        self.assertIn("- **A look at the locks failed**, the releases: `HTTP 502`.\n", self.open_issue(jobs.TITLE))
        # Nor does a look that left nothing at all, or something else than a result.
        for given in (None, [], {"found": []}, {"found": 1, "failed": [], "notes": []}):
            self.assertNotIn("As listed.", self.watch(given))
            self.assertEqual(self.open_issue(jobs.TO_THE_OWNER), said)
            self.assertIn("- **A look at the locks failed**, all of them: the look at the locks left no result.\n",
                          self.open_issue(jobs.TITLE))
        self.watch()
        self.assertEqual((self.open_issue(jobs.TO_THE_OWNER), self.open_issue(jobs.TITLE)), (None, None))

    def test_no_number_of_findings_makes_the_text_too_long(self):
        for found in ([f"**{n}** {'x' * 5000}" for n in range(30)], [f"**{n}**" for n in range(30)], ["x" * 70000]):
            self.github.issues.clear()
            text = self.watch(self.locks(*found))
            said = self.open_issue(jobs.TO_THE_OWNER)
            self.assertLess(len(said), 65536)
            self.assertRegex(said, r"\n- and \d+ more: the summary of the run has them all\n")
            self.assertTrue(all(f"- {one}\n" in text for one in found))
            # What did not fit is not new at every look, and the count of it is no finding.
            self.watch(self.locks(*found))
            self.assertEqual(self.github.sent, [])
            self.watch(self.locks(failed=["x"]))
            self.assertNotRegex(self.open_issue(jobs.TO_THE_OWNER) or "", r"and \d+ more")
            self.watch(self.locks(*found))
            self.watch(self.locks("**new**", *found))
            self.assertLess(len(self.github.sent[0][2]["body"]), 65536)

    def test_one_issue_that_github_refuses_does_not_keep_the_other_from_being_written(self):
        self.job("a.yml", DAILY, run(HOUR, "failure"))
        self.github.issue(jobs.TO_THE_OWNER, "old")
        self.github.refuse = {"PATCH repos/o/r/issues/1": "gh: HTTP 500"}
        self.watch(self.locks("**A**"), refused=1)
        self.assertIsNotNone(self.open_issue(jobs.TITLE))
        self.assertIn("::error::gh api repos/o/r/issues/1: gh: HTTP 500", self.output.getvalue())

    def test_an_issue_of_that_title_by_somebody_else_is_left_alone(self):
        self.github.issue(jobs.TO_THE_OWNER, "- **A**", by="stranger")
        self.watch(self.locks("**A**"))
        self.assertEqual([one[:2] for one in self.github.sent], [("POST", "issues"), ("POST", "issues/2/assignees")])


class TheCommand(unittest.TestCase):
    def test_what_it_is_asked(self):
        for words in ([], ["--dry-run"], ["a", "b"]):
            with mock.patch.object(jobs.sys, "argv", ["watch_jobs.py", *words]), self.assertRaises(SystemExit) as ended:
                jobs.main()
            self.assertIn("watch_jobs.py FILE", str(ended.exception))
        with mock.patch.dict(os.environ, {"GITHUB_REPOSITORY": REPO}):
            for words, dry in ((["a"], False), (["a", "--dry-run"], True), (["--dry-run", "a"], True)):
                with mock.patch.object(jobs.sys, "argv", ["watch_jobs.py", *words]), \
                        mock.patch.object(jobs, "watch", return_value=1) as watch:
                    self.assertEqual(jobs.main(), 1)
                self.assertEqual((watch.call_args.args[:2], watch.call_args.args[3]), ((REPO, "a"), dry))

    def test_the_job_that_reads_what_others_write_can_change_nothing(self):
        text = locks.files_of(locks.ROOT)[f"{jobs.WORKFLOWS}/{jobs.ITSELF}"]
        first, _, second = text.partition("\n  jobs:\n")
        self.assertIn("tools/watch_locks.py look", first)
        self.assertNotIn(": write", first)
        self.assertIn("tools/watch_jobs.py", second)
        self.assertNotIn("watch_locks.py", second)


if __name__ == "__main__":
    unittest.main()
