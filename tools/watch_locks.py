#!/usr/bin/env python3
"""Looks at the locks on the repository (ADR-0131), run by .github/workflows/job-watch.yml with a token that can
only read: the rules on main, the published releases and tags, and what each workflow may do.

tools/locks.json says what is expected. A wanted change is a line there, in the pull request that makes it.
Anything else that differs goes to the owner, in the issue that tools/watch_jobs.py keeps.

  watch_locks.py look FILE                         writes what differs to FILE
  watch_locks.py accept rules|releases|workflows   writes that part of tools/locks.json again from what is there
                                                   now: read the difference before it is merged

Needs GH_TOKEN and GITHUB_REPOSITORY (owner/name), and the `gh` command. `accept workflows` needs none of them."""

import base64
import datetime
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile

from watch_shared import BOT, every, gh, gh_bytes, gh_or_none, quoted, unlike

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
LIST = os.path.join(ROOT, "tools", "locks.json")
GITHUB = "https://github.com"
WORKFLOWS = ".github/workflows"
ACTIONS = ".github/actions"
# Whoever changes one of these can make the watch blind, so the owner is told of that too.
OWN = ["tools/locks.json", "tools/watch_locks.py", "tools/watch_jobs.py", "tools/watch_shared.py",
       f"{WORKFLOWS}/job-watch.yml"]
# How many days a change of those files, or a run from a branch, is said. After that the issue closes by itself.
LATELY = 3
# GitHub shows no more runs than this for one question.
MOST_RUNS = 1000
MOST_DETAILS = 8

VERSION = re.compile(r"v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)")
SUMS = "SHA256SUMS"
SUM_LINE = re.compile(r"([0-9a-f]{64}) [ *](.+)")
# What release.yml proves the origin of; the Mac's archives and SHA256SUMS have no such proof (ADR-0034).
PROVEN = (".msi", ".exe", ".dmg", ".deb", ".rpm", ".AppImage")
MADE = (*PROVEN, ".app.tar.gz", SUMS)
# How many levels of a part of the list stand on lines of their own, so that a wanted change is one line.
LEVELS = {"rules": 3, "releases": 1, "workflows": 1}


# ---- what a workflow may do ----

# The forms a line of our workflow files has: a name, a value, or both, and each value ends on its line. Only the
# text after `|` or `>` goes on below.
VALUE = (
    r"""(?:"[^"\\]*"|'[^']*'|\[[^\[\]{}]*\]|\{[^\[\]{}]*\}"""
    r"""|(?!---|\.\.\.)[^\s"'\[\]{}&*!|>%@`#?,](?:(?!: |:$| #).)*)"""
)
LINE = re.compile(rf"(?:- +)*(?:[\w.-]+:(?: +|$))?(?:{VALUE}|[|>][+-]?)?(?:(?: +|(?<= ))#.*)?")
TEXT = re.compile(r"((?:- +)*)(?:([\w.-]+): +)?[|>][+-]?(?: +#.*)?")
SCOPE = re.compile(r"([a-z-]+): (read|write|none)(?: +#.*)?")
USES = re.compile(
    r"(?:- )?uses: (?:\./\.github/(?:actions/[\w-]+|workflows/[\w-]+\.yml)|[\w.-]+/[\w./-]+@[0-9a-f]{40})(?: +#.*)?"
)
RIGHTS = ("secrets", "starts", "write")
# What anybody with an account can cause, and what then runs with all our rights.
STRANGERS = {"discussion", "discussion_comment", "fork", "gollum", "issue_comment", "issues", "pull_request_target",
             "watch"}
# A shell runs what stands in its script, so the words of a post, a branch or an input must never be put there: they
# go through `env:`. These are the names that hold such words.
EXPRESSION = re.compile(r"\$\{\{(.*?)(?:\}\}|$)")
WORDS = re.compile(r"\b(?:inputs|env|github(?!\.(?:sha|run_id|run_number|run_attempt|repository|workspace)\b))\b", re.I)


