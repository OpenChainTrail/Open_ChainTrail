// Which view of a trace the board opens on (ADR-0041): the story, the money river, the 3D view
// ("space", ADR-0043), the graph, the route map and table or the timeline.
// A new trace opens on the story at the Standard level, whatever tab was chosen last (ADR-0068:
// a second trace opened on the tab left from the first). At the
// Advanced level the last one chosen is kept in this window's local storage for the next trace,
// else the graph. A trace's own kept screen state (`ViewState.view`) wins over both. The Standard level shows the story
// and the graph. The route map, the money river and the 3D view are parked (ADR-0184): no level
// shows them, their code and its tests stay; the list of a route's transfers opens in the story.
// The timeline is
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
  return level === "advanced" ? (chosen && levelViews(level).includes(chosen) ? chosen : "graph") : "story";
}

/** The views a level shows as its tabs, in their order: the answer, then the views to work in,
 * then the pictures. What the Standard level sets apart after its tabs is its "More views"
 * (`STANDARD_MORE_VIEWS`, ADR-0089); there is none while the pictures are parked. */
export const STANDARD_VIEWS: readonly BoardView[] = ["story", "graph"];
export const STANDARD_MORE_VIEWS: readonly BoardView[] = [];
export const ADVANCED_VIEWS: readonly BoardView[] = ["story", "graph", "timeline"];

/** The views taken out until they are worth their place (ADR-0184). Nothing in the app shows them or
 * names the key that does: it is for whoever works on them, and for their browser checks. */
export const PARKED_VIEWS: readonly BoardView[] = ["route", "river", "space"];
const PARKED_KEY = "chaintrail-parked-views";
export function parkedShown(): boolean {
  try {
    return localStorage.getItem(PARKED_KEY) === "1";
  } catch {
    return false;
  }
}

/** Every view a level shows, the tabs first and then its "More views", in the order the arrow keys
 * move through them. */
export function levelViews(level: Level): readonly BoardView[] {
  if (level !== "advanced") return [...STANDARD_VIEWS, ...moreViews(level)];
  return parkedShown() ? [...ADVANCED_VIEWS.slice(0, -1), ...PARKED_VIEWS, ...ADVANCED_VIEWS.slice(-1)] : ADVANCED_VIEWS;
}

/** The views a level shows under "More views" (none at Advanced, where every view is a tab). */
export function moreViews(level: Level): readonly BoardView[] {
  if (level === "advanced") return [];
  return parkedShown() ? [...STANDARD_MORE_VIEWS, ...PARKED_VIEWS] : STANDARD_MORE_VIEWS;
}

/** The view shown for a chosen one: the choice where the level has it, else the story. */
export function shownView(level: Level, chosen: BoardView): BoardView {
  return levelViews(level).includes(chosen) ? chosen : "story";
}
