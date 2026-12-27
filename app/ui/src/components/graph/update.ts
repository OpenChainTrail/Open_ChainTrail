// The drawn graph changed: it is updated in place, and only a change in the set of points moves
// any of them.

import type cytoscape from "cytoscape";
import type { Core, Position } from "cytoscape";
import type { Display, Lean } from "../../lib/graph";
import { supersedeLayouts } from "../layoutWork";
import { MAX_PLACED, MAX_REMOVED, combsFit, forWorker, glide, layOut, layoutOffThread, placeNear } from "./arrange";
import { MOVE_MS, measureAgain, moveTo, reducedMotion, wordEdges } from "./draw";
import { ROUTED, routeAroundNodes } from "./lines";
import { leftOpening, openUp, restoreCamera } from "./opening";
import { STOOD_MOST, type Shared, type Stood, leadOrStart, pointAt } from "./shared";
import { isSmall, opensWrapped, view } from "./view";

type Places = Map<string, Position>;
/** How the lines are worded (`wordEdges`). */
type Words = { lean: Lean; amounts: ReadonlySet<string>; dated: boolean } | undefined;

const placesOf = (cy: Core): Places => new Map(cy.nodes().map((n) => [n.id(), { ...n.position() }]));

/** Kept points go where the person put them. */
function toPins(g: Shared, cy: Core) {
  cy.nodes().forEach((n) => {
    const p = g.pinned.get(n.id());
    if (p) n.position(p);
  });
}

/** Points not drawn before appear from a neighbour that was. */
function fromNeighbours(points: cytoscape.NodeCollection, before: Places) {
  points.forEach((n) => {
    if (before.has(n.id())) return;
    const old = n.neighborhood("node").filter((m) => before.has(m.id())).first();
    if (old.nonempty()) before.set(n.id(), before.get(old.id())!);
  });
}

/** Keeps how the graph stands, for a step back to these points. */
function rememberStood(g: Shared, cy: Core) {
  const left: Stood = { at: placesOf(cy), words: cy.scratch("_lean"), wrapped: cy.scratch("_wrapped"), camera: g.asLeft ? undefined : { zoom: cy.zoom(), pan: { ...cy.pan() } } };
  // The bar of a point that was pointed at closes: the pointer is not on it any more, and the
  // point stands elsewhere. A chosen point keeps its bar.
  pointAt(g, null, true);
  if (g.laidOut) {
    g.stood.delete(g.nodeSet);
    g.stood.set(g.nodeSet, left);
    if (g.stood.size > STOOD_MOST) g.stood.delete(g.stood.keys().next().value!);
  }
}

/** Adds, changes and removes what is drawn; true where a point or a line came or went. */
function applyElements(cy: Core, display: Display): boolean {
  const want = new Map(display.elements.map((e) => [String(e.data.id), e]));
  let structure = false;
  const reworded = new Set<string>();
  cy.batch(() => {
    cy.elements().forEach((el) => {
      if (!want.has(el.id())) {
        cy.remove(el);
        structure = true;
      }
    });
    for (const [id, def] of want) {
      const el = cy.getElementById(id);
      if (el.empty()) {
        cy.add(def);
        structure = true;
      } else {
        const { id: _id, source: _s, target: _t, ...rest } = def.data;
        if (el.isNode() && rest.label !== el.data("label")) reworded.add(id);
        el.data(rest);
        // How its way and its amount were drawn stays until it is routed again.
        const routed = ROUTED.filter((c) => el.hasClass(c));
        el.classes(def.classes ?? "");
        el.addClass(routed.join(" "));
      }
    }
  });
  measureAgain(cy, cy.nodes().filter((n) => reworded.has(n.id())));
  return structure;
}

/** The drawn points stay where they are, new ones beside them. */
function stayPut(g: Shared, cy: Core, added: cytoscape.NodeCollection, removed: number, before: Places, back: Stood | undefined) {
  // The same points as before: where they stood. Or a few nodes revealed (e.g. the route to a
  // selected lead): place them next to what is already drawn and move nothing else. "Reset
  // layout" gives the full layout again.
  // A worker's layout still on its way was made for the graph before: not applied.
  supersedeLayouts();
  g.setArranging(false);
  fromNeighbours(added, before);
  g.glideFrom = before;
  if (back && removed + added.length > MAX_REMOVED) {
    g.viewBack = back.camera !== undefined;
    leftOpening(g);
    cy.stop(true);
    if (!back.camera) view(cy, cy.elements(), leadOrStart(g, cy), true, isSmall(cy));
    else if (reducedMotion()) cy.viewport(back.camera);
    else cy.animate(back.camera, { duration: MOVE_MS });
  }
}

