# 0076: A first-person view in 3D: Orbit, Fly and Ride

**Status:** Accepted (2026-12-19: stage 4 of the graph workspace plan the owner read and chose,
"add first person view to 3d so interacting look and feel like a game", after the snips, ADR-0075).

## Context
The 3D view (ADR-0054) shows the trace from outside: the start in the middle, a ring per step,
turned around its middle with a drag or the arrow keys. The owner asked for a way to be inside it,
moving through it as in a game. A game's camera brings what a report must not: motion that makes
people ill (bobbing, rolling, speed), and a picture whose place on screen can seem to say
something. The same scene is drawn whatever the mode, so the 3D view's own record holds; this one
says how the camera moves through it and what a ride's card may say.

## Decision
1. **Three ways to move, one scene.** A switch under the 3D picture: **Orbit** (the view as it
   was), **Fly** and **Ride**. They are ways to look at the same Deep Orbit scene: the same points,
   lines, names, legend, "Main routes only", the person's hidden points and marks (ADR-0073), and
   the same menu on a point (right-click, a long press, the Menu key). No mode states anything the
   2D views do not. "Follow the money" is Orbit's (Ride is its first-person form). Snip (ADR-0075)
   takes the scene from where the eye is in any mode.
2. **Fly.** W A S D (by their place on the keyboard, so Z Q S D on a French one) or the arrow keys
   move ahead, back and sideways; ← and → turn; Q and E (or Page Down and Page Up) go down and up;
   Home and End look up and down; Shift is faster. A drag looks around (no pointer lock: the mouse
   stays the person's), the wheel moves ahead or back. A point under the pointer is named with its
   amount; a click selects it and its details open beside the view, as in Orbit; F goes to the
   selected point; R goes back to where the flight began; Esc goes back to Orbit. On a touch screen
   two thumb sticks appear: one moves, the other looks.
3. **Ride.** The chosen lead's route (the lead the board has chosen, else the largest end, as
   "Follow the money" chooses), from the start of the trace to the lead's end, stopping at each
   point: the Route tab's rows (`routeTable`), its main way (`routeWays`), in the order the trace
   reached them (a backward trace rides from the start back to where the funds came from). The eye
   glides between stops and stops behind each point looking along the route. Space goes on,
   Shift+Space or Backspace back, R back to the stop's view after looking around, Esc leaves.
4. **A stop's card says only what the Route tab says.** Where the ride is ("Stop 2 of 5"), the hop,
   the point's name (and its short address where the name is not it), the label the trace saw
   there as a label ("Labelled X, medium confidence, from the “pack” pack: a lead, not proof"),
   the amount still followed (the transfer to that point's own amount; at the start the traced
   amount), its share of the traced amount and how it is known ("On-chain fact", "Proportional
   share", the rule's allocation, with "at least … whatever the rule" where the Route tab has it).
   The last card adds what the end is, in the Story's words. The card is read out at each stop.
5. **What is drawn over the scene.** While flying or riding: a small map of the whole trace seen
   from above (the chosen route lit, a triangle where the eye is and the way it looks) and a
   compass pointing to the start, said in words for a screen reader ("the start is to the right").
   Names keep clear of them, as of the other boxes.
6. **Comfort.** The speed is capped (a fixed share of the scene's size a second, Shift included);
   the horizon stays level (no roll) and the look up and down stops short of straight up or down;
   the eye never bobs, and stands still when nothing is pressed; the rings' slow turning stands
   still while flying or riding, so the points stay where the eye left them (the bits still travel
   unless "Stop motion" is on); with "reduce motion" a ride jumps from stop to stop. Every action
   has a key, and the keys are in the "?" sheet.
7. **Large traces.** On a trace of more than 150 points, points far from the eye are drawn simpler
   while flying or riding (no ring, no glow), so the picture keeps up.
8. **Pure rules, drawn by the scene.** `lib/firstPerson.ts` holds the moves, the limits, the
   ride's stops and its card as pure functions with tests; `components/Scene3D.tsx` draws them.
   Nothing is kept: a new trace or a reload opens on Orbit.

## Not in this stage
- Pointer lock and a game controller.
- A ride along a route other than the lead's main way (the Route tab lists the others).
- A recorded fly-through as a video for a report.

## Consequences
- `lib/firstPerson.ts` (+ tests): `flyStep`, `rideStops`, `rideEye`, `rideCard`, `compassAngle`,
  `compassWords`, `mapPlace`, `drawnSimpler`, the constants of point 6 and 7.
- `components/Scene3D.tsx`: the stage's `setMode`, `setRide`, `rideTo`, `stick`; the eye and its
  glide; the map and the compass; the mode switch, the fly note, the ride's card, the thumb sticks.
- `lib/routeTable.ts` `basisWords`: the Route tab's words for how an amount is known, shared with
  the ride's card.
- `lib/shortcuts.ts`: "3D view, flying" and "3D view, riding"; `lib/help.ts` names Fly and Ride.
- `e2e/fp.e2e.mjs`: the switch, flying (keys, a drag, the compass, the map, Esc), a ride to the end
  with its cards checked against the Route tab, reduce motion, the thumb sticks on a touch screen.
