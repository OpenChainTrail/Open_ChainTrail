"""What the tools that watch the repository share: GitHub's answers through the `gh` command, one issue that is kept
up to date, words of others written as a quotation, and where two JSON values differ.

Needs GH_TOKEN and the `gh` command."""

import json
import re
import subprocess
import time

LABEL = "agents"
# The accounts that write for the project by a program: GitHub's own, and the one the AIs work from.
BOT, AI = "github-actions[bot]", "chaintrail-bot"
# Seconds before a question that GitHub could not answer just now is asked again.
AGAIN = [5, 30]
# Nothing and an empty value mean the same: one side can be older than a field.
EMPTY = (None, False, 0, "0", "", [], {})


def gh_bytes(*args, body=None):
    """What `gh api` answers, as it is: a file, or JSON for `gh`."""
    command = ["gh", "api", *args] + (["--input", "-"] if body is not None else [])
    # Only a question is asked twice: a change could be made twice.
    waits = [] if "-X" in args or body is not None else list(AGAIN)
    while True:
        done = subprocess.run(command, input=None if body is None else json.dumps(body).encode(), capture_output=True)
        if done.returncode == 0:
            return done.stdout
        said = done.stderr.decode(errors="replace").strip()
        if not waits or re.search(r"\bHTTP 4\d\d\b", said):
            raise SystemExit(f"::error::gh api {' '.join(args)}: {said}")
        time.sleep(waits.pop(0))


def gh(*args, body=None):
    answer = gh_bytes(*args, body=body)
    return json.loads(answer) if answer.strip() else None


def gh_or_none(path):
    """What GitHub has there, or None where it has nothing."""
    try:
        return gh(path)
    except SystemExit as error:
        if "(HTTP 404)" in str(error):
            return None
        raise


def every(path, key=None):
    """All pages of one of GitHub's lists. `key`: the list's name, where the answer is not the list itself."""
    found, page = [], 1
    while True:
        answer = gh(f"{path}{'&' if '?' in path else '?'}per_page=100&page={page}")
        part = answer[key] if key else answer
        found += part
        if len(part) < 100:
            return found
        page += 1


def find_issue(repo, title):
    """The open issue of that title a workflow made, or None."""
    found = gh(f"repos/{repo}/issues?state=open&creator=github-actions%5Bbot%5D&per_page=100")
    return next((one for one in found if one["title"] == title), None)


def keep_issue(repo, title, text, dry):
    """Opens the issue `title`, or brings its text up to date; closes it when `text` is None. Returns the issue
    where this call opened it."""
    issue = find_issue(repo, title)
    if text is None:
        if issue:
            print(f"closing issue #{issue['number']}")
            if not dry:
                gh("-X", "PATCH", f"repos/{repo}/issues/{issue['number']}", body={"state": "closed"})
    elif issue is None:
        print(f"opening an issue: {text}")
        if not dry:
            return gh("-X", "POST", f"repos/{repo}/issues", body={"title": title, "body": text, "labels": [LABEL]})
    elif issue["body"] != text:
        print(f"updating issue #{issue['number']}: {text}")
        if not dry:
            gh("-X", "PATCH", f"repos/{repo}/issues/{issue['number']}", body={"body": text})
    return None


def quoted(text, most=300):
    """Words of others as data: one line without any character that could end the quotation or hide in it, and no
    more of them than a reader needs."""
    plain = "".join(c if c.isprintable() and c != "`" else " " for c in text)
    # GitHub's machines take `##[…]` for a command wherever it stands in a line of a job's output.
    plain = " ".join(plain.replace("##[", "## [").split()) or "(nothing)"
    return f"`{plain[:most]}{' …' if len(plain) > most else ''}`"


def unlike(before, now, at="", skip=()):
    """Each place where `now` is not what was stored, in words."""
    if at in skip:
        return
    if isinstance(before, dict) and isinstance(now, dict):
        for key in sorted(before.keys() | now.keys()):
            yield from unlike(before.get(key), now.get(key), f"{at}.{key}" if at else key, skip)
    elif isinstance(before, list) and isinstance(now, list):
        if len(before) != len(now):
            yield f"{at}: {len(before)} stored, {len(now)} now"
        for i, (a, b) in enumerate(zip(before, now)):
            yield from unlike(a, b, f"{at}[{i}]", skip)
    elif before != now and not (before in EMPTY and now in EMPTY):
        was, is_now = ((one[:120] + " …" if len(one) > 120 else one) for one in (json.dumps(before), json.dumps(now)))
        yield f"{at}: {was} stored, {is_now} now"
