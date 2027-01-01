// The one thing to do first, in view wherever the Story stands: while its button is off the
// screen, the same button is in the bar above the Story, which always is. (It was under the
// bars of the answer, below the edge of most windows, and the bar then had no main button.)

import { type ReactNode, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

/** Where the bar takes it (`KeepActions`). */
export const MAIN_SLOT = "data-main-slot";

export function MainAction({ children, kept = true }: { children: ReactNode; /** False where it is not the first thing to do: it then stays where it is. */ kept?: boolean }) {
  const at = useRef<HTMLSpanElement | null>(null);
  const [away, setAway] = useState(false);
  useEffect(() => {
    if (!at.current || typeof IntersectionObserver === "undefined") return;
    // Only the button itself is looked for: with less than half of it showing, it is not in view.
    const seen = new IntersectionObserver((e) => setAway((e.at(-1)?.intersectionRatio ?? 1) < 0.5), { threshold: [0, 0.5, 1] });
    seen.observe(at.current);
    return () => seen.disconnect();
  }, []);
  const slot = away ? document.querySelector(`[${MAIN_SLOT}]`) : null;
  return (
    <>
      <span ref={at} className="main-action">
        {children}
      </span>
      {kept && slot && createPortal(children, slot)}
    </>
  );
}
