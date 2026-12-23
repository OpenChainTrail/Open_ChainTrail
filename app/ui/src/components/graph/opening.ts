// The view a graph opens on: worked out once it is laid out, or the one it was left with.

import type { Core } from "cytoscape";
import { panFor } from "../../lib/camera";
import type { Shared } from "./shared";
import { openingView } from "./view";

/** Shows the opening view and tells the board which one it is. */
export function openUp(g: Shared, cy: Core) {
  g.needOpening = false;
  g.atOpening = true;
  g.now.onFit?.(openingView(cy));
}

/** Any other view: the opening's note no longer applies. */
export function leftOpening(g: Shared) {
  g.asLeft = false;
  g.refit = null;
  if (!g.atOpening) return;
  g.atOpening = false;
  g.now.onFit?.(null);
}

/** Opens the graph where it was left, if it was kept; false if there is nothing to restore. */
export function restoreCamera(g: Shared, cy: Core) {
  const c = g.openCamera;
  if (!c) return false;
  g.openCamera = null;
  cy.viewport({ zoom: c.zoom, pan: panFor(c, cy.width(), cy.height()) });
  g.asLeft = true;
  return true;
}
