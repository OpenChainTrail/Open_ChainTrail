// The results of a trace, for every chain: the graph with its notice and tools (or, in its
// place, the selected lead's route as a table), the details of what is selected, the leads,
// the accounting and the exports. The trace pages (Bitcoin and
// Ethereum/Tron) own the form and the running trace; they hand a finished trace here as the
// model (lib/model.ts).

import { type CSSProperties, type KeyboardEvent, type ReactNode, Suspense, lazy, useCallback, useContext, useEffect, useId, useMemo, useRef, useState } from "react";
import { call } from "../api/client";
import type { CaseAbout, Verification, VerifyRequest } from "../api/types";
import { exportCsv, exportJson, exportPng, partialNotes } from "../lib/export";
import { amountQuery, buildDisplay, defaultMinShareBp, displayPath, findNodes, isGroupId, leadPath, leadSpine, nodeForLead, routeToNode } from "../lib/graph";
import { type Camera, parseCamera, sameCamera } from "../lib/camera";
import { formatInt } from "../lib/format";
import {
  DETAILS_DEFAULT,
  DETAILS_MAX,
  DETAILS_MIN,
  DETAILS_STEP,
  type Layout,
  SIDE_MAX,
  SIDE_MIN,
  SIDE_STEP,
  UNDER_DEFAULT,
  UNDER_MAX,
  UNDER_MIN,
  UNDER_STEP,
  type UnderView,
  clampDetails,
  clampSide,
  clampUnder,
  defaultSide,
  useLayout,
} from "../lib/layout";
import { type MLead, type MNode, type Trace, addressHref } from "../lib/model";
import { type MenuItem, pointMenu } from "../lib/pointMenu";
import {
  EMPTY_WORKSPACE,
  MARK_COLOURS,
  MARK_WORDS,
  type Pins,
  type Steps,
  type Workspace,
  type WorkspaceChange,
  changed,
  isEmptyWorkspace,
  leftOut,
  onwardOf,
  parsePins,
  parseWorkspace,
  redo,
  routesThrough,
  routesTo,
  startSteps,
  stepTo,
  stepWords,
  undo,
} from "../lib/workspace";
import { href } from "../lib/route";
import { shortLabel } from "../lib/names";
import { answerLead } from "../lib/story";
import type { TraceContext } from "../lib/report";
import { type BoardView, levelViews, loadBoardView, openingView, parseBoardView, shownView, storeBoardView } from "../lib/boardView";
import { loadLevel, useAdvanced } from "../lib/level";
import { routeLines } from "../lib/routeTable";
import { verdict, verifyProgressText, verifyPace } from "../lib/verification";
import { useFactCheck } from "../lib/factCheck";
import { DataRecord } from "./Advanced";
import { ErrorBox } from "./bits";
import { drag, nodeDragged, targetAt } from "../lib/findingDrop";
import { FindingsTray, useSavedTraceInCase } from "./FindingsTray";
import { SavedTraceContext } from "./CaseMemory";
import { CaseContext, caseChanged } from "./CaseNotes";
import { annotationOf } from "../lib/cases";
import { AboutSheet } from "./ReportAbout";
import { EMPTY_ABOUT, sessionAbout, setSessionAbout } from "../lib/reportAbout";
import { SCENE_CHOICE, SCENE_CHOICE_WHY, sceneInReports, setSceneInReports } from "../lib/scenePref";
import { DetailsPanel, type FollowHooks, type Next, nextTrace } from "./DetailsPanel";
import { pastService } from "./NextSteps";
import { type FollowKept, FollowedSection, parseFollows, showFollowed, useFollows } from "./Follows";
import { joinedId, leadOrigin, originOf } from "../lib/join";
import { isFollowRoute } from "../lib/follow";
import { PointMenu } from "./PointMenu";
import type { GraphControls, OpeningFit, Selection } from "./GraphCanvas";
import { LeadsPanel } from "./LeadsPanel";
import { Legend } from "./Legend";
import { RouteView } from "./RouteView";
import { RiverView } from "./RiverView";
import { StoryView } from "./StoryView";
import { TimelineView } from "./TimelineView";

// The 3D view brings three.js with it: loaded when its tab is first opened (ADR-0043).
const Scene3D = lazy(() => import("./Scene3D"));
/** The graph (Cytoscape and its layout) is a chunk of its own, loaded when a trace board first
 * shows: the start page and the other pages do not wait for it (review 5, engineering F6). */
const GraphCanvas = lazy(() => import("./GraphCanvas").then((m) => ({ default: m.GraphCanvas })));
import { type Saveable, SaveToCase } from "./SaveToCase";
import { BoardPictures, captureView, snipUnavailable, useBoardPictures } from "./Snips";
import { type SnipDraft, SnipSheet } from "./SnipSheet";
import type { SceneSnap } from "./Scene3D";
import type { PictureCrop } from "../api/types";
import { MAX_POINTS, type NewPicture, snipShows } from "../lib/snips";
import { croppedPng } from "../lib/svgPicture";
import { boardPictures } from "../lib/reportPictures";
import { Splitter } from "./Splitter";
import { ErrorBoundary } from "./ErrorBoundary";
import { Glossed } from "./Term";
import { VerifyPanel } from "./VerifyPanel";

/** What the investigator had on screen for a trace, kept in its history entry. */
export interface ViewState {
  lead: number | null;
  hideBp: number;
  simplify: boolean;
  expanded: string[];
  /** The story, the graph, or the selected lead's route as a table (absent in states kept before it existed: the graph). */
  view?: BoardView;
  /** Where the graph was looked at: zoom and pan (absent before it was kept, or not yet drawn: the opening view). */
  camera?: Camera;
  /** The details of the selection were open (the Standard level shows them only once something is chosen). */
  details?: boolean;
  /** What the investigator changed on the picture (ADR-0073); absent when nothing is. */
  ws?: Workspace;
  /** Points the investigator put in a place of their own on the graph (ADR-0073); absent when none. */
  pins?: Pins;
  /** The traces followed on from its points (ADR-0074), in order; absent when none. */
  follows?: FollowKept[];
}

export type { BoardView };

export function savedViewState(): ViewState | null {
  return (history.state as { ui?: ViewState } | null)?.ui ?? null;
}


/** Graphs with more addresses than this show "Arranging…" before a redraw. */
const BIG_VIEW = 300;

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

/** Each view's tab: its name and what it shows. */
const TAB_NAMES: Record<BoardView, string> = { story: "Story", river: "River", space: "3D", graph: "Graph", route: "Route", timeline: "Timeline" };
const TAB_TITLES: Record<BoardView, string | undefined> = {
  story: "The trace in plain words: where the funds ended up, and how they got there step by step",
  river: "The money river: bands as wide as the share of the traced amount they carry",
  space: "The trace in 3D: the start in the middle, a ring for each step",
  graph: undefined,
  route: "The selected lead's route as a table: every transfer in order, with how each amount is known",
  timeline: "When the money moved on the selected lead's route: how long it sat at each point",
};

const PDF_TITLE = "A report to read and file: what was traced, what it was made with, every lead with its basis and path, and your notes";

