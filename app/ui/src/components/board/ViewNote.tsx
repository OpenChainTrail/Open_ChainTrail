// The line above the graph, never over it (ADR-0082): what the opening view shows (the start and
// the main route at a size to read, with "Show the whole graph"), then what the graph leaves out
// (flows hidden under the slider's share, groups and runs, points not linked to the start, points
// hidden by the investigator), and, at a size too small for captions, how to read one (ADR-0089);
// closed for this board with its ×. Nothing while there is nothing to say.

import { formatInt } from "../../lib/format";
import type { Display } from "../../lib/graph";
import { SMALL_GRAPH_NODES } from "../../lib/graphFit";
import type { OpeningFit } from "../GraphCanvas";

export function ViewNote({
  display,
  openFit,
  captions = true,
  account,
  beside = null,
  chosen = false,
  onFit,
  onEveryRoute,
  onShowAll,
  onUngroup,
  onClose,
}: {
  display: Display;
  /** What the graph's opening view shows (null once anything else moved it). */
  openFit: OpeningFit | null;
  /** Captions are drawn: false while the view is too small for them (ADR-0089). */
  captions?: boolean;
  /** An Ethereum, rollup or Tron trace: its graph has points, not addresses. */
  account: boolean;
  /** The drawn route's own share, where a group of ends beside it holds more: the picture must not
   * read as if most of the money went that way. */
  beside?: string | null;
  /** Routes the person ticked or chose are drawn too (ADR-0146). */
  chosen?: boolean;
  /** Show the whole graph. */
  onFit: () => void;
  /** Draw every route, not the main one alone (ADR-0116). */
  onEveryRoute: () => void;
  /** Draw every flow, with none hidden under the slider's share. */
  onShowAll: () => void;
  /** Draw every point one by one, none gathered. */
  onUngroup: () => void;
  onClose: () => void;
}) {
  const countsNote = display.mainOnly || display.hidden > 0 || display.unlinked > 0 || display.groups.size > 0 || display.leftOut > 0;
  const fitNote = openFit === "main" || openFit === "end";
  const smallNote = !captions && !fitNote;
  if (!countsNote && !fitNote && !smallNote) return null;
  const inGroups = display.total - display.shown - display.hidden - display.unlinked;
  return (
    <div className="view-note" role="status">
      <p>
        {fitNote && (
          <span className="fit-note">
            {openFit === "main" ? "The start and the main route" : "The end of the main route"}.{" "}
            <button type="button" className="linklike" onClick={onFit}>
              Show the whole graph
            </button>
            {countsNote && ". "}
          </span>
        )}
        {smallNote && (
          <span className="small-note">
            At this size only the main names and amounts are drawn: point at any other to read it, or zoom in.{countsNote && " "}
          </span>
        )}
        {countsNote && (
          <>
            {display.mainOnly ? (chosen ? "The routes you chose and the main one:" : beside ? `The largest single route (${beside}; a group beside it holds more):` : "The main route:") : "Showing"} {formatInt(display.shown)} of {formatInt(display.total)} {account ? "points" : "addresses"}
            {inGroups > 0 && (display.mainOnly ? ", the rest in groups that open on click" : ` (${formatInt(inGroups)} in groups that open on click)`)}
            {display.hidden > 0 && `; ${formatInt(display.hidden)} with smaller flows hidden (slider below)`}
            {display.unlinked > 0 && `; ${formatInt(display.unlinked)} not linked to the start`}
            {display.leftOut > 0 && `; ${formatInt(display.leftOut)} hidden by you`}.
            {!display.mainOnly && inGroups === 0 && display.groups.size > 0 && " Groups open on click."}
            {!display.mainOnly && " Every lead is in the results."}
          </>
        )}
      </p>
      {countsNote && display.hidden > 0 && (
        <button type="button" className="btn small" onClick={onShowAll} title="Hide no flow, however small">
          Show smaller flows
        </button>
      )}
      {display.mainOnly && (
        <button type="button" className="btn small" onClick={onEveryRoute} title="Draw every route, not only the main one (“Main route only” below brings this view back)">
          Show every route
        </button>
      )}
      {!display.mainOnly && display.total > SMALL_GRAPH_NODES && display.groups.size > 0 && display.hidden === 0 && (
        <button type="button" className="btn small" onClick={onUngroup} title="Draw each one, none in a group: a large graph then needs zooming to be read (“Group small branches” below groups them again)">
          Draw all {formatInt(display.total)}
        </button>
      )}
      <button type="button" className="note-close" aria-label="Close this note" onClick={onClose}>
        <span aria-hidden="true">×</span>
      </button>
    </div>
  );
}
