// "Follow from here" (ADR-0074): the trace a point's details offer, run for the board it is on.
// It is the very trace the link would open: the same request, so the trace's own page and the
// board share the work (one task in the strip) and its result.

import type { AccountTraceRequest, AccountTraceView, TraceRequest, TraceView } from "../api/types";
import { call, startTrace } from "../api/client";
import { fromParams as btcForm, toRequest } from "./btcForm";
import { fromParams as accountForm, toAccountRequest } from "./accountForm";
import { partialNotes } from "./export";
import { type Route, href } from "./route";
import { type Task, tasks } from "./tasks";
import { CHAIN_NAMES } from "./assets";

export type FollowRoute = Extract<Route, { page: "trace" } | { page: "atrace" }>;
export type FollowView = TraceView | AccountTraceView;

type Work =
  | { chain: "bitcoin"; key: string; req: TraceRequest }
  | { chain: "account"; key: string; req: AccountTraceRequest };

/** A followed trace's route, if it names a trace that can run (a link the details made). */
export function isFollowRoute(r: Route): r is FollowRoute {
  return (r.page === "trace" || r.page === "atrace") && r.params !== null;
}

/** Its request and the strip's key for it, as its own page makes them. */
export function followWork(r: FollowRoute): Work | null {
  if (r.page === "trace") {
    if (!r.params) return null;
    const req = toRequest(btcForm(r.params));
    return "message" in req ? null : { chain: "bitcoin", key: `btc_trace:${JSON.stringify(req)}`, req };
  }
  if (!r.params) return null;
  const req = toAccountRequest(r.chain, accountForm(r.params), null);
  return "message" in req ? null : { chain: "account", key: `account_trace:${JSON.stringify(req)}`, req };
}

/** Its result where it is already held: ended while nobody looked, or kept by the app. Nothing
 * is read again; a partial result (stopped, or with data errors) is not taken. */
export async function recallFollow(r: FollowRoute): Promise<FollowView | null> {
  const w = followWork(r);
  if (!w) return null;
  const kept = tasks.take<FollowView>(w.key);
  if (kept && "value" in kept) return kept.value;
  if (tasks.find(w.key)) return null;
  const earlier =
    w.chain === "bitcoin"
      ? await call("btc_trace_recall", w.req).catch(() => null)
      : await call("account_trace_recall", w.req).catch(() => null);
  return earlier && partialNotes(earlier).length === 0 ? earlier : null;
}

/** Starts it, or joins it where it is already running (the strip lists it either way). */
export function startFollow(r: FollowRoute, what: string): Task<FollowView> | null {
  const w = followWork(r);
  if (!w) return null;
  const stopped = (v: FollowView) => v.report.leads.some((l) => l.kind.kind === "unexplored" && l.kind.stop.reason === "stopped");
  const summary = (v: FollowView) => `${v.report.leads.length} ${v.report.leads.length === 1 ? "lead" : "leads"}`;
  const title = `${what}, ${w.chain === "bitcoin" ? "Bitcoin" : CHAIN_NAMES[(w.req as AccountTraceRequest).chain]}`;
  if (w.chain === "bitcoin")
    return tasks.start<FollowView>({
      key: w.key,
      kind: "trace",
      title,
      href: href(r),
      run: (onProgress) => startTrace("btc_trace", w.req, onProgress),
      stopped,
      summary,
    });
  return tasks.start<FollowView>({
    key: w.key,
    kind: "trace",
    title,
    href: href(r),
    run: (onProgress) => startTrace("account_trace", w.req, onProgress),
    stopped,
    summary,
  });
}
