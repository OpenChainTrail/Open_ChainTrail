// The results of a trace, for every chain: the board's tabs (the Story, the graph with its notice
// and tools, the selected lead's route as a table, and the other views), the details of what is
// selected, the leads, the accounting and the exports. The trace pages (Bitcoin and
// Ethereum/Tron) own the form and the running trace; they hand a finished trace here as the model
// (lib/model.ts). `Board` holds what is chosen on the board and wires together its parts, each in
// its own file in board/:
// - viewState.ts: what was on screen, kept in the history entry, and where a board opens;
// - drawing.ts: the slider and the grouping, and the graph as drawn from them;
// - steps.ts: the groups opened and the workspace, as steps to undo and redo;
// - follows.ts: "Follow from here" on the board, and which trace the details are of;
// - menu.ts: the menu of a point;
// - exports.ts and ExportMenu.tsx: every file the board saves, and its Export menu;
// - snip.tsx: snips of the tab in view;
// - keys.ts: the board's own keys;
// - Tabs.tsx, Tools.tsx and ViewNote.tsx: the tabs, the tools over the views, the line above the graph;
// - Panels.tsx: a panel for each tab, and dragging a point onto the findings tray;
// - ends.tsx, several.ts and severalBar.tsx: "Find and filter", and several points chosen at once;
// - layout.tsx: the board's sizes and bars;
// - Side.tsx: the results panel, the details of what is selected and the list.

import { type ReactNode, Suspense, lazy, useCallback, useContext, useEffect, useId, useMemo, useRef, useState } from "react";
import type { Verification, VerifyRequest } from "../api/types";
import { type BoardView, levelViews, moreViews, shownView, storeBoardView } from "../lib/boardView";
import { type Camera, sameCamera } from "../lib/camera";
import { LIST_FROM, behind, endsOf, routesOf } from "../lib/ends";
import { partialNotes } from "../lib/export";
import { useFactCheck } from "../lib/factCheck";
import { formatInt } from "../lib/format";
import { leadsCountText } from "../lib/story";
import { useActionFocus } from "../lib/focus";
import { gatheredWith, isGathered, isGroupId, leadPath, nodeForLead, opensOnMainRoute, smallerThanGroup } from "../lib/graph";
import { SMALL_GRAPH_NODES } from "../lib/graphFit";
import { SHORT_WINDOW, type UnderView, sideIsHidden, useLayout, useSideHidden, STACKED_WINDOW } from "../lib/layout";
import { useAdvanced } from "../lib/level";
import type { Trace } from "../lib/model";
import { smallForPictures } from "../lib/river";
import type { TraceContext } from "../lib/report";
import { verdict } from "../lib/verification";
import type { Pins } from "../lib/workspace";
import { SavedTraceContext } from "./CaseMemory";
import { CaseContext } from "./CaseNotes";
import { ErrorBoundary } from "./ErrorBoundary";
import { useSavedTraceInCase } from "./FindingsTray";
import { parseFollows, useFollows } from "./Follows";
import type { GraphControls, OpeningFit, Selection, ViewTarget } from "./GraphCanvas";
import { PointMenu } from "./PointMenu";
import { senderOffer } from "../lib/reportAbout";
import { AboutSheet } from "./ReportAbout";
import type { Saveable } from "./SaveToCase";
import { SnipSheet } from "./SnipSheet";
import { BoardPictures, useBoardPictures } from "./Snips";
import { useDrawing, useGraphSettings } from "./board/drawing";
import { ExportMenu } from "./board/ExportMenu";
import { useExports } from "./board/exports";
import { useHandoverReport } from "./board/handover";
import { copyFirst } from "../lib/nextSteps";
import { pastService } from "./NextSteps";
import { useBoardFollows } from "./board/follows";
import { useCarryOn, useWayOnFirst } from "./CarryOn";
import { boardKeys, useKeysWithoutFocus } from "./board/keys";
import { BoardRail, DetailsSplitter, SideToggle, UnderPane, boardStyle } from "./board/layout";
import { usePointMenu } from "./board/menu";
import { ViewPanels, useNodeDrag } from "./board/Panels";
import { KeepActions, ResultsList, SelectionDetails, focusView } from "./board/Side";
import { useFullScreen } from "./board/fullScreen";
import { SnipButton, useSnip } from "./board/snip";
import { useSteps } from "./board/steps";
import { SeveralBar, SideTabs } from "./board/severalBar";
import { type Within, useEndsBoard, useSeveral } from "./board/several";
import { ViewSwitch, ViewTabs, tabbed as hasTabs, useSwitchFocus } from "./board/Tabs";
import { CanvasTools, FindForm, WorkspaceBar, useFind } from "./board/Tools";
import { ViewNote } from "./board/ViewNote";
import { type ViewState, openingState, savedViewState, useKeepViewState } from "./board/viewState";

export type { BoardView, ViewState };
export { savedViewState };

/** Loaded when the list is first opened. */
const EndsPanel = lazy(() => import("./board/ends").then((m) => ({ default: m.EndsPanel })));

