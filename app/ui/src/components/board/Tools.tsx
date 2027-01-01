// The tools over the board's views: "Find in graph" (`useFind`, `FindForm`: one search for the
// Graph and the 3D view, ADR-0073), the bar of the investigator's changes to the picture with
// Undo and Redo (`WorkspaceBar`), and the Graph's toolbar under it (`CanvasTools`).

import type { FullScreen } from "./fullScreen";
import { type ReactNode, type RefObject, useRef, useState } from "react";
import type { BoardView } from "../../lib/boardView";
import { formatInt, plural } from "../../lib/format";
import { amountQuery, findNodes, routeToNode } from "../../lib/graph";
import type { Layout, UnderView } from "../../lib/layout";
import type { Trace } from "../../lib/model";
import { shortLabel } from "../../lib/names";
import { MARK_COLOURS, MARK_WORDS, type WorkspaceChange, isChanged, isEmptyWorkspace } from "../../lib/workspace";
import type { GraphControls } from "../GraphCanvas";
import { ZOOM_STEP } from "../graph/shared";
import type { Drawing, GraphSettings } from "./drawing";
import type { BoardSteps } from "./steps";

/** Find an address or transaction in this trace: draw it with its route and select it (`onFound`).
 * Enter again moves to the next match. */
export function useFind({
  trace,
  bt,
  drawing,
  steps,
  onFound,
  onList,
}: {
  trace: Trace;
  /** The trace on the board, with the traces followed on from it. */
  bt: Trace;
  drawing: Drawing;
  steps: BoardSteps;
  onFound: (id: string) => void;
  /** Lists everything that matches ("Find and filter"); null where the trace has no such list. */
  onList: ((text: string) => void) | null;
}) {
  const [text, setText] = useState("");
  const [note, setNote] = useState("");
  const [several, setSeveral] = useState(false);
  const findIndex = useRef<{ q: string; i: number }>({ q: "", i: 0 });
  const find = () => {
    const q = text.trim();
    const matches = findNodes(bt, q);
    setSeveral(matches.length > 1);
    if (matches.length === 0) {
      setNote(q.length < 4 && !amountQuery(q, trace.seedAsset.decimals) ? "Type at least 4 characters, or an amount." : "Not in this trace.");
      return;
    }
    const i = findIndex.current.q === q ? (findIndex.current.i + 1) % matches.length : 0;
    findIndex.current = { q, i };
    const n = matches[i]!;
    const route = routeToNode(bt, n.id);
    const found = drawing.found;
    const next = { nodes: new Set([...found.nodes, ...route.nodes]), edges: new Set([...found.edges, ...route.edges]) };
    // Open any group or run of addresses that still stands in for it.
    const open = drawing.openingFor(n.id, next);
    if (open.size !== steps.expanded.size) steps.setExpanded(open);
    drawing.setFound(next);
    onFound(n.id);
    setNote(matches.length > 1 ? `${i + 1} of ${matches.length}: Enter for the next` : "");
  };
  return {
    text,
    note,
    edit: (value: string) => {
      setText(value);
      setNote("");
      setSeveral(false);
    },
    find,
    /** Several match: they can be listed. */
    list: several && onList ? () => onList(text.trim()) : null,
  };
}

export type Finder = ReturnType<typeof useFind>;

/** "Find in graph", in the Graph's tools and over the 3D view. */
export function FindForm({ view, finder }: { view: BoardView; finder: Finder }) {
  return (
    <form
      className="find"
      role="search"
      aria-label={view === "space" ? "This 3D view" : "This graph"}
      onSubmit={(e) => {
        e.preventDefault();
        finder.find();
      }}
    >
      <input
        aria-label={`Find an address, transaction, label or amount in this ${view === "space" ? "3D view" : "graph"}`}
        placeholder={view === "space" ? "Find in 3D" : "Find in graph"}
        value={finder.text}
        onChange={(e) => finder.edit(e.target.value)}
        spellCheck={false}
      />
      {finder.note && (
        <span className="small muted" role="status">
          {finder.note}
        </span>
      )}
      {finder.list && (
        <button type="button" className="linklike small" onClick={finder.list}>
          List them
        </button>
      )}
    </form>
  );
}

/** What the investigator changed on the picture (ADR-0073), with Undo and Redo; nothing while
 * there is nothing to undo, redo or show. */
export function WorkspaceBar({ steps, bt, change }: { steps: Omit<BoardSteps, "undo" | "redo"> & { undo: () => void; redo: () => void }; bt: Trace; change: (c: WorkspaceChange) => void }) {
  const { ws, canUndo, canRedo, undoWords, redoWords } = steps;
  if (!(canUndo || canRedo || !isEmptyWorkspace(ws))) return null;
  const markCounts = MARK_COLOURS.map((c) => [c, Object.values(ws.marks).filter((x) => x === c).length] as const).filter(([, n]) => n > 0);
  const nameOf = (id: string | null) => (id === null ? null : shortLabel(bt.graph.nodes.find((n) => n.id === id)?.label ?? "a point"));
  const onlyName = nameOf(ws.only);
  const litName = nameOf(ws.lit);
  return (
    <div className="workspace-bar" role="group" aria-label="Your changes to the picture">
      <button type="button" className="btn small subtle" disabled={!canUndo} onClick={steps.undo} title={canUndo ? `Undo: ${undoWords}` : "Nothing to undo"}>
        Undo
      </button>
      <button type="button" className="btn small subtle" disabled={!canRedo} onClick={steps.redo} title={canRedo ? `Redo: ${redoWords}` : "Nothing to redo"}>
        Redo
      </button>
      {onlyName && <span>Only the routes through {onlyName}</span>}
      {ws.these.length > 0 && <span>Only the routes through {ws.these.length === 1 ? nameOf(ws.these[0]!) : `${formatInt(ws.these.length)} points`}</span>}
      {ws.gone.length > 0 && <span>{plural(ws.gone.length, "point")} hidden</span>}
      {ws.gather.length > 0 && <span>{formatInt(ws.gather.flat().length)} gathered</span>}
      {ws.cut.length > 0 && (
        <span>
          {formatInt(ws.cut.length)} {ws.cut.length === 1 ? "branch" : "branches"} hidden
        </span>
      )}
      {litName && <span>The routes to {litName} highlighted</span>}
      {markCounts.length > 0 && (
        <span className="workspace-marks">
          Your marks:{" "}
          {markCounts.map(([c, n]) => (
            <span key={c} className="workspace-mark">
              <span className={`mark-dot mark-${c}`} aria-hidden="true" /> {MARK_WORDS[c].toLowerCase()} {formatInt(n)}{" "}
            </span>
          ))}
        </span>
      )}
      {isChanged(ws) && (
        <button type="button" className="btn small subtle" onClick={() => change({ kind: "clear" })} title="Draw every point again and stop the highlight (your marks stay)">
          Show everything
        </button>
      )}
    </div>
  );
}