def rights_of(text):
    """What the text of a workflow lets it do: what starts it, the scopes it may write, the secrets it reads, which
    of its lines could give it more than can be told here (`unclear`), and what no workflow of ours does (`loose`).

    It reads line by line and takes only the plain forms our files use: any other form is itself said."""
    starts, write, secrets, unclear, loose = set(), set(), set(), [], []
    tops, top, event = set(), None, None  # the names at the left edge, the last of them, how far events stand in
    script, of = None, None  # how far the name of a text stands in, while that text goes on, and that name
    block = None  # how far a `permissions:` line stands in, while its scopes follow
    for number, line in enumerate(text.splitlines(), 1):
        content = line.strip()
        here = f"line {number}: {content[:100]}{' …' if len(content) > 100 else ''}"
        if not content:
            continue
        indent = len(line) - len(line.lstrip())
        in_text = script is not None and indent > script
        if not in_text:
            script = None
        # GitHub fills in `${{ … }}` in a comment of a shell script as well.
        if content.startswith("#") and not (in_text and "${{" in content):
            continue
        if not in_text:
            # A line longer than any of ours is not even tried: one could be written to take the look all day.
            if len(content) > 1000 or not LINE.fullmatch(content) or "\t" in line:
                unclear.append(here)
            if opened := TEXT.fullmatch(content):
                script, of = indent + len(opened[1]), opened[2]
            if indent == 0:
                top, event = content.partition(":")[0], None
                tops.add(top)
                if top == "on" and content != "on:":
                    unclear.append(here)
            elif top == "on":
                event = event or indent
                if indent == event and (name := re.match(r"(\w+):", content)):
                    starts.add(name[1])
                elif indent <= event:
                    unclear.append(here)
        if in_text and of in ("run", "script") or re.match(r"(?:- +)*(?:run|script):", content):
            if any(WORDS.search(one) for one in EXPRESSION.findall(content)):
                loose.append(here)
        if block is not None and indent > block:
            scope = SCOPE.fullmatch(content)
            if scope is None:
                unclear.append(here)
            elif scope[2] == "write":
                write.add(scope[1])
            continue
        block = None
        if re.search(r"\bpermissions\b[\"']?\s*:", content, re.I):
            if content == "permissions:":
                block = indent
            elif content not in ("permissions: {}", "permissions: read-all"):
                unclear.append(here)
        for name in re.finditer(r"\bsecrets\b", content, re.I):
            after = content[name.end():]
            if known := re.match(r"\.(\w+)", after):
                secrets.add(known[1].upper())
            elif re.match(r"\s*(?:$|[^\w\s])", after):
                unclear.append(here)
        # `\x70` in a name could be any of the words looked for here.
        if re.search(r"\\[xuU]", content):
            unclear.append(here)
        if re.search(r"\buses\b[\"']?\s*:", content, re.I) and not USES.fullmatch(content):
            loose.append(here)
    if "permissions" not in tops:
        unclear.append("no `permissions:` at the top, so a setting decides that no job can read")
    if "on" not in tops:
        unclear.append("no `on:` at the top")
    if starts & STRANGERS:
        loose.append(f"starts on {', '.join(sorted(starts & STRANGERS))}")
    # What the token of every job may do is said by the scopes.
    secrets -= {"GITHUB_TOKEN"}
    return {"starts": sorted(starts), "write": sorted(write), "secrets": sorted(secrets),
            "unclear": list(dict.fromkeys(unclear)), "loose": list(dict.fromkeys(loose))}


def few(words, between):
    """The first of a list that others can make as long as they like."""
    more = [f"and {len(words) - MOST_DETAILS} more"] if len(words) > MOST_DETAILS else []
    return between.join(words[:MOST_DETAILS] + more)


def details(lines):
    """Words that others can choose, as quotations."""
    return few([quoted(line) for line in lines], "; ")


