// The line a look-up shows from the press of its button until its answer (`lib/lookingUp.ts`).

import { useEffect, useState } from "react";
import { SLOW_AFTER, lookingUpText } from "../lib/lookingUp";

export function LookingUp({ query, onStop }: { query: string; onStop: () => void }) {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(() => setSlow(true), SLOW_AFTER * 1000);
    return () => window.clearTimeout(timer);
  }, []);
  return (
    <div className="looking-up">
      <div className="progress" role="status">
        <div className="track" />
        <span>{lookingUpText(query, slow ? SLOW_AFTER : 0)}</span>
      </div>
      <button type="button" className="btn small subtle" onClick={onStop}>
        Stop looking
      </button>
    </div>
  );
}
