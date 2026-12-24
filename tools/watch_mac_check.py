#!/usr/bin/env python3
"""Watches what runs on a Mac after each merge to main (ADR-0108, ADR-0126), run by
.github/workflows/mac-check.yml after each of those runs and every hour.

GitHub often has no Mac free: a job then ends cancelled without a step. This starts it again on the
newest commit, and keeps one issue open while the macOS tests fail or have not run for 12 hours,
and one while the Mac's test installers fail. `--dry-run` prints what it would do and changes nothing.

Needs GH_TOKEN and GITHUB_REPOSITORY (owner/name), and the `gh` command."""

import datetime
import json
import os
import subprocess
import sys

LABEL = "agents"
LOOK_BACK = 20
UNRUN_HOURS = 12
# GitHub refuses a run's 51st attempt.
LAST_ATTEMPT = 50

TESTS = {
    "workflow": "macos.yml",
    "jobs": ["fmt, clippy, test (macos-latest)"],
    "title": "For Claude: the macOS tests on main need a look",
    "failed": "The macOS tests failed on {sha}: {url}\n\n"
    "Windows and Linux are checked before a merge, macOS only after it (ADR-0108), so a merge "
    "since the last pass broke it on the Mac. Fix it in a pull request, and start "
    "the workflow \"macOS tests\" on that branch. No release can be made from this commit.",
    # A release cannot be made without them, so it is said when no Mac was free for long.
    "unrun": "The macOS tests have not run on main for more than {hours} hours. The first commit "
    "without them is {sha}: {url}\n\n"
    "Usually GitHub has no Mac free: they are started again on each look. Look here if that "
    "goes on, or if somebody stopped the run by hand (it is then not started again).",
}
INSTALLERS = {
    "workflow": "test-build-mac.yml",
    "jobs": ["Mac / installers (macOS Apple Silicon)", "Mac / installers (macOS Intel)"],
    "title": "For Claude: the Mac installers on main need a look",
    "failed": "The Mac's test installers failed on {sha}: {url}\n\n"
    "A release builds them by the same steps (release.yml), so it would fail too. Fix it in a pull "
    "request, and start the workflow \"Test build (Mac)\" on that branch.",
    "unrun": None,
}
WATCHED = [TESTS, INSTALLERS]


def verdict(run, job):
    """passed, failed, waiting (still to come), no_machine, or none (stopped by a person, or absent)."""
    if job is None:
        return "waiting" if run["status"] != "completed" else "none"
    if job["status"] != "completed":
        return "waiting"
    if job["conclusion"] == "success":
        return "passed"
    if job["conclusion"] == "skipped":
        return "none"
    if job.get("steps"):
        return "failed"
    # GitHub fails the run when it finds no machine; a run a person stops ends cancelled.
    return "no_machine" if run["conclusion"] == "failure" else "none"


def run_verdict(run, jobs, names):
    """One verdict for a run of several jobs: a failure first, then what is still to come; passed only when
    every one of them passed."""
    by_name = {job["name"]: job for job in jobs}
    all_of_them = [verdict(run, by_name.get(name)) for name in names]
    return next((what for what in ("failed", "waiting", "no_machine", "none") if what in all_of_them), "passed")


def decide(seen, now, watched=TESTS):
    """What to do about `seen`, main's runs of the workflow, newest first as (run, verdict), up to the first that
    passed or failed. Returns (run to start again or None, issue text, or None when all is well)."""
    if not seen:
        return None, None
    newest, first = seen[0]
    again = newest if first == "no_machine" and newest["run_attempt"] < LAST_ATTEMPT else None
    last, result = seen[-1]
    if result == "failed":
        return again, watched["failed"].format(sha=last["head_sha"], url=last["html_url"])
    unrun = [run for run, what in seen if what != "passed"]
    if unrun and watched["unrun"]:
        since = datetime.datetime.fromisoformat(unrun[-1]["created_at"].replace("Z", "+00:00"))
        if now - since > datetime.timedelta(hours=UNRUN_HOURS):
            return again, watched["unrun"].format(
                hours=UNRUN_HOURS, sha=unrun[-1]["head_sha"], url=unrun[-1]["html_url"]
            )
    return again, None


def gh(*args, body=None):
    command = ["gh", "api", *args] + (["--input", "-"] if body is not None else [])
    done = subprocess.run(
        command, input=json.dumps(body) if body is not None else None, capture_output=True, text=True
    )
    if done.returncode != 0:
        raise SystemExit(f"::error::gh api {' '.join(args)}: {done.stderr.strip()}")
    return json.loads(done.stdout) if done.stdout.strip() else None


def read_runs(repo, watched):
    path = f"repos/{repo}/actions/workflows/{watched['workflow']}/runs?branch=main&per_page={LOOK_BACK}"
    runs = gh(path)["workflow_runs"]
    seen = []
    for run in runs:
        # A fork's branch may be called main too: its pull request's runs are not main's.
        if run["event"] not in ("push", "workflow_dispatch"):
            continue
        jobs = gh(f"repos/{repo}/actions/runs/{run['id']}/jobs?per_page=100")["jobs"]
        what = run_verdict(run, jobs, watched["jobs"])
        print(f"{run['head_sha'][:7]} attempt {run['run_attempt']}: {what} {run['html_url']}")
        seen.append((run, what))
        if what in ("passed", "failed"):
            break
    return seen


def find_issue(repo, title):
    """The open issue of that title a workflow made, or None."""
    found = gh(f"repos/{repo}/issues?state=open&creator=github-actions%5Bbot%5D&per_page=100")
    return next((one for one in found if one["title"] == title), None)


def keep_issue(repo, title, text, dry):
    """Opens the issue `title`, or brings its text up to date; closes it when `text` is None."""
    issue = find_issue(repo, title)
    if text is None:
        if issue:
            print(f"closing issue #{issue['number']}")
            if not dry:
                gh("-X", "PATCH", f"repos/{repo}/issues/{issue['number']}", body={"state": "closed"})
    elif issue is None:
        print(f"opening an issue: {text}")
        if not dry:
            gh("-X", "POST", f"repos/{repo}/issues", body={"title": title, "body": text, "labels": [LABEL]})
    elif issue["body"] != text:
        print(f"updating issue #{issue['number']}: {text}")
        if not dry:
            gh("-X", "PATCH", f"repos/{repo}/issues/{issue['number']}", body={"body": text})


def look(repo, watched, dry):
    print(f"{watched['workflow']}:")
    again, text = decide(read_runs(repo, watched), datetime.datetime.now(datetime.timezone.utc), watched)
    # The issue first: a refused re-run must not hide a failure.
    keep_issue(repo, watched["title"], text, dry)
    if again:
        print(f"no Mac was free: starting the jobs that did not pass again in {again['html_url']}")
        if not dry:
            gh("-X", "POST", f"repos/{repo}/actions/runs/{again['id']}/rerun-failed-jobs")


def main():
    dry = "--dry-run" in sys.argv[1:]
    refused = 0
    for watched in WATCHED:
        # What GitHub refuses for one must not keep the other from being looked at.
        try:
            look(os.environ["GITHUB_REPOSITORY"], watched, dry)
        except SystemExit as error:
            print(error)
            refused = 1
    return refused


if __name__ == "__main__":
    sys.exit(main())
