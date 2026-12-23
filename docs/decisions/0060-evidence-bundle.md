# 0060: The evidence bundle: one ZIP with checksums and a list of every request

**Status:** Accepted (2026-12-18, the owner's "Ok that's good let's do it" to the second idea of the
research report on other open-source tracing tools).

## Context
A trace is handed on: to an exchange's compliance desk or to a lawyer. ChainTrail
already saved a report (PDF, HTML, Excel), the result (JSON), the leads (CSV), and kept the facts a
trace read so that "Verify facts" could check them (ADR-0016). What it could not answer was a
question the receiver may ask months later: are these the files that were made then, and where did
the data come from? Other open tools (ChainTrace, Crypttrace) write a hashed bundle for this.

The accuracy rule sets the limit. A checksum shows that a file was not changed. It shows nothing
about whether the file is right, who made it, or when. A bundle that let a reader think otherwise
would present an untested claim as a fact.

## Decision
1. **A request list for each piece of work.** The shared HTTP client notes every request sent for a
   trace or a facts check (`ct_providers::requests`): the time the answer came by this computer's
   clock, the host, the method, the HTTP status, and the size and SHA-256 of the answer as read. A
   refused or failed request is noted with its status alone (0 when no answer came). The list
   belongs to the work that runs inside `with_request_log`; other work running at the same time is
   not noted. At most `REQUEST_LOG_MAX` entries are kept; later ones are counted.
2. **Never the address of a request.** A path can hold a key (Infura's does), so the list holds no
   URL, body or header. The host and the answer's hash are what can be compared later.
3. **Where the lists live.** A trace's list is part of its record (`TraceData::requests`), so it is
   saved, exported and imported with the trace and needs no file of its own. A check's list is on
   its result (`Verification::requests`), filled in by the app around the check.
4. **The bundle** ("Save evidence bundle (ZIP)" in a trace's Export menu, `lib/bundle.ts`,
   `lib/bundleExport.ts`): `README.txt`, `report.pdf`, `trace.json`, `leads.csv`, `facts.json` (the
   evidence file, read through the new `trace_evidence` command), `requests-trace.csv`,
   `requests-check.csv` (when a check was run in this session) and `SHA256SUMS`, the SHA-256 of every
   other file in the form `sha256sum -c` reads. A part that is not held is left out and the README
   says which and why. The ZIP is stored, with fixed file times: the same parts give the same bytes.
5. **The fingerprint** is the SHA-256 of `SHA256SUMS`. The app shows it when the bundle is saved,
   puts its first 16 characters in the file name and, for a saved trace, writes it into the case's
   activity log. Checking it later needs a note of it kept somewhere else.
6. **Said in the bundle itself.** The README states what the checksums show (the files are those the
   bundle was made with) and what they do not: that the trace is right; who made the bundle or when
   (nothing is signed or time-stamped by a third party, anyone can make a new bundle); what was
   asked (no request addresses, answers not kept as received); and that data read from the local
   cache sent no request and is not listed.
7. **Our own SHA-256** (`lib/sha256.ts`, tested against the standard's vectors and the platform's
   implementation): the browser's `crypto.subtle` is missing where a page is not served over HTTPS,
   and a dependency for one function is not worth its licence review.

## Consequences
- A saved trace's JSON grows by its request list (about 130 bytes a request).
- The request list is not proof of the answers: they are not kept as received, and a host may give
  different bytes for the same question later (field order, a newer tip). The facts taken from them
  are in `facts.json`, and "Verify facts" is what checks those.
- Not done: signing, or a third party's time-stamp (a free RFC 3161 service would be a new host and
  a new claim to explain). The fingerprint in the case's activity log, or noted elsewhere by the
  user, is the anchor. (ADR-0072 adds, as choices off by default, the answers as received for the
  main route and an OpenTimestamps proof of the fingerprint.)
- Traces made before this have no request list; the bundle says so.

## Addendum (2026-12-23): the exact build
Reports and the bundle name the version and the commit it was built from ("ChainTrail 0.5.0, build 67e3288"), as two
copies of one version could not be told apart. `ct-service/build.rs` takes the commit from git where the workspace is
its own checkout ("-changed" after it where tracked Rust files differ), else from `GITHUB_SHA`, else prints none
(`app_build`, `StatusView::build`, `TraceData::build`; words in `lib/madeWith.ts`). One commit always gives the same
build. `app_version`, which decides whether a saved result can be made again, is unchanged.
