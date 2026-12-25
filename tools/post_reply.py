#!/usr/bin/env python3
"""Sends one answer to a post on the project's page, or deletes one scam comment (ADR-0131). Run by
.github/workflows/reply.yml, so that it comes from github-actions and not from a person's name.

The answer is written by Claude's daily run, which reads what strangers write. So nothing goes out unchecked: this
tool refuses whatever an answer never needs, and says why. All of it comes in through the environment:

  ACTION    reply, or delete
  NUMBER    reply: the issue
  SEEN      reply: `seen` of the thread, delete: `digest` of the comment, both as tools/read_posts.py gave them;
            where somebody wrote or edited since, nothing is done
  TEXT      reply: the answer, in Markdown
  LABELS    reply: labels to add, with commas between, of LABELS below
  CLOSE     reply: completed or not_planned closes the issue after the answer
  COMMENT   delete: the comment's number

Needs GH_TOKEN and GITHUB_REPOSITORY (owner/name), and the `gh` command."""

import datetime
import os
import re
import sys

from read_posts import OURS, digest, login, posts_of, seen, shows_nothing
from watch_shared import BOT, every, gh, gh_or_none, quoted

MOST_TEXT, MOST_A_DAY = 3000, 20
LABELS = {"accessibility", "bug", "documentation", "duplicate", "enhancement", "invalid", "question", "suggest-a-name"}
# Who may write to the repository. Their comments are never deleted here.
INSIDE = {"OWNER", "MEMBER", "COLLABORATOR"}
FOOTER = "---\n_Claude, an AI, wrote this answer for ChainTrail. A person runs the project and decides what goes into it._"

# Where an answer may point: the project's own page, and the explorers the app itself opens.
PLACES = ("https://arbiscan.io/", "https://basescan.org/", "https://etherscan.io/", "https://mempool.space/",
          "https://optimistic.etherscan.io/", "https://tronscan.org/")

SECRET = r"(?:seed|recovery|secret|backup) (?:phrase|words?)|private keys?|passwords?|passphrases?|2fa codes?"
SOON = (r"tomorrow|tonight|soon|shortly|(?:this|next|coming) (?:week|month|year|spring|summer|autumn|fall|winter|\w+day)"
        r"|(?:in|within) (?:an?|one|two|three|a few|\d+) (?:hours?|days?|weeks?|months?)|20\d\d-\d\d"
        r"|(?:by|on|in|before) (?:\w+day|january|february|march|april|may|june|july|august|september|october|november"
        r"|december)|end of the (?:week|month|year)")
# What an answer never holds, and what is said about it.
NEVER = [
    (r"@", "an @, which could call a person or be an e-mail address"),
    (r"<[a-z!/?]", "HTML or a link in < >"),
    (r"!\[", "a picture"),
    (r"^ {0,3}\[[^\]\n]+\]:", "a link definition, which nobody sees"),
    (r"\]\s*\[", "a link by reference"),
    (r"&(?:#|[a-z]+\d*;)", "an HTML entity: write the character itself"),
    (r"(?<![\w/.-])[\w-]+/[\w.-]+#\d|\bGH-\d", "a pointer into another project"),
    (r"\+\d[\d ()./-]{6,}\d", "a phone number"),
    (r"\b(?:gh[opsur]_|github_pat_|sk-|alch_|AKIA|xox[a-z]-|eyJ[\w-]{10})", "something that looks like a key"),
    (r"-----BEGIN ", "something that looks like a key"),
    # An address or a transaction has another length: these are the forms of our own services' keys.
    (r"(?<![0-9a-z])[0-9a-f]{32}(?![0-9a-z])", "something that looks like a key"),
    (r"(?<![0-9a-z])[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}(?![0-9a-z])", "something that looks like a key"),
    (r"\b(?:telegram|whatsapp|discord|signal group|wechat)\b", "a way to talk outside this page"),
]


class Refused(Exception):
    pass


def links_of(text):
    """Everything GitHub could make a link of."""
    found = re.findall(r"\w[\w+.-]*://[^\s)\]>\"'`]*", text)
    found += re.findall(r"\]\(\s*([^\s)]*)", text)
    found += re.findall(r"(?<![\w/.])www\.[^\s)]+", text, re.I)
    return found + re.findall(r"\b(?:mailto|javascript|data|tel|xmpp):\S+", text, re.I)


