// The board's canvas: a panel for each tab, named by it. The graph's is always there (its code
// and the 3D view's are loaded on first use); the Story, River, 3D, Timeline and Route panels are
// drawn while their tab is chosen; the findings tray is over every one of them, and a point of
// the graph can be dragged onto it (`useNodeDrag`).

import { type ComponentProps, type ReactNode, Suspense, lazy, useEffect, useRef } from "react";
import type { BoardView } from "../../lib/boardView";
import { drag, nodeDragged, targetAt } from "../../lib/findingDrop";
import { isGroupId } from "../../lib/graph";
import { originOf } from "../../lib/join";
import type { Trace } from "../../lib/model";
import { ErrorBoundary } from "../ErrorBoundary";
import { FindingsTray } from "../FindingsTray";
import type { GraphCanvas as GraphCanvasView } from "../GraphCanvas";
import { Legend } from "../Legend";
import { RouteView } from "../RouteView";
import type { Scene3DProps } from "../Scene3D";
import { StoryView } from "../StoryView";

// The 3D view brings three.js with it: loaded when its tab is first opened (ADR-0043).
const Scene3D = lazy(() => import("../Scene3D"));
// Two views most traces are read without: each loads when its tab is first opened.
const RiverView = lazy(() => import("../RiverView").then((m) => ({ default: m.RiverView })));
const TimelineView = lazy(() => import("../TimelineView").then((m) => ({ default: m.TimelineView })));

/** A view that loads when it is first opened; its code failing to load shows here, the other tabs stay usable. */
function Later({ name, children }: { name: string; children: ReactNode }) {
  return (
    <ErrorBoundary>
      <Suspense fallback={<p className="scene-loading" role="status">Opening {name}…</p>}>{children}</Suspense>
    </ErrorBoundary>
  );
}

/** The graph (Cytoscape and its layout) is a chunk of its own, loaded when a trace board first
 * shows: the start page and the other pages do not wait for it. */
const GraphCanvas = lazy(() => import("../GraphCanvas").then((m) => ({ default: m.GraphCanvas })));

/** The River or 3D tab of a trace too small for it: one line, and the picture for whoever wants it. */
const smallLine = (why: string, what: string) => `${why}: ${what} adds nothing to its Story and Graph.`;

function SmallTrace({ why, what, onDraw }: { why: string; what: string; onDraw: () => void }) {
  return (
    <div className="small-trace">
      <p>{smallLine(why, what)}</p>
      <button type="button" className="btn" data-act="draw-anyway" onClick={onDraw}>
        Draw it anyway
      </button>
    </div>
  );
}

