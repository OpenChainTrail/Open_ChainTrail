# 0106: The label sources are read again every week by themselves, and a list says which names are missing most

**Status:** Accepted (2026-12-22). The owner asked for ideas for the constant development of the labels and
approved these two.

## Context
Every pack is made by a tool that reads a published source, and each was run by hand, when somebody thought
of it. Exchanges change wallets every few weeks, THORChain's vaults every few days, and a sanctions list
whenever one is published: a label nobody refreshes is slowly wrong. And which name to look for next was
picked from whatever trace somebody had last looked at.

Reading unattended has its own danger. A source that answers with half a list, an error page or another
format would, taken as it comes, take away good labels, or give a name to the wrong address, with nobody
looking.

## Decision
1. **Weekly, free, as a pull request.** `.github/workflows/label-refresh.yml` runs every Sunday (every Monday until 2026-12-24) on GitHub's
   free runners. `tools/refresh_labels.py` runs the import tools as they are, one source after another, and
   judges what each did to the packs before keeping any of it. No key is used: no source in it needs one.
2. **A source that fails never costs a label.** Where a tool fails, times out, writes a file that does not
   parse, touches another source's pack, empties a pack, would take away or rename more than a quarter of a
   pack at once, or lists over a quarter fewer addresses than before (addendum of 2026-12-27), its packs are put
   back exactly as they were and it is reported, in the pull request and in one issue that is kept current and
   closes when every source answers.
3. **Two pull requests, by who says it.**
   - *Merges by itself on green checks:* what a service states about its own addresses and official acts, as
     long as nothing in it is a judgement: only new labels, and listings the exchange itself ended (kept,
     with their last date).
   - *Waits for a reader:* everybody else's lists, forfeiture notices, and from the first kind any source
     that takes a label away, changes whose an address is, names an address another pack gives to somebody
     else, adds unusually many at once, lists over a twentieth fewer addresses than before, replaces more than half
     of them or names an address that an address set gives to somebody else.
   The first real run showed why. The forfeiture notices of that week named two of Binance's own wallets,
   through which seized money had passed, and the tool would have labelled them as forfeited property. The
   tool now leaves out an address an exchange or service lists as its own, on every EVM chain, and that
   source always waits.
   What a service's list, a protocol's registry or L2BEAT drops is not taken away: a closed bridge and a
   replaced deposit address are still where old payments went. The refresh writes such a label back with
   the date it was last listed, at most Medium, as ADR-0044 does for exchanges' lists (`keep_ended`; the
   import tool run by hand does not, so these packs are refreshed through `tools/refresh_labels.py`).
4. **The merge is the ordinary one.** The checks that merge a pull request run on it, all of them. The
   repository variable `LABELS_AUTO_MERGE` set to `off` stops the merging and nothing else. A merge is not a
   release: new labels reach people with the next version, after the accuracy gate, as always.
5. **The job that reads cannot write.** The outside world is read, and code is built, with a read-only
   token; the job that pushes runs nothing of what was read, and stops if anything but label files comes out
   of it. A branch somebody has added a commit to is never written over.
6. **What is left out is said every week.** Refreshes that are too heavy for every week or ask for a login
   or a reader are listed with their reason in the tool (`LEFT_OUT`) and in the pull request:
   OKX's deposit addresses, WalletExplorer, Tronscan's tags, the wallets spent with published addresses,
   pools read from the chain, the EU list, and every pack written by hand from a document.
7. **The most-wanted list.** `docs/MOST_WANTED.md`, written by `cargo run --release -p ct-verify --example
   most_wanted -- --write`, ranks the busy wallets without a name at which our own stored test traces end:
   the short-trace sets, the golden cases and the court records' published starts. Never a person's trace:
   the app sends none. It ranks by how many separate starts end there, a court filing counting as one, and
   the weekly run writes it again, so a wallet that got its name drops off.
8. **The list never spoils the measure.** `named_ends` measures how many sampled payments end at a name.
   Working down a list made from the same payments would raise that number and nothing else, so half of each
   sampled set (the even starts) is held out: the list does not show their ends, and the measure on that
   half stays honest.

## Consequences
- A pack's date says when its list was last read, never more than about five weeks behind for a source
  that answers.
- A person reads one pull request a week at most, with what was added, changed and gone, by source.
- GitHub stops scheduled workflows in a repository without activity for 60 days; a merge every few weeks
  is activity.
- If the repository does not let a workflow open a pull request (Settings, Actions, General), the branch
  is still pushed and the issue says so with the link that opens it.

## Addendum, 2026-12-23: a signed commit
(The cause given here was not the whole of it: see the next addendum.)

The first full run stopped at the merge. The rule on main asks for a person's approval of a commit GitHub
cannot tie to an account, and a commit made by git inside a job is one. The owner decided that
`labels/weekly` merges without a person from now on. The job therefore has GitHub make that one commit
itself (same files, same message), which signs it as the job's account. The rule on main stays as it is, and
every required check still has to pass. `labels/weekly-review` is not signed: it needs a person's approval.
`LABELS_AUTO_MERGE` set to `off` still stops the merging.

