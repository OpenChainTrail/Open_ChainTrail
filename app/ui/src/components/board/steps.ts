// The groups opened on the graph and the workspace (ADR-0073: what the investigator hides,
// lights and marks), as steps to undo and redo, each said in words when it is undone or done
// again.

import { useCallback, useMemo, useState } from "react";
import { type Steps, type Workspace, type WorkspaceChange, changed, redo, startSteps, stepTo, stepWords, undo } from "../../lib/workspace";

export function useSteps(initial: { ws: Workspace; expanded: ReadonlySet<string> }, said: (text: string) => void) {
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
  const canUndo = steps.past.length > 0;
  const canRedo = steps.future.length > 0;
  const undoWords = canUndo ? stepWords(steps.past[steps.past.length - 1]!, steps.now) : "";
  const redoWords = canRedo ? stepWords(steps.now, steps.future[0]!) : "";
  const doUndo = () => {
    if (!canUndo) return;
    setSteps(undo);
    said(`Undone: ${undoWords}.`);
  };
  const doRedo = () => {
    if (!canRedo) return;
    setSteps(redo);
    said(`Done again: ${redoWords}.`);
  };
  return { ws, expanded, setExpanded, change, unlight, canUndo, canRedo, undoWords, redoWords, undo: doUndo, redo: doRedo };
}

export type BoardSteps = ReturnType<typeof useSteps>;
