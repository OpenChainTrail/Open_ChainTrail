#!/usr/bin/env python3
"""Watches the macOS tests on main (ADR-0108), run by .github/workflows/mac-check.yml
after each run of macos.yml on main and every hour.

They run after each merge, and GitHub often has no Mac free: the job then ends cancelled without a
step. This starts it again on the newest commit, and keeps one issue open while the tests fail or
have not run for 12 hours. `--dry-run` prints what it would do and changes nothing.

Needs GH_TOKEN and GITHUB_REPOSITORY (owner/name), and the `gh` command."""

import datetime
import json
import os
import subprocess
import sys

WORKFLOW = "macos.yml"
JOB = "fmt, clippy, test (macos-latest)"
TITLE = "For Claude: the macOS tests on main need a look"
LABEL = "agents"
LOOK_BACK = 20
UNRUN_HOURS = 12
# GitHub refuses a run's 51st attempt.
LAST_ATTEMPT = 50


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


def decide(seen, now):
    """What to do about `seen`, main's runs of the tests, newest first as (run, verdict), up to the first that
    passed or failed. Returns (run to start again or None, issue text, or None when all is well)."""
    if not seen:
        return None, None
    newest, first = seen[0]
    again = newest if first == "no_machine" and newest["run_attempt"] < LAST_ATTEMPT else None
    last, result = seen[-1]
    if result == "failed":
        return again, (
            f"The macOS tests failed on {last['head_sha']}: {last['html_url']}\n\n"
            "Windows and Linux are checked before a merge, macOS only after it (ADR-0108), so a merge "
            "since the last pass broke it on the Mac. Fix it in a pull request, and start "
            "the workflow \"macOS tests\" on that branch. No release can be made from this commit."
        )
    unrun = [run for run, what in seen if what != "passed"]
    if unrun:
        since = datetime.datetime.fromisoformat(unrun[-1]["created_at"].replace("Z", "+00:00"))
        if now - since > datetime.timedelta(hours=UNRUN_HOURS):
            return again, (
                f"The macOS tests have not run on main for more than {UNRUN_HOURS} hours. The first commit "
                f"without them is {unrun[-1]['head_sha']}: {unrun[-1]['html_url']}\n\n"
                "Usually GitHub has no Mac free: they are started again on each look. Look here if that "
                "goes on, or if somebody stopped the run by hand (it is then not started again)."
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


def read_runs(repo):
    runs = gh(f"repos/{repo}/actions/workflows/{WORKFLOW}/runs?branch=main&per_page={LOOK_BACK}")["workflow_runs"]
    seen = []
    for run in runs:
        # A fork's branch may be called main too: its pull request's runs are not main's.
        if run["event"] not in ("push", "workflow_dispatch"):
            continue
        jobs = gh(f"repos/{repo}/actions/runs/{run['id']}/jobs?per_page=100")["jobs"]
        what = verdict(run, next((job for job in jobs if job["name"] == JOB), None))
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


def main():
    dry = "--dry-run" in sys.argv[1:]
    repo = os.environ["GITHUB_REPOSITORY"]
    again, text = decide(read_runs(repo), datetime.datetime.now(datetime.timezone.utc))
    # The issue first: a refused re-run must not hide a failure.
    keep_issue(repo, TITLE, text, dry)
    if again:
        print(f"no Mac was free: starting the jobs that did not pass again in {again['html_url']}")
        if not dry:
            gh("-X", "POST", f"repos/{repo}/actions/runs/{again['id']}/rerun-failed-jobs")


if __name__ == "__main__":
    main()
