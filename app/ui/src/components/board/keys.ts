// The board's own keys, outside a field that has its own (each listed in lib/shortcuts.ts):
// Mod+Z undoes a change to the picture, Mod+Shift+Z or Mod+Y does it again, and Mod+Shift+S
// takes a snip of the tab in view.

import { type KeyboardEvent as ReactKeyboardEvent, useEffect, useRef } from "react";

type Pressed = KeyboardEvent | ReactKeyboardEvent<HTMLDivElement>;

export function boardKeys(act: { undo: () => void; redo: () => void; snip: () => void; escape: (() => void) | null }) {
  return (e: Pressed) => {
    // A box drawn leaves the focus on the page, not on the graph: Escape lets the points go from there too,
    // and closes the details of what is chosen, from the page, the graph or inside them.
    if (e.key === "Escape" && !e.defaultPrevented && (e.target === document.body || (e.target as HTMLElement).matches(".canvas, .side-details *, .board.full .canvas-tools *"))) return act.escape?.();
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const k = e.key.toLowerCase();
    const t = e.target as HTMLElement;
    if (k === "s" && e.shiftKey) {
      if (t.closest("input, textarea, select, [contenteditable=true]")) return;
      e.preventDefault();
      act.snip();
      return;
    }
    if (k !== "z" && k !== "y") return;
    if (t.closest("input, textarea, select, [contenteditable=true]")) return;
    e.preventDefault();
    if (k === "y" || e.shiftKey) act.redo();
    else act.undo();
  };
}

/** The same keys while nothing has the focus: a press on a menu or a bar that then goes away (hide a branch)
 * leaves it on the page itself, outside the board, and Mod+Z did nothing there. */
export function useKeysWithoutFocus(keys: (e: Pressed) => void) {
  const now = useRef(keys);
  useEffect(() => {
    now.current = keys;
  });
  useEffect(() => {
    const pressed = (e: KeyboardEvent) => {
      if (e.target === document.body) now.current(e);
    };
    document.addEventListener("keydown", pressed);
    return () => document.removeEventListener("keydown", pressed);
  }, []);
}
