# 0034: Release pipeline: the gate enforced by the workflow, Intel Macs, checksums and provenance

**Status:** Accepted (2026-12-12). Proposed 2026-12-10, to be accepted once a release had gone through it
end to end: 0.4.0 did (the gate on commit 3fd0170, Actions run 48903156429; then `release.yml`, run
48965821456, built the draft with every installer, `SHA256SUMS` and provenance). One defect was found on
the way and fixed (Consequences, last point).

## Context
ADR-0015 point 4 says a release is made only when, on the commit to be released, the tests
pass on Windows, macOS and Linux, every golden case passes offline and live, the verifier finds
no wrong fact over the verification corpus, and the error rates in TRACING.md are current.
Nothing enforced it: `release.yml` built and drafted installers for any commit it was started
on, and the live checks ran only on someone's own computer, with nothing kept of what they
showed.

Two parts of the gate do not exist yet: the large set of short real traces checked against a
reference implementation, and measured error rates for the heuristics and label data (ROADMAP,
Accuracy control).

The installers also lacked an Intel macOS build (`macos-latest` runners are Apple Silicon), and a
person downloading an installer had no way to check that it is the file this repository built.
Code signing costs money on macOS (Apple's developer programme) and usually on Windows, which
ADR-0001 rules out unless a free route exists.

## Decision
1. **The live gate runs in GitHub Actions** (`accuracy-gate.yml`, started by hand from the Actions
   tab): `cargo test -p ct-verify -- --ignored`, which checks every golden recording, Bitcoin and
   Ethereum/Tron, against the chain and second sources. Ethereum needs the owner's free Alchemy and
   Infura keys, kept as secrets of the environment `keys` (ADR-0131; `CT_ALCHEMY_KEY`, `CT_INFURA_KEY`; the optional Tron
   keys as `CT_TRONGRID_KEY`, `CT_TRONSCAN_KEY`). They are never in the repository; GitHub hides
   them in logs and gives them to no fork's pull request. The run keeps each case's tallies,
   notes and stated gaps on its summary page and its log for 90 days.
2. **`release.yml` refuses to build** unless CI (`ci.yml`) and the accuracy gate both passed on
   the exact commit being released (looked up by commit hash in GitHub's own run records).
3. **No release until the whole of ADR-0015 point 4 exists** (the owner's decision,
   2026-12-10, over stating the missing parts as gaps): `release.yml` refuses to build while the
   large set of short real traces or the measured error rates are missing. It looks for them
   where they are to live: the short-trace check as `crates/ct-verify/tests/short_traces_live.rs`
   (an ignored live test, so the accuracy gate runs it), the rates under `## Measured error rates`
   in TRACING.md. Whoever builds either may put it elsewhere, and then changes the check with it.
4. **Each release says what was checked**: links to the CI run and the accuracy-gate run on its
   commit, written into the release notes by the workflow. Releases stay marked pre-release.
   The notes also name the Rust toolchain (`rustc -V`, `cargo -V`) each installer was built with:
   the toolchain is "stable" on the build day, not pinned (added 2026-12-18, audit REL-7/DEP-7).
   Since 2026-12-24 it is the version `rust-toolchain.toml` names (ADR-0126).
5. **Intel Macs**: a separate Intel installer, built on the Apple Silicon runner for
   `x86_64-apple-darwin` (Tauri's own pattern; GitHub's Intel runners are being retired). Test
   builds make it too and check that the binary is Intel code (`lipo -archs`).
6. **Checking a download**: the release carries `SHA256SUMS`, computed from the files on the
   release itself, and each installer gets GitHub build provenance (`actions/attest-build-provenance`,
   free for public repositories), so `gh attestation verify <file> --repo <owner>/<repo>` shows it
   was built by this workflow from the named commit. This is not code signing: the operating
   systems still warn.
7. **Code signing stays open.** macOS signing and notarisation need Apple's paid programme
   (ADR-0001 rules it out unless the owner decides otherwise). For Windows, SignPath Foundation
   signs open-source projects for free after an application by the owner; to be decided.
8. **The release workflow refuses to finish a draft** while the install-and-open test has not passed for Windows,
   Apple Silicon Macs and Linux (ADR-0157, added 2026-12-27).

## Consequences
- A release needs the gate first (about an hour when written; 3 h 23 min on 2026-12-11 with the
  short-trace set, ADR-0035; about six hours expected since mempool.space is asked half as often,
  ADR-0035 A.9), and the keys as secrets once. If a provider
  refuses GitHub's runners (rate limits for cloud addresses), the gate fails visibly; the fallback
  would be a gate record made on the owner's computer, which this record does not set up.
- A commit made after the gate (even one changing only documentation) needs the gate again.
- The gate costs the providers' free quota each run; it is not run on every push.
- Until the short-trace set and the error-rate measurements were built (2026-12-10, ADR-0035), no
  release could be made; test builds (ADR-0015 point 5) remain the way to try the app between
  releases. The pipeline after the gate (builds, checksums, provenance, notes) was first tried on
  a real release with 0.4.0 (2026-12-12). It built and checked everything, but its last update,
  which writes the notes, did not send the draft's tag again, and GitHub renamed the tag
  "untagged-…", as it had for an earlier update (commit 3b2b402): publishing would have made that
  the tag. The update now sends the tag and the commit and checks what GitHub kept, as the draft
  job does, and the draft job also finds a draft of its version that lost its tag. The 0.4.0
  draft was built before that fix, so the owner sets its tag (`v0.4.0`, at commit 3fd0170) when
  publishing it. The macOS app archives (`.app.tar.gz`) are in `SHA256SUMS` but have no
  provenance: it is made for the installers only.

## Addendum (2026-12-19): when the gate cannot pass for want of a provider

The fifth independent review (engineering F8) asked what happens when the gate is blocked by someone
else's limit or by the one account that holds the keys. The rule stays: a release needs a passing gate
run on its commit. What can be done without changing it, from the most common case:

1. **Infura's day credits are spent** (the Ethereum job fails with HTTP 402, no wrong fact): re-run that
   job alone after 00:00 UTC ("Re-run failed jobs"; a job with no wrong fact may be re-run, see the
   workflow's header). The other jobs need not run again.
2. **The keys are an account's, not a person's.** Any free Alchemy and Infura account's keys check the
   same facts; whoever has admin rights on the repository can put another account's keys in the secrets
   (`CT_ALCHEMY_KEY`, `CT_INFURA_KEY`; Settings → Secrets and variables → Actions) and start the gate
   again. A second person with those rights is therefore the second key holder; nothing in the code or
   the repository names the account. The keys are never put in the repository, a commit or a log.
3. **Blockstream's keyless host is too slow or refuses the runners**: set Blockstream's free Explorer API
   key as the secrets `CT_BLOCKSTREAM_CLIENT_ID` and `CT_BLOCKSTREAM_CLIENT_SECRET` (LEGAL_REVIEW.md
   item 7); the gate then asks Blockstream's keyed endpoint instead of the keyless host. The parts still
   run one after another.
4. **A provider refuses GitHub's runners altogether**: no fallback is set up. A gate run made on a
   computer of the owner's (the same `cargo test -p ct-verify -- --ignored` commands, `CT_SHORT_PART`
   for the Bitcoin parts) checks the same facts, but `release.yml` cannot see it and refuses the release.
   Accepting such a record would be the owner's decision, in a new ADR saying how its log is kept with
   the release.

## Addendum (2026-12-22): what a scheduled gate would take
Not set up; the gate stays a run a person starts. Written down so the choice can be made with its costs known.
- **Time.** About six hours of a runner a run: Bitcoin in parts, one after another; Ethereum and Tron beside it.
  A public repository's runner time is free.
- **Shared limits.** A run uses the project's own Alchemy, Infura, TronGrid and Tronscan keys and, for Bitcoin, the
  keyless hosts. While it runs, no other work of the project may read from the same hosts, or both are slowed or
  refused. A weekly run at a fixed hour (say Saturday night, UTC) would need every session to know that hour.
- **What a red run means.** Sources change and hosts fail: most red runs would be a source that did not answer, not
  a wrong fact. Someone has to read each one; a run nobody reads is worse than none, because its badge says more
  than it proves.
- **What is needed to switch it on.** A `schedule:` line in `accuracy-gate.yml`, the job skipped when `main` has not
  changed since the last pass, and its date, commit and result written where the README can show them.
A release would still need its own run on its own commit.

## Addendum (2026-12-23): the version numbers restart at 0.1.0
The owner's decision: the first release from this repository is 0.1.0, and it is made only when the owner calls for
it. The higher numbers in older records (0.2.0 to 0.4.0) are development builds made before; the CHANGELOG names
them by their dates. What a lower number than an installed build's means:
- **Windows.** Tauri's installer allows it (`allowDowngrades`, on by default): it says a newer version is installed
  and offers to uninstall it first. The uninstaller removes no saved case: they are in the app's own data folder,
  which neither it nor its "Delete the application data" box touches.
- **Saved work.** Case files are read by their own format number, never the app's version. A trace saved by another
  version opens with its result, and "Verify facts" checks its facts; its result is not made again from them, as
  after any change of version. The last finished traces kept outside cases are dropped, as after any change of version.
- **The version check** (ADR-0065) compares numbers, so a development build with a higher number is never told of
  0.1.0; it has to be replaced by hand.
