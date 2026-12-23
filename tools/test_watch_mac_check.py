#!/usr/bin/env python3
"""Tests of tools/watch_mac_check.py, without a request. Run: python3 -B tools/test_watch_mac_check.py"""

import datetime
import os
import unittest

import watch_mac_check as watch

NOW = datetime.datetime(2026, 12, 22, 20, 0, tzinfo=datetime.timezone.utc)
WORKFLOWS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".github", "workflows")


def run(name, hours_ago=1, attempt=1, status="completed", conclusion="failure"):
    created = (NOW - datetime.timedelta(hours=hours_ago)).strftime("%Y-%m-%dT%H:%M:%SZ")
    return {"head_sha": name, "html_url": f"https://example.org/{name}", "created_at": created,
            "run_attempt": attempt, "status": status, "conclusion": conclusion}


def job(conclusion, steps=0, status="completed"):
    return {"name": watch.JOB, "status": status, "conclusion": conclusion, "steps": [{}] * steps}


class Verdict(unittest.TestCase):
    def test_each_way_a_job_ends(self):
        self.assertEqual(watch.verdict(run("a", conclusion="success"), job("success", 8)), "passed")
        self.assertEqual(watch.verdict(run("a"), job("failure", 8)), "failed")
        # Out of time: it ran and did not pass.
        self.assertEqual(watch.verdict(run("a"), job("cancelled", 8)), "failed")
        # As GitHub answered for main on 2026-12-22: no machine, the run failed.
        self.assertEqual(watch.verdict(run("a"), job("cancelled")), "no_machine")
        self.assertEqual(watch.verdict(run("a", conclusion="cancelled"), job("cancelled")), "none")
        self.assertEqual(watch.verdict(run("a"), job("skipped")), "none")
        self.assertEqual(watch.verdict(run("a", status="queued"), job(None, status="queued")), "waiting")
        self.assertEqual(watch.verdict(run("a", status="queued"), None), "waiting")
        self.assertEqual(watch.verdict(run("a"), None), "none")


class Decide(unittest.TestCase):
    def test_passed_needs_nothing(self):
        self.assertEqual(watch.decide([(run("a", 99), "passed")], NOW), (None, None))
        self.assertEqual(watch.decide([], NOW), (None, None))

    def test_no_machine_starts_the_newest_again(self):
        newest = run("b")
        self.assertEqual(watch.decide([(newest, "no_machine"), (run("a", 2), "passed")], NOW), (newest, None))

    def test_only_the_newest_is_started_again(self):
        seen = [(run("b"), "waiting"), (run("a", 2), "no_machine"), (run("z", 3), "passed")]
        self.assertEqual(watch.decide(seen, NOW), (None, None))

    def test_a_failure_opens_an_issue_and_is_not_started_again(self):
        again, text = watch.decide([(run("b"), "failed")], NOW)
        self.assertIsNone(again)
        self.assertIn("failed on b", text)

    def test_a_failure_is_said_while_a_newer_commit_waits(self):
        again, text = watch.decide([(run("c"), "no_machine"), (run("b", 2), "failed")], NOW)
        self.assertEqual(again["head_sha"], "c")
        self.assertIn("failed on b", text)

    def test_unrun_too_long_is_said(self):
        seen = [(run("c"), "no_machine"), (run("b", 13), "no_machine"), (run("a", 20), "passed")]
        again, text = watch.decide(seen, NOW)
        self.assertEqual(again["head_sha"], "c")
        self.assertIn("without them is b", text)

    def test_stopped_by_a_person_is_left_alone_and_said_later(self):
        self.assertEqual(watch.decide([(run("b"), "none"), (run("a", 2), "passed")], NOW), (None, None))
        again, text = watch.decide([(run("b", 13), "none"), (run("a", 14), "passed")], NOW)
        self.assertIsNone(again)
        self.assertIn("without them is b", text)

    def test_stops_at_githubs_limit_of_attempts(self):
        seen = [(run("b", attempt=watch.LAST_ATTEMPT), "no_machine"), (run("a", 2), "passed")]
        self.assertIsNone(watch.decide(seen, NOW)[0])


def workflow(name):
    with open(os.path.join(WORKFLOWS, name), encoding="utf-8") as file:
        return file.read()


class Workflows(unittest.TestCase):
    def test_the_tests_are_their_own_workflow_and_ci_has_no_mac(self):
        self.assertIn(f"    name: {watch.JOB}\n", workflow(watch.WORKFLOW))
        self.assertNotIn("runs-on: macos", workflow("ci.yml"))
        self.assertNotIn("macos-latest", workflow("ci.yml"))

    def test_a_pull_request_still_reports_the_job(self):
        # The rule on main asks for a check of this name: without one no pull request can merge.
        text = workflow(watch.WORKFLOW)
        self.assertIn("\n  pull_request:\n", text)
        self.assertIn("if: github.event_name != 'pull_request'\n", text)
        # The weekly labels' merge starts nothing on main by itself (ADR-0106).
        self.assertIn(f"gh workflow run {watch.WORKFLOW} --ref main\n", workflow("label-merge.yml"))

    def test_the_weekly_labels_merge_on_a_pull_requests_checks_only(self):
        # Checks started any other way do not count for the rule on main (ADR-0106).
        text = workflow("label-merge.yml")
        ci = workflow("ci.yml").splitlines()[0].removeprefix("name: ")
        self.assertIn(f"workflows: [{ci}]\n", text)
        self.assertIn("github.event.workflow_run.event == 'pull_request'\n", text)
        self.assertIn("vars.LABELS_AUTO_MERGE != 'off'\n", text)
        self.assertIn('--match-head-commit "$SHA"\n', text)
        # It holds a token that can write, so it never runs what the branch holds.
        self.assertNotIn("actions/checkout", text)
        self.assertNotIn("--admin", text)

    def test_the_watcher_follows_the_workflow_by_its_name(self):
        name = workflow(watch.WORKFLOW).splitlines()[0].removeprefix("name: ")
        self.assertIn(f"workflows: [{name}]\n", workflow("mac-check.yml"))

    def test_the_release_asks_for_the_job_in_that_workflow(self):
        text = workflow("release.yml")
        self.assertIn(f"passed {watch.WORKFLOW} '&event=push'", text)
        self.assertIn(f'select(.name == "{watch.JOB}" and .conclusion == "success")', text)
        self.assertIn('[ -n "$ci" ] && [ -n "$mac" ] && [ -n "$accuracy" ] || exit 1', text)


if __name__ == "__main__":
    unittest.main()
