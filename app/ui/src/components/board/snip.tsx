// Snips on the board (ADR-0075): a picture of the tab in view with the record its caption is
// written from (`useSnip`: taken by the Snip button or Ctrl+Shift+S, kept or discarded on its
// sheet), and the Snip button with what it last said beside it (`SnipButton`).

import { type RefObject, useId, useRef, useState } from "react";
import type { PictureCrop } from "../../api/types";
import { DEMO_TITLE, isDemo } from "../../lib/demo";
import type { BoardView } from "../../lib/boardView";
import { leadOrigin } from "../../lib/join";
import type { Trace } from "../../lib/model";
import { MAX_POINTS, type NewPicture, snipShows } from "../../lib/snips";
import { croppedPng } from "../../lib/svgPicture";
import type { PictureSource } from "../../lib/pictureSource";
import type { Follows } from "../Follows";
import type { GraphControls } from "../GraphCanvas";
import type { SceneSnap } from "../Scene3D";
import type { SnipDraft } from "../SnipSheet";
import { captureView, snipUnavailable } from "../Snips";

export function useSnip({
  view,
  notDrawn,
  tabs,
  controls,
  trace,
  fl,
  selectedLead,
  firstLead,
  out,
  savedTrace,
  pictures,
}: {
  view: BoardView;
  /** The tab has not drawn its picture (a trace too small for it). */
  notDrawn: boolean;
  /** The tabs' id: each tab's panel is `${tabs}-${view}-panel`. */
  tabs: string;
  controls: RefObject<GraphControls | null>;
  trace: Trace;
  fl: Follows;
  selectedLead: number | null;
  /** The chosen lead as this trace's own views know it. */
  firstLead: number | null;
  /** The points the workspace leaves out. */
  out: ReadonlySet<string>;
  savedTrace: string | null;
  pictures: PictureSource;
}) {
  const board = fl.board;
  const bt = board.trace;
  const sceneSnap = useRef<SceneSnap | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const [draft, setDraft] = useState<(SnipDraft & { rec: NewPicture }) | null>(null);
  const [note, setNote] = useState("");
  // A snip of the tab in view (ADR-0075): the picture, and the record its caption is written from.
  const take = async () => {
    setNote("");
    const got = await captureView({ view, graph: controls.current, scene: sceneSnap.current, panel: document.getElementById(`${tabs}-${view}-panel`) });
    if (typeof got === "string") {
      setNote(got);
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
    const shows = `${isDemo() ? DEMO_TITLE : ""}${snipShows({ view, trace: of, lead, follow, hidden })}`;
    setDraft({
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
  const keep = async (words: string, crop: PictureCrop | null): Promise<string | null> => {
    if (!draft) return null;
    let data = draft.png;
    if (crop) {
      const part = await croppedPng(draft.png, "png", crop).catch(() => null);
      if (!part) return "The part could not be cut from the picture.";
      data = part.png;
    }
    const problem = await pictures.add({ ...draft.rec, words: words.trim() }, data);
    if (!problem)
      setNote(`Picture kept (${pictures.list.length + 1} of this trace). The reports place it by what it shows; Export ▸ “Your pictures” lists them in order.`);
    return problem;
  };
  /** The Snip button and Ctrl+Shift+S: a snip, or why this tab has none. */
  const now = () => {
    const why = snipUnavailable(view, notDrawn);
    if (why) setNote(why);
    else void take();
  };
  return { sceneSnap, button, draft, discard: () => setDraft(null), note, now, keep };
}

export type BoardSnip = ReturnType<typeof useSnip>;

/** Said beside the greyed Snip on a tab that has no picture to take. */
export const SNIP_WHY_SHORT = "Snip takes a picture on the other tabs";

export function SnipButton({ snip, view, notDrawn }: { snip: BoardSnip; view: BoardView; notDrawn: boolean }) {
  const why = snipUnavailable(view, notDrawn);
  const whyId = useId();
  // The Story is words, with no picture to take: no button there, only the answer to its shortcut.
  if (view === "story")
    return snip.note ? (
      <span className="snip-note small" role="status">
        {snip.note}
      </span>
    ) : null;
  return (
    <>
      <button
        type="button"
        ref={snip.button}
        className="btn snip-btn"
        data-act="snip"
        aria-disabled={why ? true : undefined}
        aria-describedby={why && snip.note !== why ? whyId : undefined}
        title={why ?? "Take a picture of this view as it is now, for the reports (Ctrl+Shift+S, ⌘⇧S on a Mac)"}
        onClick={() => snip.now()}
      >
        Snip
      </button>
      {/* Why it is greyed, in sight and read with the button: a hover title alone reaches neither
          a keyboard nor a touch screen. A press gives the whole reason in the line after it. */}
      {why && snip.note !== why && (
        <span className="snip-why small" id={whyId} data-snip-why>
          {notDrawn ? "Nothing drawn yet" : SNIP_WHY_SHORT}
          <span className="sr-only"> {why}</span>
        </span>
      )}
      {snip.note && (!why || snip.note === why) && (
        <span className="snip-note small" role="status">
          {snip.note}
        </span>
      )}
    </>
  );
}
