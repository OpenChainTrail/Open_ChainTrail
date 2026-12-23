// What the investigator had on screen for a trace (`ViewState`), kept in its history entry for
// Back, Forward and a reload; where a board opens (`openingState`: what was kept, or the lead the
// answer starts from); and keeping it there as it changes (`useKeepViewState`).

import { useEffect, useRef } from "react";
import { type BoardView, loadBoardView, openingView, parseBoardView } from "../../lib/boardView";
import { type Camera, parseCamera } from "../../lib/camera";
import type { FollowKept } from "../Follows";
import { defaultMinShareBp, opensOnMainRoute } from "../../lib/graph";
import { SMALL_GRAPH_NODES } from "../../lib/graphFit";
import { originOf } from "../../lib/join";
import { loadLevel } from "../../lib/level";
import type { Trace } from "../../lib/model";
import { answerLead } from "../../lib/story";
import { EMPTY_WORKSPACE, type Pins, type Workspace, isEmptyWorkspace, parsePins, parseWorkspace } from "../../lib/workspace";

/** What the investigator had on screen for a trace, kept in its history entry. */
export interface ViewState {
  lead: number | null;
  hideBp: number;
  simplify: boolean;
  /** Only the main route drawn point by point (ADR-0116); absent when every route is. */
  mainOnly?: boolean;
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

export function savedViewState(): ViewState | null {
  return (history.state as { ui?: ViewState } | null)?.ui ?? null;
}

/** Where a board opens. */
export interface Opening {
  hideBp: number;
  simplify: boolean;
  mainOnly: boolean;
  expanded: Set<string>;
  lead: number | null;
  view: BoardView;
  camera: Camera | null;
  details: boolean;
  ws: Workspace;
  pins: Pins | null;
}

/** Where a board opens: what was on screen for this trace before, if anything; a link to a lead
 * (`focusLead`) opens on that lead whatever was there. */
export function openingState(trace: Trace, restore: ViewState | null, focusLead: number | null | undefined): Opening {
  const opened = keptOrFresh(trace, restore);
  if (focusLead !== null && focusLead !== undefined && focusLead < trace.leads.length) {
    // A link to a lead opens on that lead, not where the graph was left, with its details.
    opened.lead = focusLead;
    opened.camera = null;
    opened.details = true;
  }
  return opened;
}

function keptOrFresh(trace: Trace, restore: ViewState | null): Opening {
  if (restore)
    return {
      hideBp: restore.hideBp,
      simplify: restore.simplify,
      mainOnly: restore.mainOnly === true,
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
  // Too many points to be read at once: on the main route alone, every flow in what is gathered beside it.
  const mainOnly = opensOnMainRoute(trace, SMALL_GRAPH_NODES);
  return {
    hideBp: mainOnly ? 0 : defaultMinShareBp(trace),
    simplify: true,
    mainOnly,
    expanded: new Set<string>(),
    lead: first >= 0 ? first : trace.leads.length > 0 ? 0 : null,
    // The story at the Standard level; at Advanced the view chosen last, else the graph (ADR-0068).
    view: openingView(loadLevel(), loadBoardView()),
    camera: null,
    details: false,
    ws: EMPTY_WORKSPACE,
    pins: null,
  };
}

/** What is on screen now, as `useKeepViewState` keeps it. */
export interface OnScreen {
  lead: number | null;
  hideBp: number;
  simplify: boolean;
  mainOnly: boolean;
  expanded: ReadonlySet<string>;
  view: BoardView;
  camera: Camera | null;
  picked: boolean;
  ws: Workspace;
  pins: Pins | null;
  follows: readonly FollowKept[];
}

/** Keeps what is on screen in this trace's history entry, for Back and Forward, once it has
 * settled, or at once where the page is left or loaded again before that; `onViewState` is told it too (a saved trace keeps it as the case's workspace). */
export function useKeepViewState(s: OnScreen, onViewState: ((s: ViewState) => void) | undefined) {
  const onViewStateRef = useRef(onViewState);
  onViewStateRef.current = onViewState;
  const { lead, hideBp, simplify, mainOnly, expanded, view, camera, picked, ws, pins, follows } = s;
  useEffect(() => {
    let t: ReturnType<typeof setTimeout> | undefined;
    // The entry it is for: a link to another trace pressed just before is an entry of its own.
    const entry = window.location.href;
    const keep = () => {
      clearTimeout(t);
      const ui: ViewState = {
        lead,
        hideBp,
        simplify,
        ...(mainOnly ? { mainOnly } : {}),
        expanded: [...expanded],
        view,
        ...(camera ? { camera } : {}),
        ...(picked ? { details: true } : {}),
        ...(isEmptyWorkspace(ws) ? {} : { ws }),
        ...(pins && Object.keys(pins).length > 0 ? { pins } : {}),
        ...(follows.length > 0 ? { follows: [...follows] } : {}),
      };
      history.replaceState({ ...((history.state as object | null) ?? {}), ui }, "", window.location.href);
      onViewStateRef.current?.(ui);
    };
    t = setTimeout(keep, 300);
    // Not `pagehide`: a history entry changed then is not kept.
    const leaving = () => {
      if (window.location.href === entry) keep();
    };
    window.addEventListener("beforeunload", leaving);
    return () => {
      clearTimeout(t);
      window.removeEventListener("beforeunload", leaving);
    };
  }, [lead, hideBp, simplify, mainOnly, expanded, view, camera, picked, ws, pins, follows]);
}
