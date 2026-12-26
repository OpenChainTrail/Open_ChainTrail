// The parts of "Find and filter" and of several points at once that the board always has (ADR-0146):
// the tabs over the results panel, the bar of points chosen on the graph, and what can be done with
// several of them. The list itself (ends.tsx) is loaded when it is first opened.

import { useState } from "react";
import { formatInt, plural } from "../../lib/format";
import { MARK_COLOURS, MARK_WORDS, WORKSPACE_MAX_IDS } from "../../lib/workspace";
import type { EndsBoard, Several } from "./several";

/** The two tabs over the results panel. */
export function SideTabs({ board, sideId }: { board: EndsBoard; sideId: string }) {
  const tabs = [
    ["results", "Results"],
    ["find", "Find and filter"],
  ] as const;
  return (
    <div
      className="side-tabs"
      role="tablist"
      aria-label="Results panel"
      onKeyDown={(e) => {
        if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
        e.preventDefault();
        const to = board.tab === "find" ? "results" : "find";
        board.show(to);
        document.getElementById(`${sideId}-tab-${to}`)?.focus();
      }}
    >
      {tabs.map(([key, name]) => (
        <button key={key} id={`${sideId}-tab-${key}`} type="button" role="tab" aria-selected={board.tab === key} tabIndex={board.tab === key ? 0 : -1} onClick={() => board.show(key)}>
          {name}
        </button>
      ))}
    </div>
  );
}

/** What can be done with several points at once. */
export function SeveralActions({ ids, several, from }: { ids: readonly string[]; several: Several; from: "list" | "graph" }) {
  const [marking, setMarking] = useState(false);
  const none = ids.length === 0;
  const many = ids.length > WORKSPACE_MAX_IDS;
  const why = many ? `At most ${formatInt(WORKSPACE_MAX_IDS)} points at once` : undefined;
  const off = none || many;
  return (
    <>
      <button type="button" className="btn small" disabled={off} title={why ?? "Draw these routes and nothing else, until you show everything again"} onClick={() => several.only(ids, from)}>
        {from === "list" ? "Show only these routes" : "Show only these"}
      </button>
      <button type="button" className="btn small" disabled={off} title={why ?? "Leave them out of the drawing; the amount is written where it left. The results still count them"} onClick={() => several.hide(ids)}>
        Hide
      </button>
      <button type="button" className="btn small" disabled={off || ids.length < 2} title={why ?? "Draw them as one point that opens again on click"} onClick={() => several.gather(ids)}>
        Gather into one
      </button>
      <button type="button" className="btn small" disabled={off} aria-expanded={marking && !off} title={why ?? "Ring them in a colour of your own: a note, never a label"} onClick={() => setMarking((m) => !m)}>
        Mark
      </button>
      {marking && !off && (
        <span className="several-marks" role="group" aria-label="Mark them">
          {MARK_COLOURS.map((c) => (
            <button
              key={c}
              type="button"
              className="btn small"
              onClick={() => {
                several.mark(ids, c);
                setMarking(false);
              }}
            >
              <span className={`mark-dot mark-${c}`} aria-hidden="true" /> {MARK_WORDS[c]}
            </button>
          ))}
          <button
            type="button"
            className="btn small"
            onClick={() => {
              several.mark(ids, null);
              setMarking(false);
            }}
          >
            No mark
          </button>
        </span>
      )}
    </>
  );
}

/** Over the foot of the graph while several of its points are chosen, or while they are being chosen. */
export function SeveralBar({ several }: { several: Several }) {
  const { chosen, ids, choosing } = several;
  if (chosen.length === 0 && !choosing) return null;
  return (
    <div className="several-bar" role="group" aria-label="Several points">
      <span role="status">{chosen.length === 0 ? "Drag a box round points, or click them one by one." : `${plural(ids.length, "point")} selected`}</span>
      {chosen.length > 0 && <SeveralActions ids={ids} several={several} from="graph" />}
      <button type="button" className="btn small subtle" onClick={several.done}>
        {chosen.length === 0 ? "Done" : "Clear"}
      </button>
    </div>
  );
}
