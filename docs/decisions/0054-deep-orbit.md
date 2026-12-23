# 0054: Deep Orbit, the one 3D scene

**Status:** Accepted (2026-12-16)

## Context
ADR-0043 gave the board a 3D tab with two scenes, Skyline and Orbits, chosen by the owner from a
prototype. After using them in the build of 2026-12-13 the owner found both "bland and confusing" and not what had
been pictured: the wish was "a sci-fi style orbit with moving nodes and bits", "interesting yet
simple to follow". A new prototype, Deep Orbit, was tried on recorded traces and the owner
decided three things: routes that are easy to read come before true planet-like motion; the
"bits" are small lights travelling along the lines the way the money moved; and the new scene
replaces both earlier ones.

A scene that moves and glows is where a tool most easily says more than it knows. ADR-0043's
rules about what the picture may state stay in force; this record says what changes and what the
motion is allowed to mean, which is nothing.

## Decision
1. **One scene.** The 3D tab draws Deep Orbit only. Skyline, Orbits, their switch and "Flatten to
   2D" are removed (ADR-0043 points 2 and its flat board no longer apply; its points 1, 3 to 6
   and 8 to 10 stand as changed below). The tab stays at both levels.
2. **The picture.** A night sky in both themes (since ADR-0065: in the dark theme; the light theme draws the same scene on the page's colours). The start is a glowing core in the middle; each
   step from it is a ring, wider and a little lower than the one before; a point stands on its
   step's ring, in the sector of the point it was reached from (`orbitLayout` in
   `lib/scene3d.ts`). Each ring is turned a little further than the last, so a branch runs out
   as a spiral arm. A crowded ring seats its points in three lanes beside the ring. Rings are
   named "Step N".
3. **Motion that keeps the routes readable (the owner's first choice).** All rings turn together,
   slowly, and each sways a little about its place; points rise and fall slightly (`orbitAt`,
   `ORBIT_TURN`, `ORBIT_SWAY`, `ORBIT_BOB`). A point never leaves its ring and never passes its
   neighbour, so the picture stays one picture: a test holds the motion to that. Rings do not
   turn at their own speeds, which would cross the lines.
4. **Bits.** Small lights travel every line from the sender to the receiver of the transfer, the
   direction the model's edge has. A line that carried a larger share of the traced amount has
   more of them (`bitCount`, by the square root of the share, one to `BITS_MOST`) and is drawn
   brighter. Their speed is the same everywhere and states nothing. A bit that arrives makes its
   receiver glow for a moment.
5. **What the motion and the light state: nothing.** The turning, the sway, the speed of the
   bits, the glow and the stars are decoration. They do not stand for time, pace, risk or
   confidence, and the legend says so in the scene. Nothing is coloured, sized or made to pulse
   by a risk or a label's category beyond the kind colours of point 6. The times of transfers
   are shown only by "Play over time", as before.
6. **Kinds, lines and amounts as in ADR-0043.** A point's kind is its shape together with its
   colour (`SCENE_SHAPES`; the scene's colours are the dark palette's kinds, a little brighter
   on black, set on `.scene`). A ring around a point marks an end of the trace (a lead). Size
   grows with the share that reached the point; the amount is written on its name. A solid line
   is a transfer on the chain; a dashed line is inferred change or a cross-chain link. The
   lit route is amber: the chosen lead's route, or the selected point's.
7. **Simple to follow.** "Main routes only" keeps the largest ends of the trace (`MAIN_ROUTES`
   leads, or the largest ends of the tree where there are no leads) with every point on their
   way back to the start, and says how many points of how many it shows (`mainRoutes`). The
   chosen lead's route and the selected point are always shown. "Follow the money" is unchanged
   in its words (the Story's own sentences and bases); the camera now stays with the point of
   each step as it drifts.
8. **Stopping it.** "Stop motion" holds the scene still. With "reduce motion" set in the system
   the scene opens still and views change at once.
9. **Unchanged:** the shared selection, the free view in every direction, the keys, "Play over
   time", the limit of `SCENE_MAX_POINTS` with its note, the message where 3D cannot be drawn,
   three.js loaded when the tab opens.

## Not in this decision
- The scene as a picture in reports; drawing every point of the largest traces.
- Sound, and rings that turn at their own speeds: not adopted.

## Consequences
- `lib/scene3d.ts` loses the board and tower layouts and the remembered scene; a stored
  `chaintrail-scene` value is simply no longer read.
- Browser checks (`e2e/space.e2e.mjs`) cover that the scene moves, that "Stop motion" holds it
  still, "Main routes only", the selection, the tour, play, the keys and the message without
  WebGL.
- The scene costs more to draw than the earlier ones (every line is redrawn each frame). At the
  point limit this is a few hundred curved lines; a slow computer has "Stop motion" and
  "Main routes only".