/** Lays a large graph out in a worker, shown as being arranged until the answer is in. */
function layOutLarge(g: Shared, cy: Core, before: Places, first: boolean) {
  // Large graph: lay out in a worker; meanwhile new nodes wait next to a neighbour.
  cy.nodes().forEach((n) => {
    if (before.has(n.id())) return;
    const old = n.neighborhood("node").filter((m) => before.has(m.id())).first();
    if (old.nonempty()) n.position(before.get(old.id())!);
  });
  g.setArranging(true);
  void layoutOffThread(cy).then((pos) => {
    if (!pos || g.cy !== cy) return;
    cy.nodes().stop(true, true);
    const from = placesOf(cy);
    cy.batch(() => {
      cy.nodes().forEach((n) => {
        const p = pos.get(n.id());
        if (p) n.position(p);
      });
      toPins(g, cy);
    });
    routeAroundNodes(cy);
    g.laidOut = true;
    const onPath = cy.elements(".path");
    const focus = leadOrStart(g, cy);
    if (first && restoreCamera(g, cy)) g.holdView = false;
    else if (g.needOpening) openUp(g, cy);
    else {
      leftOpening(g);
      view(cy, onPath.nonempty() ? onPath : cy.elements(), focus, !first);
    }
    if (!first) glide(cy, from);
    g.setArranging(false);
  });
}

/** Lays the whole graph out here and now. */
function layOutWhole(g: Shared, cy: Core, before: Places, first: boolean) {
  supersedeLayouts();
  g.setArranging(false);
  layOut(cy);
  toPins(g, cy);
  // New nodes appear from a neighbour that was already drawn.
  fromNeighbours(cy.nodes(), before);
  if (!first) g.glideFrom = before;
  g.laidOut = true;
  const focus = leadOrStart(g, cy);
  // The first view waits for the main route to be marked (the effect below).
  if (!(first && restoreCamera(g, cy)) && !g.needOpening) {
    leftOpening(g);
    view(cy, cy.elements(), focus, !first, isSmall(cy) || opensWrapped(cy));
  }
}

export function drawDisplay(g: Shared, cy: Core, display: Display) {
  cy.nodes().stop(true, true);
  cy.scratch("_mainOnly", display.mainOnly);
  const ids = display.elements
    .filter((e) => e.group === "nodes")
    .map((e) => String(e.data.id))
    .sort()
    .join("|");
  const first = g.nodeSet === "";
  const nodesChanged = ids !== g.nodeSet;
  if (nodesChanged && !first) rememberStood(g, cy);
  // The first drawing opens on the opening view, unless the graph opens where it was left.
  if (first && nodesChanged && !g.openCamera) g.needOpening = true;
  g.nodeSet = ids;
  const before = placesOf(cy);
  const structure = applyElements(cy, display);
  const words = cy.scratch("_lean") as Words;
  wordEdges(cy, words?.lean ?? 0, words?.amounts, words?.dated);
  const added = cy.nodes().filter((n) => !before.has(n.id()));
  const removed = [...before.keys()].filter((id) => cy.getElementById(id).empty()).length;
  const back = nodesChanged && !first ? g.stood.get(ids) : undefined;
  if (back) {
    const w = back.words as Words;
    wordEdges(cy, w?.lean ?? 0, w?.amounts, w?.dated);
    moveTo(cy, back.at);
    cy.scratch("_wrapped", back.wrapped);
    toPins(g, cy);
  }
  if (
    back ||
    (nodesChanged &&
      !first &&
      removed <= MAX_REMOVED &&
      added.length <= MAX_PLACED &&
      placeNear(cy, added, new Set(g.pinned.keys())) &&
      combsFit(cy))
  ) {
    stayPut(g, cy, added, removed, before, back);
  } else if (nodesChanged && forWorker(cy)) {
    layOutLarge(g, cy, before, first);
    return;
  } else if (nodesChanged) {
    layOutWhole(g, cy, before, first);
  }
  // Re-route only when lines were added or removed (labels changing alone keep their place).
  if (structure) routeAroundNodes(cy);
}
