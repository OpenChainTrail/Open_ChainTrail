// What the board's graph draws. `useGraphSettings`: the "Hide payments under" slider and "Group
// small branches", with "Arranging…" said first where redrawing a big graph blocks the page.
// `useDrawing`: the graph as drawn from those, the routes revealed so far, the points found, and
// what the workspace leaves out (ADR-0073); the chosen route, the marks and the selection as the
// drawn graph has them.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { buildDisplay, defaultMinShareBp, displayPath, everyRouteBp, isGroupId, leadPath, leadSpine, nodeForLead, opensOnMainRoute } from "../../lib/graph";
import { SMALL_GRAPH_NODES } from "../../lib/graphFit";
import type { Trace } from "../../lib/model";
import { routesOf } from "../../lib/ends";
import { routeLines } from "../../lib/routeTable";
import { EMPTY_WORKSPACE, type Workspace, leftOut, routesTo } from "../../lib/workspace";
import type { Board } from "../../lib/join";
import { answerLead } from "../../lib/story";
import { mainWay } from "../../lib/mainWay";
import type { Selection } from "../GraphCanvas";

/** Graphs with more addresses than this show "Arranging…" before a redraw. */
const BIG_VIEW = 300;

/** Points and lines, by id. */
interface Ids {
  nodes: ReadonlySet<string>;
  edges: ReadonlySet<string>;
}

/** The slider, the grouping, and whether only the main route is drawn point by point (ADR-0116). A
 * graph of many points says first that it is being arranged. */
