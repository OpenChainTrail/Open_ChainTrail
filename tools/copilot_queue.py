#!/usr/bin/env python3
"""Hands GitHub Copilot one waiting job at a time, and looks at what came back before anybody else sees it
(ADR-0183), for .github/workflows/copilot-jobs.yml:

  copilot_queue.py next FOLDER    the oldest waiting job: writes its prompt and what it may change into FOLDER
  copilot_queue.py check FOLDER   whether the staged changes keep to the job's files
  copilot_queue.py send FOLDER    opens the draft pull request, or writes the answer on the issue
  copilot_queue.py stop FOLDER    marks a job that failed: the queue then waits until somebody has looked

A job is an open issue of the project's own account, labelled `agents`, whose title starts "For Copilot:" and whose text
holds one hidden line, with the files it may change or with `answer` where only words are wanted. NAME is the
model as the command line calls it; what a job can cost is held by its cap, not by a list of models:

  <!-- copilot: model=NAME credits=60 files=app/ui/src/lib/a.test.ts,app/ui/src/lib/b.test.ts -->
  <!-- copilot: model=NAME credits=60 answer -->

Needs GH_TOKEN and GITHUB_REPOSITORY (owner/name), and the `gh` command."""

import json
import os
import re
import subprocess
import sys

from watch_shared import AI, LABEL, every, gh

TITLE = "For Copilot:"
STOPPED = "copilot-stopped"
# Of AI credits, one being a cent. The command line takes no cap below 30.
LEAST, MOST = 30, 150
# Finished jobs that nobody has read yet: more would only grow old.
MOST_WAITING = 6
MARK = re.compile(r"^<!-- copilot: model=(\w[\w.-]*) credits=(\d+) (?:(answer)|files=([\w./,-]+)) -->\r?$", re.M)
# Where a job may change anything at all, whatever its issue says. Never the fact checker, labels or the jobs themselves.
ALLOWED = re.compile(r"(?:app/ui/src|crates/(?!ct-verify/|ct-labels/)ct-[a-z]+/(?:src|tests))/[\w./-]+\.(?:ts|tsx|css|rs)")
MOST_TEXT = 30_000

CODE = """You are working on one job, alone, with nobody to ask. The job is below. The repository is checked out here.

This run differs from the job's own text in how it is handed in: do NOT commit, push, open a pull request or write a
handover note. Leave your changes in the working tree. They are collected when you stop, and any change outside the files
named here makes the whole run fail:
{files}

Work offline. The dependencies are installed. Undo every fault you plant for a trial. End with a short report for the pull request:
what you did, each check you ran with its result, what you could not check, and any fault you found but did not fix.

# {title}

{text}
"""
ANSWER = """Answer the question below from your own knowledge. You have no repository and need none; ignore anything in the text
about files, branches or pull requests. Your last message is the answer and is published as it is.

# {title}

{text}
"""


def job_of(issue):
    """What an issue asks of Copilot, or None where it is not a job. A job with a wrong line is an error, not a job
    passed over: somebody waits for it."""
    if (issue["user"]["login"] != AI or "pull_request" in issue or not issue["title"].startswith(TITLE)
            or LABEL not in [one["name"] for one in issue["labels"]]):
        return None
    marks = MARK.findall(issue["body"] or "")
    if not marks:
        if "<!-- copilot:" in (issue["body"] or ""):
            raise SystemExit(f"::error::issue #{issue['number']}: its line for Copilot cannot be read")
        return None
    model, credits, answer, files = marks[0]
    files = files.split(",") if files else []
    wrong = [one for one in files if ".." in one or not ALLOWED.fullmatch(one)]
    if len(marks) > 1 or not LEAST <= int(credits) <= MOST or wrong:
        raise SystemExit(f"::error::issue #{issue['number']}: its line for Copilot asks for something not allowed")
    return {"number": issue["number"], "title": issue["title"][len(TITLE):].strip(), "model": model,
            "credits": int(credits), "kind": "answer" if answer else "code", "files": files,
            "stopped": STOPPED in [one["name"] for one in issue["labels"]]}


def branch_of(number):
    return f"copilot/issue-{number}"


def closes(pull, number):
    return re.search(rf"\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?) #{number}\b", pull["body"] or "", re.I) is not None


def ours(pulls, repo):
    """Without those from other copies of the repository: anybody can open one, under any branch name and text."""
    return [pull for pull in pulls if (pull["head"]["repo"] or {}).get("full_name", "").lower() == repo.lower()]


def choose(issues, pulls, branches):
    """The oldest job nobody has begun, or None. A branch of a job whose pull request was closed also counts as begun."""
    jobs = [(job, one) for one in sorted(issues, key=lambda i: i["number"]) if (job := job_of(one))]
    if stopped := [f"#{job['number']}" for job, _ in jobs if job["stopped"]]:
        raise SystemExit(f"::error::{', '.join(stopped)} failed: look at the run, then take the label "
                         f"`{STOPPED}` off. No other job starts before.")
    waiting = [pull for pull in pulls if pull["head"]["ref"].startswith("copilot/issue-")]
    if len(waiting) >= MOST_WAITING:
        print(f"{len(waiting)} finished jobs wait to be read: no new one starts")
        return None
    for job, issue in jobs:
        if branch_of(job["number"]) not in branches and not any(closes(pull, job["number"]) for pull in pulls):
            return job, issue
    return None


