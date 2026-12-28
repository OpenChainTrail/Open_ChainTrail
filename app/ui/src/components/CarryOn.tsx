// A trace that carries on by itself on the other chain (ADR-0104 addendum): the board starts the
// traces `lib/carryOn.ts` names as traces followed from their leads' points (ADR-0074), once, for
// a trace that has just finished here, and the Story says each in one line under its headline.

import { useEffect, useMemo, useSyncExternalStore } from "react";
import { type Carried, carriedOf, carryLine, carryOns, carryRunning, publishCarried, takeFresh, watchCarried } from "../lib/carryOn";
import { CHAIN_NAMES } from "../lib/assets";
import { wayOnFirst } from "../lib/goesOn";
import { nodeForLead } from "../lib/graph";
import type { Trace } from "../lib/model";
import { href } from "../lib/route";
import type { Next } from "./DetailsPanel";
import type { Follows } from "./Follows";
import { pastService } from "./NextSteps";

/** Called by the board: starts the carry-ons of a fresh trace and keeps the Story told. */
export function useCarryOn(trace: Trace, fl: Follows, followAt: (at: string, next: Next, leadIndex: number | null, unasked?: boolean) => void): void {
  const result = trace.source.view;
  const carries = useMemo(() => carryOns(trace, pastService(trace) !== null), [trace]);
  useEffect(() => {
    if (carries.length === 0 || !takeFresh(result)) return;
    for (const c of carries) {
      const node = nodeForLead(trace, c.lead);
      if (node) followAt(node.id, { route: c.route, label: c.label }, c.lead, true);
    }
    // Once per board (it is keyed by its trace).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const list = fl.list;
  useEffect(() => {
    const said: Carried[] = [];
    for (const c of carries) {
      const h = href(c.route);
      const s = list.find((f) => f.href === h)?.state;
      if (s?.kind === "running") said.push({ carry: c, state: { kind: "running", stop: s.stop } });
      else if (s?.kind === "done") said.push({ carry: c, state: { kind: "done", trace: s.trace } });
      else if (s?.kind === "failed") said.push({ carry: c, state: { kind: "failed" } });
    }
    publishCarried(result, said);
  }, [result, carries, list]);
}

/** Whether the way to the other chain is still to be pressed for: most of the money went there, and no trace
 * has carried on by itself. */
export function useWayOnFirst(trace: Trace, past: boolean): boolean {
  const carried = useSyncExternalStore(watchCarried, () => carriedOf(trace.source.view)).length > 0;
  const first = useMemo(() => !past && wayOnFirst(trace), [trace, past]);
  return first && !carried;
}

/** The lines under the Story's headline. */
export function CarryOnLines({ trace }: { trace: Trace }) {
  const list = useSyncExternalStore(watchCarried, () => carriedOf(trace.source.view));
  if (list.length === 0) return null;
  return (
    <div className="carry-on" role="status">
      {list.map(({ carry: c, state }) => {
        const key = href(c.route);
        if (state.kind === "running")
          return (
            <p key={key} className="story-note">
              {carryRunning(c)}{" "}
              <button type="button" className="linklike" onClick={state.stop}>
                Stop
              </button>
            </p>
          );
        if (state.kind === "failed")
          return (
            <p key={key} className="story-note">
              The trace on {CHAIN_NAMES[c.chain]} did not finish. <a href={key}>Open it on its own page</a>
            </p>
          );
        return (
          <p key={key} className="story-note">
            <span className="basis inference">Carried on</span> {carryLine(trace, c, state.trace)} It is drawn on the graph and listed under the leads.{" "}
            <a href={key}>Open that trace</a>
          </p>
        );
      })}
    </div>
  );
}
