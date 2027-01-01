// "Check secondary source" on the page of its trace (ADR-0093): how long it takes, said before it starts,
// and while it runs one line with a bar, a Stop, and why it takes that long behind a fold. The
// only place on the page that says it; the strip at the bottom keeps its own short entry.

import type { Ref } from "react";
import type { Chain } from "../api/types";
import type { FactCheck } from "../lib/factCheck";
import { CHECK_OF, beforeCheck, verifyProgressText, whyThisLong } from "../lib/verification";

/** Before a check starts: how long it takes, and the check of the answer's facts beside it. */
export function BeforeCheck({ check, chain }: { check: FactCheck; chain?: Chain }) {
  if (!check.target || !check.plan || check.verification || check.verifying) return null;
  const { all, answer, payment, keys } = beforeCheck(check.plan, chain);
  return (
    <p className="small check-time">
      {all}
      {payment && (
        <>
          {" "}
          <button type="button" className="linklike small" onClick={() => check.startQuick("payment")} data-check-payment>
            Ask about the payment and the address paid only
          </button>{" "}
          ({payment}).
        </>
      )}
      {answer && (
        <>
          {" "}
          <button type="button" className="linklike small" onClick={() => check.startQuick()}>
            Ask only about the facts behind the answer
          </button>{" "}
          ({answer}).
        </>
      )}
      {keys && (
        <>
          {" "}
          {keys} <a href="#/settings">Add them in Settings</a>.
        </>
      )}
    </p>
  );
}

/** While a check runs. */
export function CheckProgress({ check, chain, ref }: { check: FactCheck; chain: Chain; ref?: Ref<HTMLDivElement> }) {
  const v = check.verifying;
  if (!v) return null;
  const p = v.progress;
  return (
    <div className="verify-progress small" ref={ref}>
      <div className="verify-line">
        <span>
          {v.scope === "all" ? "Every fact" : CHECK_OF[v.scope]}:{" "}
          {v.stopping ? "stopping; what was compared so far is kept" : p ? verifyProgressText(p) : "starting"}
          {!v.stopping && v.left ? `; ${v.left}` : ""}
        </span>
        <button type="button" className="btn small" onClick={v.stop} disabled={v.stopping}>
          {v.stopping ? "Stopping…" : "Stop"}
        </button>
      </div>
      <progress max={100} value={p?.percent ?? undefined} aria-label="How much of the check is done" />
      <details className="fold">
        <summary>Why does it take this long?</summary>
        <p>{whyThisLong(chain)}</p>
      </details>
    </div>
  );
}
