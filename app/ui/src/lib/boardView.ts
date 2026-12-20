// Which view of a trace the board opens on (ADR-0041): the story, the money river, the 3D view
// ("space", ADR-0043), the graph, the route table or the timeline.
// A new trace opens on the story at the Standard level, whatever tab was chosen last (ADR-0068:
// review 5 saw a victim's second trace open on the Route tab left from the first). At the
// Advanced level the last one chosen is kept in this window's local storage for the next trace,
// else the graph. A trace's own kept screen state (`ViewState.view`) wins over both. The Standard level shows the story,
// the graph and the route table as its tabs, and the money river and the 3D view beside them
// under "More views" (the owner's choices, ADR-0041 point 10, ADR-0043 and ADR-0048; ADR-0089:
// an outside review saw five tabs, two of them pictures, as too much to learn first, and the
// owner keeps both pictures one click away); the timeline is
// Advanced only: chosen at Advanced it is kept, and shown again when Advanced is switched back
// on; meanwhile the story is shown.

import type { Level } from "./level";

export type BoardView = "story" | "river" | "space" | "graph" | "route" | "timeline";

const KEY = "chaintrail-board-view";

export function parseBoardView(v: unknown): BoardView | null {
  return v === "story" || v === "river" || v === "space" || v === "graph" || v === "route" || v === "timeline" ? v : null;
}

export function loadBoardView(): BoardView | null {
  try {
    return parseBoardView(localStorage.getItem(KEY));
  } catch {
    return null;
  }
}

export function storeBoardView(v: BoardView): void {
  try {
    localStorage.setItem(KEY, v);
  } catch {
    /* storage unavailable: the choice lasts until the page is closed */
  }
}

/** The view a trace opens on when it has no kept screen state of its own: the story at the
 * Standard level; at Advanced the view chosen last, else the graph. */
export function openingView(level: Level, chosen: BoardView | null): BoardView {
  return level === "advanced" ? (chosen ?? "graph") : "story";
}

/** The views a level shows as its tabs, in their order: the answer, then the views to work in,
 * then the pictures (review 5, m2: River and 3D sat ahead of the graph and told less on a large
 * trace). The Standard level's pictures are its "More views" (`STANDARD_MORE_VIEWS`, ADR-0089):
 * on the same row, one click away, set apart and quieter. */
export const STANDARD_VIEWS: readonly BoardView[] = ["story", "graph", "route"];
export const STANDARD_MORE_VIEWS: readonly BoardView[] = ["river", "space"];
export const ADVANCED_VIEWS: readonly BoardView[] = ["story", "graph", "route", "river", "space", "timeline"];

/** Every view a level shows, the tabs first and then its "More views", in the order the arrow keys
 * move through them. */
const STANDARD_ALL: readonly BoardView[] = [...STANDARD_VIEWS, ...STANDARD_MORE_VIEWS];
export function levelViews(level: Level): readonly BoardView[] {
  return level === "advanced" ? ADVANCED_VIEWS : STANDARD_ALL;
}

/** The views a level shows under "More views" (none at Advanced, where every view is a tab). */
export function moreViews(level: Level): readonly BoardView[] {
  return level === "advanced" ? [] : STANDARD_MORE_VIEWS;
}

/** The view shown for a chosen one: the choice where the level has it, else the story. */
export function shownView(level: Level, chosen: BoardView): BoardView {
  return levelViews(level).includes(chosen) ? chosen : "story";
}
