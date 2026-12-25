# 0065: A theme choice, the night look as the dark theme's version, and a version check on request

**Status:** Accepted (2026-12-18: the owner started package E of the plan for independent review 4
with these choices: "River and 3D follow the light theme, the night look kept as the dark version",
an in-app theme switch, and "the app may check the releases page for a newer version only when
the user opens Settings or asks, listed under Who sees your lookups").

## Context
Independent review 4 (2026-12-18) found three things about how the app looks and one about how it
is kept up to date:

- The theme followed the operating system only. Investigators want light for screenshots in a
  report and dark for long sessions, whatever the system says.
- River, the Route tab's map and the 3D view were drawn on a night sky in both themes (ADR-0054
  point 2, ADR-0056 point 1). In the light theme two thirds of the screen turned near black on
  changing tab: a harsh change for a reader who chose light for glare or low vision, and it read
  like another product embedded in the page.
- The results panel was about 400 px wide with the details in a slot above the list: a
  42-character address wrapped, details were cut short, and "Save to case" stood under the whole
  list of leads.
- The app cannot tell its user that a newer version, perhaps a security fix, exists. It has no
  server and sends nothing on its own (ADR-0042's privacy list), which a silent update check
  would break.

## Decision
1. **Theme choice.** Settings has "Appearance": As the system, Light, Dark (`lib/theme.ts`,
   `components/ThemeChoice.tsx`). The choice is kept in the window's local storage, like the
   Standard/Advanced level. The theme in force is written on `<html data-theme>`; `styles.css`
   has the dark colours once for the system's dark theme (so nothing flashes before the script
   runs) and once for `data-theme="dark"`, and a test holds the two equal. What is drawn on a
   canvas (graph, overview, River's bits, 3D) reads its colours again on `onThemeChange`.
2. **The night look is the dark theme's version** of River, the Route map and 3D. In the light
   theme the same pictures are drawn with the light theme's own colours on the page's surface.
   This replaces "in both themes" in ADR-0054 and ADR-0056; nothing else of those records
   changes. The night colours are now written once (`:root[data-theme="dark"] .night`, `.scene`),
   which settles ADR-0056's note that they were written twice.
   - `--night: 1` tells a canvas to add light (bits and lines glow, a weaker line is darker);
     without it the same marks are ink: a weaker line is nearer the page's colour, stars and
     clouds are not drawn, halos are a faint tint. Positions, shapes, sizes, dashes and motion
     are the same in both. Display only, as before: neither version states anything the other
     does not.
   - The 3D picture in a report (ADR-0058) is always the night one (`.scene-night`), so the same
     trace gives the same file whatever theme the app is in. Whether reports should carry a
     light picture is the report design's question, not this record's.
3. **Room in the results panel.** Its default width is 460 px (340 px in a narrow window, as
   before) and the details may take two thirds of it before they scroll; both stay adjustable
   and remembered (`lib/layout.ts`). "Save to case…" and "Save report (PDF)" are the first thing
   in the panel; the Export menu lists the PDF first. Three long explanations became folds
   (ADR-0055): the Route table's "How to read this table", a key's "Where this key goes" in
   Settings, and "What each part holds" in the case report dialog.
4. **A version check only on request.** Settings has "Version" with the button "Check for a
   newer version" (`ct-service/src/update.rs`, command `update_check`). Pressing it sends one
   request to `api.github.com` for the latest published release of this project and shows its
   number, its day and a link to the releases page. Rules:
   - never at start, on a timer, when Settings opens, or during a trace: only on the press;
   - nothing about the user or their lookups is in the request; GitHub sees the internet
     address (or the proxy's), so the host is in `lib/privacy.ts`, PRIVACY.md and the README;
   - nothing is downloaded or installed, and no link is opened for the user;
   - an answer that cannot be read is an error, never "you are up to date"; a tag this version
     cannot read is never announced as newer; "no release published" is said as such.
   - (2026-12-19, ADR-0079 point 4) the request is for the release list, not "the latest
     release", which leaves out pre-releases (every release is one, ADR-0034); the newest
     published version counts, pre-release or not, and the answer says when it is one.

## Consequences
- The owner's choice allowed the check "when the user opens Settings or asks". Only the button
  is built: opening Settings to change a key should not send a request the user did not ask
  for, and one rule ("only on the press") is easier to state in the privacy list and to test.
  Checking on opening Settings can be added later without changing the request.
- Unsigned installers stay as they are until code signing (the owner's item); the check tells
  that a newer version exists, it does not prove a download is genuine. The releases page does
  that as far as GitHub's account security goes.
- A reader who liked the night sky in the light theme chooses Dark in Settings.
- The light 3D scene has less depth than the night one (no glow on a light ground). It is the
  same layout; the dark theme keeps the look ADR-0054 designed.

## Addendum (2026-12-24): a newer version is also named by the weekly label file
"The app never looks on its own" (point 4) holds for the request to `api.github.com` alone: that one is still made only
on the press. Since [ADR-0130](0130-weekly-label-file.md) the installed app fetches new address labels once a week by
itself, and the file's description names the newest published version. Where that is newer than the running one, the
start page and Settings' "Version" say so with a link to the releases page, in place of the line on this version's age.
Nothing is installed. Where the weekly look is switched off, or the build fetches no labels, nothing is asked
without a press, and Settings says that.
