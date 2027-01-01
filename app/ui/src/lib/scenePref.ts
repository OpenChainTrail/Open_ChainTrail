// Whether reports carry a picture of the 3D view (before: "a decorative 3D picture" on page
// two that "says nothing"; ADR-0068 point 10). Off unless chosen, in the trace's Export menu or a
// case's "Report…": a preference of this window, kept on this computer. While the 3D view is parked
// (ADR-0185) the choice is not offered and one made before counts for nothing.

import { parkedShown } from "./boardView";

const KEY = "chaintrail-report-scene";

export function sceneInReports(): boolean {
  try {
    return parkedShown() && window.localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

export function setSceneInReports(on: boolean): void {
  try {
    if (on) window.localStorage.setItem(KEY, "1");
    else window.localStorage.removeItem(KEY);
  } catch {
    // Not kept: reports go on without the picture.
  }
}

/** Said beside the choice. */
export const SCENE_CHOICE = "Add a picture of the 3D view to reports";
export const SCENE_CHOICE_WHY = "Off unless chosen: it adds a page and states nothing the graph does not.";