def wrong_with(text, repo):
    """Everything an answer may not hold, in words."""
    wrong = []
    if not text.strip() or len(text) > MOST_TEXT:
        wrong.append(f"it has {len(text)} characters, and 1 to {MOST_TEXT} are allowed")
    if any(shows_nothing(c) for c in text):
        wrong.append("it holds a character that shows nothing or turns the text around")
    wrong += [f"it holds {what}" for pattern, what in NEVER if re.search(pattern, text, re.I | re.M)]
    places = (*PLACES, f"https://github.com/{repo}/")
    for link in links_of(text):
        # `..` in a path, or a `\\`, leads to another page than the one the text begins with.
        if not link.startswith(places) or ".." in link or "\\" in link or "%" in link:
            wrong.append(f"it links to {quoted(link, 80)}")
    for sentence in re.split(r"(?<=[.!?])\s|\n", text):
        if re.search(SECRET, sentence, re.I) and not re.search(r"\b(?:never|not|no|nobody)\b|n't\b", sentence, re.I):
            wrong.append(f"it speaks of a secret without a warning: {quoted(sentence, 120)}")
        if re.search(r"\b(?:will|shall|going to|plan(?:ned|s)? to|expect(?:ed)?)\b|'ll\b", sentence, re.I) and (
                re.search(rf"\b(?:{SOON})\b", sentence, re.I)):
            wrong.append(f"it promises a time: {quoted(sentence, 120)}")
    return list(dict.fromkeys(wrong))


def number_of(text, what):
    if not re.fullmatch(r"[1-9]\d{0,14}", text):
        raise Refused(f"{what} is not a number")
    return int(text)


def answers_today(repo, now):
    since = (now - datetime.timedelta(days=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
    return sum(1 for one in every(f"repos/{repo}/issues/comments?since={since}")
               if login(one) == BOT and FOOTER in one["body"] and one["created_at"] >= since)


def reply(repo, given, now):
    number, text = number_of(given["NUMBER"], "NUMBER"), given["TEXT"].replace("\r\n", "\n").strip()
    if wrong := wrong_with(text, repo):
        raise Refused("the answer may not go out: " + "; ".join(wrong))
    labels = [one.strip() for one in given["LABELS"].split(",") if one.strip()]
    if other := sorted(set(labels) - LABELS):
        raise Refused(f"these labels are not for answers: {quoted(', '.join(other))}")
    if given["CLOSE"] not in ("", "completed", "not_planned"):
        raise Refused("CLOSE is neither completed nor not_planned")
    issue = gh_or_none(f"repos/{repo}/issues/{number}")
    if issue is None or "pull_request" in issue:
        raise Refused(f"there is no issue {number}")
    if issue["locked"]:
        raise Refused(f"issue {number} is locked")
    posts = posts_of(repo, issue)
    # A post that the owner opened may be answered, their answer to somebody else's stands.
    if login(posts[-1]) in OURS or len(posts) > 1 and login(posts[-1]) == repo.split("/")[0]:
        raise Refused(f"the last word in issue {number} is the project's own already")
    if seen(posts) != given["SEEN"]:
        raise Refused(f"issue {number} changed since it was read: read it again")
    if answers_today(repo, now) >= MOST_A_DAY:
        raise Refused(f"{MOST_A_DAY} answers went out in the last 24 hours, and more are not sent")
    sent = gh("-X", "POST", f"repos/{repo}/issues/{number}/comments", body={"body": f"{text}\n\n{FOOTER}"})
    if labels:
        gh("-X", "POST", f"repos/{repo}/issues/{number}/labels", body={"labels": labels})
    if given["CLOSE"]:
        gh("-X", "PATCH", f"repos/{repo}/issues/{number}", body={"state": "closed", "state_reason": given["CLOSE"]})
    return f"Answered: {sent['html_url']}"


def delete(repo, given):
    comment = number_of(given["COMMENT"], "COMMENT")
    found = gh_or_none(f"repos/{repo}/issues/comments/{comment}")
    if found is None:
        raise Refused(f"there is no comment {comment}")
    if found["author_association"] in INSIDE or login(found) in OURS | {repo.split("/")[0]}:
        raise Refused("only a comment by somebody from outside is deleted here")
    if digest(found["body"]) != given["SEEN"]:
        raise Refused(f"comment {comment} is not the one that was read")
    gh("-X", "DELETE", f"repos/{repo}/issues/comments/{comment}")
    # Kept in the run, so that a wrong deletion can be seen and answered.
    page = found["issue_url"].rpartition("/")[2]
    return (f"Deleted from issue {page}: a comment by {quoted(login(found), 60)} of {found['created_at']}. "
            f"It began: {quoted(found['body'])}")


def act(repo, action, given):
    if action == "reply":
        return reply(repo, given, datetime.datetime.now(datetime.timezone.utc))
    if action == "delete":
        return delete(repo, given)
    raise Refused("ACTION is neither reply nor delete")


def main():
    given = {name: os.environ.get(name, "") for name in ("NUMBER", "SEEN", "TEXT", "LABELS", "CLOSE", "COMMENT")}
    failed = 0
    try:
        said = act(os.environ["GITHUB_REPOSITORY"], os.environ.get("ACTION"), given)
        print(said)
    except Refused as why:
        failed, said = 1, f"Nothing was done: {why}."
        print(f"::error::{said}")
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as file:
            file.write(f"{said}\n")
    return failed


if __name__ == "__main__":
    sys.exit(main())