def in_words(rights):
    secrets, starts, write = (few([name[:60] for name in rights[kind]], ", ") for kind in RIGHTS)
    parts = [f"starts on {starts}"] if starts else []
    if write:
        parts.append(f"may write {write}")
    if secrets:
        parts.append(f"reads the secrets {secrets}")
    if rights.get("unclear"):
        parts.append("has rights the watch cannot read: " + details(rights["unclear"]))
    return "; it ".join(parts) or "may only read"


def files_of(root):
    """The text of each workflow and each action of a checkout, by its path."""
    found = {}
    for top in (WORKFLOWS, ACTIONS):
        for folder, inside, names in os.walk(os.path.join(root, top)):
            # GitHub runs only what lies in the folder of the workflows itself. A file further in with the name of a
            # workflow must not stand in for it here.
            if top == WORKFLOWS:
                inside.clear()
            for name in sorted(names):
                if name.endswith((".yml", ".yaml")):
                    path = os.path.join(folder, name)
                    with open(path, encoding="utf-8", newline="") as file:
                        found[os.path.relpath(path, root).replace(os.sep, "/")] = file.read()
    return found


def workflow_lines(files):
    """The list's part for the workflows of a checkout."""
    found = {}
    for path, text in sorted(files.items()):
        if path.startswith(WORKFLOWS):
            rights = rights_of(text)
            found[os.path.basename(path)] = {kind: rights[kind] for kind in RIGHTS}
    return found


def look_at_workflows(files, listed):
    """What is not as listed, and what nobody has to act on."""
    found, notes, now = [], [], workflow_lines(files)
    for path, text in sorted(files.items()):
        rights, name = rights_of(text), os.path.basename(path)
        if path.startswith(ACTIONS):
            # An action has the rights of the job that calls it, and starts with it.
            rights["unclear"] = [one for one in rights["unclear"] if one.startswith("line ")]
        elif name not in listed:
            found.append(f"**A workflow that nobody listed is on `main`:** `{name}` {in_words(rights)}.")
        elif {kind: listed[name].get(kind) for kind in RIGHTS} != now[name]:
            found.append(f"**The workflow `{name}` has other rights than listed:** it {in_words(rights)}. "
                         f"Listed: it {in_words(listed[name])}.")
        for lines, what in [(rights["unclear"], "may do more than the watch can tell"),
                            (rights["loose"], "does what no workflow here should: code that is not pinned, a start "
                                              "for strangers with our rights, or words of others in a script")]:
            if lines:
                found.append(f"**`{path}` {what}:** {details(lines)}.")
    for name, line in listed.items():
        # A workflow on its way to main is listed before it is there, so that two merges can come in any order.
        if "coming" in line:
            notes.append(f"`{name}` ({line['coming']}) " + ("is on `main` now: its `coming` mark in the list can go"
                                                            if name in now else "is listed and still to come"))
        elif name not in now:
            found.append(f"**The workflow `{name}` is listed and no longer on `main`.**")
    return found, notes


def lines_to_change(files, listed):
    """What tools/locks.json needs so that it says what the workflows may do: one sentence for each line."""
    now, wanted = workflow_lines(files), []
    for name, line in now.items():
        if name not in listed:
            wanted.append(f"A line is missing: {json.dumps(name)}: {json.dumps(line)}")
        elif {kind: listed[name].get(kind) for kind in RIGHTS} != line:
            wanted.append(f"A line is out of date, it must be: {json.dumps(name)}: {json.dumps(line)}")
    return wanted + [f"The line of {json.dumps(name)} must go: there is no such workflow"
                     for name, line in listed.items() if name not in now and "coming" not in line]


