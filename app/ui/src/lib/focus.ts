// Focus that would be lost when the control that has it goes away (an editor closes, a row is
// removed, a button replaces itself): the browser drops it to the start of the page, so a
// keyboard user starts again from the top. The control that goes away asks for the focus to
// go somewhere sensible once the page has drawn the change (audit A11Y-8).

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
