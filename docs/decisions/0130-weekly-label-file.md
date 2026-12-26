# 0130: An installed copy fetches new labels by itself, once a week

**Status:** Accepted (2026-12-24, the owner's decision: "Yes, by itself every week")

## Context
The label sources are read again every week (ADR-0106), but what they gave reached people only with the next
version. Exchanges change wallets every few weeks and a sanctions list changes whenever one is published, so a
copy that nobody updates names fewer and fewer of the wallets where money ends. A wrong label taken out of the
repository stayed in every installed copy in the same way.

Until now the app asked for nothing by itself. The owner was offered a button and chose the app doing it by
itself. That is the one thing it does unasked that no lookup started, so it has to be said where people see it,
be easy to switch off, and send nothing about them.

## Decision

### What the app does
1. **The labels stay built in.** Every version holds the whole list, as before. The label file comes on top of it: a copy
   that never fetches one works as it always did.
2. **Once a week the desktop app looks for a newer label file** on this project's own releases page, by itself. It
   sends no more than any download does: GitHub sees the internet address (or the proxy's) and the app's name and
   version. Nothing about the person, their lookups or their cases is in it.
   - The first look comes an hour or more after the app was started for the first time, so the line on the start page
     that says so ("Get them now", "Turn this off") has been there before anything was sent.
   - A look that fails is said in Settings, never as a warning on the page, and is tried again six hours later while
     the app is open.
   - Settings has the switch, the date of the labels in use, when it last looked, and "Look for new labels now".
     Switched off, the app asks for nothing; the labels it has stay.
   - `chaintrail serve` and the command line never look by themselves. Both can when told to: `chaintrail labels update`.
3. **What was fetched is used by every new trace.** A trace that is running keeps the labels it started with. A trace's
   record names the label data it used, pack by pack with each one's digest, as before; a pack from a label file says
   so, with the commit its file can be compared with.
4. **The person's own labels stay on top.** The one exception is mended: a sanctions list fetched with "Update the
   OFAC list now" replaced the built-in one for ever, also a newer one. Now the newer of the two counts.

### What keeps it honest
5. **Signed.** The label file's description is signed (Ed25519). The app holds the public key and checks the signature
   and the file's digest after every download and at every start; a file that does not pass is not used. The private
   key is worked out inside one GitHub job from a password only the owner has saved: the secret `LABELS_SIGNING_KEY` of the
   repository's environment `labels`, which gives it to a run on `main` and to nothing else. Nobody else has seen it, no Claude
   session either. That job runs none of the code the check built: it is told two commits, a digest and a count, makes the file
   again from the repository and signs it only where the digest is the same. A build without a public key asks for nothing.
6. **Three days in public first.** A label file holds the labels of the newest commit of `main` whose checks had passed three
   days earlier (counted from the checks, not from a commit's own date, which whoever makes it can set), or of the newest
   published version where that is later. A wrong label merged on Sunday can so be seen and taken back before
   any installed copy reads it. A **correction** does not wait: a pack named in `data/label-corrections.toml` is taken as it
   is now, so a label found wrong is gone from the next day's file.
7. **Only from a commit that passed CI**, whose tests read every pack, compare the labels with each other and hold the
   measured error rates (ADR-0035). The accuracy gate checks facts, not labels, and is not run for a label file.
8. **A file that shrinks is not published**, and not used if it were: the publishing job stops where a quarter of the
   labels, or a pack of the last file without a correction that names it, would be gone. A person can start it by hand
   with `allow_shrink` where the first is on purpose; nothing lifts the second. The app refuses a file with
   fewer than half of its built-in labels.
9. **Never backwards.** The app takes a label file only when it is newer than the one it has and not older than the labels
   its own version was built with. After a new version is installed, a label file older than its built-in labels is ignored.
10. **A version reads only what it understands.** A pack with a field, a category or an address set this version does not
    know keeps the version built into it, and Settings says how many did. Address sets (ADR-0062) are not in the
    file: a pack that names one is taken where its sets are the ones built in, else it stays as built in. For that a
    pack with an unknown field is refused everywhere now, a misspelled one in a pack of our own included.

### What it costs
Nothing. GitHub serves release files free of charge for public repositories. A file is about 5 MB.

GitHub counts how often each file was downloaded and shows the number to everyone. It is the only thing the project
learns: about how many copies look, never which.

## The files (format 1)
Both are assets of one release that is not a version, tagged `labels` and marked a pre-release; the version check
(ADR-0065) passes over it.

`labels.json`, the description:
```json
{"signed": "<the text below, as a string>", "signatures": ["<base64 of 64 bytes>"]}
```
The signatures are over the UTF-8 bytes of `signed`, exactly as they stand. One that fits one of the app's public keys is
enough, so a key can be changed by signing with the old and the new one for a while. `signed` is itself JSON:
```json
{
  "for": "chaintrail-labels",
  "format": 1,
  "edition": 1798329600,
  "labels_of": 1798070400,
  "commit": "<40 hex digits: the commit of main the packs are from>",
  "corrected": {"commit": "<40 hex digits>", "packs": ["court-seizures"]},
  "file": "labels-20261227-000000.json.gz",
  "bytes": 5012345,
  "sha256": "<64 hex digits: of the file as downloaded>",
  "packs": 137,
  "labels": 187654,
  "app": {"version": "0.1.0", "published": "2027-01-10"}
}
```
- `edition`: when it was made, in Unix seconds, always larger than the last one's. `labels_of`: when `commit` was made.
- `corrected`: the packs taken from a later commit than `commit` (point 6), by id, and that commit; `null` where there
  are none.
- `file`: always `labels-YYYYMMDD-HHMMSS.json.gz`, the edition's time in UTC. The app reads no other name.
- `labels`: addresses listed in the packs themselves, address sets not counted.
- `app`: the newest published version of ChainTrail, or `null`. The app can so say that a newer one is out without
  another request; it still installs nothing (ADR-0065).

`labels-….json.gz`, the packs: gzip of
```json
{"format": 1, "packs": [{"file": "ofac-sdn.toml", "text": "<the file of data/labels, byte for byte>"}]}
```
every pack of `data/labels`, in the order of their file names.

A change after which this version of the app would misread a pack without noticing gets a new `format`: the app then
says that newer labels need a newer version of ChainTrail, and keeps what it has. `for`, `format` and `app` keep their
meaning in every later format, so that an old version still learns that a newer one is out.

## Consequences
- "ChainTrail asks for nothing by itself" is no longer true. PRIVACY.md, the README and Settings say what it asks for,
  when, and how to switch it off, and the start page says it before the first time.
- A new label is in people's hands about three to ten days after it was merged; a correction one to seven.
- An old version goes on getting labels for as long as it can read them, also where nobody updates it.
- If the password is lost, a new one is saved and its public key goes into the next version. Older copies then keep
  the labels they have.
- The release `labels` has its files replaced, so GitHub's setting "immutable releases" stays off. GitHub says it holds
  for later releases only, but [users report](https://github.com/orgs/community/discussions/171210) that an older release
  is locked too at its next edit, and a locked name can never be used again. The daily watch compares the files of every
  version with their record instead (ADR-0131).
- A label's name, source and licence are in its pack, so the Labels page shows them for a fetched pack as for a
  built-in one (docs/LEGAL_REVIEW.md).

## Addendum, 2026-12-26: a correction can only take away
A pull request that names a pack in `data/label-corrections.toml` used to skip the three-day wait for the whole pack, so the same change could also
add or rename labels unseen. Now `only_less` in `tools/publish_labels.py` compares the named pack with the one people have: it goes out at once
only if every label it holds is one they have already, with the same name and category and no more confidence. Anything added, renamed or raised
sends the pack through the three days like the rest, and the job's summary says how many packs wait and why.
