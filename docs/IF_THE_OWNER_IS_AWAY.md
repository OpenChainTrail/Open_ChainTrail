# If the owner is away

ChainTrail has no server and no bill: a copy already installed goes on working. This page is for somebody
with rights on the repository who has to keep it going meanwhile. How to work on it is in
[CONTRIBUTING.md](../CONTRIBUTING.md); the AI agents' rules are in [AGENTS.md](../AGENTS.md).

## What it needs
Secrets, under Settings → Environments → `keys`, which only runs on `main` may read (ADR-0131). Only the accuracy gate and
the daily live check use them. Each is a free key; if one stops working, make an account at the service and save a new key
under the same name. Never write a key anywhere else: one saved under Secrets and variables → Actions can be read from any branch.

| Secret | What for | Without it |
|---|---|---|
| `CT_ALCHEMY_KEY` | Reads Ethereum, Arbitrum, OP Mainnet and Base, and checks Tron (alchemy.com) | The gate fails: no release |
| `CT_INFURA_KEY` | The second source those are checked against (infura.io) | The gate fails: no release |
| `CT_TRONGRID_KEY` | Faster reading and checking of Tron | Slower only |
| `CT_BLOCKSTREAM_CLIENT_ID`, `CT_BLOCKSTREAM_CLIENT_SECRET` | Bitcoin's second source, through an account | The public address is asked, which is meant for light use |

GitHub makes `GITHUB_TOKEN` itself. The variable `LABELS_AUTO_MERGE`, set to `off`, stops labels from merging by
themselves. The secret `LABELS_PR_TOKEN`, in the same place, opens the weekly label pull request and Copilot's (ADR-0183); when it has run out (a year at most),
somebody presses "Approve workflows to run" on that pull request instead (ADR-0106); Copilot's jobs then stop until there is a new one.

The password that signs the weekly label file is kept apart, under Settings → Environments → `labels`, as
`LABELS_SIGNING_KEY` (ADR-0130). Only its owner has a copy. If it is lost, save a new one (50 random characters or more),
start "Publish labels" by hand, and add the public key it prints to `PUBLIC_KEYS` in
`crates/ct-service/src/label_update.rs`: copies from the next version on take the new files, older ones keep the labels
they have. To stop label files at once, switch off the workflow "Publish labels" in the Actions tab.

## What runs by itself
- **Every pull request and every merge:** CI. The macOS tests and the installers for testing are made after a merge;
  an hourly job starts the Mac's again when GitHub had no Mac free (ADR-0108, ADR-0126).
- **Sundays:** the label refresh (ADR-0106). Services' own lists and official acts merge when CI is green; other
  people's lists wait as a pull request for a reader.
- **Every day:** "Publish labels" puts the labels of three days ago, if they changed, into the release `labels`, where
  installed copies look once a week (ADR-0130). Never delete that release: the program would find no new labels.
- **Every day:** one small stored payment per chain is traced live, to see when a source changes its answers. **Twice a day:**
  the job watch looks whether every scheduled job ran and whether the locks on the repository are as `tools/locks.json` lists
  them (ADR-0131). What it can't see, look at now and then: who has
  access, the secrets, two-step sign-in, that outsiders' runs need approval, and who may pass a rule by (on 2026-12-25: nobody
  on `main`, only the owner on versions).
- **Every four hours:** Copilot does the oldest waiting "For Copilot" issue and leaves a draft pull request, or a comment where the issue asks a question (ADR-0183). It spends
  the monthly credits of the owner's Copilot plan and stops when they are used up. To end it, switch off the workflow "Copilot jobs".
- **On Claude's schedule:** the rounds in [UPKEEP.md](UPKEEP.md). Answers to posts go out through the workflow "Reply".
- **Sundays:** the mutation run and the coverage report. Neither blocks anything.
- **Mondays, and with every change:** the security scan. Its findings are under "Security and quality", where only the owner
  sees them. GitHub's "default setup" for CodeQL has to stay off, or this scan's results are refused (ADR-0131).
- **Every half hour or so (each run starts the next through the environment `sideshift-timer`):** SideShift's public list of swaps is saved on the branch
  `data/sideshift-swaps` (ADR-0128). Nobody else writes that branch, and it must not be deleted: what it holds cannot
  be had again.
- **Thursdays:** Dependabot's pull requests for newer libraries, and once a month for a newer Rust. Take them in together,
  on one branch: how is in [ADR-0126](decisions/0126-red-means-something-is-broken.md).
- **Issues to look for:** the ones labelled `agents` (something failed on the Mac, planted bugs no test noticed) and
  "Weekly label refresh: what needs a look"; "For the owner: the watch over the repository found something". They are rewritten, and close by themselves.

GitHub stops scheduled runs after 60 days without a commit: switch them on again in the Actions tab.

## How to release
The full rules are [ADR-0034](decisions/0034-release-pipeline.md). All from the Actions tab, on one commit of `main`:
1. Raise the version in every manifest (`python3 -B tools/check_versions.py` names one that was missed), date the
   entry in [CHANGELOG.md](../CHANGELOG.md), merge. With it, make the list of Tron's empty slots again
   (`tools/tron_blocks.py` says how); an old one makes the app slower and never wrong.
2. Wait until "CI" and "macOS tests" have passed on that commit.
3. Run "Accuracy gate" on it: about six hours, at most twice a day (free quotas). A part that ran out of time may
   be run again. **A part that found a wrong fact may not:** find the bug, and start over with a new commit.
4. Run "Release installers" on it. It refuses a commit without all three, then makes a draft.
5. Read `WHATS-NEW.md` on the draft: what is new, changed and gone, listed by a program from the code (ADR-0136).
   Something gone that nobody meant to remove is a reason to stop.
6. Try an installer from the draft, then publish it by hand, signed in as the repository's owner. Publishing makes the
   version's tag, and the rule "Versions" lets only the owner make, move or delete a tag `v…`: the workflows and the AIs'
   account `chaintrail-bot` can prepare a version and not put it out. If GitHub refuses the tag, look at that rule's
   bypass list: it must hold the owner.

A commit made after the gate needs the gate again, even one that changes only a document.

## What comes first, and what may wait
- **First:** a security report (the Security tab, [SECURITY.md](../SECURITY.md)); a wrong fact or a wrong label
  ([LABEL_CORRECTIONS.md](LABEL_CORRECTIONS.md)); a red CI run on `main`.
- **May wait:** the roadmap, dependency updates without an advisory, other people's label lists, a release.
- **Leave for the owner:** anything that costs money, code signing, the licence, and changes to the accuracy rules
  ([ADR-0015](decisions/0015-accuracy-standard.md)). No release is better than one past the gate.
