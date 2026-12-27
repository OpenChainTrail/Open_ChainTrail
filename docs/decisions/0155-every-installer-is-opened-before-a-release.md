# 0155: Every installer is installed and opened before a release

**Status:** Accepted (2026-12-27); the owner approved the plan on 2026-12-26.

## Context
The tests run the program's parts and the page in a browser, and the build looks for the address-set file in two of the installers. Nothing ever
started the program a person downloads. A window that stays empty, a file the installer forgot or a web view that refuses the page would first be
seen by the first user.

## Decision
1. **The installed app checks itself.** Started with `--open-check <folder>` it goes through a person's first minutes by the same buttons: the start
   page, a stored trace, its graph, a report saved as HTML and one as PDF (`app/src-tauri/src/open_check.rs`, `open_check.js`). Before that it looks up
   an address that only the installed address-set file names. It writes each step it saw drawn, then "passed" or why not. Two minutes without an end
   is a failure that names what it was waiting for; so is any error in the page.
2. **It sends nothing and touches nothing of a person's.** Every request is refused before it is sent, and cases, settings, log and reports go into the
   folder given. In that mode only, a report is saved without asking where. The script is not in the page otherwise.
3. **Another machine does it.** `tools/open_installer.py` installs each finished file as a person would, on a fresh machine that did not build it (the
   program knows where it was built and would find its files there): the `.exe` and `.msi` on Windows, the disk image on an Apple Silicon Mac, the
   `.deb` with what it says it needs and the AppImage on Linux. The steps, the log, the reports and a picture of the screen per step are kept with the run
   for a week.
4. **After every test build, and before a release's draft is finished.** `release.yml` leaves the draft without notes and checksums until Windows, Apple
   Silicon and Linux have passed. An Intel Mac is tried where GitHub still has one; where not, the notes say that this installer was not opened.

## Not covered
The `.rpm` (the build's machines take no `.rpm`; the notes say so), Windows' and macOS' warnings for unsigned programs, older versions of the systems,
and anything that needs a live source, which the accuracy gate and the daily live check cover.
