// The board's own keys, outside a field that has its own (each listed in lib/shortcuts.ts):
// Mod+Z undoes a change to the picture, Mod+Shift+Z or Mod+Y does it again, and Mod+Shift+S
// takes a snip of the tab in view.

import type { KeyboardEvent } from "react";

export function boardKeys(act: { undo: () => void; redo: () => void; snip: () => void }) {
  return (e: KeyboardEvent<HTMLDivElement>) => {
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