def workflows_at(repo, commits):
    """The commits that `main` has stood at, and {commit: {path of a workflow: git's name for its text}} for `commits`.
    Two fetches bring it all: a question to GitHub for each commit would use up a good part of what the repository may
    ask in an hour."""
    with tempfile.TemporaryDirectory() as folder:

        def git(*words):
            done = subprocess.run(["git", "-C", folder, *words], capture_output=True, encoding="utf-8")
            if done.returncode != 0:
                raise SystemExit(f"::error::git {words[0]}: {done.stderr.strip()}")
            return done.stdout

        git("init", "--quiet", "--bare")
        fetch = ["fetch", "--quiet", "--no-tags", "--filter=blob:none"]
        git(*fetch, f"{GITHUB}/{repo}", "+refs/heads/main:refs/heads/main")
        stood_at = set(git("rev-list", "--first-parent", "main").split())
        # These come without their history, which would cut that of main short: so main was read first.
        if commits:
            git(*fetch, "--depth=1", f"{GITHUB}/{repo}", *commits)
        at = {}
        for commit in commits:
            lines = git("ls-tree", "-z", commit, f"{WORKFLOWS}/").split("\0")
            at[commit] = {line.partition("\t")[2]: line.split()[2] for line in lines if line}
        lines = git("ls-tree", "-z", "main", f"{WORKFLOWS}/").split("\0")
        at["main"] = {line.partition("\t")[2]: line.split()[2] for line in lines if line}
    return stood_at, at


# The one workflow made to run from a branch: a delivery of labels starts it there, where it holds no key and only
# starts itself again on main (ADR-0171). It is no news as long as the branch has main's own text of it.
DELIVERY = (f"{WORKFLOWS}/label-take.yml", "labels/incoming")


def look_at_branches(repo, now, since):
    """Workflows that ran lately with rights of their own, from a commit where `main` never stood. Whoever may push a
    branch can change there what such a run does, with the repository's secrets, and no rule on main stops it.

    A run that read secrets is said to the owner. One that could only write is a note: who may push a branch can do
    the same without a workflow, and an alarm for nothing teaches not to read the next one. `since`: the first day
    that counts."""
    found, notes, ran = [], [], []
    for before in range(LATELY + 1):
        day = (now - datetime.timedelta(days=before)).date().isoformat()
        if day < since:
            break
        runs = every(f"repos/{repo}/actions/runs?created={day}", "workflow_runs")
        if len(runs) >= MOST_RUNS:
            found.append(f"**On {day} so many workflows ran that GitHub does not show them all:** the runs from "
                         "branches could not all be looked at.")
        # A fork's run gets no secret and a token that can only read. What GitHub runs by itself has no file here.
        ran += [run for run in runs if run["path"].startswith(WORKFLOWS)
                and (run["head_repository"] or {}).get("full_name") == repo]
    # The commit decides what is main's, not the name: a tag may be called main too.
    stood_at, at = workflows_at(repo, sorted({run["head_sha"] for run in ran}))
    rights, said = {}, set()
    for run in ran:
        path, branch = run["path"].partition("@")[0], run["head_branch"]
        name = at[run["head_sha"]].get(path)
        if run["head_sha"] in stood_at or name is None or (path, branch) in said:
            continue
        if (path, branch) == DELIVERY and name == at["main"].get(path):
            continue
        if name not in rights:
            text = base64.b64decode(gh(f"repos/{repo}/git/blobs/{name}")["content"])
            rights[name] = rights_of(text.decode("utf-8", "replace"))
        if rights[name]["write"] or rights[name]["secrets"] or rights[name]["unclear"]:
            said.add((path, branch))
            to = found if rights[name]["secrets"] or rights[name]["unclear"] else notes
            to.append(f"**A workflow with rights of its own ran from the branch {quoted(branch, 80)}** on "
                      f"{run['created_at'][:10]}: {quoted(os.path.basename(path), 80)} {in_words(rights[name])}. "
                      f"[The run]({run['html_url']}).")
    return found, notes


# ---- the rules on main ----


def repository_of(repo):
    answer = gh(f"repos/{repo}")
    # The home page is the link that the page itself gives to its visitors.
    return {name: answer[name] for name in ("archived", "default_branch", "homepage", "visibility")}


