// The graph alone on the whole screen (the owner, 2026-12-31: "expand it and throw it on a larger
// screen"). The board fills the window (`.board.full`, 13-next-steps-and-trays.css), and the window the screen
// where the system lets a page ask for that; where it does not, filling the window is what there is.

import { useCallback, useEffect, useState } from "react";

export interface FullScreen {
  on: boolean;
  toggle: () => void;
  leave: () => void;
}

export function useFullScreen(possible: boolean): FullScreen {
  const [asked, setAsked] = useState(false);
  const on = asked && possible;
  // Left by the system's own way (Esc, F11), or the graph is no longer in view.
  useEffect(() => {
    if (!on) return;
    const changed = () => {
      if (!document.fullscreenElement) setAsked(false);
    };
    document.addEventListener("fullscreenchange", changed);
    return () => {
      document.removeEventListener("fullscreenchange", changed);
      if (document.fullscreenElement) void document.exitFullscreen().catch(() => {});
      setAsked(false);
    };
  }, [on]);
  const toggle = useCallback(() => {
    // The whole page, so that menus and sheets drawn outside the board are still seen.
    if (!on) void document.documentElement.requestFullscreen?.().catch(() => {});
    setAsked(!on);
  }, [on]);
  const leave = useCallback(() => setAsked(false), []);
  return { on, toggle, leave };
}
