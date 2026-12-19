# 0072: The evidence bundle's two choices: the answers as received, and a timestamp of its fingerprint

**Status:** Accepted (2026-12-19, review 5, investigator finding 9: "the bundle cannot show what a
source sent, and its fingerprint is anchored only by a note the user keeps"). Extends ADR-0060.

## Context
ADR-0060's bundle lists every request a trace sent: the time, the host and the SHA-256 of each answer.
It does not hold the answers. A receiver who asks "what did the source say about this transaction?"
has the facts the trace took from it (`facts.json`) and a hash to compare with an answer fetched
again, which a host may no longer give byte for byte. And the fingerprint proves something only
against a note of it made elsewhere: ADR-0060 left out a third party's timestamp because it would be
a new host and a new claim to explain.

The investigator asked for both, with the limits this project keeps: an answer must never carry a
key, nothing may be sent without the user's press, nothing may cost money, and the bundle must say
what each part shows and what it does not.

## Decision
1. **Both are choices, off by default.** The Export menu has two checkboxes under "Save evidence
   bundle (ZIP)": "Bundle: add the answers as received" and "Bundle: add a timestamp (sends one
   hash)". They are off each time a trace is shown and never remembered. With both off the bundle's
   files and README are ADR-0060's.
2. **Answers kept while a trace runs.** A trace's request log is made with
   `RequestLog::keeping_answers()`: each answer read whole is kept as received, once per SHA-256,
   at most 4 MB each (`ANSWER_MAX_BYTES`) and 64 MB a trace (`ANSWERS_MAX_BYTES`); the others are
   counted. When the trace ends, only answers naming a transaction of its report are held
   (`ct-service/src/answers.rs`: every run of exactly 64 hex digits in the answer, against those in
   the report), at most 16 MB a trace, under the trace's evidence id, **in memory only and for the
   newest four traces of the run** (`ANSWERS_KEEP`). They are never written into a case file, the
   cache or any other file: only into a bundle the user saves. A trace from a case, an earlier run, or
   past the newest four has none, and the bundle's README says so and says to trace again.
3. **Never a key.** Three guards, each counted (never listed) in the README as "left out":
   - the HTTP client keeps no answer that contains a key the request was sent with (a host key's
     header value, a bearer token), and never the answer of a token request (`post_form_text`);
   - `trace_answers` drops any answer that contains a key saved in Settings (Alchemy, Infura,
     TronGrid, Tronscan) before handing it out;
   - no URL is kept, so no file name or row carries one: an answer's file is named by its SHA-256.
4. **The main route's answers only.** The UI asks for the answers naming the transactions of the
   routes the reports picture (`mainRouteTxids` in `lib/reportParts.ts`: the start's transaction and
   every transfer of `routeLeads`' routes). The bundle keeps an answer only where its bytes hash to
   the SHA-256 it is handed out with *and* that hash is in the trace's request list, so each file,
   its line in `SHA256SUMS` and its request agree. Files: `answers/<sha256>.json|txt|bin` and
   `answers.csv` (hash, host, file, size, transactions named), all listed in `SHA256SUMS`. The README
   says they are what a host sent, not that it is true: "Verify facts" checks facts against other
   sources.
5. **The timestamp: OpenTimestamps, the standard format, our own writer.** With the choice ticked,
   saving the bundle:
   - makes 16 random bytes (`crypto.getRandomValues`) and sends **one SHA-256 digest of 32 bytes**,
     `SHA-256(fingerprint ‖ random)`, to `https://a.pool.opentimestamps.org/digest` and
     `https://b.pool.opentimestamps.org/digest` (the reference client's default calendars, run by
     different people), one POST each, at once, no retry (`ct-service/src/timestamp.rs`, command
     `timestamp_digest`, which refuses anything but 64 hex digits). The calendars never see the
     fingerprint, and nothing else about the trace is sent. As the reference client does.
   - reads each answer strictly (`lib/ots.ts`: only SHA-256, append and prepend operations, pending
     attestations with an `https` calendar address or Bitcoin block attestations, the format's size
     and depth limits, nothing left over) and writes `SHA256SUMS.ots`: the magic header, version 1,
     SHA-256, the fingerprint, then "append the random bytes, SHA-256" and the calendars' answers as
     branches. `ots verify SHA256SUMS.ots` reads it beside `SHA256SUMS`.
   - writes `TIMESTAMP.txt`: the fingerprint, the digest sent, each calendar's answer or why there is
     none, and how to complete and check the proof (`ots upgrade`, then `ots verify`, with the
     OpenTimestamps client, outside ChainTrail).
   - Both files are made from `SHA256SUMS`, after it, so neither is in it. The README, which is,
     says when the choice was made and what the two files are; so the fingerprint covers the
     statement that a timestamp was asked.
   The format was written from its description (python-opentimestamps' serialisation, operations and
   attestations), not from its code (LGPL-3.0), and tested on two calendars' recorded answers to one
   random throwaway digest (`app/ui/fixtures/ots_calendar_answers.json`, read back byte for byte).
6. **What a timestamp shows, said in the bundle.** At first a calendar's answer is pending: a
   promise to put the digest into a Bitcoin transaction within hours. After `ots upgrade` and
   `ots verify`, it shows that `SHA256SUMS`, and so every file it lists, existed no later than that
   block's time. Never who made the bundle, nor anything about what the files state. The README's
   "Nothing here is signed or time-stamped by a third party" becomes, with a timestamp, "Nothing here
   is signed", followed by what the proof shows and when.
7. **Hosts listed.** `a.pool.opentimestamps.org` and `b.pool.opentimestamps.org` are in
   `lib/privacy.ts` ("ChainTrail itself", "Timestamping an evidence bundle"), PRIVACY.md and the
   README. The calendar a later `ots upgrade` asks (named in the file) is asked by the user's own
   client, never by ChainTrail; PRIVACY.md says so.

## Why OpenTimestamps, and not printing the fingerprint with instructions
The brief allowed the fallback of printing the fingerprint with instructions where the format or the
terms made a timestamp unsound. The format does not: it is open and documented, a proof is checked
against Bitcoin by anyone without trusting the calendar, and what is sent is a hash of a hash with
random bytes, which tells a calendar nothing. The calendars need no key or account (zero running
cost), and the project states them free to use: its site says the calendar servers "are free to use
and they don't require any registration or api key" (read 2026-12-19, with the aggregators' and the
calendar's own pages, which state no terms; `docs/LEGAL_REVIEW.md`). If the project ever forbids this
use, the fallback is the one the brief named: drop the request and keep `TIMESTAMP.txt`'s instructions
with the fingerprint. That a calendar
may stop answering is why two are asked, and why `TIMESTAMP.txt` says which answered. A free RFC
3161 service was not taken: its proof rests on trusting the service's signing certificate, not on a
public chain anyone can check.

## Consequences
- A trace holds its answers in memory while it is among the newest four of the run: up to 16 MB
  each after it ends, up to 64 MB while it runs. Older ones are let go.
- Data the local cache answered sent no request and has no answer; the README says so.
- A pending proof needs the user to run `ots upgrade` later; a calendar that disappears before that
  leaves its branch unprovable (the other may still complete).
- The fingerprint stays what checks the files; the timestamp only dates it.
- Not done: signing the bundle; keeping answers in case files (they can be large and may hold more
  than the case needs).
