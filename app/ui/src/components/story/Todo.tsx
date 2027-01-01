// "What to do now" (ADR-0167): at most three short steps for the place chosen, one main button and the report
// that is not the report, which is in the bar above with the other ways to keep the result; everything else
// that can be done there behind "More you can do". The button stays in view: off the screen, it is in that
// bar (`MainAction`).

import { type ReactNode, useId } from "react";
import { Id } from "../bits";
import { MainAction } from "../MainAction";

export interface Act {
  key: string;
  /** Drawn as the main button or a plain one. */
  button: (className: string) => ReactNode;
}

export function StoryTodo({ steps, acts, leads, about, at = null, note, scam, children }: { steps: readonly ReactNode[]; acts: readonly Act[]; /** The first act is the main thing to do; else the report is. */ leads: boolean; /** Said where another place than the answer's own is chosen. */ about: ReactNode | null; /** The address the money is still at: to act on at once. */ at?: string | null; note?: ReactNode; scam: string | null; children?: ReactNode }) {
  const head = useId();
  return (
    <section className="story-todo" aria-labelledby={head}>
      <h2 id={head} className="story-part">
        What to do now
      </h2>
      {about}
      <ol>
        {steps.map((s, i) => (
          <li key={i}>{s}</li>
        ))}
      </ol>
      {at && (
        <p className="small story-at">
          The address: <Id value={at} />
        </p>
      )}
      {acts.length > 0 && (
        <MainAction kept={leads}>
          {acts.map((a, i) => (
            <span key={a.key} className="story-act">
              {a.button(leads && i === 0 ? "btn primary" : "btn")}
            </span>
          ))}
        </MainAction>
      )}
      {note}
      {scam && <p className="small muted story-scam">{scam}</p>}
      {children && (
        <details className="fold story-more-actions">
          <summary>More you can do</summary>
          <div>{children}</div>
        </details>
      )}
    </section>
  );
}
