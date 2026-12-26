// The groups opened on the graph and the workspace (ADR-0073: what the investigator hides,
// lights and marks), as steps to undo and redo, each said in words when it is undone or done
// again.

import { useCallback, useMemo, useState } from "react";
import { originOf } from "../../lib/join";
import { type Steps, type Workspace, type WorkspaceChange, changed, everyStep, followedChange, redo, startSteps, stepTo, stepWords, undo } from "../../lib/workspace";

/** What `undo` and `redo` leave to the board: the followed traces to take off and to put back. */
export type FollowedChange = ReturnType<typeof followedChange>;

export function useSteps(initial: { ws: Workspace; expanded: ReadonlySet<string>; followed: readonly number[] }, said: (text: string) => void) {
  const [steps, setSteps] = useState<Steps>(() => startSteps({ ws: initial.ws, expanded: [...initial.expanded], followed: [...initial.followed] }));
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
  /** A trace followed from a point (`unasked`: by the app itself, no step of the person's), or closed. */
  const follow = useCallback(
    (n: number, unasked: boolean) => setSteps((st) => (unasked ? everyStep(st, n) : stepTo(st, { ...st.now, followed: [...st.now.followed, n] }))),
    [],
  );
  const unfollow = useCallback(
    (gone: ReadonlySet<number>) =>
      setSteps((st) => {
        if (!st.now.followed.some((n) => gone.has(n))) return st;
        // A route lit, or shown alone, by a point that goes with the trace is no longer one.
        const here = (id: string | null) => (id !== null && gone.has(originOf(id).n) ? null : id);
        const { ws, followed } = st.now;
        const kept = (ids: readonly string[]) => ids.filter((id) => here(id) !== null);
        return stepTo(st, { ...st.now, ws: { ...ws, only: here(ws.only), these: kept(ws.these), gone: kept(ws.gone), gather: ws.gather.map(kept).filter((g) => g.length > 1), lit: here(ws.lit) }, followed: followed.filter((n) => !gone.has(n)) });
      }),
    [],
  );
  const canUndo = steps.past.length > 0;
  const canRedo = steps.future.length > 0;
  const undoWords = canUndo ? stepWords(steps.past[steps.past.length - 1]!, steps.now) : "";
  const redoWords = canRedo ? stepWords(steps.now, steps.future[0]!) : "";
  const doUndo = (): FollowedChange | null => {
    if (!canUndo) return null;
    setSteps(undo);
    said(`Undone: ${undoWords}.`);
    return followedChange(steps.now, steps.past[steps.past.length - 1]!);
  };
  const doRedo = (): FollowedChange | null => {
    if (!canRedo) return null;
    setSteps(redo);
    said(`Done again: ${redoWords}.`);
    return followedChange(steps.now, steps.future[0]!);
  };
  return { ws, expanded, setExpanded, change, unlight, follow, unfollow, canUndo, canRedo, undoWords, redoWords, undo: doUndo, redo: doRedo };
}

export type BoardSteps = ReturnType<typeof useSteps>;