def rules_of(repo):
    """Every rule set of the repository by its number, in the list's form."""
    found = {}
    for one in every(f"repos/{repo}/rulesets"):
        rule = gh(f"repos/{repo}/rulesets/{one['id']}")
        parts = {}
        for part in rule["rules"]:
            # A rule without parameters is `true`: an empty value would mean the same as no rule.
            parts.setdefault(part["type"], []).append(part.get("parameters") or True)
        found[str(rule["id"])] = {
            # Who may pass the rule by is shown only to those who may change it, never to the job. The date below
            # is shown to everybody, and moves when the rule is changed.
            "bypass_actors": rule.get("bypass_actors") or [],
            "changed": rule["updated_at"],
            "conditions": rule["conditions"],
            "enforcement": rule["enforcement"],
            "name": rule["name"],
            "rules": {kind: all_of[0] if len(all_of) == 1 else all_of for kind, all_of in sorted(parts.items())},
            "target": rule["target"],
        }
    return found


def look_at_rules(repo, listed):
    found = []
    if other := list(unlike(listed["repository"], repository_of(repo))):
        found.append(f"**The repository itself is not as listed:** {details(other)}.")
    there = rules_of(repo)
    for number, rule in listed["rules"].items():
        name, page = quoted(rule["name"]), f"https://github.com/{repo}/rules/{number}"
        if number not in there:
            found.append(f"**A rule that protects the repository is gone:** {name}.")
        elif other := list(unlike(rule, there[number])):
            found.append(f"**The rule {name} was changed:** {details(other)}. [The rule]({page}) also shows who may "
                         "pass it by.")
    for number in sorted(there.keys() - listed["rules"].keys()):
        found.append(f"**There is a rule that nobody listed:** {quoted(there[number]['name'])}.")
    return found


# ---- releases ----


def digest(content):
    return hashlib.sha256(content).hexdigest()


def line_of(release, commit):
    """A published version in the list: its commit, the words of its page, and the file that names the SHA-256 of
    every other."""
    sums = next((one for one in release["assets"] if one["name"] == SUMS), {})
    return {
        "commit": commit,
        "notes": digest(f"{release['name']}\n{release['body']}".replace("\r\n", "\n").encode()),
        "sums": (sums.get("digest") or "").removeprefix("sha256:"),
    }


def look_at_files(repo, release):
    """What is wrong with the files of a published version, by themselves."""
    wrong, sums, files = [], {}, {}
    for one in release["assets"]:
        name, by = one["name"], one["uploader"]["login"]
        files[name] = (one["digest"] or "").removeprefix("sha256:")
        if by != BOT:
            wrong.append(f"{name} was put there by {by}, not by the release job")
        if not name.endswith(MADE):
            wrong.append(f"{name} is not a file that the release job makes")
        if one["created_at"] > release["published_at"]:
            wrong.append(f"{name} was put there on {one['created_at'][:10]}, after the version was published")
        if name == SUMS:
            content = gh_bytes("-H", "Accept: application/octet-stream", f"repos/{repo}/releases/assets/{one['id']}")
            if digest(content) != files[name]:
                wrong.append(f"{SUMS} is not what GitHub says it is")
            for line in content.decode("utf-8", "replace").splitlines():
                if match := SUM_LINE.fullmatch(line):
                    sums[match[2]] = match[1]
                else:
                    wrong.append(f"a line of {SUMS} that cannot be read: {line}")
    if SUMS not in files:
        wrong.append(f"it has no {SUMS}")
    for name in sorted(sums.keys() | files.keys() - {SUMS}):
        if name not in files:
            wrong.append(f"{name} is in {SUMS} and gone from the page")
        elif sums.get(name) != files[name]:
            wrong.append(f"{name} is not the file that {SUMS} names")
    return wrong


