// Snips on a trace's board (ADR-0075): where the board's pictures are kept, taking a picture of
// the tab in view, and the board's own picture tray ("Your pictures…" in the Export menu).

import { useEffect, useMemo, useState } from "react";
import type { BoardView } from "../lib/boardView";
import type { Trace } from "../lib/model";
import { type PictureSource, caseSource, heldSource } from "../lib/pictureSource";
import { routeLeads } from "../lib/reportSections";
import { type TrayPart, byTrace, onHeldChange, pictureHeader, traceKey, trayParts } from "../lib/snips";
import { canvasPng, dataUrlBytes, svgPng } from "../lib/svgPicture";
import type { CasePicture } from "../api/types";
import { type CaseCtx, caseChanged } from "./CaseNotes";
import type { GraphControls } from "./GraphCanvas";
import { PictureTray } from "./PictureTray";
import type { SceneSnap } from "./Scene3D";
import { FormSheet } from "./Sheet";

/** The board's pictures: the case's, for a trace saved in the case open on the page; otherwise
 * those kept in this window for this trace. */
export function useBoardPictures(trace: Trace, savedTrace: string | null, caseCtx: CaseCtx | null): PictureSource {
  const key = traceKey(trace);
  const [tick, setTick] = useState(0);
  useEffect(() => onHeldChange(() => setTick((x) => x + 1)), []);
  const file = savedTrace && caseCtx ? caseCtx.file : null;
  return useMemo(
    () => (file && savedTrace ? caseSource(file, savedTrace, caseChanged) : heldSource(key)),
    // `tick`: a picture kept in this window was added or changed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [file, savedTrace, key, tick],
  );
}

/** Why a tab has no snip, or null when it has one. `notDrawn`: the tab says its picture would add
 * nothing and has not drawn it. */
export function snipUnavailable(view: BoardView, notDrawn = false): string | null {
  if (notDrawn) return "Nothing is drawn on this tab yet: choose “Draw it anyway” first, or take a picture of the Graph.";
  return view === "story" ? "The Story is words: they are in the report word for word already. Take a picture of the Graph, Route map, River, 3D or Timeline." : null;
}

/** What a snip took: the picture and the points in view (by the board's ids). */
export interface Taken {
  png: Uint8Array;
  width: number;
  height: number;
  points: string[];
}

/** Takes a picture of the tab in view as it is now; a reason in words when there is none. */
export async function captureView(o: {
  view: BoardView;
  graph: GraphControls | null;
  scene: SceneSnap | null;
  panel: HTMLElement | null;
}): Promise<Taken | string> {
  const none = snipUnavailable(o.view);
  if (none) return none;
  try {
    if (o.view === "graph") {
      const s = o.graph?.snap();
      if (!s?.png) return "The graph is not drawn yet.";
      const png = dataUrlBytes(s.png);
      const head = pictureHeader(png);
      if (!head) return "The graph's picture could not be made.";
      return { png, width: head.width, height: head.height, points: s.points };
    }
    if (o.view === "space") {
      const s = o.scene?.();
      if (!s) return "The 3D view cannot be drawn on this computer, so it has no picture to take.";
      const made = await canvasPng(s.canvas);
      return made ? { ...made, points: s.points } : "The 3D view's picture could not be made.";
    }
    const svg = o.panel?.querySelector<SVGSVGElement>("svg.river-svg, svg.timeline-svg, svg.transit-svg");
    if (!svg) return o.view === "route" ? "This trace's Route tab has no map to take a picture of: its table is in the report word for word." : "Nothing is drawn here to take a picture of.";
    const made = await svgPng(svg);
    return made ? { ...made, points: [] } : "The picture could not be made.";
  } catch (e) {
    return e instanceof Error ? e.message : String(e);
  }
}

/** The board's pictures in report order: the first trace's parts, then each followed trace's. */
export function boardTrayParts(list: readonly CasePicture[], trace: Trace, followed: { n: number; trace: Trace }[]): TrayPart<CasePicture>[] {
  const split = byTrace(list, new Set(followed.map((f) => f.n)));
  const out = trayParts(split.first, trace, routeLeads(trace));
  for (const f of followed) {
    const ps = split.followed.get(f.n) ?? [];
    for (const part of trayParts(ps, f.trace, routeLeads(f.trace))) out.push({ ...part, key: `t${f.n}:${part.key}`, title: `Trace ${f.n}, followed on by you: ${part.title.charAt(0).toLowerCase()}${part.title.slice(1)}` });
  }
  return out;
}

export function BoardPictures({
  source,
  trace,
  followed,
  onClose,
  opener,
}: {
  source: PictureSource;
  trace: Trace;
  followed: { n: number; trace: Trace }[];
  onClose: () => void;
  opener: HTMLElement | null;
}) {
  const parts = boardTrayParts(source.list, trace, followed);
  return (
    <FormSheet title="Your pictures of this trace" onClose={onClose} opener={opener} className="pictures-sheet">
      <p className="small muted">
        In the order the reports print them, each where it belongs by what it shows. {source.inCase ? "Kept in this case." : "Kept until OpenChainTrail closes; save the trace to a case to keep them with it."} To take one, choose
        a tab and press Snip (Ctrl+Shift+S, ⌘⇧S on a Mac).
      </p>
      <PictureTray source={source} parts={parts} empty="No pictures yet." />
    </FormSheet>
  );
}
