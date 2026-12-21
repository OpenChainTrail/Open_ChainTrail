// The bar under an address page's list once payments are ticked (ADR-0095): "Trace these N
// payments together", the one line that says what that traces, or why these cannot be. The
// words and the route are `lib/tickStarts.ts`'s.

import { formatInt } from "../lib/format";
import { href, ownRoute } from "../lib/route";
import type { TickPlan } from "../lib/tickStarts";

export function TickBar({ plan, onClear, own = false }: { plan: TickPlan; onClear: () => void; own?: boolean }) {
  if (plan.count === 0) return null;
  return (
    <div className="tick-bar" role="status" aria-label="Payments ticked">
      {plan.route ? (
        <>
          <a className="btn primary" data-act="trace-together" href={href(ownRoute(plan.route, own))}>
            Trace these {formatInt(plan.count)} payments together
          </a>
          <span className="small tick-bar-line">{plan.line}</span>
        </>
      ) : (
        <span className="small tick-bar-line">
          {plan.refusal ?? `${formatInt(plan.count)} payment ticked. Tick one more to trace them together.`}
        </span>
      )}
      <button type="button" className="btn subtle" onClick={onClear}>
        Clear ticks
      </button>
    </div>
  );
}