export function TraceBoard(props: {
  trace: Trace | null;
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
  const side = useId();
  // A new trace starts its board afresh (selection, slider, groups), from `restore` if any.
  if (trace && !running) return <Board key={traceKey(trace)} {...props} trace={trace} />;
  return (
    <div className={`board${layout.sideHidden ? " side-hidden" : ""}`} style={boardStyle(layout)}>
      <div className="canvas-wrap">
        {!running && props.canvasEmpty}
        {running && props.canvasRunning}
      </div>
      <div className="board-rail">
        <SideToggle hidden={layout.sideHidden} controls={side} onToggle={() => setLayout({ sideHidden: !layout.sideHidden })} />
      </div>
      <aside id={side} className="side" aria-label="Results">
        <div className="side-scroll" tabIndex={-1}>
          <p className="muted small">Results appear here: where the funds went, how much, and how sure we are.</p>
        </div>
      </aside>
    </div>
  );
}

/** The board's sizes as the styles read them (ADR-0036 stage 6). */
function boardStyle(layout: Layout): CSSProperties {
  return { ...(layout.side !== null ? { "--side": `${layout.side}px` } : {}), "--details": `${layout.details}%`, "--under": `${layout.underSize}%` } as CSSProperties;
}

/** Hides or shows the results panel, from the bar between it and the graph. `held`: the
 * panel says something that has to be read, and stays open until that is gone. */
function SideToggle({ hidden, controls, onToggle, what, held }: { hidden: boolean; controls: string; onToggle: () => void; what?: string; held?: boolean }) {
  return (
    <button
      type="button"
      className="rail-toggle"
      aria-expanded={!hidden}
      aria-controls={controls}
      aria-disabled={held || undefined}
      title={
        held
          ? "The results panel stays open while it says something to read first (an error, or facts found wrong)"
          : hidden
            ? "Show the results panel again"
            : "Hide the results panel: the graph takes the whole width"
      }
      onClick={held ? undefined : onToggle}
    >
      <span aria-hidden="true">{hidden ? "‹" : "›"}</span>
      {hidden ? <span className="rail-text">Show results{what ? ` (${what})` : ""}</span> : <span className="sr-only">Hide the results panel</span>}
    </button>
  );
}

function Board({
  trace,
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
  const initial = useMemo(() => {
    const opened = openingState();
    if (focusLead !== null && focusLead !== undefined && focusLead < trace.leads.length) {
      // A link to a lead opens on that lead, not where the graph was left, with its details.
      opened.lead = focusLead;
      opened.camera = null;
      opened.details = true;
    }
    return opened;
    // Once per trace (the board is keyed by it).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  function openingState() {
    if (restore)
      return {
        hideBp: restore.hideBp,
        simplify: restore.simplify,
        expanded: new Set(restore.expanded),
        lead: restore.lead !== null && restore.lead < trace.leads.length ? restore.lead : null,
        view: parseBoardView(restore.view) ?? ("graph" as const),
        // Checked: a history entry is whatever the page left in it.
        camera: parseCamera(restore.camera),
        details: restore.details === true,
        // A followed trace's points are on the board only once it is joined again (ADR-0074).
        ws: parseWorkspace(restore.ws, (id) => originOf(id).n > 1 || trace.graph.nodes.some((n) => n.id === id)) ?? EMPTY_WORKSPACE,
        pins: parsePins(restore.pins),
      };
    // Open on the lead the answer starts from, the headline's first point (ADR-0080): the
    // Story, the graph and the panel then tell the same route.
    const first = answerLead(trace) ?? -1;
    return {
      hideBp: defaultMinShareBp(trace),
      simplify: true,
      expanded: new Set<string>(),
      lead: first >= 0 ? first : trace.leads.length > 0 ? 0 : null,
      // The story at the Standard level; at Advanced the view chosen last, else the graph (ADR-0068).
      view: openingView(loadLevel(), loadBoardView()),
      camera: null as Camera | null,
      details: false,
      ws: EMPTY_WORKSPACE,
      pins: null as Pins | null,
    };
  }
  /** Where the last export went ("Saved to …"). */
  const [saved, setSaved] = useState("");
  // One sentence at a time for screen readers, in a region that is always there: the start and
  // the verdict of "Verify facts" and where an export went (audit A11Y-6, A11Y-7).
  const [said, setSaid] = useState("");
  // The traces followed on from its points (ADR-0074): one graph for the Graph and 3D views,
  // `bt`, drawn from this trace and theirs. Everything else is this trace's own.
  // Once per trace (the board is keyed by it).
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const openedFollows = useMemo(() => parseFollows(restore?.follows), []);
  const fl = useFollows(trace, openedFollows, setSaid);
  const board = fl.board;
  const bt = board.trace;
  // "Verify facts" (ADR-0016): every fact the trace read, checked against independent sources.
  const check = useFactCheck(trace, verifyTarget, { said: setSaid, verified: (v) => onVerified?.(v) });
  const { target, verification, verifying } = check;
  const verifyError = check.error;
  const verify = check.start;
  // The check's progress and result are below the list; its button is above it.
  const verifyRef = useRef<HTMLDivElement>(null);
  const checking = !!verifying;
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
  /** The details of the selection take the whole side panel (the list is hidden). */
  const [detailsFull, setDetailsFull] = useState(false);
  const [selectedLead, setSelectedLead] = useState<number | null>(initial.lead);
  // The chosen lead as this trace's own views know it: a followed trace's lead is not one of them.
  const firstLead = selectedLead !== null && selectedLead < trace.leads.length ? selectedLead : null;
  // Review 5 (M5, ADR-0067): at the Standard level the details of what is selected open only
  // once the investigator chooses something; until then the list of results has the whole
  // panel (the Story already tells the chosen lead's story). The Advanced level always has them.
  const [picked, setPicked] = useState(initial.details);
  // What is selected: a point or a line of the graph. A line chosen in the route table is
  // named by its own id even when the graph draws it combined with others.
  const [selection, setSelection] = useState<Selection>(null);
  // The view chosen, and the one shown: the Standard level has only the story and the river.
  const [chosenView, setView] = useState<BoardView>(initial.view);
  const tabs = useId();
  const underId = useId();
  const advanced = useAdvanced();
  const detailsShown = advanced || picked;
  const views = levelViews(advanced ? "advanced" : "standard");
  const view = shownView(advanced ? "advanced" : "standard", chosenView);
  const wrapRef = useRef<HTMLDivElement>(null);
  const [hideBp, setHideBp] = useState(initial.hideBp);
  // The slider moves freely; the graph follows once it settles (each change re-lays out).
  const [sliderBp, setSliderBp] = useState(initial.hideBp);
  // Redrawing a big graph blocks the page for a moment: say so first, then do it.
  const [busy, setBusy] = useState(false);
  const bigRef = useRef(false);
  bigRef.current = bt.graph.nodes.length > BIG_VIEW;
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
  // The groups opened and the workspace (ADR-0073), as steps to undo and redo.
  const [steps, setSteps] = useState<Steps>(() => startSteps({ ws: initial.ws, expanded: [...initial.expanded] }));
  const ws = steps.now.ws;
  const expandedList = steps.now.expanded;
  const expanded = useMemo<ReadonlySet<string>>(() => new Set(expandedList), [expandedList]);
  const setExpanded = useCallback(
    (next: ReadonlySet<string> | ((cur: ReadonlySet<string>) => ReadonlySet<string>)) =>
      setSteps((st) => stepTo(st, { ...st.now, expanded: [...(typeof next === "function" ? next(new Set(st.now.expanded)) : next)] })),
    [],
  );
  const change = useCallback((c: WorkspaceChange) => setSteps((st) => stepTo(st, { ...st.now, ws: changed(st.now.ws, c) })), []);
  /** A highlight given up by choosing something else: not a step of its own. */
  const unlight = useCallback(
    () => setSteps((st) => (st.now.ws.lit === null ? st : { ...st, now: { ...st.now, ws: { ...st.now.ws, lit: null } } })),
    [],
  );
  /** Where the graph is looked at (zoom and pan), kept with the rest of what is on screen. */
  const [camera, setCamera] = useState<Camera | null>(initial.camera);
  const onCamera = useCallback((c: Camera) => setCamera((cur) => (sameCamera(cur, c) ? cur : c)), []);
  /** Where the investigator put points on the graph (not an undo step: a drag is not one). */
  const [pins, setPins] = useState<Pins | null>(initial.pins);
  const [noteClosed, setNoteClosed] = useState(false);
  /** Nodes to bring into view after the graph changes (e.g. an opened group). */
  const [viewTarget, setViewTarget] = useState<{ ids: string[] } | null>(null);
  /** Nodes found with "Find in graph", drawn with their route from the start. */
  const [found, setFound] = useState<{ nodes: ReadonlySet<string>; edges: ReadonlySet<string> }>({
    nodes: new Set(),
    edges: new Set(),
  });
  const [findText, setFindText] = useState("");
  const [findNote, setFindNote] = useState("");
  const findIndex = useRef<{ q: string; i: number }>({ q: "", i: 0 });
  const controls = useRef<GraphControls | null>(null);
  /** The graph's opening view showed only the start and the main route (to keep its text readable). */
  const [openFit, setOpenFit] = useState<OpeningFit | null>(null);

  const onViewStateRef = useRef(onViewState);
  onViewStateRef.current = onViewState;
  // Keep what is on screen in this trace's history entry, for Back and Forward.
  useEffect(() => {
    const t = setTimeout(() => {
      const ui: ViewState = {
        lead: selectedLead,
        hideBp,
        simplify,
        expanded: [...expanded],
        view: chosenView,
        ...(camera ? { camera } : {}),
        ...(picked ? { details: true } : {}),
        ...(isEmptyWorkspace(ws) ? {} : { ws }),
        ...(pins && Object.keys(pins).length > 0 ? { pins } : {}),
        ...(fl.kept.length > 0 ? { follows: [...fl.kept] } : {}),
      };
      history.replaceState({ ...((history.state as object | null) ?? {}), ui }, "", window.location.href);
      onViewStateRef.current?.(ui);
    }, 300);
    return () => clearTimeout(t);
  }, [selectedLead, hideBp, simplify, expanded, chosenView, camera, picked, ws, pins, fl.kept]);

  const partial = partialNotes(trace);
  const exportRef = useRef<HTMLDetailsElement>(null);
  const exportId = useId();
  // The details for a report's first page (ADR-0068): the case's, for a trace saved in the case
  // on screen; otherwise this window's, kept until ChainTrail closes.
  const aboutCase = savedTrace && caseCtx ? caseCtx.file : null;
  const [windowAbout, setWindowAbout] = useState<CaseAbout>(sessionAbout);
  const about: CaseAbout | null = aboutCase ? (aboutCase.about ?? null) : windowAbout;
  const [aboutOpen, setAboutOpen] = useState(false);
  // Snips (ADR-0075): the picture waiting for Keep or Discard, the board's tray, what was said.
  const pictures = useBoardPictures(trace, savedTrace, caseCtx);
  const sceneSnap = useRef<SceneSnap | null>(null);
  const snipButton = useRef<HTMLButtonElement>(null);
  const [snip, setSnip] = useState<(SnipDraft & { rec: NewPicture }) | null>(null);
  const [snipNote, setSnipNote] = useState("");
  const [picturesOpen, setPicturesOpen] = useState(false);
  /** The report's pictures, read when a report is made. */
  const reportPictures = () => boardPictures(pictures, fl.parts);
  const [scene, setScene] = useState(sceneInReports);
  // The evidence bundle's two choices (ADR-0072): off each time, never remembered.
  const [withAnswers, setWithAnswers] = useState(false);
  const [withStamp, setWithStamp] = useState(false);
  const keepAbout = async (a: CaseAbout) => {
    if (aboutCase) {
      caseChanged(await call("case_update", { id: aboutCase.id, about: a }));
    } else {
      setSessionAbout(a);
      setWindowAbout(sessionAbout());
    }
  };
  // The Export menu closes on a click anywhere else, as a menu does.
  useEffect(() => {
    const close = (e: PointerEvent) => {
      const menu = exportRef.current;
      if (menu?.open && !menu.contains(e.target as Node)) menu.removeAttribute("open");
    };
    document.addEventListener("pointerdown", close);
    return () => document.removeEventListener("pointerdown", close);
  }, []);
  const exporting = (p: Promise<string> | null) => {
    if (!p) {
      setSaved("There is no graph to save at the current setting.");
      setSaid("There is no graph to save at the current setting.");
      return;
    }
    setSaved("Saving…");
    const done = (text: string) => {
      setSaved(text);
      setSaid(text);
    };
    p.then(done, (e: unknown) => done(`Not saved: ${e instanceof Error ? e.message : String(e)}`));
  };
  /** The full report as a PDF: in the Export menu, and beside "Save to case" at the top of the results. */
  const savePdf = () =>
    exporting(
      (async () => {
        const { exportTracePdf } = await import("../lib/pdfExport");
        return exportTracePdf(
          trace,
          {
            ...report,
            past: report?.past ?? pastService(),
            caseNotes: report?.caseTitle ? caseCtx?.file.notes : undefined,
            annotations: caseCtx?.file.annotations ?? [],
            verification: verification ?? undefined,
            about,
            ...(await reportPictures()),
          },
          verifyTarget?.case && verifyTarget.trace ? { case: verifyTarget.case, trace: verifyTarget.trace } : undefined,
        );
      })(),
    );

  // What is drawn: small flows hidden, small branches grouped. The main route to every lead
  // selected so far is revealed and stays revealed, so selecting leads does not reshuffle
  // the graph (it only changes when a route that was hidden has to be drawn).
  const reportPath = useMemo(() => (selectedLead !== null && selectedLead < bt.leads.length ? leadPath(bt, selectedLead) : null), [bt, selectedLead]);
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
    const k = new Set<string>(found.nodes);
    if (selectedLead !== null && selectedLead < bt.leads.length)
      for (const id of (wholeRoute === selectedLead ? routeLines(bt, selectedLead) : leadSpine(bt, selectedLead)).nodes) k.add(id);
    return k;
  }, [bt, selectedLead, wholeRoute, found]);
  // Only what hides points redraws the graph: a mark or a highlight leaves it as it is.
  const wsCut = ws.cut;
  const wsOnly = ws.only;
  const out = useMemo(() => leftOut(bt, { ...EMPTY_WORKSPACE, cut: wsCut, only: wsOnly }, kept), [bt, wsCut, wsOnly, kept]);
  const cutSet = useMemo(() => new Set(ws.cut), [ws.cut]);
  const display = useMemo(
    () =>
      buildDisplay(bt, {
        minShareBp: hideBp,
        simplify,
        expanded,
        keep: found.nodes.size ? new Set([...revealed.nodes, ...found.nodes]) : revealed.nodes,
        keepEdges: found.edges.size ? new Set([...revealed.edges, ...found.edges]) : revealed.edges,
        leftOut: out,
        cut: cutSet,
      }),
    [bt, hideBp, simplify, expanded, revealed, found, out, cutSet],
  );
  /** The line above the graph: what it leaves out, and what its opening view shows (ADR-0082). */
  const countsNote = !noteClosed && (display.hidden > 0 || display.unlinked > 0 || display.groups.size > 0 || display.leftOut > 0);
  const fitNote = !noteClosed && (openFit === "main" || openFit === "end");
  const inGroups = display.total - display.shown - display.hidden - display.unlinked;
  // "Highlight its route" takes the place of the chosen lead's route while it is on.
  const litPath = useMemo(() => (ws.lit !== null ? routesTo(bt, ws.lit) : null), [bt, ws.lit]);
  const shownPath = litPath ?? reportPath;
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
  const expand = (id: string) => {
    const g = display.groups.get(id);
    setExpanded((cur) => new Set([...cur, id]));
    setSelection(null);
    if (g) setViewTarget({ ids: g.members });
  };

  // Find an address or transaction in this trace: draw it with its route and select it.
  // Enter again moves to the next match.
  const find = () => {
    const q = findText.trim();
    const matches = findNodes(bt, q);
    if (matches.length === 0) {
      setFindNote(q.length < 4 && !amountQuery(q, trace.seedAsset.decimals) ? "Type at least 4 characters, or an amount." : "Not in this trace.");
      return;
    }
    const i = findIndex.current.q === q ? (findIndex.current.i + 1) % matches.length : 0;
    findIndex.current = { q, i };
    const n = matches[i]!;
    const route = routeToNode(bt, n.id);
    const next = { nodes: new Set([...found.nodes, ...route.nodes]), edges: new Set([...found.edges, ...route.edges]) };
    // Open any group or run of addresses that still stands in for it.
    const open = new Set(expanded);
    for (let k = 0; k < 4; k++) {
      const d = buildDisplay(bt, {
        minShareBp: hideBp,
        simplify,
        expanded: open,
        keep: new Set([...revealed.nodes, ...next.nodes]),
        keepEdges: new Set([...revealed.edges, ...next.edges]),
        leftOut: leftOut(bt, ws, new Set([...kept, ...next.nodes])),
        cut: cutSet,
      });
      const at = d.nodeOf.get(n.id);
      if (!at || !isGroupId(at)) break;
      open.add(at);
    }
    if (open.size !== expanded.size) setExpanded(open);
    setFound(next);
    setPicked(true);
    setSelection({ type: "node", id: n.id });
    setViewTarget({ ids: [n.id] });
    if (view === "space") setFlyTo({ id: n.id });
    setFindNote(matches.length > 1 ? `${i + 1} of ${matches.length}: Enter for the next` : "");
  };

  // Back to where the trace starts.
  const goToStart = () => {
    const seed = trace.graph.nodes.find((n) => n.seed);
    const id = seed ? (display.nodeOf.get(seed.id) ?? seed.id) : null;
    if (!id) return;
    setPicked(true);
    setSelection({ type: "node", id });
    controls.current?.focus(id);
  };

  // Selecting never toggles off (arrow keys and clicks stay predictable); selecting the
  // chosen lead again brings it back into view. Close or Esc clears it.
  const selectLead = (i: number) => {
    if (i === selectedLead) {
      const n = nodeForLead(bt, i);
      const id = n ? display.nodeOf.get(n.id) : undefined;
      if (id) setViewTarget({ ids: [id] });
    }
    setSelectedLead(i);
    setSelection(null);
    setPicked(true);
    unlight();
  };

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
  // A transfer chosen in the Route table or the timeline.
  const selectEdge = (edge: string) => {
    setPicked(true);
    setSelection({ type: "edge", id: edge });
    // A line the graph is hiding (a flow under the "Hide flows under" share): draw this lead's
    // routes in full, so the line is there on going back to the graph.
    if (!display.edgeOf.has(edge)) setWholeRoute(selectedLead);
  };
  // A point or a line chosen in the graph or the 3D view: the lead that ends there is chosen with it.
  const onPick = (s: Selection) => {
    setSelection(s);
    if (s) setPicked(true);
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
  // "Follow from here" (ADR-0074). A point of the board as its own trace has it: the first
  // trace's, or a followed trace's (with its own id there).
  const own = (id: string): { n: number; t: Trace; id: string; node: MNode | undefined } | null => {
    const o = originOf(id);
    const t = o.n === 1 ? trace : fl.trace(o.n);
    return t ? { n: o.n, t, id: o.id, node: t.graph.nodes.find((x) => x.id === o.id) } : null;
  };
  const toBoard = (n: number, id: string) => (n === 1 ? id : joinedId(n, id));
  /** Follows the next trace from a lead's point of the board. `leadIndex`: the lead, in the
   * point's own trace, that the next trace was worked out for. */
  const followAt = (at: string, next: Next, leadIndex: number | null) => {
    if (!isFollowRoute(next.route)) return;
    const node = bt.graph.nodes.find((x) => x.id === at);
    const o = own(at);
    const offset = o && o.n > 1 ? (board.offsets.get(o.n) ?? 0) : 0;
    const lead: MLead | undefined = node?.lead ? bt.leads[leadIndex !== null ? leadIndex + offset : node.lead.index] : undefined;
    if (!node || !lead) return;
    const n = fl.follow({ at, from: shortLabel(node.label), equiv: lead.equiv.toString(), amount: lead.amount.toString() }, next.route);
    if (n !== null) followedNow.current.add(n);
  };
  /** Traces followed on this board since it opened: brought into view when they join (one kept
   * from before joins where the graph was left). */
  const followedNow = useRef(new Set<number>());
  /** The section of a followed trace, in view (the results panel shown first). */
  const revealFollowed = (n: number) => {
    if (layout.sideHidden) setLayout({ sideHidden: false });
    setTimeout(() => showFollowed(n), 60);
  };
  const followHooks = (n: number): FollowHooks => ({
    here: (id) => fl.at(toBoard(n, id)),
    full: fl.full,
    start: (id, next, leadIndex) => followAt(toBoard(n, id), next, leadIndex),
    show: revealFollowed,
  });
  /** A point of the board chosen and brought into view (a followed trace's "Start"). */
  const goToPoint = (id: string) => {
    const at = display.nodeOf.get(id) ?? id;
    setPicked(true);
    setSelection({ type: "node", id: at });
    controls.current?.focus(at);
  };
  const closeFollow = (n: number) => {
    // Its leads leave the board, and later ones move up: a chosen followed lead is let go.
    if (selectedLead !== null && selectedLead >= trace.leads.length) setSelectedLead(null);
    if (selection && originOf(selection.id).n > 1) setSelection(null);
    setWholeRoute(null);
    fl.close(n);
  };
  // A followed trace joining the board can come before one followed earlier: the chosen lead
  // keeps being the same lead of the same trace.
  const boardBefore = useRef(board);
  useEffect(() => {
    const before = boardBefore.current;
    boardBefore.current = board;
    if (before === board) return;
    setSelectedLead((cur) => {
      if (cur === null || cur < trace.leads.length) return cur;
      const o = leadOrigin(before, cur);
      const at = board.offsets.get(o.n);
      return at === undefined ? null : at + o.index;
    });
    // A trace that has just joined is brought into view with the point it was followed from.
    const joinedNow = [...board.offsets.keys()].filter((n) => !before.offsets.has(n) && followedNow.current.has(n));
    if (joinedNow.length > 0) {
      const ids = new Set<string>();
      for (const n of bt.graph.nodes) if (n.followed !== undefined && joinedNow.includes(n.followed)) ids.add(display.nodeOf.get(n.id) ?? n.id);
      for (const f of fl.list) if (joinedNow.includes(f.n)) ids.add(display.nodeOf.get(f.at) ?? f.at);
      if (ids.size > 0) setViewTarget({ ids: [...ids] });
    }
    // Only when the board changes; what it reads is of the same render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [board, trace.leads.length]);
  // The menu of a point (ADR-0073), opened in the Graph or the 3D view.
  type MenuAt = { id: string; at: { x: number; y: number }; in: "graph" | "space" };
  const [menu, setMenu] = useState<(MenuAt & ReturnType<typeof menuFor>) | null>(null);
  /** The 3D view is asked to fly to a point (a new object each time). */
  const [flyTo, setFlyTo] = useState<{ id: string } | null>(null);
  /** The opened group or run a drawn point comes out of, to close it again. */
  const openedGroupOf = (id: string): string | null => {
    for (const g of expanded) {
      const without = new Set(expanded);
      without.delete(g);
      const d = buildDisplay(bt, {
        minShareBp: hideBp,
        simplify,
        expanded: without,
        keep: revealed.nodes,
        keepEdges: revealed.edges,
        leftOut: out,
        cut: cutSet,
      });
      if (d.nodeOf.get(id) === g) return g;
    }
    return null;
  };
  function menuFor(m: MenuAt) {
    const group = isGroupId(m.id);
    const node = group ? undefined : bt.graph.nodes.find((n) => n.id === m.id);
    // The next trace as the point's own trace has it (a followed trace's point, ADR-0074).
    const o = node ? own(m.id) : null;
    const lead = o?.node?.lead ? o.t.leads[o.node.lead.index] : undefined;
    const next = o?.node ? nextTrace(o.t, o.node, lead) : null;
    const g = group ? display.groups.get(m.id) : undefined;
    return {
      next,
      leadIndex: o?.node?.lead ? o.node.lead.index : null,
      name: node ? node.label : g ? `${formatInt(g.members.length)} ${g.kind === "chain" ? "addresses in a row" : "addresses in a group"}` : "this point",
      menu: pointMenu({
        view: m.in,
        id: m.id,
        group,
        openedGroup: !group && m.in === "graph" ? openedGroupOf(m.id) : null,
        pinned: m.in === "graph" && Boolean(controls.current?.pinned(m.id)),
        hasOnward: node ? onwardOf(bt, node.id).size > 0 : false,
        start: Boolean(node?.seed),
        ws,
        address: node?.address ?? null,
        txid: node?.txid ?? null,
        caseOpen: Boolean(caseCtx),
        noted: Boolean(
          node &&
            (node.address ?? node.txid) &&
            annotationOf(caseCtx?.file, trace.chain, node.address ? "address" : "transaction", (node.address ?? node.txid)!)?.note,
        ),
        next: next ? { label: next.label, href: href(next.route), ...(next.caution ? { title: next.caution } : {}) } : null,
        addressHref: node?.address ? addressHref(trace, node.address) : null,
        follow: next && lead && isFollowRoute(next.route) ? { followed: fl.at(m.id), full: fl.full } : null,
      }),
    };
  }
  // Worked out once, when it opens: the menu says what was true then.
  const openMenu = (m: MenuAt) => setMenu({ ...m, ...menuFor(m) });
  const onMenuPick = (m: MenuAt & { next: Next | null; leadIndex: number | null }, item: MenuItem) => {
    const id = m.id;
    const node = bt.graph.nodes.find((n) => n.id === id);
    switch (item.action) {
      case "lit":
      case "unlit":
        change({ kind: "lit", id: item.action === "lit" ? id : null });
        setSaid(item.action === "lit" ? "Its routes from the start are highlighted." : "The highlight is off.");
        break;
      case "only": {
        change({ kind: "only", id });
        // A chosen lead off its routes is let go: its route would otherwise stay drawn.
        const end = selectedLead !== null ? nodeForLead(bt, selectedLead) : undefined;
        if (end && !routesThrough(bt, id).nodes.has(end.id)) setSelectedLead(null);
        setSaid("Only its routes are shown. Show everything brings the rest back.");
        break;
      }
      case "everything":
        change({ kind: "clear" });
        setSaid("Everything is shown again.");
        break;
      case "cut":
      case "uncut": {
        // A chosen lead in the branch is let go: its route would otherwise stay drawn.
        const end = selectedLead !== null ? nodeForLead(bt, selectedLead) : undefined;
        if (item.action === "cut" && end && onwardOf(bt, id).has(end.id)) setSelectedLead(null);
        change({ kind: "cut", id, on: item.action === "cut" });
        setSaid(item.action === "cut" ? "What follows it is hidden; the amount is written on it." : "What follows it is shown again.");
        break;
      }
      case "pin":
      case "unpin":
        controls.current?.pin(id, item.action === "pin");
        setSaid(item.action === "pin" ? "Pinned where it stands." : "Unpinned.");
        break;
      case "open-group":
        expand(id);
        break;
      case "close-group": {
        const g = openedGroupOf(id);
        if (g) {
          setExpanded((cur) => new Set([...cur].filter((x) => x !== g)));
          setSelection(null);
          setSaid("The group is closed again.");
        }
        break;
      }
      case "mark":
      case "unmark":
        change({ kind: "mark", id, colour: item.action === "mark" ? item.colour! : null });
        setSaid(item.action === "mark" ? `Marked ${MARK_WORDS[item.colour!].toLowerCase()}.` : "The mark is removed.");
        break;
      case "finding":
        // The details' own form, opened with the point chosen.
        setSelection({ type: "node", id });
        setPicked(true);
        setTimeout(() => document.querySelector<HTMLButtonElement>(".details [data-act=add-finding]")?.click(), 60);
        break;
      case "note":
        // The card's own note, opened with the point chosen (kept in the case, as yours).
        setSelection({ type: "node", id });
        setPicked(true);
        setTimeout(() => document.querySelector<HTMLButtonElement>(".details [data-act=item-note]")?.click(), 60);
        break;
      case "copy": {
        const text = node?.address ?? node?.txid ?? "";
        if (text)
          void navigator.clipboard?.writeText(text).then(
            () => setSaid(node?.address ? "The address is copied." : "The transaction id is copied."),
            () => setSaid("It could not be copied here."),
          );
        break;
      }
      case "fly":
        setFlyTo({ id });
        break;
      case "follow":
        if (m.next) followAt(id, m.next, m.leadIndex);
        break;
      case "show-follow": {
        const f = fl.at(id);
        if (f !== null) revealFollowed(f);
        break;
      }
      case "trace":
      case "address":
        // Links: the page opens.
        break;
    }
  };
  // Which trace the details are of (ADR-0074): a point, transfer or lead of a followed trace is
  // shown as that trace has it (its own ids, its own lead numbers); a group or a combined line
  // as the board draws it; anything else is this trace's.
  const detailsOf = ((): { n: number; t: Trace; selection: Selection; lead: number | null } | null => {
    if (!detailsShown) return null;
    if (selection) {
      if ((selection.type === "node" && isGroupId(selection.id)) || (selection.type === "edge" && selection.id.startsWith("agg|")))
        return { n: 1, t: bt, selection, lead: null };
      const o = originOf(selection.id);
      const t = o.n > 1 ? fl.trace(o.n) : null;
      return t ? { n: o.n, t, selection: { ...selection, id: o.id }, lead: null } : null;
    }
    if (selectedLead !== null && selectedLead >= trace.leads.length) {
      const o = leadOrigin(board, selectedLead);
      const t = fl.trace(o.n);
      return t ? { n: o.n, t, selection: null, lead: o.index } : null;
    }
    return null;
  })();
  /** The person's marks on a followed trace's points, by their own ids there. */
  const marksOf = (n: number) => {
    const m: Record<string, (typeof ws.marks)[string]> = {};
    const prefix = joinedId(n, "");
    for (const [id, c] of Object.entries(ws.marks)) if (id.startsWith(prefix)) m[id.slice(prefix.length)] = c;
    return m;
  };
  const canUndo = steps.past.length > 0;
  const canRedo = steps.future.length > 0;
  const undoWords = canUndo ? stepWords(steps.past[steps.past.length - 1]!, steps.now) : "";
  const redoWords = canRedo ? stepWords(steps.now, steps.future[0]!) : "";
  const doUndo = () => {
    if (!canUndo) return;
    setSteps(undo);
    setSaid(`Undone: ${undoWords}.`);
  };
  const doRedo = () => {
    if (!canRedo) return;
    setSteps(redo);
    setSaid(`Done again: ${redoWords}.`);
  };
  // Mod+Z and Mod+Shift+Z (or Mod+Y) on the board, outside a field that has its own undo.
  // A snip of the tab in view (ADR-0075): the picture, and the record its caption is written from.
  const takeSnip = async () => {
    setSnipNote("");
    const got = await captureView({ view, graph: controls.current, scene: sceneSnap.current, panel: document.getElementById(`${tabs}-${view}-panel`) });
    if (typeof got === "string") {
      setSnipNote(got);
      return;
    }
    let lead: number | null = null;
    let follow: number | null = null;
    let of = trace;
    if (view === "graph" || view === "space") {
      if (selectedLead !== null && selectedLead < bt.leads.length) {
        const o = leadOrigin(board, selectedLead);
        const ft = o.n > 1 ? fl.trace(o.n) : null;
        if (o.n === 1) lead = o.index;
        else if (ft) {
          lead = o.index;
          follow = o.n;
          of = ft;
        }
      }
    } else lead = firstLead;
    const hidden = view === "graph" || view === "space" ? out.size : 0;
    const takenAt = Math.floor(Date.now() / 1000);
    const shows = snipShows({ view, trace: of, lead, follow, hidden });
    setSnip({
      png: got.png,
      width: got.width,
      height: got.height,
      shows,
      takenAt,
      rec: {
        kind: "view",
        ...(savedTrace ? { trace: savedTrace } : {}),
        view,
        ...(lead !== null ? { lead } : {}),
        ...(follow !== null ? { follow } : {}),
        points: got.points.slice(0, MAX_POINTS),
        shows,
        words: "",
        taken_at: takenAt,
      },
    });
  };
  const keepSnip = async (words: string, crop: PictureCrop | null): Promise<string | null> => {
    if (!snip) return null;
    let data = snip.png;
    if (crop) {
      const part = await croppedPng(snip.png, "png", crop).catch(() => null);
      if (!part) return "The part could not be cut from the picture.";
      data = part.png;
    }
    const problem = await pictures.add({ ...snip.rec, words: words.trim() }, data);
    if (!problem)
      setSnipNote(`Picture kept (${pictures.list.length + 1} of this trace). The reports place it by what it shows; Export ▸ “Your pictures” lists them in order.`);
    return problem;
  };
  const onBoardKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const k = e.key.toLowerCase();
    const t = e.target as HTMLElement;
    if (k === "s" && e.shiftKey) {
      if (t.closest("input, textarea, select, [contenteditable=true]")) return;
      e.preventDefault();
      const why = snipUnavailable(view);
      if (why) setSnipNote(why);
      else void takeSnip();
      return;
    }
    if (k !== "z" && k !== "y") return;
    if (t.closest("input, textarea, select, [contenteditable=true]")) return;
    e.preventDefault();
    if (k === "y" || e.shiftKey) doRedo();
    else doUndo();
  };
  const markCounts = MARK_COLOURS.map((c) => [c, Object.values(ws.marks).filter((x) => x === c).length] as const).filter(([, n]) => n > 0);
  const nameOf = (id: string | null) => (id === null ? null : shortLabel(bt.graph.nodes.find((n) => n.id === id)?.label ?? "a point"));
  const onlyName = nameOf(ws.only);
  const litName = nameOf(ws.lit);
  // "Find in graph", in the Graph's tools and over the 3D view (ADR-0073: one search for both).
  const findForm = (
    <form
      className="find"
      role="search"
      aria-label={view === "space" ? "This 3D view" : "This graph"}
      onSubmit={(e) => {
        e.preventDefault();
        find();
      }}
    >
      <input
        aria-label={`Find an address, transaction, label or amount in this ${view === "space" ? "3D view" : "graph"}`}
        placeholder={view === "space" ? "Find in 3D" : "Find in graph"}
        value={findText}
        onChange={(e) => {
          setFindText(e.target.value);
          setFindNote("");
        }}
        spellCheck={false}
      />
      {findNote && (
        <span className="small muted" role="status">
          {findNote}
        </span>
      )}
    </form>
  );
  const workspaceBar = (canUndo || canRedo || !isEmptyWorkspace(ws)) && (
    <div className="workspace-bar" role="group" aria-label="Your changes to the picture">
      <button type="button" className="btn small subtle" disabled={!canUndo} onClick={doUndo} title={canUndo ? `Undo: ${undoWords}` : "Nothing to undo"}>
        Undo
      </button>
      <button type="button" className="btn small subtle" disabled={!canRedo} onClick={doRedo} title={canRedo ? `Redo: ${redoWords}` : "Nothing to redo"}>
        Redo
      </button>
      {onlyName && <span>Only the routes through {onlyName}</span>}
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
      {(ws.cut.length > 0 || ws.only !== null || ws.lit !== null) && (
        <button type="button" className="btn small subtle" onClick={() => change({ kind: "clear" })} title="Draw every point again and stop the highlight (your marks stay)">
          Show everything
        </button>
      )}
    </div>
  );

  // Advanced level, investigator board (ADR-0041 point 9): the route table or the timeline under the graph.
  const under: UnderView | null = advanced && view === "graph" ? layout.under : null;
  const showView = (v: BoardView) => {
    setView(v);
    storeBoardView(v);
  };
  const onTabKey = (e: KeyboardEvent<HTMLButtonElement>) => {
    const at = views.indexOf(view);
    const next: BoardView | undefined =
      e.key === "ArrowRight"
        ? views[(at + 1) % views.length]
        : e.key === "ArrowLeft"
          ? views[(at + views.length - 1) % views.length]
          : e.key === "Home"
            ? views[0]
            : e.key === "End"
              ? views[views.length - 1]
              : undefined;
    if (!next) return;
    e.preventDefault();
    showView(next);
    document.getElementById(`${tabs}-${next}`)?.focus();
  };

  // A point of the graph dragged onto a finding of the open case (the findings tray). A
  // group or run of addresses stands for several and is not taken.
  const draggingNode = useRef<string | null>(null);
  const onDragNode = (id: string, phase: "move" | "end", at: { x: number; y: number } | null): boolean => {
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

  const account = trace.chain !== "bitcoin";
  const linesNote = account
    ? `Amounts on lines are in the asset of the point they leave (lines out of a swap say their asset); line widths use the share of the traced ${trace.seedAsset.symbol} they stand for.`
    : "Amounts on lines are BTC.";

  // What only the results panel says and has to be read keeps it open whatever the layout
  // says: an error, or a check that found facts wrong ("do not rely on this trace").
  const checked = verification ? verdict(verification) : null;
  const mustShow = Boolean(error || verifyError || checked?.kind === "wrong");
  const sideHidden = layout.sideHidden && !mustShow;
  const sideNow = layout.side ?? defaultSide(window.innerWidth);
  // Hidden, the bar says what is waiting in the panel.
  const waiting = [
    detailsShown && (selection || selectedLead !== null) ? "details of what is selected" : null,
    `${formatInt(trace.leads.length)} lead${trace.leads.length === 1 ? "" : "s"}`,
    verifying ? "the facts are being checked" : checked ? "the result of the check of the facts" : null,
  ]
    .filter((x) => x !== null)
    .join("; ");
  return (
    <div className={`board${sideHidden ? " side-hidden" : ""}`} style={boardStyle(layout)} ref={boardRef} onKeyDown={onBoardKey}>
      <div className={`canvas-wrap${under ? " has-under" : ""}`} ref={wrapRef}>
        <div className="view-bar">
        <div className="view-tabs" role="tablist" aria-label="How the trace is shown">
          {/* In the order of `levelViews` (review 5, m2: Story, Graph, Route, River, 3D). */}
          {views.map((v) => (
            <button
              key={v}
              type="button"
              role="tab"
              id={`${tabs}-${v}`}
              aria-selected={view === v}
              aria-controls={v === "graph" ? `${tabs}-graph-panel` : view === v ? `${tabs}-${v}-panel` : undefined}
              tabIndex={view === v ? 0 : -1}
              title={TAB_TITLES[v]}
              onClick={() => showView(v)}
              onKeyDown={onTabKey}
            >
              {TAB_NAMES[v]}
            </button>
          ))}
        </div>
          <button
            type="button"
            ref={snipButton}
            className="btn snip-btn"
            data-act="snip"
            aria-disabled={snipUnavailable(view) ? true : undefined}
            title={snipUnavailable(view) ?? "Take a picture of this view as it is now, for the reports (Ctrl+Shift+S, ⌘⇧S on a Mac)"}
            onClick={() => {
              const why = snipUnavailable(view);
              if (why) setSnipNote(why);
              else void takeSnip();
            }}
          >
            Snip
          </button>
          {snipNote && (
            <span className="snip-note small" role="status">
              {snipNote}
            </span>
          )}
          {(view === "graph" || view === "space") && workspaceBar}
          {view === "space" && <div className="space-find">{findForm}</div>}
          {menu && (
            <PointMenu
              menu={menu.menu}
              at={menu.at}
              name={menu.name}
              onPick={(item) => onMenuPick(menu, item)}
              onClose={() => setMenu(null)}
            />
          )}
          <details
            className="export-menu"
            ref={exportRef}
            onKeyDown={(e) => {
              if (e.key !== "Escape" || !exportRef.current?.open) return;
              e.stopPropagation();
              exportRef.current.removeAttribute("open");
              exportRef.current.querySelector("summary")?.focus();
            }}
          >
            <summary className="btn" title="Save this trace as a report to read, file or send: PDF, HTML or Excel; the data as JSON or CSV; an evidence bundle; or the graph as a picture">
              Export <span aria-hidden="true">▾</span>
            </summary>
            {/* Grouped by what the file is for, each group's choices under its own actions (ADR-0085). */}
            <div className="export-items" role="group" aria-label="Export" onClick={() => exportRef.current?.removeAttribute("open")}>
              <div className="export-group" role="group" aria-labelledby={`${exportId}-reports`}>
                <span className="export-head" id={`${exportId}-reports`}>
                  Reports
                </span>
        <button
          type="button"
          className="btn"
          title="For the police: two pages to hand over, beside the full report: the answer, the main route, who to ask for records and how to read it"
          onClick={() =>
            exporting(
              (async () => {
                const { exportShortPdf } = await import("../lib/pdfExport");
                return exportShortPdf(
                  trace,
                  {
                    ...report,
                    past: report?.past ?? pastService(),
                    caseNotes: report?.caseTitle ? caseCtx?.file.notes : undefined,
                    annotations: caseCtx?.file.annotations ?? [],
                    verification: verification ?? undefined,
                    about,
                    ...(await reportPictures()),
                  },
                  verifyTarget?.case && verifyTarget.trace ? { case: verifyTarget.case, trace: verifyTarget.trace } : undefined,
                );
              })(),
            )
          }
        >
          Save short report (PDF)
        </button>
        <button type="button" className="btn" title={PDF_TITLE} onClick={savePdf}>
          Save report (PDF)
        </button>
        <button
          type="button"
          className="btn"
          title="The same report as the PDF, as one web page: it opens in any browser, a screen reader reads it, and it loads and runs nothing"
          onClick={() =>
            exporting(
              (async () => {
                const { exportTraceHtml } = await import("../lib/htmlExport");
                return exportTraceHtml(
                  trace,
                  {
                    ...report,
                    past: report?.past ?? pastService(),
                    caseNotes: report?.caseTitle ? caseCtx?.file.notes : undefined,
                    annotations: caseCtx?.file.annotations ?? [],
                    verification: verification ?? undefined,
                    about,
                    ...(await reportPictures()),
                  },
                  verifyTarget?.case && verifyTarget.trace ? { case: verifyTarget.case, trace: verifyTarget.trace } : undefined,
                );
              })(),
            )
          }
        >
          Save report (HTML)
        </button>
        <button
          type="button"
          className="btn"
          title="An Excel workbook: the report's answer and key figures on its first sheet, then every lead, transfer, small branch and label as tables to sort and filter (amounts as exact text)"
          onClick={() =>
            exporting(
              (async () => {
                const { exportTraceXlsx } = await import("../lib/xlsxExport");
                return exportTraceXlsx(
                  trace,
                  {
                    ...report,
                    past: report?.past ?? pastService(),
                    caseNotes: report?.caseTitle ? caseCtx?.file.notes : undefined,
                    annotations: caseCtx?.file.annotations ?? [],
                    verification: verification ?? undefined,
                    about,
                    ...(await reportPictures()),
                  },
                  verifyTarget?.case && verifyTarget.trace ? { case: verifyTarget.case, trace: verifyTarget.trace } : undefined,
                );
              })(),
            )
          }
        >
          Save report (Excel)
        </button>
                <div className="export-options">
        <button
          type="button"
          className="btn"
          title="A name, a police reference, your own address and what happened, printed on the first page of the reports (PDF, HTML, Excel and the evidence bundle's). Kept on this computer only"
          onClick={() => setAboutOpen(true)}
        >
          {about && Object.values(about).some((x) => x.trim()) ? "Details for page one (given)…" : "Details for page one…"}
        </button>
        {/* Review 5, m8: the 3D picture said nothing to a police reader; in reports only when chosen. */}
        <label className="export-check" title={SCENE_CHOICE_WHY} onClick={(e) => e.stopPropagation()}>
          <input
            type="checkbox"
            checked={scene}
            onChange={(e) => {
              setSceneInReports(e.target.checked);
              setScene(e.target.checked);
            }}
          />
          {SCENE_CHOICE}
        </label>
                </div>
              </div>
              <div className="export-group" role="group" aria-labelledby={`${exportId}-data`}>
                <span className="export-head" id={`${exportId}-data`}>
                  Data
                </span>
        <button type="button" className="btn" onClick={() => exporting(exportJson(trace, verification))}>
          Save report (JSON)
        </button>
        <button type="button" className="btn" onClick={() => exporting(exportCsv(trace))}>
          Save leads (CSV)
        </button>
              </div>
              <div className="export-group" role="group" aria-labelledby={`${exportId}-evidence`}>
                <span className="export-head" id={`${exportId}-evidence`}>
                  Evidence
                </span>
        <button
          type="button"
          className="btn"
          title="One ZIP to file or hand over: the PDF report, the result, every fact the trace read, the list of every request sent (time, host, SHA-256 of the answer) and a checksum of each file. The checksums show later that the files were not changed, never that the trace is right"
          onClick={() =>
            exporting(
              (async () => {
                const { exportBundle } = await import("../lib/bundleExport");
                return exportBundle(
                  trace,
                  {
                    ...report,
                    past: report?.past ?? pastService(),
                    caseNotes: report?.caseTitle ? caseCtx?.file.notes : undefined,
                    annotations: caseCtx?.file.annotations ?? [],
                    about,
                    // The bundle is the trace's own (ADR-0074): its pictures, without the followed traces.
                    pictures: (await reportPictures()).pictures,
                  },
                  verification,
                  target,
                  verifyTarget?.case && verifyTarget.trace ? { case: verifyTarget.case, trace: verifyTarget.trace } : undefined,
                  { answers: withAnswers, timestamp: withStamp },
                );
              })(),
            )
          }
        >
          Save evidence bundle (ZIP)
        </button>
                <div className="export-options">
        <label
          className="export-check"
          title="Adds to the evidence bundle the answers the data sources sent for the main route's transactions, byte for byte, each named by the SHA-256 its request lists. Held in memory for the newest four traces of this run only; an answer holding a key is never included"
          onClick={(e) => e.stopPropagation()}
        >
          <input type="checkbox" checked={withAnswers} onChange={(e) => setWithAnswers(e.target.checked)} />
          Bundle: add the answers as received
        </label>
        <label
          className="export-check"
          title="Anchors the bundle's fingerprint in Bitcoin through the public OpenTimestamps calendars (a.pool and b.pool.opentimestamps.org): one hash of 32 bytes is sent when you save, the fingerprint hashed with random bytes first, nothing else. The proof is pending for a few hours; the bundle says how to complete and check it"
          onClick={(e) => e.stopPropagation()}
        >
          <input type="checkbox" checked={withStamp} onChange={(e) => setWithStamp(e.target.checked)} />
          Bundle: add a timestamp (sends one hash)
        </label>
                </div>
              </div>
              <div className="export-group" role="group" aria-labelledby={`${exportId}-picture`}>
                <span className="export-head" id={`${exportId}-picture`}>
                  Picture
                </span>
        <button
          type="button"
          className="btn"
          onClick={() => {
            const png = controls.current?.png() ?? "";
            const note = `Drawn: ${display.shown} of ${display.total} ${account ? "points (addresses, one per asset, and swaps)" : "addresses"}${display.hidden > 0 ? `; ${display.hidden} with flows under ${(hideBp / 100).toFixed(hideBp % 100 ? 1 : 0)}% of the traced amount hidden` : ""}${display.groups.size > 0 ? "; smaller branches grouped and runs of addresses collapsed" : ""}. ${linesNote}${fl.parts.length > 0 ? ` Dotted lines and points with a number by the name: ${fl.parts.length === 1 ? "a trace" : `${fl.parts.length} traces`} you followed on from its points, each its own result (in the PDF report, not in the CSV and JSON exports).` : ""} Every lead is in the CSV and JSON exports.`;
            exporting(exportPng(trace, png, note));
          }}
        >
          Save graph (PNG)
        </button>
                <div className="export-options">
        <button
          type="button"
          className="btn"
          data-act="your-pictures"
          title="The pictures you took of this trace's views (Snip), in the order the reports print them: put them in another order, leave one out, crop or remove one"
          onClick={() => setPicturesOpen(true)}
        >
          Your pictures ({formatInt(pictures.list.length)})…
        </button>
                </div>
              </div>
            </div>
          </details>
          {snip && (
            <SnipSheet
              draft={snip}
              where={pictures.where}
              onKeep={keepSnip}
              onClose={() => setSnip(null)}
              opener={snipButton.current}
            />
          )}
          {picturesOpen && (
            <BoardPictures
              source={pictures}
              trace={trace}
              followed={fl.parts.map((f) => ({ n: f.n, trace: f.trace }))}
              onClose={() => setPicturesOpen(false)}
              opener={exportRef.current?.querySelector("summary") ?? null}
            />
          )}
          {aboutOpen && (
            <AboutSheet
              initial={about ?? EMPTY_ABOUT}
              inCase={!!aboutCase}
              save={keepAbout}
              onClose={() => setAboutOpen(false)}
              opener={exportRef.current?.querySelector("summary") ?? null}
            />
          )}
        </div>
        {partial.length > 0 && (
          <div className="partial-banner" role="alert">
            {partial.map((t) => (
              <p key={t}>{t}</p>
            ))}
          </div>
        )}
        {view === "graph" && (countsNote || fitNote) && (
          // One line above the canvas, never over it (ADR-0082): what the opening view shows, then
          // what the graph leaves out; closed for this board with its ×.
          <div className="view-note" role="status">
            <p>
              {fitNote && (
                <span className="fit-note">
                  {openFit === "main" ? "The start and the main route" : "The end of the main route and the part before it"}, at a size to read.{" "}
                  <button type="button" className="linklike" onClick={() => controls.current?.fit()}>
                    Show the whole graph
                  </button>
                  {countsNote && ". "}
                </span>
              )}
              {countsNote && (
                <>
              Showing {formatInt(display.shown)} of {formatInt(display.total)} {account ? "points" : "addresses"}
              {inGroups > 0 && ` (${formatInt(inGroups)} more in groups and runs, which open on click)`}
              {display.hidden > 0 && `; ${formatInt(display.hidden)} with smaller flows hidden (slider below)`}
              {display.unlinked > 0 && `; ${formatInt(display.unlinked)} not linked to the start`}
              {display.leftOut > 0 && `; ${formatInt(display.leftOut)} hidden by you`}.
              {inGroups === 0 && display.groups.size > 0 && " Groups and runs open on click."} Every lead is listed with the results.
                </>
              )}
            </p>
            {countsNote && display.hidden > 0 && (
              <button type="button" className="btn small" onClick={() => setSliderBp(0)} title="Draw every address, with no flow hidden (a large graph takes a moment)">
                Show all
              </button>
            )}
            <button type="button" className="note-close" aria-label="Close this note" onClick={() => setNoteClosed(true)}>
              <span aria-hidden="true">×</span>
            </button>
          </div>
        )}
        <div className="canvas-stage">
          {/* The graph stays in place behind the route table (hidden, not removed), so its
              layout, zoom and selection are as they were on coming back to it. */}
          <div
            className="graph-layer"
            role="tabpanel"
            id={`${tabs}-graph-panel`}
            aria-labelledby={`${tabs}-graph`}
            aria-hidden={view !== "graph"}
            data-off={view !== "graph" ? "" : undefined}
          >
            {/* Its code failing to load shows here, the other tabs stay usable. */}
            <ErrorBoundary>
              <Suspense fallback={<p className="scene-loading" role="status">Opening the graph…</p>}>
                <GraphCanvas
                  display={display}
                  path={path}
                  focusId={focusId}
                  viewTarget={viewTarget}
                  selected={graphSelection}
                  onSelect={onPick}
                  controls={controls}
                  busy={busy}
                  onOpen={expand}
                  camera={initial.camera}
                  onCamera={onCamera}
                  pins={initial.pins}
                  onPins={setPins}
                  minimap={layout.minimap}
                  onDragNode={caseCtx ? onDragNode : undefined}
                  onFit={setOpenFit}
                  onMenu={(id, at) => openMenu({ id, at, in: "graph" })}
                  marks={drawnMarks}
                />
              </Suspense>
            </ErrorBoundary>
            <Legend trace={bt} />
          </div>
          {view === "story" && (
            <div className="route-layer story-layer" role="tabpanel" id={`${tabs}-story-panel`} aria-labelledby={`${tabs}-story`} tabIndex={-1}>
              <StoryView trace={trace} lead={firstLead} onChooseLead={selectLead} onShowRoute={() => showView("route")} />
            </div>
          )}
          {view === "river" && (
            <div className="route-layer river-layer" role="tabpanel" id={`${tabs}-river-panel`} aria-labelledby={`${tabs}-river`} tabIndex={-1}>
              <RiverView trace={trace} lead={firstLead} onChooseLead={selectLead} />
            </div>
          )}
          {view === "space" && (
            <div className="route-layer space-layer" role="tabpanel" id={`${tabs}-space-panel`} aria-labelledby={`${tabs}-space`} tabIndex={-1}>
              <ErrorBoundary>
                <Suspense fallback={<p className="scene-loading" role="status">Opening the 3D view…</p>}>
                  <Scene3D
                    trace={bt}
                    lead={selectedLead}
                    path={shownPath}
                    selected={selection?.type === "node" ? selection.id : null}
                    onSelect={(id) => onPick(id === null ? null : { type: "node", id })}
                    onChooseLead={selectLead}
                    hidden={out}
                    marks={ws.marks}
                    onMenu={(id, at) => openMenu({ id, at, in: "space" })}
                    flyTo={flyTo}
                    snapRef={sceneSnap}
                  />
                </Suspense>
              </ErrorBoundary>
            </div>
          )}
          {view === "timeline" && (
            <div className="route-layer timeline-layer" role="tabpanel" id={`${tabs}-timeline-panel`} aria-labelledby={`${tabs}-timeline`} tabIndex={-1}>
              <TimelineView
                trace={trace}
                lead={firstLead}
                selected={selectedEdges}
                onSelect={selectEdge}
              />
            </div>
          )}
          {view === "route" && (
            <div className="route-layer" role="tabpanel" id={`${tabs}-route-panel`} aria-labelledby={`${tabs}-route`}>
              {/* The route's own heading is an h3: with the form folded nothing else stands above it (audit A11Y-17). */}
              <h2 className="sr-only">Route</h2>
              <RouteView
                trace={trace}
                lead={firstLead}
                selected={selectedEdges}
                onSelect={selectEdge}
                onChooseLead={selectLead}
              />
            </div>
          )}
          <FindingsTray />
        </div>
        <div className="canvas-tools" role="toolbar" aria-label="Graph tools" hidden={view !== "graph"}>
          <label title="Hide flows smaller than this share of the traced amount">
            Hide flows under {(sliderBp / 100).toFixed(sliderBp % 100 ? 1 : 0)}%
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
          <label title="Group many small branches and collapse long runs of plain addresses">
            <input
              type="checkbox"
              checked={simplifyBox}
              onChange={(e) => {
                const on = e.target.checked;
                setSimplifyBox(on);
                heavy(() => setSimplify(on));
              }}
            />
            Group small branches
          </label>
          {view === "graph" && findForm}
          <label title="A small map of the whole graph in its corner, with a frame where the view is: click or drag it to move the view. It shows while part of the graph is out of view.">
            <input type="checkbox" checked={layout.minimap} onChange={(e) => setLayout({ minimap: e.target.checked })} />
            Overview
          </label>
          <button type="button" className="btn subtle" onClick={goToStart} title="Show where the trace starts">
            Start
          </button>
          <button type="button" className="btn subtle" onClick={() => controls.current?.fit()}>
            Fit
          </button>
          <button
            type="button"
            className="btn subtle"
            title="Undo any nodes you dragged and lay the graph out again"
            onClick={() => controls.current?.relayout()}
          >
            Reset layout
          </button>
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
        </div>
        {under && (
          <>
            <Splitter
              orientation="horizontal"
              label="Height of the view under the graph"
              valueText={`${layout.underSize} percent of the board`}
              value={layout.underSize}
              min={UNDER_MIN}
              max={UNDER_MAX}
              step={UNDER_STEP}
              grow="ArrowUp"
              shrink="ArrowDown"
              controls={underId}
              fromDrag={(start, _dx, dy) => clampUnder(start - (dy / Math.max(1, wrapRef.current?.getBoundingClientRect().height ?? 1)) * 100)}
              onLive={(v) => boardRef.current?.style.setProperty("--under", `${v}%`)}
              onChange={(v) => setLayout({ underSize: clampUnder(v) })}
              onEnter={() => setLayout({ underSize: UNDER_DEFAULT })}
            />
            <section id={underId} className="under-pane" aria-labelledby={`${underId}-h`}>
              <h2 className="sr-only" id={`${underId}-h`}>
                {under === "route" ? "Route table under the graph" : "Timeline under the graph"}
              </h2>
              {under === "route" ? (
                <RouteView trace={trace} lead={firstLead} selected={selectedEdges} onSelect={selectEdge} />
              ) : (
                <TimelineView trace={trace} lead={firstLead} selected={selectedEdges} onSelect={selectEdge} compact />
              )}
            </section>
          </>
        )}
        {view === "graph" && display.elements.length === 0 && (
          <div className="canvas-empty" role="status">
            <p>
              Nothing to draw at this setting: every flow is smaller than the “Hide flows under” share. Move the slider left to
              show them.
            </p>
          </div>
        )}
      </div>

      <div className="board-rail">
        <SideToggle
          hidden={sideHidden}
          controls={sideId}
          what={waiting}
          held={mustShow}
          onToggle={() => setLayout({ sideHidden: !layout.sideHidden })}
        />
        {!sideHidden && (
          <Splitter
            orientation="vertical"
            label="Width of the results panel"
            valueText={`${formatInt(sideNow)} pixels${layout.side === null ? " (the default)" : ""}`}
            value={sideNow}
            min={SIDE_MIN}
            max={SIDE_MAX}
            step={SIDE_STEP}
            grow="ArrowLeft"
            shrink="ArrowRight"
            controls={sideId}
            current={() => Math.round(sideRef.current?.getBoundingClientRect().width ?? sideNow)}
            fromDrag={(start, dx) => clampSide(start - dx, boardRef.current?.clientWidth)}
            onLive={(v) => boardRef.current?.style.setProperty("--side", `${v}px`)}
            onChange={(v) => setLayout({ side: clampSide(v, boardRef.current?.clientWidth) })}
            // Enter or a double click: back to the default width.
            onEnter={() => setLayout({ side: null })}
          />
        )}
      </div>

      <aside id={sideId} ref={sideRef} className={`side${detailsFull ? " details-full" : ""}`} aria-label="Results">
        {/* The selection's details and the list scroll separately: nothing is drawn under
            the details, and the details can take the whole panel. */}
        <div className="side-details" id={`${sideId}-details`} ref={detailsRef}>
          <button
            type="button"
            className="linklike small details-size"
            onClick={() => setDetailsFull((f) => !f)}
          >
            {detailsFull ? "Show the list of leads again" : "Details at full height"}
          </button>
          {detailsOf && detailsOf.n > 1 && (
            <p className="small followed-line">
              In trace {detailsOf.n}, followed on by you from {fl.list.find((f) => f.n === detailsOf.n)?.from ?? "a point"}: its own result, apart from the first
              trace's.
            </p>
          )}
          <SavedTraceContext.Provider value={detailsOf && detailsOf.n > 1 ? null : savedCtx}>
          <DetailsPanel
            trace={detailsOf?.t ?? trace}
            display={detailsOf && detailsOf.n > 1 ? null : display}
            onExpand={expand}
            selection={detailsOf ? detailsOf.selection : detailsShown ? selection : null}
            selectedLead={detailsOf ? detailsOf.lead : selection || !detailsShown ? null : firstLead}
            onShowRoute={view === "graph" && !(detailsOf && detailsOf.n > 1) ? () => showView("route") : undefined}
            marks={detailsOf && detailsOf.n > 1 ? marksOf(detailsOf.n) : ws.marks}
            onUnmark={(id) => change({ kind: "mark", id: toBoard(detailsOf?.n ?? 1, id), colour: null })}
            follow={followHooks(detailsOf?.n ?? 1)}
            onClose={() => {
              setSelection(null);
              setSelectedLead(null);
              setDetailsFull(false);
              setPicked(false);
              // Keep keyboard users in place: back to the graph (or the route table).
              document.querySelector<HTMLElement>(view === "route" ? ".route-scroll" : view === "story" ? ".story-layer" : view === "river" ? ".river-layer" : view === "timeline" ? ".timeline-layer" : view === "space" ? ".scene-canvas" : ".canvas")?.focus();
            }}
          />
          </SavedTraceContext.Provider>
        </div>
        <Splitter
          orientation="horizontal"
          label="How much of the results panel the details take"
          valueText={`At most ${layout.details} percent of the panel`}
          value={layout.details}
          min={DETAILS_MIN}
          max={DETAILS_MAX}
          step={DETAILS_STEP}
          grow="ArrowDown"
          shrink="ArrowUp"
          controls={`${sideId}-details`}
          // From the share the details take now: they are often shorter than the most they may take.
          current={() => {
            const all = sideRef.current?.getBoundingClientRect().height ?? 0;
            const taken = detailsRef.current?.getBoundingClientRect().height ?? 0;
            return all > 0 && taken > 0 ? clampDetails((taken / all) * 100) : layout.details;
          }}
          fromDrag={(start, _dx, dy) => clampDetails(start + (dy / Math.max(1, sideRef.current?.getBoundingClientRect().height ?? 1)) * 100)}
          onLive={(v) => boardRef.current?.style.setProperty("--details", `${v}%`)}
          onChange={(v) => setLayout({ details: clampDetails(v) })}
          onEnter={() => setLayout({ details: DETAILS_DEFAULT })}
        />
        <div className="side-scroll" tabIndex={-1}>
          {header}
          {/* Keeping the result comes first, above the list (review 4: "Save to case" was under
              every lead). The other formats are in the Export menu. */}
          <div className="actions keep-actions">
            {save && <SaveToCase save={save} />}
            <button type="button" className="btn" title={PDF_TITLE} onClick={savePdf}>
              Save report (PDF)
            </button>
            {/* Review 5: the check was under every lead, found only by those told it exists. Its
                progress and result stay below the list and are scrolled to when it starts. */}
            <button
              type="button"
              className="btn"
              onClick={verify}
              data-verify-facts
              disabled={!target || !!verifying}
              title={
                target
                  ? "Check every fact this trace read (transactions, amounts, addresses, blocks, spends) against independent sources, live"
                  : "This trace has no record of the facts it read (saved before ChainTrail kept them): run it again to verify it"
              }
            >
              {verification ? "Verify facts again" : "Verify facts"}
            </button>
          </div>
          {saved && <p className="small saved-note">{saved}</p>}
          {error ? <ErrorBox error={error} /> : null}
          {partial.length > 0 && (
            <div className="partial-banner" role="note">
              {partial.map((t) => (
                <p key={t}>{t}</p>
              ))}
            </div>
          )}
          <LeadsPanel
            trace={trace}
            selectedLead={firstLead}
            onSelectLead={selectLead}
            onGoToStart={goToStart}
            onClearLead={() => {
              setSelectedLead(null);
              setSelection(null);
            }}
            onLowerMinimum={trace.minAmount <= 1n ? undefined : onLowerMinimum}
          />
          {/* The traces followed on from its points (ADR-0074), each its own result. */}
          {fl.list.map((f) => (
            <FollowedSection
              key={f.n}
              entry={f}
              offset={board.offsets.get(f.n)}
              selectedLead={selectedLead}
              onSelectLead={selectLead}
              onClearLead={() => {
                setSelectedLead(null);
                setSelection(null);
              }}
              onGoToStart={() => goToPoint(f.at)}
              onClose={() => closeFollow(f.n)}
              onAgain={() => fl.again(f.n)}
              onChecked={(v) => fl.checked(f.n, v)}
            />
          ))}
          <div className="callout">
            <Glossed
              text="Leads are leads, not proof. Anything inferred or taken from a label is marked as such; check it before acting on it."
              terms={["lead", "inference", "label"]}
            />
          </div>
          {verifying && (
            <div className="verify-progress small" ref={verifyRef}>
              <span>
                Checking every fact this trace read against independent sources
                {verifying.progress ? `: ${verifyProgressText(verifying.progress)}` : "…"}
                {verifying.left ? `; ${verifying.left}` : ""} ({verifyPace(trace.chain)})
              </span>
              <button type="button" className="btn small" onClick={verifying.stop}>
                Stop
              </button>
            </div>
          )}
          <ErrorBox error={verifyError} />
          {verification && !verifying && <VerifyPanel v={verification} />}
          <p className="sr-only sr-fixed" role="status">
            {said}
          </p>
          <DataRecord view={trace.source.view} />
        </div>
      </aside>
    </div>
  );
}

