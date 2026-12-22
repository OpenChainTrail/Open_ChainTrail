# 0075: Snips: pictures of the views, placed in the report by what they show

**Status:** Accepted (2026-12-19: stage 3 of the graph workspace plan the owner read and chose,
"take screenshots or snips and the program organizes them into the report in a way that makes
sense and is in order").

## Context
An investigator shapes a view to make a point (a route lit on the graph, the 3D scene turned to
show where the funds gather, the River with one band chosen) and then has no way to keep it: the
reports print the app's own pictures (the main route, the whole graph, the home view of the 3D
scene, ADR-0047 and ADR-0058), never the view they built. Screenshots taken with the computer's
own tool land in a downloads folder with no record of what they show, and pasting them into a
report by hand puts a picture beside text it may not match.

A picture is also a place where a guess can pass for a fact: a caption written by a person can
say more than the trace does, a cropped picture can hide what changes its meaning, and a picture
swapped after it was taken would carry the app's caption over something else.

## Decision
1. **Snip.** A "Snip" button in the view bar of a trace's board, and Ctrl+Shift+S (⌘⇧S) anywhere
   on the board outside a text box, take a picture of the tab in view as it is now: the Graph
   (the part in the window, with the route lit and the selection as shown, points hidden by the
   person left hidden), 3D (the scene from where the camera is, with its names), River, the Route
   tab's map and the Timeline. The person's marks (ADR-0073), a hover card, menus, the panels
   around and the River's moving bits are never in it. A tab with nothing drawn to take (the
   Story, which is words, or a Route tab without its map) says so when Snip is pressed. The words
   and tables of the Story and the Route tab are not snipped: the report prints them word for word
   already.
2. **Before it is kept.** A sheet shows the picture. The person can drag out an area to keep only
   that part ("Keep all of it" undoes that), read the caption the app writes, add their own words
   (at most 2,000 characters) and Keep or Discard. Nothing is kept before Keep.
3. **The record.** With the picture the app keeps: the trace, the tab, the lead chosen (and, if it
   is a lead of a trace followed on from a point, ADR-0074, that trace's number), the points in
   view (at most 500), the time, the caption, the person's words, the picture's size, and its
   SHA-256 fingerprint. The caption is written from that record, never read from the picture:
   "Graph, lead 2 (Binance, labelled, 16.9% of the traced amount)", with "of trace 2, followed on
   by you" and "3 points hidden by you" where they apply, then "taken {time}" (the app's local
   time on screen, UTC in the reports, as every time there). The person's words are printed under
   it as theirs: "In the words of the person who took it".
4. **Where it is kept.** For a trace saved in the case open on the page, in the case: the file in
   `pictures/<id>.png`, written once, and its record in `case.json` (version 4 only when the case
   has pictures, as version 3 is only for the details for page one). Outside a case, in this
   window's memory until ChainTrail closes (as the details for page one are, ADR-0068); "Save to
   case" takes them into the case with the trace. A saved trace removed from its case takes its
   pictures with it, and the question before it says so. At most 300 pictures in a case, 50 kept
   for a trace outside one, 10 MB and 8,000 pixels a side each.
5. **The fingerprint.** It is worked out when the picture is kept and checked every time the file
   is read. A file whose bytes no longer give it is never shown or printed: the tray and the
   report say "changed after it was taken: left out". Nothing changes a kept file: a crop made in
   the tray is kept as an area and applied where the picture is shown or printed, and the caption
   then says "a part of the picture as taken".
6. **Placed by what it shows.** In a trace's report (the Export menu's, and each trace's part of a
   case report):
   - a picture of a lead the report draws as a main route (`routeLeads`) goes after that route;
   - a picture of the 3D view goes after the trace's 3D picture (or where it would be);
   - a picture of another lead goes in that lead's details, which are then given in full;
   - a picture of a followed trace's lead goes in that trace's part where the report prints it
     (the board's report, ADR-0074 point 8);
   - anything else goes under "Your pictures" at the end of the trace's part, and so does a
     picture of another lead when the report leaves the leads' details out, and a picture of a
     followed trace in a case report (which prints the saved trace alone).
   Within a part, pictures follow the lead's route from start to end (by the earliest point of the
   route in view), then the time they were taken.
