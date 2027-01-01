// Focus that would be lost when the control that has it goes away (an editor closes, a row is
// removed, a button replaces itself): the browser drops it to the start of the page, so a
// keyboard user starts again from the top. The control that goes away asks for the focus to
// go somewhere sensible once the page has drawn the change.

import { useCallback, useEffect, useRef } from "react";

type Target = () => HTMLElement | null | undefined;

/** Renders `focusLater` waits for its element (a change can reach the page in two renders). */
const TRIES = 3;

/** Returns `focusLater(find)`: after the next render of this component, `find()` takes the
 * focus; while it finds nothing, it is tried again after the next renders, a few at most.
 * Call it before the state change. */
export function useFocusLater(): (find: Target) => void {
  const pending = useRef<{ find: Target; left: number } | null>(null);
  // After every render: the one that follows the change has the new element in place.
  useEffect(() => {
    const p = pending.current;
    if (!p) return;
    const el = p.find();
    if (el) el.focus();
    pending.current = el || p.left <= 1 ? null : { find: p.find, left: p.left - 1 };
  });
  return useCallback((find: Target) => {
    pending.current = { find, left: TRIES };
  }, []);
}

/** The two actions that keep a trace's result, which stand in the results panel or, while it is
 * folded, in the bar above the view: the panel opens and folds by itself while they run. */
type Action = "report" | "verify";
/** (The report's button in the Export menu is another: closed, the menu still has its size.) */
const ACTION_BUTTONS: Record<Action, string> = { report: ":is(.keep-actions, .story-todo) [data-handover-report]", verify: "[data-verify-facts]" };

/** Which of the two actions a control belongs to: its button, or a control beside it that goes
 * away once pressed ("Save it now, without the check", "Stop"). Null for every other control, and
 * for a followed trace's own check. */
function actionOf(el: Element): Action | null {
  if (el.closest(".followed")) return null;
  if (el.closest(`${ACTION_BUTTONS.report}, .handover-status`)) return "report";
  if (el.closest(`${ACTION_BUTTONS.verify}, .verify-progress, .check-time`)) return "verify";
  return null;
}

/** Gives the focus back to "Report to hand over" or "Check secondary source" where the control that had it
 * went away with the action's own progress. Returns the board's `onFocus`. */
export function useActionFocus(): (e: { target: EventTarget }) => void {
  const last = useRef<{ el: Element; action: Action } | null>(null);
  // After every render: any of them may have taken the control away.
  useEffect(() => {
    const was = last.current;
    if (!was || document.activeElement !== document.body || drawn(was.el)) return;
    [...document.querySelectorAll<HTMLElement>(ACTION_BUTTONS[was.action])].find(drawn)?.focus({ preventScroll: true });
  });
  return useCallback((e: { target: EventTarget }) => {
    // The report's own form comes between its button and the report: the button is still meant.
    if (!(e.target instanceof Element) || e.target.closest("[role=dialog]")) return;
    const action = actionOf(e.target);
    last.current = action && { el: e.target, action };
  }, []);
}

/** On the page and not hidden. */
const drawn = (el: Element): boolean => el.isConnected && el.getClientRects().length > 0;

/** The first control of the next item after `el` among its siblings, else of the one before;
 * null when `el` is the only one. For a row about to be removed. */
export function neighbourControl(el: Element | null | undefined, selector = "button, a[href], [tabindex]"): HTMLElement | null {
  if (!el) return null;
  for (const sib of [el.nextElementSibling, el.previousElementSibling]) {
    const c = sib?.matches(selector) ? sib : sib?.querySelector(selector);
    if (c instanceof HTMLElement) return c;
  }
  return null;
}
