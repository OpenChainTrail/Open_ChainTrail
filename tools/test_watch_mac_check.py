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


TESTS_JOB = watch.TESTS["jobs"][0]


def job(conclusion, steps=0, status="completed", name=TESTS_JOB):
    return {"name": name, "status": status, "conclusion": conclusion, "steps": [{}] * steps}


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

    def test_a_run_of_two_jobs(self):
        arm, intel, opened = watch.INSTALLERS["jobs"]

        def both(first, second, **of_run):
            return watch.run_verdict(run("a", **of_run), [first, second], [arm, intel])

        built, unbuilt = job("success", 17, name=arm), job("cancelled", name=intel)
        self.assertEqual(both(built, job("success", 17, name=intel), conclusion="success"), "passed")
        # One Mac was free and the other not, as on 2026-12-24: only the one that did not pass is started again.
        self.assertEqual(both(built, unbuilt), "no_machine")
        self.assertEqual(both(job("failure", 9, name=arm), unbuilt), "failed")
        self.assertEqual(both(built, job(None, status="queued", name=intel), status="in_progress"), "waiting")
        # Its place was taken by a newer commit before a job was made.
        self.assertEqual(watch.run_verdict(run("a", conclusion="cancelled"), [], watch.INSTALLERS["jobs"]), "none")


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

    def test_the_installers_are_said_when_they_fail_and_not_when_no_mac_was_free(self):
        again, text = watch.decide([(run("b", 40), "no_machine")], NOW, watch.INSTALLERS)
        self.assertEqual((again["head_sha"], text), ("b", None))
        again, text = watch.decide([(run("b"), "failed")], NOW, watch.INSTALLERS)
        self.assertIsNone(again)
        self.assertIn("installers failed on b: https://example.org/b", text)

    def test_stops_at_githubs_limit_of_attempts(self):
        seen = [(run("b", attempt=watch.LAST_ATTEMPT), "no_machine"), (run("a", 2), "passed")]
        self.assertIsNone(watch.decide(seen, NOW)[0])


def workflow(name):
    with open(os.path.join(WORKFLOWS, name), encoding="utf-8") as file:
        return file.read()


def title(name):
    return workflow(name).splitlines()[0].removeprefix("name: ")


class Workflows(unittest.TestCase):
    def test_the_tests_are_their_own_workflow_and_ci_has_no_mac(self):
        self.assertIn(f"    name: {TESTS_JOB}\n", workflow(watch.TESTS["workflow"]))
        self.assertNotIn("runs-on: macos", workflow("ci.yml"))
        self.assertNotIn("macos-latest", workflow("ci.yml"))

    def test_a_pull_request_still_reports_the_job(self):
        # The rule on main asks for a check of this name: without one no pull request can merge.
        text = workflow(watch.TESTS["workflow"])
        self.assertIn("\n  pull_request:\n", text)
        self.assertIn("if: github.event_name != 'pull_request'\n", text)
        # The weekly labels' merge starts nothing on main by itself (ADR-0106).
        self.assertIn(f"gh workflow run {watch.TESTS['workflow']} --ref main\n", workflow("label-merge.yml"))

    def test_the_weekly_labels_merge_on_a_pull_requests_checks_only(self):
        # Checks started any other way do not count for the rule on main (ADR-0106).
        text = workflow("label-merge.yml")
        self.assertIn(f"workflows: [{title('ci.yml')}]\n", text)
        self.assertIn("github.event.workflow_run.event == 'pull_request'\n", text)
        self.assertIn("vars.LABELS_AUTO_MERGE != 'off'\n", text)
        self.assertIn('--match-head-commit "$SHA"\n', text)
        # It holds a token that can write, so it never runs what the branch holds.
        self.assertNotIn("actions/checkout", text)
        self.assertNotIn("--admin", text)

    def test_the_watcher_follows_the_workflows_by_their_names(self):
        names = ", ".join(title(watched["workflow"]) for watched in watch.WATCHED)
        self.assertIn(f"workflows: [{names}]\n", workflow("mac-check.yml"))

    def test_the_mac_installers_are_made_apart_by_the_same_steps(self):
        # A Mac that is not free must not turn the Windows and Linux builds red (ADR-0126).
        mac, builds = workflow(watch.INSTALLERS["workflow"]), workflow("test-build.yml")
        self.assertIn("    name: Mac\n    uses: ./.github/workflows/test-build.yml\n    with:\n      mac: true\n", mac)
        self.assertIn("    name: installers (${{ matrix.name }})\n", builds)
        of_mac, of_others = builds.split("fromJSON(inputs.mac")[1].split("|| '", 1)
        for name in watch.INSTALLERS["jobs"]:
            machine = name.removeprefix("Mac / installers (").removeprefix("Mac / opening (")
            self.assertIn(f'"name": "{machine.removesuffix(")")}"', of_mac)
        self.assertNotIn("macos-", of_others.split("}}")[0])

    def test_the_release_asks_for_the_job_in_that_workflow(self):
        text = workflow("release.yml")
        self.assertIn(f"passed {watch.TESTS['workflow']} main", text)
        self.assertIn("passed ci.yml main", text)
        # The weekly label merge starts its checks on main by hand, as a job's own merge starts none; a
        # pull request's run is of another commit.
        self.assertIn('select($only == "" or .event == "push" or .event == "workflow_dispatch")', text)
        self.assertIn(f'select(.name == "{TESTS_JOB}" and .conclusion == "success")', text)
        self.assertIn('[ -n "$ci" ] && [ -n "$mac" ] && [ -n "$accuracy" ] || exit 1', text)


if __name__ == "__main__":
    unittest.main()
