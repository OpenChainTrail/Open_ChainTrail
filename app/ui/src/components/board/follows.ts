// "Follow from here" on the board (ADR-0074): a point of the board as its own trace has it (the
// first trace's, or a followed trace's with its own id there), following the next trace from a
// lead's point, bringing a followed trace's section into view, closing one, and keeping the
// chosen lead the same lead of the same trace when a followed trace joins the board.

import { type Dispatch, type SetStateAction, useEffect, useRef } from "react";
import { isFollowRoute } from "../../lib/follow";
import { type Display, isGroupId } from "../../lib/graph";
import { joinedId, leadOrigin, originOf } from "../../lib/join";
import { type Layout, sideIsHidden } from "../../lib/layout";
import type { MLead, MNode, Trace } from "../../lib/model";
import { shortLabel } from "../../lib/names";
import type { MarkColour } from "../../lib/workspace";
import type { FollowHooks, Next } from "../DetailsPanel";
import { type Follows, closing, showFollowed } from "../Follows";
import type { Selection } from "../GraphCanvas";
import type { BoardSteps, FollowedChange } from "./steps";

/** A point of trace `n` by its id on the board. */
export const toBoard = (n: number, id: string) => (n === 1 ? id : joinedId(n, id));

export function useBoardFollows({
  trace,
  fl,
  display,
  layout,
  setLayout,
  selectedLead,
  setSelectedLead,
  selection,
  setSelection,
  setWholeRoute,
  setViewTarget,
  showList,
  steps,
}: {
  trace: Trace;
  fl: Follows;
  display: Display;
  layout: Layout;
  setLayout: (patch: Partial<Layout>) => void;
  selectedLead: number | null;
  setSelectedLead: Dispatch<SetStateAction<number | null>>;
  selection: Selection;
  setSelection: (s: Selection) => void;
  setWholeRoute: (lead: number | null) => void;
  setViewTarget: (t: { ids: string[]; joined?: boolean } | null) => void;
  /** The list of results in place of the details, where the two take turns (Advanced); says whether it changed. */
  showList: () => boolean;
  /** Following a trace and closing one are steps to undo, as a mark is. */
  steps: Pick<BoardSteps, "follow" | "unfollow">;
}) {
  const board = fl.board;
  const bt = board.trace;
  const own = (id: string): { n: number; t: Trace; id: string; node: MNode | undefined } | null => {
    const o = originOf(id);
    const t = o.n === 1 ? trace : fl.trace(o.n);
    return t ? { n: o.n, t, id: o.id, node: t.graph.nodes.find((x) => x.id === o.id) } : null;
  };
  /** Traces followed on this board since it opened: brought into view when they join (one kept
   * from before joins where the graph was left). */
  const followedNow = useRef(new Set<number>());
  /** Follows the next trace from a lead's point of the board. `leadIndex`: the lead, in the
   * point's own trace, that the next trace was worked out for; `unasked`: it starts by itself
   * (components/CarryOn.tsx), so the results panel stays as the person has it. */
  const followAt = (at: string, next: Next, leadIndex: number | null, unasked = false) => {
    if (!isFollowRoute(next.route)) return;
    const node = bt.graph.nodes.find((x) => x.id === at);
    const o = own(at);
    const offset = o && o.n > 1 ? (board.offsets.get(o.n) ?? 0) : 0;
    const lead: MLead | undefined = node?.lead ? bt.leads[leadIndex !== null ? leadIndex + offset : node.lead.index] : undefined;
    if (!node || !lead) return;
    const n = fl.follow({ at, from: shortLabel(node.label), equiv: lead.equiv.toString(), amount: lead.amount.toString() }, next.route);
    if (n === null) return;
    followedNow.current.add(n);
    steps.follow(n, unasked);
    if (unasked) return;
    // Its section, with how far it is, stands in the list: shown, whether the details had its place or the list was
    // open already: what the press started is then in view.
    showList();
    setTimeout(() => showFollowed(n), 60);
  };
  /** The section of a followed trace, in view (the results panel shown first). */
  const revealFollowed = (n: number) => {
    if (sideIsHidden(layout, window.innerWidth)) setLayout({ sideHidden: false });
    showList();
    setTimeout(() => showFollowed(n), 60);
  };
  const followHooks = (n: number): FollowHooks => ({
    here: (id) => fl.at(toBoard(n, id)),
    full: fl.full,
    start: (id, next, leadIndex) => followAt(toBoard(n, id), next, leadIndex),
    show: revealFollowed,
  });
  const takeOff = (n: number) => {
    // Its leads leave the board, and later ones move up: a chosen followed lead is let go.
    if (selectedLead !== null && selectedLead >= trace.leads.length) setSelectedLead(null);
    if (selection && originOf(selection.id).n > 1) setSelection(null);
    setWholeRoute(null);
    fl.close(n);
  };
  const closeFollow = (n: number) => {
    steps.unfollow(closing(fl.list, n));
    takeOff(n);
  };
  /** The followed traces a step undone, or done again, takes off the board and puts back. */
  const stepped = (c: FollowedChange | null) => {
    if (!c) return;
    // The latest first: one followed from another goes before it.
    for (const n of [...c.off].sort((a, b) => b - a)) if (fl.list.some((f) => f.n === n)) takeOff(n);
    if (c.back.length > 0) fl.reopen(c.back);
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
      if (ids.size > 0) setViewTarget({ ids: [...ids], joined: true });
    }
    // Only when the board changes; what it reads is of the same render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [board, trace.leads.length]);
  return { own, followAt, revealFollowed, followHooks, closeFollow, stepped };
}

/** Which trace the details are of (ADR-0074): a point, transfer or lead of a followed trace is
 * shown as that trace has it (its own ids, its own lead numbers); a group or a combined line
 * as the board draws it; anything else (null) is this trace's. */
export function detailsOf(
  trace: Trace,
  fl: Follows,
  selection: Selection,
  selectedLead: number | null,
): { n: number; t: Trace; selection: Selection; lead: number | null } | null {
  const bt = fl.board.trace;
  if (selection) {
    if ((selection.type === "node" && isGroupId(selection.id)) || (selection.type === "edge" && selection.id.startsWith("agg|")))
      return { n: 1, t: bt, selection, lead: null };
    const o = originOf(selection.id);
    const t = o.n > 1 ? fl.trace(o.n) : null;
    return t ? { n: o.n, t, selection: { ...selection, id: o.id }, lead: null } : null;
  }
  if (selectedLead !== null && selectedLead >= trace.leads.length) {
    const o = leadOrigin(fl.board, selectedLead);
    const t = fl.trace(o.n);
    return t ? { n: o.n, t, selection: null, lead: o.index } : null;
  }
  return null;
}

/** The person's marks on a followed trace's points, by their own ids there. */
export function marksOf(marks: Readonly<Record<string, MarkColour>>, n: number): Record<string, MarkColour> {
  const m: Record<string, MarkColour> = {};
  const prefix = joinedId(n, "");
  for (const [id, c] of Object.entries(marks)) if (id.startsWith(prefix)) m[id.slice(prefix.length)] = c;
  return m;
}
