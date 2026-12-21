# Test the 200% zoom Graph height

- **Branch:** `copilot/graph-zoom-height`
- **State:** in progress by Copilot
- **Updated:** 2026-12-21
- **Asked for by:** issue 93

## Done
Claimed the 200% zoom Graph item; confirmed the 512 px media layout already stacks the board and gives the canvas a 360 px minimum.

## Next step
Add a browser assertion in `app/ui/e2e/layout.e2e.mjs` for the Graph canvas height and horizontal overflow at 512 px.

## Checks
Not run yet.

## Open questions
None.

## Do not
Change the layout implementation unless the measured regression check exposes a defect.