export function ViewPanels({
  view,
  small,
  smallNote,
  onDrawSmall,
  tabs,
  trace,
  own,
  tabbed,
  onShow,
  bt,
  lead,
  onChooseLead,
  onShowRoute,
  routeOpen,
  onShowList,
  listOpen,
  onOpenTransfer,
  selectedEdges,
  onSelectEdge,
  graph,
  space,
}: {
  view: BoardView;
  /** Why the River or 3D tab in view has nothing to add (`smallForPictures`), until it is asked for. */
  small: string | null;
  /** The same, said above the picture (Advanced: it is drawn at once). */
  smallNote: string | null;
  onDrawSmall: () => void;
  /** The tabs' id: each panel is `${tabs}-${view}-panel`, named by its tab `${tabs}-${view}`. */
  tabs: string;
  trace: Trace;
  /** The person marked this as their own payment (display only). */
  own: boolean;
  /** The views have tabs, which name their panels; else each names itself. */
  tabbed: boolean;
  onShow: (v: BoardView) => void;
  /** The trace on the board, with the traces followed on from it: the graph and the 3D view draw it. */
  bt: Trace;
  /** The chosen lead as this trace's own views know it. */
  lead: number | null;
  onChooseLead: (i: number) => void;
  /** Opens or closes the list of the route's transfers under the Story. */
  onShowRoute: () => void;
  routeOpen: boolean;
  /** Opens or closes every place, one by one, beside the Story (the Standard level). */
  onShowList?: () => void;
  listOpen: boolean;
  /** A transfer of that list was chosen: its line on the graph. */
  onOpenTransfer: (edge: string) => void;
  selectedEdges: Set<string>;
  onSelectEdge: (edge: string) => void;
  graph: ComponentProps<typeof GraphCanvasView>;
  space: Scene3DProps;
}) {
  // Drawn after all: the button is gone, the focus goes to the panel that holds the picture.
  const draw = () => {
    document.getElementById(`${tabs}-${view}-panel`)?.focus();
    onDrawSmall();
  };
  const panel = (v: "story" | "graph") => (tabbed ? { role: "tabpanel", "aria-labelledby": `${tabs}-${v}` } : { role: "region", "aria-label": v === "story" ? "The answer" : "The graph" });
  return (
    <div className="canvas-stage">
      {/* The graph stays in place behind the route table (hidden, not removed), so its
          layout, zoom and selection are as they were on coming back to it. */}
      <div
        className="graph-layer"
        {...panel("graph")}
        id={`${tabs}-graph-panel`}
        aria-hidden={view !== "graph"}
        data-off={view !== "graph" ? "" : undefined}
      >
        {/* Its code failing to load shows here, the other tabs stay usable. */}
        <div className="graph-area">
          <ErrorBoundary>
            <Suspense fallback={<p className="scene-loading" role="status">Opening the graph…</p>}>
              <GraphCanvas {...graph} />
            </Suspense>
          </ErrorBoundary>
        </div>
        <Legend display={graph.display} chain={bt.chain} lit={graph.path !== null} chosen={graph.selected !== null} controls={graph.controls} />
      </div>
      {view === "story" && (
        <div className="route-layer story-layer" {...panel("story")} id={`${tabs}-story-panel`} tabIndex={-1}>
          <StoryView trace={trace} lead={lead} onChooseLead={onChooseLead} onShowRoute={onShowRoute} own={own} toGraph={tabbed ? undefined : () => onShow("graph")} onShowList={onShowList} listOpen={listOpen}
            transfers={routeOpen && lead !== null ? <StoryTransfers lead={lead}><RouteView trace={trace} lead={lead} selected={selectedEdges} onSelect={onOpenTransfer} /></StoryTransfers> : null}
          />
        </div>
      )}
      {view === "river" && (
        <div className="route-layer river-layer" role="tabpanel" id={`${tabs}-river-panel`} aria-labelledby={`${tabs}-river`} tabIndex={-1}>
          {smallNote && <p className="small-trace-line">{smallLine(smallNote, "the River")}</p>}
          {small ? <SmallTrace why={small} what="the River" onDraw={draw} /> : <Later name="the River"><RiverView trace={trace} lead={lead} onChooseLead={onChooseLead} /></Later>}
        </div>
      )}
      {view === "space" && (
        <div className="route-layer space-layer" role="tabpanel" id={`${tabs}-space-panel`} aria-labelledby={`${tabs}-space`} tabIndex={-1}>
          {smallNote && <p className="small-trace-line">{smallLine(smallNote, "the 3D view")}</p>}
          {small ? (
            <SmallTrace why={small} what="the 3D view" onDraw={draw} />
          ) : (
            <ErrorBoundary>
              <Suspense fallback={<p className="scene-loading" role="status">Opening the 3D view…</p>}>
                <Scene3D {...space} />
              </Suspense>
            </ErrorBoundary>
          )}
        </div>
      )}
      {view === "timeline" && (
        <div className="route-layer timeline-layer" role="tabpanel" id={`${tabs}-timeline-panel`} aria-labelledby={`${tabs}-timeline`} tabIndex={-1}>
          <Later name="the Timeline"><TimelineView trace={trace} lead={lead} selected={selectedEdges} onSelect={onSelectEdge} /></Later>
        </div>
      )}
      {view === "route" && (
        <div className="route-layer" role="tabpanel" id={`${tabs}-route-panel`} aria-labelledby={`${tabs}-route`}>
          {/* The route's own heading is an h3: with the form folded nothing else stands above it. */}
          <h2 className="sr-only">Route</h2>
          <RouteView trace={trace} lead={lead} selected={selectedEdges} onSelect={onSelectEdge} onChooseLead={onChooseLead} />
        </div>
      )}
      <FindingsTray />
    </div>
  );
}

/** The route's transfers under the Story (ADR-0186): brought into view and focused when it opens. */
function StoryTransfers({ lead, children }: { lead: number; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    ref.current?.scrollIntoView({ block: "start" });
    ref.current?.focus({ preventScroll: true });
  }, []);
  return (
    <div className="story-transfers" ref={ref} tabIndex={-1} data-lead={lead}>
      {children}
    </div>
  );
}

/** A point of the graph dragged onto a finding of the open case (the findings tray). A group or
 * run of addresses stands for several and is not taken. `bt`: the trace on the board. */
export function useNodeDrag(bt: Trace, savedTrace: string | null) {
  const draggingNode = useRef<string | null>(null);
  return (id: string, phase: "move" | "end", at: { x: number; y: number } | null): boolean => {
    if (phase === "move") {
      if (draggingNode.current !== id) {
        const n = isGroupId(id) ? undefined : bt.graph.nodes.find((x) => x.id === id);
        // A point of a followed trace is not the saved trace's (ADR-0074).
        const d = n ? nodeDragged(n, originOf(id).n > 1 ? null : savedTrace) : null;
        if (!d) return false;
        draggingNode.current = id;
        drag.start(d);
      }
      drag.over(at ? targetAt(at.x, at.y) : null);
      return false;
    }
    if (draggingNode.current !== id) return false;
    draggingNode.current = null;
    const target = at ? targetAt(at.x, at.y) : null;
    const taken = target !== null && drag.drop(target);
    drag.end();
    return taken;
  };
}