const keys = new WeakMap<Trace, number>();
let nextKey = 0;
function traceKey(t: Trace): number {
  let k = keys.get(t);
  if (k === undefined) {
    k = ++nextKey;
    keys.set(t, k);
  }
  return k;
}

export function TraceBoard(props: {
  trace: Trace | null;
  /** What was traced, in one line, with "Edit". */
  line?: ReactNode;
  own?: boolean;
  running: boolean;
  /** The canvas before any result (the start screen, with any error). */
  canvasEmpty: ReactNode;
  /** The canvas while a trace runs (progress and Stop). */
  canvasRunning: ReactNode;
  error: unknown;
  /** What was on screen for this trace before (Back, Forward, reload). */
  restore: ViewState | null;
  /** Trace again with a lower minimum branch size. */
  onLowerMinimum?: () => void;
  /** The trace on screen as it can be saved into a case (live traces only). */
  save?: Saveable | null;
  /** Shown above the leads (a saved trace's record, say). */
  header?: ReactNode;
  /** For the PDF report: the saved trace's case title, note and when it was saved. */
  report?: TraceContext;
  /** A saved trace: verify the facts kept with it in its case (a live trace uses its own). */
  verifyTarget?: VerifyRequest | null;
  /** Called with each check this page finishes. */
  onVerified?: (v: Verification) => void;
  /** Told what is on screen whenever it changes (a saved trace keeps it as the case's workspace). */
  onViewState?: (s: ViewState) => void;
  /** A lead to select on opening, whatever was on screen before (a link to it). */
  focusLead?: number | null;
}) {
  const { trace, running } = props;
  const [layout, setLayout] = useLayout();
  const folded = useSideHidden(layout);
  const side = useId();
  // A new trace starts its board afresh (selection, slider, groups), from `restore` if any.
  if (trace && !running) return <Board key={traceKey(trace)} {...props} trace={trace} />;
  return (
    <div className={`board${folded ? " side-hidden" : ""}`} style={boardStyle(layout)}>
      <div className="canvas-wrap">
        {!running && props.canvasEmpty}
        {running && props.canvasRunning}
      </div>
      <div className="board-rail">
        <SideToggle hidden={folded} controls={side} onToggle={() => setLayout({ sideHidden: !folded })} />
      </div>
      <aside id={side} className="side" aria-label="Results">
        <div className="side-scroll" tabIndex={-1}>
          <p className="muted small">Results appear here: where the funds went, how much, and how sure we are.</p>
        </div>
      </aside>
    </div>
  );
}