7. **The tray.** A case's pictures are listed on the case page in report order, part by part, and
   a trace's own from its Export menu ("Your pictures…"). In it the person can drag one to another
   place in its part (or use "Earlier" and "Later"), move one to "Your pictures" and back, leave one
   out of the reports (kept, and put back at a press), crop one, change their words, or remove it.
   The order they give is kept (`place`); a picture taken after it goes where the rule above puts
   it among the places given.
8. **Pictures from elsewhere.** On the case page a picture can be pasted (Ctrl+V), dropped on the
   tray or chosen with "Add a picture…": a PNG or JPEG, for example an exchange's reply. The person
   must say what it shows. It is kept as an attachment of the case, with its fingerprint, and
   printed in a part of its own at the end of the case report, "Pictures supplied by the person
   making this report", each one marked: "Supplied by the person making this report. ChainTrail
   did not make or check it; its fingerprint shows only that it is the file they added."
9. **Every report the same way.** The PDF and HTML reports print each picture at its place with
   its caption, the person's words, the time and the fingerprint. The Excel workbook lists them on
   a sheet of their own, "Pictures", in report order: each one's part, what it shows, when it was
   taken, the person's words, whether it is a part of the picture, its fingerprint, and that the
   picture itself is in the PDF and HTML reports at that place. The short report (ADR-0061) says in one line how
   many pictures the full report has. The evidence bundle (ADR-0060) holds each picture of the
   trace as it was taken (`pictures/<id>.png` or `.jpg`) with its line in `SHA256SUMS`, and
   `pictures.csv`: each one's caption, words, time, crop and fingerprint.
10. **An imported case.** Its pictures come with it (in the export file, each with its
    fingerprint). One whose bytes do not give its fingerprint is not kept, and the import's line
    in the activity log says which.

## Not in this stage
- Drawing on a picture (arrows, words on it).
- Snips of an address page or a case page.
- Pictures in the Excel file itself (our writer makes no drawings; the sheet says where they are).
- Searching the person's words on pictures across cases.

## Consequences
- `crates/ct-service/src/cases/pictures.rs` keeps a case's pictures (`CasePicture`: add, change,
  order, remove, read with the fingerprint checked; PNG and JPEG told by their own headers, the
  size read from them); `case.json` lists them, `pictures/` holds the files, exports carry them.
  Commands `case_picture_add`, `case_picture_update`, `case_pictures_order`,
  `case_picture_remove`, `case_picture_image`.
- `lib/snips.ts` is the record, the caption, the placement and the order as pure functions, and
  the pictures kept outside a case; `lib/pictureSource.ts` reads and changes them the same way in
  a case or outside one; `lib/svgPicture.ts` makes a picture of a drawn view (its look written
  into the copy); `lib/reportPictures.ts` reads them for a report, crops applied;
  `components/Snips.tsx` takes a snip of the tab in view and lists the board's pictures,
  `components/SnipSheet.tsx` the sheet before keeping, `components/PictureTray.tsx` the tray,
  `components/CasePictures.tsx` the case page's part with the pictures supplied. Mock mode keeps
  them as the service does (`api/mockCases.ts`).
- The reports get no new kind of block: a picture is an `image` block (now PNG or JPEG) with its
  caption lines, in all three writers. `e2e/snips.e2e.mjs` checks it in the browser.

## Addendum (2026-12-20)

A picture's file is kept without the details a camera or phone hides in it (position, camera, name, time),
unless the person ticks "Keep the original file"; the fingerprint of point 5 is of the file as kept, and the
one of the file as added is kept beside it. Imported pictures are cleaned the same way unless their record
says the original was kept by choice ([ADR-0090](0090-hidden-details-and-imported-text.md)).

## Addendum (2026-12-21)

On the Story the Snip button is off, and why was only in its hover title. The reason now stands beside the
button ("The Story has no picture to take"), with the full sentence for screen readers (`components/board/snip.tsx`).
