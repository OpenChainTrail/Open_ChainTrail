# 0126: One Rust version, the Mac's installers apart, newer libraries in one batch: red means something is broken

**Status:** Accepted (2026-12-24). The three small repairs of the owner's upkeep plan that needed no
decision from them; each can be undone.

## Context
ChainTrail has to keep going in weeks when nobody looks (the owner, 2026-12-24). A look at what already runs
by itself found three places where the checks cried wolf, or where nothing could ever have gone green:

- **51 of the last 100 test builds on `main` ended red, 50 of them only because GitHub had no Mac free** for the
  Mac's installers. The one real failure (2026-12-23) looked like all the others.
- **Every job took the newest Rust on the day it came out.** Rust 1.101 came out on 2026-12-24, and that morning
  checks failed on code that had passed the day before. It happens every six weeks, to whoever is working then.
- **Thirteen pull requests for newer versions had been waiting for up to ten days.** Six of them could never have
  passed: there are two lockfiles, which have to agree (ADR-0009), and each request changed one.

## Decision
1. **One Rust version, raised on purpose.** `rust-toolchain.toml` names it. rustup reads that file on every machine
   and fetches the version by itself, so what passes here passes on GitHub. The workflows take it through
   `.github/actions/rust`, the release included. Each month Dependabot opens a pull request for the newest one;
   what that version newly complains about is settled there. `tools/check_versions.py` refuses a workflow that
   names a version of its own. The oldest Rust that still builds is stated and tested as before (`rust-version`).
2. **The Mac's test installers are a workflow of their own**, `test-build-mac.yml`, made by the same steps: it calls
   `test-build.yml`, which by itself now makes only the Windows and Linux ones. The watcher of ADR-0108 looks after
   them as well: no Mac free, and they are started again on the newest commit; a build that really fails, and one
   issue labelled `agents` says so. One build runs at a time, and an older one still waiting gives way to a newer
   commit. That no Mac came for a long time is not said, as a release makes its own installers.
3. **Newer libraries come in one batch.** Dependabot looks every Thursday, takes nothing younger than three days
   (its default), and changes both lockfiles in one request. Whoever takes them in puts them on one branch, writes
   the shipped licence list again (`tools/third_party_notices.py`) and runs everything. A security fix does not
   wait for the batch.

## Consequences
- A new Rust reaches the project up to a month late. One that matters for safety is a change of one line, the
  same day.
- The first build after this fetches the version (about ten seconds, 600 MB of disk) and compiles everything once.
- A commit's own mark on GitHub still sums up every workflow, so it shows a Mac that was not free until the
  build has been started again and passed (ADR-0108).
- The Mac's test installers count their own runs, so their build number starts at 1 again. The version a trace
  records does not change: it names the commit (`<version>+test.<commit>`, ADR-0015).