def look_at_origin(repo, release, commit):
    """What is wrong with where a version comes from: asked once, before it is listed."""
    wrong = []
    file = gh_or_none(f"repos/{repo}/contents/app/src-tauri/tauri.conf.json?ref={commit}")
    version = json.loads(base64.b64decode(file["content"])).get("version") if file else None
    if release["tag_name"] != f"v{version}":
        wrong.append(f"the version at its commit is {version}")
    if gh(f"repos/{repo}/compare/{commit}...main")["status"] not in ("ahead", "identical"):
        wrong.append("its commit is not on main")
    gate = f"actions/workflows/accuracy-gate.yml/runs?head_sha={commit}&status=success&per_page=1"
    if not gh(f"repos/{repo}/{gate}")["workflow_runs"]:
        wrong.append("the accuracy gate has not passed on its commit")
    with tempfile.TemporaryDirectory() as folder:
        for one in release["assets"]:
            if not one["name"].endswith(PROVEN):
                continue
            # Its name is GitHub's, but it is not ours to trust as a path.
            path = os.path.join(folder, "file")
            with open(path, "wb") as target:
                subprocess.run(["gh", "api", "-H", "Accept: application/octet-stream",
                                f"repos/{repo}/releases/assets/{one['id']}"], stdout=target, check=True)
            proof = subprocess.run(
                ["gh", "attestation", "verify", path, "--repo", repo, "--source-digest", commit,
                 "--signer-workflow", f"{repo}/{WORKFLOWS}/release.yml", "--deny-self-hosted-runners"],
                capture_output=True,
            )
            if proof.returncode != 0:
                wrong.append(f"nothing proves that the release job built {one['name']} from its commit")
    return wrong


def published(repo):
    """(the published releases by their tag, the commit of every tag)."""
    releases = {one["tag_name"]: one for one in every(f"repos/{repo}/releases") if not one["draft"]}
    return releases, {one["name"]: one["commit"]["sha"] for one in every(f"repos/{repo}/tags")}


def look_at_releases(repo, listed):
    found = []
    releases, tags = published(repo)
    for tag, release in releases.items():
        name, commit = f"{quoted(tag, 80)} (published on {release['published_at'][:10]})", tags.get(tag)
        if tag in listed["other_releases"]:
            strangers = [f"{one['name']} was put there by {one['uploader']['login']}" for one in release["assets"]
                         if one["uploader"]["login"] != BOT]
            if strangers or not release["prerelease"]:
                more = strangers or ["it is no longer marked as a pre-release"]
                found.append(f"**The release {name} is not as its job makes it:** {details(more)}.")
            continue
        if not VERSION.fullmatch(tag):
            found.append(f"**A release that nobody expects:** {name}, by {quoted(release['author']['login'])}.")
            continue
        wrong = look_at_files(repo, release)
        if tag in listed["releases"]:
            wrong += unlike(listed["releases"][tag], line_of(release, commit))
            if wrong:
                found.append(f"**The version {name} is not as it was published:** {details(wrong)}.")
            continue
        wrong += look_at_origin(repo, release, commit) if commit else ["it has no tag"]
        if wrong:
            found.append(f"**A version was published that did not come from our release job as it should:** {name}, by "
                         f"{quoted(release['author']['login'])}: {details(wrong)}.")
        else:
            line = f"{json.dumps(tag)}: {json.dumps(line_of(release, commit))}"
            found.append(f"**A new version was published:** {name}, by {quoted(release['author']['login'])}. Its "
                         "files, its commit and their origin are in order. It is not in the list yet: under "
                         f"`releases` in `tools/locks.json` goes {quoted(line)}.")
    for tag in sorted(listed["releases"].keys() - releases.keys()):
        found.append(f"**A published version is gone:** {quoted(tag, 80)}.")
    for tag in sorted(tags.keys() - releases.keys()):
        found.append(f"**There is a tag without a release:** {quoted(tag, 80)}, at the commit {tags[tag][:7]}.")
    return found


# ---- the watch itself ----


def look_at_itself(repo, now):
    """Whether one of the watch's own files is another than some days ago. The commit is taken from a run of then:
    GitHub dates a run, but whoever makes a commit writes its date."""
    runs = gh_or_none(f"repos/{repo}/actions/workflows/job-watch.yml/runs?branch=main&status=success&per_page=100")
    ours = [run for run in runs["workflow_runs"] if run["event"] in ("schedule", "workflow_dispatch")] if runs else []
    before = (now - datetime.timedelta(days=LATELY)).strftime("%Y-%m-%dT%H:%M:%SZ")
    then = next((run for run in ours if run["created_at"] <= before), ours[-1] if ours else None)
    if then is None:
        return []

    def content(path, commit):
        return (gh_or_none(f"repos/{repo}/contents/{path}?ref={commit}") or {}).get("sha")

    other = [path for path in OWN if content(path, then["head_sha"]) != content(path, "main")]
    links = ", ".join(f"[{path}](https://github.com/{repo}/commits/main/{path})" for path in other)
    return [f"**The list of locks, or the watch itself, was changed in the last days:** {links}."] if other else []


