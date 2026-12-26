# 0090: Pictures without their hidden details, and imported text checked as typed text is

Status: Accepted (2026-12-20)

## Context

An outside security review of the case files found five things to put right.

- **Pictures kept what their files hide.** A picture a person adds to a case (ADR-0075: a screenshot, a
  phone's photo of a letter) was kept byte for byte, so a phone's photo kept the GPS position where it was
  taken, the phone's make and model, the owner's name and the time, in its EXIF, XMP and IPTC records. Those
  went with it into every report, evidence bundle and exported case file, where whoever reads them can find
  where the investigator was and with what phone.
- **Text that reads as something it is not was refused only where it was typed.** The check against
  text-direction characters (U+202A–U+202E, U+2066–U+2069) and invisible ones (zero-width spaces and joiners,
  the byte-order mark, the soft hyphen, the Arabic letter mark, the Mongolian vowel separator) ran on a label
  the person typed, never on a label pack, an imported case file or a trace inside one. A label "Coin" +
  U+202E + "esab", shown as "Coinbase", came through an import as a label.
- **An import was read into a tree of JSON values** before anything was checked: the review measured 9 to
  19 times the file's size in memory.
- **PRIVACY.md said "no update checks"**, though Settings has "Check for a newer version" (ADR-0065), and
  "Who sees your lookups" listed neither the explorers ADR-0086 links to nor the host the OFAC download is
  sent on to.
- **The README told macOS users to remove the download mark** (`xattr -dr com.apple.quarantine`) before it
  told anyone to check the download against the release's checksums.

## Decision

1. **A picture is kept without the details its file hides.** When a picture is added to a case, its file's
   parts are read and those that are not the picture are left out (`cases/pictures/clean.rs`):
   - JPEG: EXIF (APP1) and XMP records, other APP2 records than the ICC colour profile (MPF, FlashPix), APP3
     to APP13 (IPTC and Photoshop records among them), APP15, comments, a JFIF thumbnail, and anything after
     the picture's end (a second picture appended by some phones). Kept: the frame, tables and scans, JFIF
     without a thumbnail, the Adobe colour record, the ICC profile, and the orientation, written again as
     the only entry of a new EXIF record so that a photo taken sideways still shows upright.
   - PNG: `eXIf`, `tEXt`, `zTXt`, `iTXt`, `tIME`, any other ancillary chunk the cleaner does not know, and
     anything after `IEND`. Kept: `IHDR`, `PLTE`, `IDAT`, `IEND`, `tRNS`, the colour chunks (`cHRM`, `gAMA`,
     `iCCP`, `sBIT`, `sRGB`, `cICP`, `mDCV`, `cLLI`), `bKGD`, `hIST`, `pHYs`, and an unknown critical chunk
     (one a reader must understand).
   The picture is never drawn again: what it shows stays byte for byte as added. A file that holds nothing
   of this is kept as it is. What the file held is named in four kinds (where it was taken, the camera or
   phone, a name, other details such as the time or the software) and kept in the picture's record
   (`hidden.found`) and its log line.
2. **The same cleaner in the UI.** `lib/pictureClean.ts` does the same, byte for byte, so the sheet can say
   what a file holds before it is added, and mock mode keeps pictures as the service does. Both are tested
   on the same small files made for the purpose (`crates/ct-service/tests/fixtures/pictures`, made by
   `make_fixtures.py` with Pillow: made-up names, a position in the North Sea) and must give the same bytes
   as the cleaned files kept there.
3. **Keeping the original is a choice, off to begin with.** Where the file holds such details, the sheet says
   so first ("This file also holds where it was taken, the camera or phone, a name and other details.
   ChainTrail takes these out when it adds the picture") and offers one box, unticked: "Keep the original
   file, with its hidden details". A picture kept that way says so on the case page, in its log line
   ("kept with the details its file hides (…), as chosen") and in every report's caption ("The file keeps
   the details a camera or phone hides in it, as the person making this report chose").
4. **The fingerprint is of the file as kept.** The SHA-256 a picture's record carries, checked every time it
   is read (ADR-0075 point 5) and printed under it, is taken after the details are taken out: it is of the
   file the case keeps, every report prints and every export holds. The SHA-256 of the file as added is kept
   beside it (`hidden.added_sha256`), in the log line and in the report's caption, so the person can show
   that the case's picture came from the file they had: cleaning that file again with these rules gives the
   same bytes.
5. **An imported picture is cleaned too**, unless its record says its details were kept by choice: a picture
   from a case file made before this change, or by a copy that did not clean, then carries the fingerprint
   of the file as kept here, the case file's own staying in its record; the import's log line says which
   pictures were cleaned. A picture whose bytes do not give the fingerprint its record states is still not
   kept. Pictures already in a case on this computer are not changed: a kept file never changes (pictures
   came after the build of 2026-12-13, so only test builds hold such cases).
6. **One check of text, shared** (`ct_core::text`): `hidden_char` finds either kind of character above,
   `reordering_char` only the text-direction ones, and `refusal` says what was found, where, by its name and
   code, and why ("Such a character can make text read as something it is not (another name, or letters in
   another order), so ChainTrail does not take it"); a message never prints the character itself. Two
   rules:
   - **Names, labels and what a trace found** refuse both kinds: every text field of a label pack as it
     loads (built in, the person's own or imported: its title, source, publisher, licence, date, the
     source it came through, description and caution, and each group's and set's entity, source, note,
     role and caution; `PackFile::check_text`), a label the person types (as before), and every string
     and field name in an imported trace's request and result (`cases/imported_text.rs`). A token's `symbol` is left as the chain wrote it: it is the chain's
     text, not a person's or a source's, and `lib/assets.ts` already marks a symbol that is a known one once
     such characters are dropped.
   - **Words a person writes** (titles, notes, findings, bookmarks, words on a picture, the marks kept with a
     screen) refuse only text-direction characters: Persian, Hindi and other scripts need the invisible
     joiners to write some words. An imported case's own text goes through the same checks as typed text.
   The evidence file of an imported trace is not walked: it holds the chain's answers for Verify facts and is
   never shown as text.
7. **An import is read into typed records.** The file's head (format, version) is read first, so a file that
   is not a case export, or comes from a newer version, is refused before the rest is read; then the case
   (`CaseFile`) and each picture are read into their own types, and each trace is kept as the text received
   (`RawValue`), read into a tree only one at a time for the checks that need one (the integrity check,
   unchanged, and the text check) and written to its file as received. The UI sends the file's text as one
   string (`CaseImportRequest.bundle`; the JSON itself is taken too), so the desktop shell's own decoding of
   a command's arguments holds one string, not a tree. The limits are unchanged (a body of at most 256 MiB;
   a screen state larger than eight times its limit refused unread). Measured with `chaintrail serve`: a
   case file of 40 traces, 30.5 MiB, imported with at most 169 MiB above the server's start (5.5 times the
   file, the request's own copies of the text included). Adding one trace (`case_add_trace`) still reads its
   result as a tree: it is one trace, made by this app.
8. **Who sees your lookups names everyone.** PRIVACY.md says the app never checks for a new version on its
   own, and asks only when the person presses "Check for a newer version". `lib/privacy.ts`, PRIVACY.md and
   the README list the explorers ADR-0086 links to (etherscan.io, arbiscan.io, optimistic.etherscan.io,
   basescan.org, tronscan.org) as links the person opens, per chain, and the host the OFAC download address
   sends the file on to (`wc2h-sls-prod-public-published.s3.us-gov-west-1.amazonaws.com`, OFAC's store at
   Amazon Web Services, seen 2026-12-20); `privacy.test.ts` checks every host in `lib/explorer.ts` is listed.
9. **The README says to check a download first.** Download the release's `SHA256SUMS`, check the installer
   (`sha256sum -c`, `shasum -a 256 -c`, PowerShell's `Get-FileHash`) or its build record (`gh attestation
   verify`), delete a file that fails, and only then open anyway past the warning; the macOS `xattr` command
   is for an app from a checked download only. The release workflow already publishes `SHA256SUMS` and the
   build record (ADR-0034 point 6): nothing changes there.

## Not adopted

- **Drawing a picture again to clean it.** It would take everything out at once, but it changes the bytes of
  what the picture shows, and a JPEG drawn again loses detail: the picture would no longer be the one added.
- **Showing every label in an isolating span** (`<bdi>`, `unicode-bidi: isolate`). With every text that comes
  in checked, there is nothing left to isolate; it can be added if a source of shown text ever comes in
  unchecked.
- **Signing the installers.** It costs a yearly fee (ADR-0034); the warning stays, after the check.

## Consequences

- A report or case file made from a phone's photo no longer says where the investigator stood or what phone
  they have, unless they chose to keep the original, and then it says so.
- A picture's fingerprint now shows that the kept file has not changed since it was added; the fingerprint
  of the file as added shows where it came from.
- A label pack or case file with a text-direction or invisible character in a name is refused whole, with the
  field named; the person asks for the file again without it. The built-in packs hold none (checked when
  they load, in every test run).
- An import holds the file's text and one trace at a time, not the whole file as a tree.

## Addendum (2026-12-26): a trace that carries megabytes of something else is refused
Fields no trace has were ignored on import, so a file could bring 30 MB of filler that was held in memory and kept on disk without a word.
A trace whose text is more than 1 MB and over four times what the trace in it needs is refused as unusually large, before it is read as a
whole (`integrity::carries_more`).
