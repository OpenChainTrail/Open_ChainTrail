// What is known past an end, as a line under its row of the answer (ADR-0167): where a swap service paid
// out, or whose address an unnamed end possibly is. One line, marked as what it is; the sentences behind
// it open in place. The end's row keeps its own name.

import type { ReactNode } from "react";
import type { Claim } from "../../api/types";
import { confidenceOf } from "../../lib/shortAnswer";
import { Basis, Meter } from "../bits";

export function UnderRow({ className, label, line, claim, basis, warn, children }: { className: string; label: string; line: string; claim?: Claim | null; /** What it rests on, where that is no claim. */ basis?: string; warn?: string; children: ReactNode }) {
  return (
    <li className={`story-under ${className}`} aria-label={label}>
      <details>
        <summary>
          <span className="story-under-mark" aria-hidden="true">
            ↳
          </span>
          <span className="story-under-line">
            <strong>{line}</strong>
            {warn && <span className="warn small"> {warn}</span>}
          </span>
          {claim ? (
            <span className="story-row-basis">
              <Basis claim={claim} /> <Meter confidence={confidenceOf(claim)} />
            </span>
          ) : (
            basis && <span className="story-row-basis muted small">{basis}</span>
          )}
        </summary>
        <div className="story-under-more">{children}</div>
      </details>
    </li>
  );
}