function Board({
  trace,
  line,
  own = false,
  error,
  restore,
  onLowerMinimum,
  save,
  header,
  report,
  verifyTarget,
  onVerified,
  onViewState,
  focusLead,
}: {
  trace: Trace;
  line?: ReactNode;
  own?: boolean;
  error: unknown;
  restore: ViewState | null;
  onLowerMinimum?: () => void;
  save?: Saveable | null;
  header?: ReactNode;
  report?: TraceContext;
  verifyTarget?: VerifyRequest | null;
  /** Called with each check this page finishes. */
  onVerified?: (v: Verification) => void;
  onViewState?: (s: ViewState) => void;
  focusLead?: number | null;
}) {
  // The case open on this page: its notes on addresses and transactions this trace shows go
  // into the PDF report (and, for a saved trace, the case notes).
  const caseCtx = useContext(CaseContext);
  const savedTrace = useSavedTraceInCase();
  const savedCtx = useContext(SavedTraceContext);
  // Once per trace (the board is keyed by it).
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const initial = useMemo(() => openingState(trace, restore, focusLead), []);
  // One sentence at a time for screen readers, in a region that is always there: the start and
  // the verdict of "Check secondary source" and where an export went.
  const [said, setSaid] = useState("");
  // The traces followed on from its points (ADR-0074): one graph for the Graph and 3D views,
  // `bt`, drawn from this trace and theirs. Everything else is this trace's own.
  // Once per trace (the board is keyed by it).
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const openedFollows = useMemo(() => parseFollows(restore?.follows), []);
  const fl = useFollows(trace, openedFollows, setSaid);
  const bt = fl.board.trace;
  // "Check secondary source" (ADR-0016): every fact the trace read, checked against independent sources.
  const check = useFactCheck(trace, verifyTarget, { said: setSaid, verified: (v) => onVerified?.(v) });
  // The check's progress is under its button, its result below the list.
  const verifyRef = useRef<HTMLDivElement>(null);
  const checking = !!check.verifying;
  useEffect(() => {
    if (checking) verifyRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [checking]);
  // Where things are drawn (ADR-0036 stage 6): the results panel's width, whether it is shown,
  // and the share of it the details take. Kept for the next trace and the next visit.
  const [layout, setLayout] = useLayout();
  const sideId = useId();
  const boardRef = useRef<HTMLDivElement>(null);
  const sideRef = useRef<HTMLElement>(null);
  const detailsRef = useRef<HTMLDivElement>(null);
  const wrapRef = useRef<HTMLDivElement>(null);
  /** The details of the selection take the whole side panel (the list is hidden). */
  const [selectedLead, setSelectedLead] = useState<number | null>(initial.lead);
  // The chosen lead as this trace's own views know it: a followed trace's lead is not one of them.
  const firstLead = selectedLead !== null && selectedLead < trace.leads.length ? selectedLead : null;
  // At the Standard level (ADR-0067) the details of what is selected open only once the
  // investigator chooses something; until then the list of results has the whole panel (the
  // Story already tells the chosen lead's story). The Advanced level does the same.
  const [picked, setPicked] = useState(initial.details);
  /** The last choice was made in the list of leads: the list stays in sight, it is where the person is working. */
  const [fromList, setFromList] = useState(false);
  /** The last choice was made in the Story's bar (the leads' fold): its details open there. */
  const [inBar, setInBar] = useState(false);
  /** The list under the Story is open: the panel then stands beside the Story, not under it. */
  const [listOpen, setListOpen] = useState(false);
  /** "Check secondary source" was pressed in the bar above the view while the panel was hidden. */
  const [forCheck, setForCheck] = useState(false);
  // What is selected: a point or a line of the graph. A line chosen in the route table is
  // named by its own id even when the graph draws it combined with others.
  const [selection, setSelection] = useState<Selection>(null);
  // The view chosen, and the one shown: a level that has no such tab shows the story (`shownView`).
  const [chosenView, setView] = useState<BoardView>(initial.view);
  // The list of the chosen route's transfers, under the Story (ADR-0186).
  const [routeOpen, setRouteOpen] = useState(false);
  const tabs = useId();
  useSwitchFocus(shownView(useAdvanced() ? "advanced" : "standard", chosenView));
  const underId = useId();
  const advanced = useAdvanced();
  // At the Advanced level the details stand in place of the list ("Back to results" returns to it):
  // the two never share the panel, which left the list a slit under them.
  const detailsShown = picked;
  // Details the person opened take the whole panel (the list is folded away) unless they chose otherwise;
  // the lead selected when a trace opens does not fold the list, so the actions stay in sight.
  const detailsFull = advanced || (layout.detailsFull && picked && !fromList);
  const views = levelViews(advanced ? "advanced" : "standard");
  const more = moreViews(advanced ? "advanced" : "standard");
  const view = shownView(advanced ? "advanced" : "standard", chosenView);
  const tabbed = hasTabs(views);
  const folded = useSideHidden(layout, view === "route");
  // A trace too small for the River or the 3D view says so on their tabs: at Standard they are drawn only
  // when asked for, at Advanced at once, under that line.
  const [drawSmall, setDrawSmall] = useState(false);
  const smallWhy = view === "river" || view === "space" ? smallForPictures(view === "space" ? bt : trace) : null;
  const small = drawSmall || advanced ? null : smallWhy;
  const settings = useGraphSettings(initial, bt);
  const { hideBp, simplify, mainOnly } = settings;
  const steps = useSteps({ ...initial, followed: openedFollows.map((f) => f.n) }, setSaid);
  const { ws, expanded, setExpanded, change } = steps;
  /** Where the graph is looked at (zoom and pan), kept with the rest of what is on screen. */
  const [camera, setCamera] = useState<Camera | null>(initial.camera);
  const onCamera = useCallback((c: Camera) => setCamera((cur) => (sameCamera(cur, c) ? cur : c)), []);
  /** Where the investigator put points on the graph (not an undo step: a drag is not one). */
  const [pins, setPins] = useState<Pins | null>(initial.pins);
  const [noteClosed, setNoteClosed] = useState(false);
  /** Nodes to bring into view after the graph changes (e.g. an opened group). */
  const [viewTarget, setViewTarget] = useState<ViewTarget | null>(null);
  /** The 3D view is asked to fly to a point (a new object each time). */
  const [flyTo, setFlyTo] = useState<{ id: string } | null>(null);
  const controls = useRef<GraphControls | null>(null);
  /** The graph's opening view showed only the start and the main route (to keep its text readable). */
  const [openFit, setOpenFit] = useState<OpeningFit | null>(null);
  /** The graph draws its captions (false while it is shown too small for them, ADR-0089). */
  const [captions, setCaptions] = useState(true);
  // "Find and filter" (ADR-0146): every place the money ended, beside the graph of a trace with many.
  const ends = useMemo(() => endsOf(trace), [trace]);
  const listed = ends.list.length >= LIST_FROM;
  const board = useEndsBoard(() => {
    // The first tick takes the place of the route that was lit.
    setSelectedLead(null);
    setSelection(null);
  });
  const drawing = useDrawing(bt, { ticked: board.ticked, selectedLead, selection, ws, expanded, hideBp, simplify, mainOnly, first: trace, board: fl.board });
  const { display } = drawing;
  useKeepViewState({ lead: selectedLead, hideBp, simplify, mainOnly, expanded, view: chosenView, camera, picked, ws, pins, follows: fl.kept }, onViewState);
  // Snips (ADR-0075) and the reports: the board's pictures.
  const pictures = useBoardPictures(trace, savedTrace, caseCtx);
  const ex = useExports({ trace, report, caseCtx, savedTrace, check, verifyTarget, pictures, followed: fl.parts, said: setSaid, graph: controls });
  // "Report to hand over" (ADR-0089): the short report, its facts checked first.
  const made = useHandoverReport(trace, check, ex, setSaid);
  // On the Story the words to copy and send, or the way to another chain, come first, the report second.
  const copies = useMemo(() => copyFirst(trace, pastService(trace)), [trace]);
  const onward = useWayOnFirst(trace, pastService(trace) !== null);
  const handover = (copies || onward) && view === "story" ? { ...made, second: true } : made;
  const snip = useSnip({ view, notDrawn: small !== null, tabs, controls, trace, fl, selectedLead, firstLead, out: drawing.out, savedTrace, pictures });

  /** Enough points for the main route alone to be another picture. */
  const canGather = useMemo(() => mainOnly || opensOnMainRoute(bt, SMALL_GRAPH_NODES), [bt, mainOnly]);
  const expand = (id: string) => {
    const g = display.groups.get(id);
    if (isGathered(id)) {
      change({ kind: "ungather", id: gatheredWith(id) });
      setSelection(null);
      if (g) setViewTarget({ ids: g.members });
      return;
    }
    setExpanded((cur) => new Set([...cur, id]));
    setSelection(null);
    if (g) setViewTarget({ ids: g.members });
  };
  /** The main route alone or every route: groups opened in one view are not the other's. */
  const showMain = (on: boolean) => {
    setExpanded(new Set());
    settings.showMain(on);
    setSelection(null);
  };
  // Back to where the trace starts.
  const goToStart = () => {
    const seed = trace.graph.nodes.find((n) => n.seed);
    const id = seed ? (display.nodeOf.get(seed.id) ?? seed.id) : null;
    if (!id) return;
    setPicked(true);
    setFromList(false);
    setSelection({ type: "node", id });
    controls.current?.focus(id);
  };
  /** A point on the way found in the list: drawn with its route, the list stays. */
  const goToFound = (id: string) => {
    drawing.setFound(routesOf(bt, [id]));
    setSelectedLead(null);
    setSelection({ type: "node", id });
    setViewTarget({ ids: [id] });
  };
  /** A point of the board chosen and brought into view (a followed trace's "Start"). */
  const goToPoint = (id: string) => {
    const at = display.nodeOf.get(id) ?? id;
    setPicked(true);
    setFromList(false);
    setSelection({ type: "node", id: at });
    controls.current?.focus(at);
  };
  // Selecting never toggles off (arrow keys and clicks stay predictable); selecting the
  // chosen lead again brings it back into view. Close or Esc clears it.
  const selectLead = (i: number, open = true) => {
    if (i === selectedLead) {
      const n = nodeForLead(bt, i);
      const id = n ? display.nodeOf.get(n.id) : undefined;
      if (id) setViewTarget({ ids: [id] });
    }
    setSelectedLead(i);
    setSelection(null);
    if (open) setPicked(true);
    setFromList(true);
    steps.unlight();
  };
  // Details opened from the list in its place: the focus goes to their heading, and "Back to
  // results" gives it back to the row (or, where no lead is chosen, to the list).
  const focusNext = useRef<"details" | "row" | null>(null);
  useEffect(() => {
    const to = focusNext.current;
    if (!to) return;
    focusNext.current = null;
    const side = sideRef.current;
    if (to === "details") {
      if (detailsRef.current) detailsRef.current.scrollTop = 0;
      const h = detailsRef.current?.querySelector<HTMLElement>(".details h2");
      h?.setAttribute("tabindex", "-1");
      h?.focus({ preventScroll: true });
    } else (side?.querySelector<HTMLElement>('li[data-lead][aria-selected="true"]') ?? side?.querySelector<HTMLElement>(".side-scroll"))?.focus();
  });
  const backToResults = () => {
    focusNext.current = "row";
    setPicked(false);
  };
  const clearLead = () => {
    setSelectedLead(null);
    setSelection(null);
  };
  // A transfer chosen in the Route table or the timeline.
  const selectEdge = (edge: string) => {
    setPicked(true);
    setFromList(false);
    setSelection({ type: "edge", id: edge });
    // A line the graph is hiding (a flow under the "Hide under" share): draw this lead's
    // routes in full, so the line is there on going back to the graph.
    if (!display.edgeOf.has(edge)) drawing.setWholeRoute(selectedLead);
  };
  // Several points at once (ADR-0146), chosen on the graph or ticked in the list.
  const several = useSeveral({
    bt,
    display,
    ws,
    change,
    said: setSaid,
    letGo: ({ off, keep, from, show }) => {
      drawing.setFound({ nodes: new Set(), edges: new Set() });
      if (off) board.untick(behind(bt, board.ticked, off));
      else if (from !== "list") board.clear();
      const end = selectedLead === null ? undefined : nodeForLead(bt, selectedLead);
      if (selectedLead !== null && (off ? off.some((id) => leadPath(bt, selectedLead).nodes.has(id)) : keep ? !(end && keep.includes(end.id)) : false)) setSelectedLead(null);
      setSelection(null);
      if (show) setViewTarget({ ids: show, ifOut: true });
    },
  });
  /** A group of the graph as the list has it, where enough ended in it to be a list. */
  const groupList = (id: string): Within | null => {
    const g = display.groups.get(id);
    if (!g || g.kind === "chain") return null;
    const ids = new Set(g.members);
    if (ends.list.filter((e) => ids.has(e.node)).length < 2) return null;
    const what = trace.chain === "bitcoin" ? "addresses" : "points";
    return { id, ids, name: `${formatInt(g.members.length)} ${what}`, equiv: g.equiv, opens: g.kind === "bundle" && !g.own ? "Show its largest route" : `Show all ${formatInt(g.members.length)}` };
  };
  // A point or a line chosen in the graph or the 3D view: the lead that ends there is chosen with it.
  const onPick = (s: Selection) => {
    setSelection(s);
    if (s) {
      setPicked(true);
      setFromList(false);
      // A group opens the list on what is in it; anything else its own details.
      const inside = listed && s.type === "node" ? groupList(s.id) : null;
      if (inside) board.openGroup(inside);
      else board.show("results");
    }
    if (s?.type === "node" && !isGroupId(s.id)) {
      const n = bt.graph.nodes.find((x) => x.id === s.id);
      // The point a cross-chain link leads to: the lead at its bridge stays chosen.
      const across = n?.cross?.links.map((l) => l.lead) ?? [];
      // Keep the chosen lead if it ends here too (several can share an address).
      setSelectedLead((cur) =>
        n?.lead
          ? cur !== null && n.lead.others.includes(cur)
            ? cur
            : n.lead.index
          : across.length > 0
            ? cur !== null && across.includes(cur)
              ? cur
              : across[0]!
            : null,
      );
    }
  };
  const closeDetails = () => {
    setSelection(null);
    setSelectedLead(null);
    setPicked(false);
    setFromList(false);
    // Keep keyboard users in place: back to the graph (or the route table).
    focusView(view);
  };
  // "Follow from here" (ADR-0074).
  const showList = () => {
    if (advanced) setPicked(false);
    return advanced && picked;
  };
  const follows = useBoardFollows({ trace, fl, display, layout, setLayout, selectedLead, setSelectedLead, selection, setSelection, setWholeRoute: drawing.setWholeRoute, setViewTarget, showList, steps });
  const undoStep = () => follows.stepped(steps.undo());
  const redoStep = () => follows.stepped(steps.redo());
  useCarryOn(trace, fl, follows.followAt);
  const pointMenu = usePointMenu({
    trace,
    fl,
    display,
    openedGroupOf: drawing.openedGroupOf,
    controls,
    ws,
    caseCtx,
    own: follows.own,
    change,
    said: setSaid,
    selectedLead,
    untick: board.untick,
    setSelectedLead,
    expand,
    setExpanded,
    setSelection,
    setPicked,
    setFlyTo,
    followAt: follows.followAt,
    revealFollowed: follows.revealFollowed,
  });
  const menu = pointMenu.menu;
  const finder = useFind({
    trace,
    bt,
    drawing,
    steps,
    onFound: (id) => {
      setPicked(true);
      setSelection({ type: "node", id });
      setViewTarget({ ids: [id] });
      if (view === "space") setFlyTo({ id });
    },
    onList: listed
      ? (text) => {
          if (sideIsHidden(layout, window.innerWidth)) setLayout({ sideHidden: false });
          board.search(text);
        }
      : null,
  });
  const findForm = <FindForm view={view} finder={finder} />;
  const onDragNode = useNodeDrag(bt, savedTrace);

  // Advanced level, investigator board (ADR-0041 point 9): the route table or the timeline under the graph.
  const under: UnderView | null = advanced && view === "graph" ? layout.under : null;
  const showView = (v: BoardView) => {
    setView(v);
    storeBoardView(v);
  };
  // In a short window a picture is brought into view whole: the bars above it scroll away.
  useEffect(() => {
    if (view !== "story" && window.innerHeight <= SHORT_WINDOW) boardRef.current?.scrollIntoView?.({ block: "start" });
  }, [view]);
  const partial = partialNotes(trace);
  // What only the results panel says and has to be read keeps it open whatever the layout
  // says: an error, or a check that found facts wrong ("do not rely on this trace").
  const checked = check.verification ? verdict(check.verification) : null;
  const mustShow = Boolean(error || check.error || checked?.kind === "wrong" || checked?.kind === "differs" || handover.asking !== false || handover.state.kind === "checking" || handover.state.kind === "failed");
  // At the Standard level the Story has the board's width, and the panel is a slim bar under it:
  // the actions, the leads in a fold (ADR-0089 and its addendum of 2026-12-21). A lead chosen in
  // that fold shows its details beside it; one chosen in the Story is told by the Story.
  const actionsOnly = !advanced && view === "story";
  const shownHere = detailsShown && (!actionsOnly || inBar);
  // A check started from the bar above the view opens the panel for its progress and result,
  // until the person hides it again.
  const checkShown = forCheck && Boolean(check.verifying || check.verification || check.error);
  const sideHidden = folded && !mustShow && !actionsOnly && !checkShown;
  // Hidden, the bar says what is waiting in the panel.
  const waiting = [
    detailsShown && (selection || selectedLead !== null) ? "details of what is selected" : null,
    // In the level's own words, as the Story and the panel count them: "2 places it came from"
    // at Standard, never "47 leads" beside it.
    leadsCountText(trace),
    check.verifying ? "a second source is being asked" : checked ? "what the second source says" : null,
  ]
    .filter((x) => x !== null)
    .join("; ");
  const full = useFullScreen(view === "graph");
  const keys = boardKeys({ undo: undoStep, redo: redoStep, snip: snip.now, escape: view === "graph" && (several.choosing || several.chosen.length > 0) ? several.done : shownHere && (selection || selectedLead !== null) ? closeDetails : full.on ? full.leave : null });
  useKeysWithoutFocus(keys);
  const actionFocus = useActionFocus();
  // Read before anything else, said over the details while they stand in place of the list.
  const readFirst = !advanced
    ? null
    : error || check.error || handover.state.kind === "failed"
      ? "Something went wrong: see the results."
      : checked?.kind === "wrong" || checked?.kind === "differs"
        ? "The two sources differ: read the results before relying on this trace."
        : check.verifying
          ? "A second source is being asked: how far it is stands with the results."
          : null;
  const sideTabs = listed && !actionsOnly && (view === "graph" || view === "space");
  const finding = sideTabs && board.tab === "find";
  // Always the same one, a point chosen or not: what it says after saving stays with it.
  const actionsPinned = !sideHidden && !actionsOnly;
  const opener = ex.ref.current?.querySelector("summary") ?? null;
  return (
    <div
      className={`board${advanced ? "" : " plain"}${sideHidden ? " side-hidden" : ""}${actionsOnly ? " story-wide" : ""}${actionsOnly && listOpen ? " list-beside" : ""}${full.on ? " full" : ""}`}
      style={boardStyle(layout)}
      ref={boardRef}
      onKeyDown={keys}
      onFocus={actionFocus}
    >
      <div className={`canvas-wrap${under ? " has-under" : ""}`} ref={wrapRef}>
        <div className="view-bar">
          {tabbed ? <ViewTabs views={views} more={more} view={view} tabs={tabs} onShow={showView} /> : view === "graph" && <ViewSwitch to="story" onShow={showView} />}
          <div className="board-line">{line}</div>
          <SnipButton snip={snip} view={view} notDrawn={small !== null} />
          {(view === "graph" || view === "space") && <WorkspaceBar steps={{ ...steps, undo: undoStep, redo: redoStep }} bt={bt} change={change} />}
          {view === "space" && small === null && <div className="space-find">{findForm}</div>}
          {menu && (
            <PointMenu menu={menu.menu} at={menu.at} on={menu.on} name={menu.name} onPick={(item) => pointMenu.pick(menu, item)} onClose={pointMenu.close} />
          )}
          <ExportMenu ex={ex} handover={handover} pictures={pictures.list.length} />
          {view === "graph" && (
            <button type="button" className="btn snip-btn full-btn" onClick={full.toggle} aria-label="Full screen" title="Full screen: the graph alone on the whole screen">
              <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
                <path d="M1 5V1h4M9 1h4v4M13 9v4H9M5 13H1V9" />
              </svg>
              <span>Full screen</span>
            </button>
          )}
          {(sideHidden || actionsOnly) && (
            <KeepActions
              className="bar-actions"
              short={!actionsOnly}
              save={save}
              handover={handover}
              check={check}
              imported={report?.imported === "not_checked"}
              onVerify={() => {
                setForCheck(true);
                // Its answer stands with the results, which a chosen place's details would cover.
                showList();
                check.start();
              }}
            />
          )}
          {/* Said in the results panel, which is hidden: a report saved without a word reads as one that was not. */}
          {sideHidden && (ex.saved !== "" || !!error) && (
            <p className="small saved-note bar-note" role="status">
              {error ? "Something went wrong: show the results to read what." : ex.saved}
            </p>
          )}
          {snip.draft && <SnipSheet draft={snip.draft} where={pictures.where} onKeep={snip.keep} onClose={snip.discard} opener={snip.button.current} />}
          {ex.picturesOpen && (
            <BoardPictures
              source={pictures}
              trace={trace}
              followed={fl.parts.map((f) => ({ n: f.n, trace: f.trace }))}
              onClose={() => ex.setPicturesOpen(false)}
              opener={opener}
            />
          )}
          {handover.asking !== false && (
            <AboutSheet draftKey={ex.aboutDraft} chain={trace.chain} sender={senderOffer(trace)} notes={ex.notesCount > 0 ? { count: ex.notesCount, on: ex.withNotes, set: ex.setWithNotes } : undefined} initial={ex.aboutStart} carried={ex.aboutCarried} inCase={ex.inCase} savedCopy={ex.savedCopy} save={handover.keepAndMake} onSkip={handover.skip} onClose={handover.cancel} opener={handover.asking ?? opener} />
          )}
          {ex.aboutOpen && (
            <AboutSheet draftKey={ex.aboutDraft} chain={trace.chain} sender={senderOffer(trace)} notes={ex.notesCount > 0 ? { count: ex.notesCount, on: ex.withNotes, set: ex.setWithNotes } : undefined} initial={ex.aboutStart} carried={ex.aboutCarried} inCase={ex.inCase} savedCopy={ex.savedCopy} save={ex.keepAbout} onClose={() => ex.setAboutOpen(false)} opener={opener} />
          )}
        </div>
        {partial.length > 0 && (
          <div className="partial-banner" role="alert">
            {partial.map((t) => (
              <p key={t}>{t}</p>
            ))}
          </div>
        )}
        {view === "graph" && !noteClosed && (
          <ViewNote
            display={display}
            openFit={openFit}
            captions={captions}
            account={trace.chain !== "bitcoin"}
            beside={smallerThanGroup(bt, display, selectedLead)}
            chosen={board.ticked.size > 0}
            onFit={() => controls.current?.fit()}
            onEveryRoute={() => showMain(false)}
            onShowAll={() => settings.setSliderBp(0)}
            onUngroup={() => {
              settings.setSimplifyBox(false);
              settings.heavy(() => settings.setSimplify(false));
            }}
            onClose={() => setNoteClosed(true)}
          />
        )}
        <ViewPanels
          view={view}
          small={small}
          smallNote={advanced ? smallWhy : null}
          onDrawSmall={() => setDrawSmall(true)}
          tabs={tabs}
          trace={trace}
          own={own}
          tabbed={tabbed}
          onShow={(v) => {
            // The graph opens on the place the answer was telling: its details first, the whole amount under them.
            if (v === "graph" && selectedLead !== null && window.innerWidth > STACKED_WINDOW) {
              setPicked(true);
              setFromList(true);
            }
            showView(v);
          }}
          onShowList={actionsOnly ? () => setListOpen((o) => !o) : undefined}
          listOpen={listOpen}
          bt={bt}
          lead={firstLead}
          onChooseLead={(i) => {
            setInBar(false);
            selectLead(i);
          }}
          onShowRoute={() => setRouteOpen((o) => !o)}
          routeOpen={routeOpen}
          onOpenTransfer={(edge) => {
            selectEdge(edge);
            showView("graph");
          }}
          selectedEdges={drawing.selectedEdges}
          onSelectEdge={selectEdge}
          graph={{
            display,
            path: drawing.path,
            pathKept: drawing.keptPath,
            focusId: drawing.focusId,
            viewTarget,
            selected: drawing.graphSelection,
            onSelect: onPick,
            controls,
            busy: settings.busy,
            onOpen: expand,
            camera: initial.camera,
            onCamera,
            pins: initial.pins,
            onPins: setPins,
            minimap: layout.minimap,
            onDragNode: caseCtx ? onDragNode : undefined,
            onFit: setOpenFit,
            onCaptions: setCaptions,
            onMenu: (id, at, on) => pointMenu.open({ id, at, in: "graph", on }),
            marks: drawing.drawnMarks,
            several: several.chosen,
            choosing: several.choosing,
            onSeveral: several.pick,
            onSeveralDone: several.done,
            point: { actions: pointMenu.actions, onAct: pointMenu.act, followable: pointMenu.followable, busy: pointMenu.busy, forward: trace.direction === "forward", menuOpen: menu !== null },
          }}
          space={{
            trace: bt,
            lead: selectedLead,
            path: drawing.shownPath,
            selected: selection?.type === "node" ? selection.id : null,
            onSelect: (id) => onPick(id === null ? null : { type: "node", id }),
            onChooseLead: selectLead,
            hidden: drawing.out,
            marks: ws.marks,
            onMenu: (id, at) => pointMenu.open({ id, at, in: "space" }),
            flyTo,
            snapRef: snip.sceneSnap,
          }}
        />
        {/* The bar of the points chosen lies over the tools: the graph keeps its size and place. */}
        <div className="tools-stack">
          <CanvasTools
            choosing={several.choosing}
            // A trace read whole keeps the shorter bar: Shift and a drag do the same there.
            onChoose={listed && canGather ? several.choose : null}
            hidden={view !== "graph"}
            covered={several.choosing || several.chosen.length > 0}
            settings={settings}
            onMainOnly={canGather ? showMain : null}
            find={view === "graph" && findForm}
            layout={layout}
            setLayout={setLayout}
            advanced={advanced}
            onStart={goToStart}
            controls={controls}
            full={full}
          />
          {view === "graph" && <SeveralBar several={several} />}
        </div>
        {under && (
          <UnderPane
            under={under}
            underId={underId}
            layout={layout}
            setLayout={setLayout}
            boardRef={boardRef}
            wrapRef={wrapRef}
            trace={trace}
            lead={firstLead}
            selected={drawing.selectedEdges}
            onSelect={selectEdge}
          />
        )}
        {view === "graph" && display.elements.length === 0 && (
          <div className="canvas-empty" role="status">
            <p>
              Nothing to draw at this setting: every flow is smaller than the “Hide under” share. Move the slider left to
              show them.
            </p>
          </div>
        )}
      </div>

      {!actionsOnly && (
        <BoardRail
          hidden={sideHidden}
          held={mustShow}
          waiting={waiting}
          sideId={sideId}
          layout={layout}
          setLayout={(patch) => {
            if ("sideHidden" in patch) setForCheck(false);
            setLayout(patch);
          }}
          boardRef={boardRef}
          sideRef={sideRef}
        />
      )}

      <aside id={sideId} ref={sideRef} className={`side${detailsFull && !actionsOnly && !finding ? " details-full" : ""}${advanced ? " one-at-a-time" : ""}${finding ? " listing" : ""}`} aria-label="Results">
        {/* Keeping the result stays in view, also while a point's details stand over the list. */}
        {advanced && actionsPinned && <KeepActions className="side-actions" imported={report?.imported === "not_checked"} save={save} handover={handover} check={check} onVerify={check.start} />}
        {sideTabs && <SideTabs board={board} sideId={sideId} />}
        {finding && (
          <ErrorBoundary>
            <Suspense fallback={<div className="side-scroll ends" aria-busy="true" />}>
              <EndsPanel
                trace={trace}
                bt={bt}
                ends={ends}
                board={board}
                several={several}
                sideId={sideId}
                first={readFirst ?? (mustShow ? "Something in the results needs you: see “Results”." : null)}
                selectedLead={firstLead}
                onChoose={(i) => selectLead(i, false)}
                onPoint={goToFound}
                onDetails={() => {
                  setPicked(true);
                  board.show("results");
                }}
                onOpenGroup={board.within && display.groups.has(board.within.id) ? () => expand(board.within!.id) : null}
              />
            </Suspense>
          </ErrorBoundary>
        )}
        {/* The selection's details and the list scroll separately: nothing is drawn under
            the details, and the details can take the whole panel. */}
        <SelectionDetails
          sideId={sideId}
          detailsRef={detailsRef}
          full={detailsFull}
          onBack={advanced ? backToResults : null}
          first={readFirst}
          wrong={!check.verifying}
          saved={ex.saved}
          onFull={() => {
            setLayout({ detailsFull: !detailsFull });
            setFromList(false);
            if (!detailsFull) setPicked(true);
          }}
          trace={trace}
          fl={fl}
          savedCtx={savedCtx}
          shown={shownHere}
          selection={selection}
          selectedLead={selectedLead}
          firstLead={firstLead}
          display={display}
          ws={ws}
          view={view}
          onExpand={expand}
          onShowRoute={() => {
            setRouteOpen(true);
            showView("story");
          }}
          change={change}
          followHooks={follows.followHooks}
          onClose={closeDetails}
        />
        <DetailsSplitter sideId={sideId} layout={layout} setLayout={setLayout} boardRef={boardRef} sideRef={sideRef} detailsRef={detailsRef} />
        <ResultsList
          header={header}
          handover={handover}
          actionsOnly={actionsOnly}
          listOpen={listOpen}
          onCloseList={() => {
            setListOpen(false);
            document.querySelector<HTMLElement>("[data-show-list]")?.focus();
          }}
          saved={ex.saved}
          error={error}
          check={check}
          imported={report?.imported === "not_checked"}
          verifyRef={verifyRef}
          trace={trace}
          fl={fl}
          selectedLead={selectedLead}
          firstLead={firstLead}
          onSelectLead={(i, moving) => {
            setInBar(true);
            // The arrow keys go through the list with its route on the graph; a press opens the lead.
            selectLead(i, !advanced || !moving);
            if (advanced && !moving) focusNext.current = "details";
          }}
          onGoToStart={() => {
            setInBar(true);
            goToStart();
          }}
          onClearLead={clearLead}
          onLowerMinimum={onLowerMinimum}
          onGoToPoint={(id) => {
            setInBar(true);
            goToPoint(id);
          }}
          onCloseFollow={follows.closeFollow}
        />
        {!advanced && actionsPinned && <KeepActions className="side-actions" short imported={report?.imported === "not_checked"} save={save} handover={handover} check={check} onVerify={check.start} />}
        {/* The last sentence for screen readers: outside both parts, so it is heard whichever is shown. */}
        <p className="sr-only sr-fixed" role="status">
          {said}
        </p>
      </aside>
    </div>
  );
}