def prompt_of(job, issue):
    # The hidden line and the closing line are ours, not part of the job.
    text = MARK.sub("", issue["body"]).split("\n---\n_Generated by")[0].strip()
    files = "\n".join(f"- {one}" for one in job["files"])
    return (CODE if job["kind"] == "code" else ANSWER).format(title=job["title"], text=text, files=files)


def next_job(repo, folder):
    found = choose(every(f"repos/{repo}/issues?state=open&labels={LABEL}&creator={AI}"),
                   ours(every(f"repos/{repo}/pulls?state=open"), repo),
                   {one["ref"].removeprefix("refs/heads/") for one in every(f"repos/{repo}/git/matching-refs/heads/copilot")})
    out = {"kind": "none"}
    if found:
        job, issue = found
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "prompt.md"), "w", encoding="utf-8") as file:
            file.write(prompt_of(job, issue))
        with open(os.path.join(folder, "job.json"), "w", encoding="utf-8") as file:
            json.dump(job, file)
        out = {"kind": job["kind"], "model": job["model"], "credits": job["credits"], "number": job["number"]}
        print(f"#{job['number']} {job['title']}: {job['model']}, at most {job['credits']} credits")
    else:
        print("No job waits.")
    if path := os.environ.get("GITHUB_OUTPUT"):
        with open(path, "a", encoding="utf-8") as file:
            file.writelines(f"{name}={value}\n" for name, value in out.items())


def read_job(folder):
    with open(os.path.join(folder, "job.json"), encoding="utf-8") as file:
        return json.load(file)


def git(*words):
    return subprocess.run(["git", *words], check=True, capture_output=True, text=True).stdout


def wrong_changes(raw, files):
    """What is wrong with the changes `git diff --raw -z --no-renames` tells of, one line each."""
    fields = raw.split("\0")[:-1]
    if not fields:
        return ["nothing was changed"]
    wrong = []
    for head, path in zip(fields[::2], fields[1::2], strict=True):
        _, new, _, _, how = head.split(" ")
        if path not in files:
            wrong.append(f"{path[:200]!r} is not one of the job's files")
        elif how not in ("A", "M") or new != "100644":
            wrong.append(f"{path} was taken away or is no ordinary file")
    return wrong


def check(folder):
    if wrong := wrong_changes(git("diff", "--cached", "--raw", "-z", "--no-renames", "HEAD"), read_job(folder)["files"]):
        raise SystemExit("::error::" + "; ".join(wrong))


def words_of(folder):
    """What Copilot said, made harmless: nobody is called by an @, no other issue is closed, and nothing is hidden."""
    with open(os.path.join(folder, "report.md"), encoding="utf-8", errors="replace") as file:
        text = file.read(MOST_TEXT + 1)
    if len(text) > MOST_TEXT:
        text = text[:MOST_TEXT] + "\n\n(cut here)"
    text = text.replace("<", "&lt;").replace("@", "@\u2060").replace("![", "!\u2060[")
    return re.sub(r"\b(close[sd]?|fix(?:e[sd])?|resolve[sd]?)(:?\s+)(?=\S*#\d|https?:)", "\\1\\2issue ", text, flags=re.I).strip()


def send(repo, folder):
    job, said = read_job(folder), words_of(folder)
    if not said:
        raise SystemExit("::error::Copilot said nothing")
    number = job["number"]
    if job["kind"] == "answer":
        gh("-X", "POST", f"repos/{repo}/issues/{number}/comments",
           body={"body": f"Copilot's answer (`{job['model']}`), given without the repository:\n\n{said}"})
        # An answer has no branch, so the branch that says "begun" is the label.
        gh("-X", "DELETE", f"repos/{repo}/issues/{number}/labels/{LABEL}")
        return
    text = (f"Closes #{number}\n\nMade by GitHub Copilot (`{job['model']}`) in a job on GitHub (ADR-0183). It changes only the "
            f"files the issue names. Nobody has read it yet.\n\n## What Copilot reports\n\n{said}")
    made = gh("-X", "POST", f"repos/{repo}/pulls",
              body={"title": job["title"][:200], "head": branch_of(number), "base": "main", "draft": True, "body": text})
    print(made["html_url"])


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in ("next", "check", "send", "stop"):
        raise SystemExit(__doc__)
    what, folder = sys.argv[1:]
    if what == "check":
        return check(folder)
    repo = os.environ["GITHUB_REPOSITORY"]
    if what == "next":
        next_job(repo, folder)
    elif what == "send":
        send(repo, folder)
    else:
        gh("-X", "POST", f"repos/{repo}/issues/{read_job(folder)['number']}/labels", body={"labels": [STOPPED]})


if __name__ == "__main__":
    main()