export function useGraphSettings(initial: { hideBp: number; simplify: boolean; mainOnly: boolean }, bt: Trace) {
  const points = bt.graph.nodes.length;
  const [hideBp, setHideBp] = useState(initial.hideBp);
  // The slider moves freely; the graph follows once it settles (each change re-lays out).
  const [sliderBp, setSliderBp] = useState(initial.hideBp);
  // Redrawing a big graph blocks the page for a moment: say so first, then do it.
  const [busy, setBusy] = useState(false);
  const bigRef = useRef(false);
  bigRef.current = points > BIG_VIEW;
  const heavy = useCallback((apply: () => void) => {
    if (!bigRef.current) return apply();
    setBusy(true);
    requestAnimationFrame(() =>
      setTimeout(() => {
        apply();
        setBusy(false);
      }, 0),
    );
  }, []);
  useEffect(() => setSliderBp(hideBp), [hideBp]);
  useEffect(() => {
    if (sliderBp === hideBp) return;
    const t = setTimeout(() => heavy(() => setHideBp(sliderBp)), 250);
    return () => clearTimeout(t);
  }, [sliderBp, hideBp, heavy]);
  const [simplify, setSimplify] = useState(initial.simplify);
  /** The checkbox follows the click at once; the graph follows `simplify`. */
  const [simplifyBox, setSimplifyBox] = useState(initial.simplify);
  useEffect(() => setSimplifyBox(simplify), [simplify]);
  const [mainOnly, setMainOnly] = useState(initial.mainOnly);
  /** Only the main route, everything else gathered beside it; or every route. */
  const choose = (on: boolean) =>
    heavy(() => {
      setMainOnly(on);
      setSimplify(true);
      setHideBp(on ? 0 : everyRouteBp(bt));
    });
  /** The person said how much to draw: the graph keeps to that whatever joins it. */
  const said = useRef(false);
  const showMain = (on: boolean) => {
    said.current = true;
    choose(on);
  };
  // A trace followed on can bring hundreds of points to a small graph that opened with every route: it then
  // goes over to its main route, as a trace of that size opens (ADR-0188).
  const before = useRef(bt);
  useEffect(() => {
    const grew = bt.graph.nodes.length > before.current.graph.nodes.length;
    before.current = bt;
    if (grew && !said.current && !mainOnly && simplify && opensOnMainRoute(bt, SMALL_GRAPH_NODES)) choose(true);
    // Only when the board changes; what it reads is of the same render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [bt]);
  /** Small branches in groups, or each drawn: without the groups the usual smallest flows are left out
   * where only the main route was drawn (every address of a large trace is a graph nobody can read). */
  const group = (on: boolean) => {
    setSimplify(on);
    if (mainOnly) setHideBp(on ? 0 : defaultMinShareBp(bt));
  };
  return { hideBp, sliderBp, setSliderBp, busy, heavy, simplify, setSimplify: group, simplifyBox, setSimplifyBox, mainOnly: mainOnly && simplify, showMain };
}

export type GraphSettings = ReturnType<typeof useGraphSettings>;

/** The graph as drawn, from the trace on the board (`bt`: the board's own, `first`, and those followed on from it) and what is chosen on it. */
export function useDrawing(
  bt: Trace,
  o: { selectedLead: number | null; selection: Selection; ws: Workspace; expanded: ReadonlySet<string>; hideBp: number; simplify: boolean; mainOnly: boolean; first: Trace; board: Board; /** Places ticked in "Find and filter" (ADR-0146): their routes are drawn and lit. */ ticked: ReadonlySet<string> },
) {
  const { first, board, selectedLead, selection, ws, expanded, hideBp, simplify, mainOnly, ticked } = o;
  /** Nodes found with "Find in graph", drawn with their route from the start. */
  const [found, setFound] = useState<Ids>({
    nodes: new Set(),
    edges: new Set(),
  });
  const tickedRoutes = useMemo(() => (ticked.size > 0 ? routesOf(bt, ticked) : null), [bt, ticked]);
  // With "Show only these routes", those routes are drawn point by point too.
  const wsThese = ws.these;
  const asked = useMemo<Ids>(() => {
    const more = [tickedRoutes, wsThese.length > 0 ? routesOf(bt, wsThese) : null].filter((x) => x !== null);
    return more.length === 0 ? found : { nodes: new Set([...found.nodes, ...more.flatMap((x) => [...x.nodes])]), edges: new Set([...found.edges, ...more.flatMap((x) => [...x.edges])]) };
  }, [bt, found, tickedRoutes, wsThese]);
  // What is drawn: small flows hidden, small branches grouped. The main route to every lead
  // selected so far is revealed and stays revealed, so selecting leads does not reshuffle
  // the graph (it only changes when a route that was hidden has to be drawn).
  // The answer's own route and where it was followed on: straight across, whatever lead is chosen (ADR-0116, ADR-0188).
  const main = useMemo(() => mainWay(first, board), [first, board]);
  const reportPath = useMemo(() => {
    if (selectedLead === null || selectedLead >= bt.leads.length) return null;
    const own = leadPath(bt, selectedLead);
    // The answer's route is lit as far as it was followed on.
    return main && board.follows.length > 0 && selectedLead === answerLead(first) ? { nodes: new Set([...own.nodes, ...main.nodes]), edges: new Set([...own.edges, ...main.edges]) } : own;
  }, [bt, selectedLead, main, board, first]);
  const revealedRef = useRef<{ nodes: Set<string>; edges: Set<string> }>({ nodes: new Set(), edges: new Set() });
  // The lead whose every route is drawn, not only its main one: a row of its route table was
  // chosen whose line the graph was hiding as a small flow.
  const [wholeRoute, setWholeRoute] = useState<number | null>(null);
  const revealed = useMemo(() => {
    let r = revealedRef.current;
    if (selectedLead !== null && selectedLead < bt.leads.length) {
      const s = wholeRoute === selectedLead ? routeLines(bt, selectedLead) : leadSpine(bt, selectedLead);
      const missing = [...s.nodes].some((n) => !r.nodes.has(n)) || [...s.edges].some((e) => !r.edges.has(e));
      if (missing) r = { nodes: new Set([...r.nodes, ...s.nodes]), edges: new Set([...r.edges, ...s.edges]) };
    }
    revealedRef.current = r;
    return r;
  }, [bt, selectedLead, wholeRoute]);
  // What the workspace leaves out (ADR-0073): never the chosen lead's own route, nor a point
  // just found.
  const kept = useMemo(() => {
    const k = new Set<string>([...found.nodes, ...(tickedRoutes?.nodes ?? [])]);
    if (selectedLead !== null && selectedLead < bt.leads.length)
      for (const id of (wholeRoute === selectedLead ? routeLines(bt, selectedLead) : leadSpine(bt, selectedLead)).nodes) k.add(id);
    return k;
  }, [bt, selectedLead, wholeRoute, found, tickedRoutes]);
  // Only what hides points redraws the graph: a mark or a highlight leaves it as it is.
  const wsCut = ws.cut;
  const wsOnly = ws.only;
  const wsGone = ws.gone;
  const out = useMemo(() => leftOut(bt, { ...EMPTY_WORKSPACE, cut: wsCut, only: wsOnly, these: wsThese, gone: wsGone }, kept), [bt, wsCut, wsOnly, wsThese, wsGone, kept]);
  const goneSet = useMemo(() => new Set(wsGone), [wsGone]);
  // A point just found is drawn on its own, whatever it was gathered with.
  const wsGather = ws.gather;
  const gather = useMemo(() => (wsGather.length === 0 ? wsGather : wsGather.map((g) => g.filter((id) => !found.nodes.has(id)))), [wsGather, found]);
  const cutSet = useMemo(() => new Set(ws.cut), [ws.cut]);
  const display = useMemo(
    () =>
      buildDisplay(bt, {
        minShareBp: hideBp,
        simplify,
        main,
        mainOnly,
        expanded,
        keep: asked.nodes.size ? new Set([...revealed.nodes, ...asked.nodes]) : revealed.nodes,
        keepEdges: asked.edges.size ? new Set([...revealed.edges, ...asked.edges]) : revealed.edges,
        leftOut: out,
        cut: cutSet,
        gone: goneSet,
        gather,
        payer: true,
      }),
    [bt, hideBp, simplify, main, mainOnly, expanded, revealed, asked, out, cutSet, goneSet, gather],
  );
  // "Highlight its route" takes the place of the chosen lead's route while it is on.
  const litPath = useMemo(() => (ws.lit !== null ? routesTo(bt, ws.lit) : null), [bt, ws.lit]);
  // A point or line chosen on the route that was lit keeps that route lit (before: choosing a point
  // changed the picture twice, the point ringed and the route back in the colour of every line).
  const [lastLead, setLastLead] = useState(selectedLead);
  // The money still at the start took no way at all: choosing the start leaves the lit route as it
  // is (before: the arrow keys, which begin there, put out the answer's route on their way).
  const stayed = selectedLead !== null && reportPath !== null && reportPath.edges.size === 0;
  if (selectedLead !== null && !stayed && selectedLead !== lastLead) setLastLead(selectedLead);
  const keptPath = useMemo(() => {
    if ((selectedLead !== null && !stayed) || !selection || lastLead === null || lastLead >= bt.leads.length) return null;
    const route = leadPath(bt, lastLead);
    const on = displayPath(display, route);
    return on.nodes.has(selection.id) || on.edges.has(selection.id) ? route : null;
  }, [bt, display, selection, selectedLead, stayed, lastLead]);
  // Ticked places light their routes together, and the lead chosen after them its own.
  const tickedPath = useMemo(() => {
    if (!tickedRoutes) return null;
    return { nodes: new Set([...tickedRoutes.nodes, ...(reportPath?.nodes ?? [])]), edges: new Set([...tickedRoutes.edges, ...(reportPath?.edges ?? [])]) };
  }, [tickedRoutes, reportPath]);
  const shownPath = litPath ?? tickedPath ?? (stayed ? keptPath : null) ?? reportPath ?? keptPath;
  const path = useMemo(() => (shownPath ? displayPath(display, shownPath) : null), [display, shownPath]);
  // The marks of the points drawn one by one (a group or run has none of its own).
  const drawnMarks = useMemo(() => {
    const m: Record<string, (typeof ws.marks)[string]> = {};
    for (const [id, c] of Object.entries(ws.marks)) if (display.nodeOf.get(id) === id) m[id] = c;
    return m;
  }, [ws.marks, display]);
  const focusId = useMemo(() => {
    if (selectedLead === null) return null;
    const n = nodeForLead(bt, selectedLead);
    return n ? (display.nodeOf.get(n.id) ?? null) : null;
  }, [bt, display, selectedLead]);
  // The selection as each view knows it: the graph by the line it draws (several transfers
  // can be one line), the route table by the transfers themselves.
  const graphSelection: Selection =
    selection?.type === "edge" ? { type: "edge", id: display.edgeOf.get(selection.id) ?? selection.id } : selection;
  const selectedEdges = useMemo(() => {
    if (!selection) return new Set<string>();
    if (selection.type === "edge") return new Set(display.edgeMembers.get(selection.id) ?? [selection.id]);
    // The point a cross-chain link leads to: its links.
    return new Set(bt.graph.edges.filter((e) => e.cross && e.target === selection.id).map((e) => e.id));
  }, [selection, display, bt]);
  /** The opened group or run a drawn point comes out of, to close it again. */
  const openedGroupOf = (id: string): string | null => {
    for (const g of expanded) {
      const without = new Set(expanded);
      without.delete(g);
      const d = buildDisplay(bt, {
        minShareBp: hideBp,
        simplify,
        main,
        mainOnly,
        expanded: without,
        keep: revealed.nodes,
        keepEdges: revealed.edges,
        leftOut: out,
        cut: cutSet,
        gather,
      });
      if (d.nodeOf.get(id) === g) return g;
    }
    return null;
  };
  /** The groups opened once every group or run of addresses that still stands in for a point
   * found is opened too (`next`: the points found with it, and their routes). */
  const openingFor = (id: string, next: { nodes: Set<string>; edges: Set<string> }): Set<string> => {
    const open = new Set(expanded);
    for (let k = 0; k < 4; k++) {
      const d = buildDisplay(bt, {
        minShareBp: hideBp,
        simplify,
        main,
        mainOnly,
        expanded: open,
        keep: new Set([...revealed.nodes, ...next.nodes]),
        keepEdges: new Set([...revealed.edges, ...next.edges]),
        leftOut: leftOut(bt, ws, new Set([...kept, ...next.nodes])),
        cut: cutSet,
      });
      const at = d.nodeOf.get(id);
      if (!at || !isGroupId(at)) break;
      open.add(at);
    }
    return open;
  };
  return {
    found,
    setFound,
    setWholeRoute,
    out,
    display,
    shownPath,
    keptPath: litPath === null && tickedPath === null && (reportPath === null || stayed) && keptPath !== null,
    path,
    drawnMarks,
    focusId,
    graphSelection,
    selectedEdges,
    openedGroupOf,
    openingFor,
  };
}

export type Drawing = ReturnType<typeof useDrawing>;