# ---- the list ----


def read_list():
    with open(LIST, encoding="utf-8") as file:
        return json.load(file)


def text_of(value, levels, indent=1):
    if not levels or not isinstance(value, dict) or not value:
        return json.dumps(value, ensure_ascii=False)
    pad = " " * indent
    lines = [f"{pad}{json.dumps(name)}: {text_of(one, levels - 1, indent + 1)}" for name, one in value.items()]
    return "{\n" + ",\n".join(lines) + "\n" + pad[1:] + "}"


def list_text(listed):
    lines = [f" {json.dumps(name)}: {text_of(part, LEVELS.get(name, 0), 2)}" for name, part in listed.items()]
    return "{\n" + ",\n".join(lines) + "\n}\n"


def accept(part):
    listed = read_list()
    if part == "workflows":
        coming = {name: line for name, line in listed["workflows"].items() if "coming" in line}
        listed["workflows"] = dict(sorted({**coming, **workflow_lines(files_of(ROOT))}.items()))
    elif part == "rules":
        repo = os.environ["GITHUB_REPOSITORY"]
        listed["repository"], listed["rules"] = repository_of(repo), rules_of(repo)
    else:
        repo = os.environ["GITHUB_REPOSITORY"]
        releases, tags = published(repo)
        new = releases.keys() - listed["releases"].keys() - set(listed["other_releases"])
        for tag in sorted(new, key=lambda tag: releases[tag]["published_at"]):
            wrong = look_at_files(repo, releases[tag]) + look_at_origin(repo, releases[tag], tags[tag])
            if wrong or not VERSION.fullmatch(tag):
                raise SystemExit(f"::error::{tag} is not listed: {'; '.join(wrong) or 'not a version'}")
            listed["releases"][tag] = line_of(releases[tag], tags[tag])
    with open(LIST, "w", encoding="utf-8") as file:
        file.write(list_text(listed))


def look(repo, now):
    """What differs, which looks failed, and notes: a look that fails must not hide what another finds."""
    listed = read_list()
    found, failed, notes = [], [], []

    def with_notes(said):
        notes.extend(said[1])
        return said[0]

    for name, one in {
        "the rules on main": lambda: look_at_rules(repo, listed),
        "the releases": lambda: look_at_releases(repo, listed),
        "the workflows on main": lambda: with_notes(look_at_workflows(files_of(ROOT), listed["workflows"])),
        "the runs from branches": lambda: with_notes(look_at_branches(repo, now, listed["since"])),
        "the watch's own files": lambda: look_at_itself(repo, now),
    }.items():
        try:
            found += one()
        except (Exception, SystemExit) as error:
            failed.append(f"{name}: {quoted(f'{type(error).__name__}: {error}')}")
    return {"found": found, "failed": failed, "notes": notes}


def main():
    words = sys.argv[1:]
    if words[:1] == ["look"] and len(words) == 2:
        said = look(os.environ["GITHUB_REPOSITORY"], datetime.datetime.now(datetime.timezone.utc))
        os.makedirs(os.path.dirname(os.path.abspath(words[1])), exist_ok=True)
        with open(words[1], "w", encoding="utf-8") as file:
            json.dump(said, file, indent=1)
        print("The locks:" if said["found"] or said["failed"] else "The locks are as listed.")
        for one in said["found"] + [f"not looked at: {one}" for one in said["failed"]] + said["notes"]:
            print(f"- {one}")
    elif words[:1] == ["accept"] and words[1:] in (["rules"], ["releases"], ["workflows"]):
        accept(words[1])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