## Addendum, 2026-12-23: the checks start with the owner's key
With the signed commit the merge was refused again: the six required checks were "expected". GitHub holds the
checks of a pull request that a workflow opened until somebody with write access presses "Approve workflows
to run" on it, and checks a workflow starts itself do not count for the rule on `main`. After that press the
checks of the first `labels/weekly-review` pull request ran, passed, and it could be merged.

So the refresh no longer starts checks of its own. It opens the `labels/weekly` pull request with a key the
owner keeps in the environment `keys` (ADR-0131), `LABELS_PR_TOKEN`: a fine-grained token for this repository that may
write pull requests and nothing else, so it can change no code. The checks then start by themselves, and `.github/workflows/label-merge.yml` merges `labels/weekly` when the checks have passed.
It takes only the refresh's own signed commit, checks out nothing, and asks for an ordinary merge, so the
rule on `main` decides. Checks that failed are started once more, never twice.

Without the key, or when it has run out (a year at most), the job opens the pull request with its own token,
says so in its issue, and a person presses the button. `labels/weekly-review` is always opened that way:
it needs the owner's approval (since 2026-12-27 Claude may give it: last addendum), and GitHub lets nobody approve a pull
request of their own.
Every run tries the key without making anything, and the job's issue says when GitHub refuses it or it ends
within 30 days.

## Addendum, 2026-12-24: what is merged reaches installed copies
A refresh used to reach people with the next version only. Now a daily job publishes the packs of `main`, three days after
their checks passed, as a signed file that installed copies fetch once a week ([ADR-0130](0130-weekly-label-file.md)). Nothing
changes in what merges by itself and what waits for a reader; the three days are the time in which a wrong label merged on
Sunday can still be taken back before anybody has it.

## Addendum, 2026-12-27: a list that replaces its addresses is not a list cut short
The first run on a Sunday refused Bitstamp's own list: "157 of 612 labels would be lost or renamed at once: the
list may be cut short". It was not. The list had grown to 665 addresses. Bitstamp replaces about a quarter of its
addresses between two reads, whatever the time between them: 187 of 653 from 20 to 22 December, 191 of 684 by the
23rd, 157 of 612 by the 27th; of the 377 replaced before, two had come back. The rule counted an address the exchange
no longer lists as a label lost, though such a label stays, with the date it was last listed. It would have refused the
list every week, and the labels would have gone out of date with a false reason in the job's issue.

A list cut short is a shorter list, so that is what is measured now: how many addresses the source lists after the
read against how many it listed before.
- More than a quarter fewer, or more than a quarter of the labels taken away or renamed: refused, as before.
- More than a twentieth fewer, or more than half of the list replaced at once: a person reads it first. The second limit
  is for a source that answers with somebody else's list of the same length.
- Otherwise the new addresses are added, the replaced ones keep their name with their last date at most Medium, and
  the pull request merges by itself.

Tried on the list as it was read that day, this alone was not enough. Three more things would have held it back, each
of them harmless, and most of them every week:
- Two addresses Bitstamp had stopped listing were listed again. That counted as a label that says something else now;
  it is counted as "listed again" and merges.
- Eight of the 208 new addresses stand in an address set that already names Bitstamp. They now stay in both
  ([ADR-0062](0062-built-in-address-sets.md), addendum of the same day); only a set that names somebody else is a reason to
  wait.
- A test named one address as one Bitstamp lists today, and Bitstamp lists it no more: the checks would have been red. A
  test names no address of a list that changes by itself as one listed now; it reads them from the pack.

The same day's list of other sources showed two faults of the import tools, which the reading before the merge is there
for. `tools/import_forfeiture_notices.py` cut the court case number "26 CR. 269 (JAV)" to "26": it now keeps
all of a number, up to the semicolon that ends it, without the judge's initials in brackets. And
`tools/import_thefts.py` took wallets that belong to a theft's victim
([ADR-0044](0044-label-sources-and-basis.md), addendum of the same day).

## Addendum, 2026-12-27: who reads other people's lists
Until now the names in `labels/weekly-review` waited for the owner's approval. The owner decided that Claude may let them in,
every week from now on: Claude reads each new name, lets the good ones in and tells the owner the numbers every Sunday. This is
for names from the lists the job reads already. A new source, and anybody's code, still waits for the owner.

How the list is read, each Sunday after the run:
1. Every new name, never a sample, beside the words of its source: the researcher's note, the notice, the project's file.
2. A name is fine when the source says what the label says. A thief's wallet is not also called the victim's or a service's, a
   case number is whole, a company's wallet stands in that company's own file, and role and date are the source's.
3. Where another label gives the same address to somebody else, both sources are read, and the wrong label goes.
4. A fault is mended in the import tool, by a rule where it can happen again and otherwise by the tool's list of corrections
   ([LABEL_CORRECTIONS.md](../LABEL_CORRECTIONS.md)), so that the next run does not bring it back. Then the job runs once more, and
   only a list without a known fault is approved.
5. The numbers go into the Sunday report: read, let in, left out and why.

The first list so read, that of 2026-12-27: 117 names, 114 fine, three with the faults of the addendum above. Written anew after
those were mended, it held three names more: Huobi's own wallets, which an address set names already. The mending had changed what
the search of the sets hands back, and the import of the mining pools asks it too. So a list written anew is read anew, against
the one read before.