/** The Graph's toolbar under the canvas (kept, hidden, on the other tabs). `find`: the find
 * form, while the graph is in view. */
export function CanvasTools({
  hidden,
  settings,
  onMainOnly,
  find,
  layout,
  setLayout,
  advanced,
  onStart,
  controls,
  choosing,
  onChoose,
  covered,
  full,
}: {
  hidden: boolean;
  settings: GraphSettings;
  /** Draw the main route alone, or every route (null: the graph is small enough to be read whole). */
  onMainOnly: ((on: boolean) => void) | null;
  find: ReactNode;
  layout: Layout;
  setLayout: (patch: Partial<Layout>) => void;
  advanced: boolean;
  onStart: () => void;
  controls: RefObject<GraphControls | null>;
  /** Several points are being chosen: a drag draws a box round them (ADR-0146). */
  choosing: boolean;
  onChoose: ((on: boolean) => void) | null;
  /** The bar of the points chosen lies over the tools. */
  covered: boolean;
  full: FullScreen;
}) {
  const { sliderBp, setSliderBp, simplifyBox, setSimplifyBox, heavy, setSimplify } = settings;
  return (
    <div className={`canvas-tools${covered ? " covered" : ""}`} role="toolbar" aria-label="Graph tools" hidden={hidden}>
      <span className="zoom-pair in-full" role="group" aria-label="Zoom">
        <button type="button" className="btn" aria-label="− Zoom out" title="Further away (−)" onClick={() => controls.current?.zoom(1 / ZOOM_STEP)}>
          −
        </button>
        <button type="button" className="btn" onClick={() => controls.current?.fit()}>
          Fit
        </button>
        <button type="button" className="btn" aria-label="+ Zoom in" title="Closer (+)" onClick={() => controls.current?.zoom(ZOOM_STEP)}>
          +
        </button>
      </span>
      <label title="Main route: the largest route point by point, what leaves it in groups that open on click. Every route: all of them, with many small branches in groups. Every point: nothing in a group; a large graph then needs zooming to be read">
        <span className="tool-word">Draw</span>
        <select
          aria-label="Draw"
          value={!simplifyBox ? "points" : settings.mainOnly ? "main" : "routes"}
          onChange={(e) => {
            const what = e.target.value;
            setSimplifyBox(what !== "points");
            if (what === "points") heavy(() => setSimplify(false));
            else if (onMainOnly) onMainOnly(what === "main");
            else heavy(() => setSimplify(true));
          }}
        >
          {onMainOnly && <option value="main">Main route</option>}
          <option value="routes">Every route</option>
          <option value="points">Every point</option>
        </select>
      </label>
      {find}
      <label title="Leave payments smaller than this share of the traced amount out of the drawing; the results still count them">
        Hide under {(sliderBp / 100).toFixed(sliderBp % 100 ? 1 : 0)}%
        <input
          type="range"
          min={0}
          max={1000}
          step={10}
          value={sliderBp}
          aria-valuetext={`${(sliderBp / 100).toFixed(sliderBp % 100 ? 1 : 0)} percent of the traced amount`}
          onChange={(e) => setSliderBp(Number(e.target.value))}
        />
      </label>
      {onChoose && (
        <button
          type="button"
          className="btn subtle"
          aria-pressed={choosing}
          onClick={() => onChoose(!choosing)}
          title="Drag a box round points, or click them one by one, to hide, mark or gather them together. Holding Shift does the same at any time"
        >
          Select several
        </button>
      )}
      <button type="button" className="btn subtle" onClick={onStart} title="Show where the trace starts">
        Start
      </button>
      <button
        type="button"
        className="btn subtle"
        title="Undo any nodes you dragged and lay the graph out again"
        onClick={() => controls.current?.relayout()}
      >
        Reset layout
      </button>
      <label title="A small map of the whole graph in its corner, with a frame where the view is: click or drag it to move the view. It shows while part of the graph is out of view.">
        <input type="checkbox" checked={layout.minimap} onChange={(e) => setLayout({ minimap: e.target.checked })} />
        Overview
      </label>
      {advanced && (
        <label title="Show the route table or the timeline under the graph, both at once">
          Under the graph
          <select value={layout.under ?? ""} onChange={(e) => setLayout({ under: (e.target.value || null) as UnderView | null })}>
            <option value="">Nothing</option>
            <option value="route">Route table</option>
            <option value="timeline">Timeline</option>
          </select>
        </label>
      )}
      {full.on && (
        <button type="button" className="btn in-full" onClick={full.toggle} title="Back to the page (Esc)">
          Exit full screen
        </button>
      )}
    </div>
  );
}
