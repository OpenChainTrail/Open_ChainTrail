// "Check secondary source" (ADR-0016) for one trace on a board: every fact the trace read, checked against
// independent sources. The check goes on when its page is left (ADR-0036 stage 6): it is listed
// in the strip at the bottom of the window, and coming back joins it or finds how it ended. A
// board checks its first trace with it, and each trace followed from it (ADR-0074) with its own.

import { useEffect, useRef, useState } from "react";
import { call, isMock, startTrace } from "../api/client";
import type { CheckPlanView, CheckScope, TraceProgress, Verification, VerifyRequest } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { shortId } from "./format";
import type { Trace } from "./model";
import { type Task, tasks } from "./tasks";
import { CHECK_OF, laterCheck, shortCheck, verdict, verifyLeftText, verifySpoken } from "./verification";

export interface FactCheck {
  /** What is checked: the trace's kept evidence (null: it has none to check). */
  target: VerifyRequest | null;
  verification: Verification | null;
  /** While it runs: when it started, its progress, the time left, which facts
   * are checked, and Stop. */
  verifying: { started: number; scope: CheckScope; progress: TraceProgress | null; left: string | null; stopping: boolean; stop: () => void } | null;
  /** How long a check takes, before it starts (null: not known). */
  plan: CheckPlanView | null;
  error: unknown;
  start: () => void;
  /** The check this trace has: the one shown, or one the service kept of exactly this result
   * (waits for its answer, a moment after the page opened); null when there is none. */
  known: () => Promise<Verification | null>;
  /** Starts the check, or joins the one running, and gives its result (for "Report to hand
   * over", ADR-0089); null when the trace has nothing to check. Throws when too much runs.
   * `href`: the page that shows it, where the caller may no longer be on it. */
  run: (href?: string) => Promise<Verification> | null;
  /** The shortest check worth having (`shortCheck`), started the same way; null while the full check runs
   * (never both at once: they ask the same hosts) and where it is not much less work. */
  runQuick: (href?: string) => Promise<Verification> | null;
  /** The check of the facts behind the answer, or of the payment alone (ADR-0093), said as such. Its result never
   * takes the place of a full check already shown. */
  startQuick: (scope?: "answer" | "payment") => void;
}

/** What the check of a trace is: a saved trace's own target, else the evidence it kept. */
export function checkTarget(trace: Trace, given?: VerifyRequest | null): VerifyRequest | null {
  return (
    given ??
    (trace.source.view.data?.evidence
      ? { evidence: trace.source.view.data.evidence }
      : // Demo mode: recorded traces predate kept evidence; the demo answer says nothing was checked.
        isMock
        ? { evidence: "demo" }
        : null)
  );
}

/** The strip's name for the check: the demo's target is the same for every trace, so the trace
 * itself is part of it. The trace's own page makes the same key, so both show one check. */
export function checkKeyOf(trace: Trace, target: VerifyRequest | null): string | null {
  return target ? `verify_trace:${JSON.stringify(target)}:${trace.chain}:${trace.direction}:${trace.seed}` : null;
}

/** The key of a check of less than every fact: the answer's, or the payment alone (ADR-0093). */
export function quickKeyOf(trace: Trace, target: VerifyRequest | null, scope: "answer" | "payment" = "answer"): string | null {
  return target ? checkKeyOf(trace, { ...target, scope }) : null;
}

/** Whether the service may hold an earlier check of this target: of a trace of this app run, or
 * of a trace saved in a case, whose check is kept beside it. */
export function recallable(target: VerifyRequest): boolean {
  return target.case ? Boolean(target.trace) : Boolean(target.evidence) && target.evidence !== "demo";
}

export function useFactCheck(
  trace: Trace,
  given: VerifyRequest | null | undefined,
  on: { said?: (text: string) => void; verified?: (v: Verification) => void } = {},
): FactCheck {
  const target = checkTarget(trace, given);
  const key = checkKeyOf(trace, target);
  const [verification, setVerification] = useState<Verification | null>(null);
  const [verifying, setVerifying] = useState<FactCheck["verifying"]>(null);
  const [error, setError] = useState<unknown>(null);
  const [plan, setPlan] = useState<CheckPlanView | null>(null);
  const watching = useRef<(() => void) | null>(null);
  const onRef = useRef(on);
  onRef.current = on;
  // The target is a new object each render; the effect below runs once per key (which names it).
  const targetRef = useRef(target);
  targetRef.current = target;
  // Whether this page is still shown: a check started for it after it was left (the full check
  // that follows a report's check of the answer) is listed in the strip, not shown here.
  const shown = useRef(false);
  const shownCheck = useRef(verification);
  shownCheck.current = verification;
  const recalled = useRef<Promise<Verification | null>>(Promise.resolve(null));
  const quickKey = quickKeyOf(trace, target);
  const paymentKey = quickKeyOf(trace, target, "payment");
  const follow = (t: Task<Verification>) => {
    const left = (p: TraceProgress | null) => (p ? verifyLeftText(p, Date.now() - t.started) : null);
    const first = t.progress();
    const stop = () => {
      t.stop();
      setVerifying((v) => (v ? { ...v, stopping: true } : v));
    };
    setVerifying({ started: t.started, scope: t.key === quickKeyOf(trace, target) ? "answer" : t.key === quickKeyOf(trace, target, "payment") ? "payment" : "all", progress: first, left: left(first), stopping: t.stopping(), stop });
    onRef.current.said?.("Checking the facts started.");
    // Held before `watch`, which tells the store's listeners (`join` below among them).
    const hold: { unwatch: () => void } = { unwatch: () => {} };
    const mark = () => hold.unwatch();
    watching.current = mark;
    hold.unwatch = t.watch((p) => setVerifying((v) => (v ? { ...v, progress: p, left: left(p), stopping: t.stopping() } : v)));
    // Only the page still showing this check takes its outcome.
    const mine = () => watching.current === mark;
    t.result.then(
      (v) => {
        if (!mine()) return;
        watching.current = null;
        setVerification((now) => laterCheck(now, v));
        setVerifying(null);
        onRef.current.said?.(verifySpoken(v));
        onRef.current.verified?.(v);
        join();
      },
      (e: unknown) => {
        if (!mine()) return;
        watching.current = null;
        setError(e);
        setVerifying(null);
        onRef.current.said?.("The check of the facts did not finish; the reason is shown.");
        join();
      },
    );
  };
  /** Shows a check of this trace that was started elsewhere (by a report waiting for it, after
   * this page was left and opened again): the full one, else the answer's. */
  const join = () => {
    if (!shown.current || !key || watching.current) return;
    const running = tasks.find<Verification>(key) ?? (quickKey ? tasks.find<Verification>(quickKey) : null) ?? (paymentKey ? tasks.find<Verification>(paymentKey) : null);
    if (running) follow(running);
  };
  /** Starts the check (or finds the one running for this trace) and shows it on this page. The
   * quick check (ADR-0093) is its own task, never joined as the full one. */
  const launch = (scope: CheckScope, href?: string): Task<Verification> | null => {
    if (!target || !key) return null;
    const asked: VerifyRequest = scope === "all" ? target : { ...target, scope };
    const taskKey = (scope === "all" ? key : quickKeyOf(trace, target, scope)) ?? key;
    const running = tasks.find<Verification>(taskKey);
    if (running) return running;
    if (shown.current) setError(null);
    const t = tasks.start<Verification>({
      key: taskKey,
      kind: "verify",
      title: `${scope === "all" ? "Facts" : CHECK_OF[scope]} of ${trace.direction === "backward" ? "backward" : "forward"} from ${shortId(trace.seed)}, ${CHAIN_NAMES[trace.chain]}`,
      href: href ?? (window.location.hash || "#/"),
      run: (onProgress) => startTrace("verify_trace", asked, onProgress),
      // The verdict says it where the check was stopped: it is then not a full check.
      summary: (v) => verdict(v).title,
    });
    if (shown.current && !watching.current) follow(t);
    return t;
  };
  const begin = (scope: CheckScope) => {
    if (!target || !key || verifying) return;
    try {
      launch(scope);
    } catch (e) {
      // As many traces or checks as may run at once are running.
      setError(e);
    }
  };
  const start = () => begin("all");
  const known = async () => shownCheck.current ?? (await recalled.current);
  const startQuick = (scope: "answer" | "payment" = "answer") => begin(scope);
  // The effect below runs once per key; it joins by this render's keys.
  const live = useRef({ join, quickKey, paymentKey });
  live.current = { join, quickKey, paymentKey };
  const run = (href?: string) => launch("all", href)?.result ?? null;
  // What a report waits for: the shortest check worth having (`shortCheck`).
  const runQuick = (href?: string) => {
    const running = [quickKey, paymentKey].map((k) => (k ? tasks.find<Verification>(k) : null)).find(Boolean);
    if (running) return running.result;
    const scope = plan ? shortCheck(plan)?.scope : "answer";
    return !key || !scope || tasks.find(key) ? null : (launch(scope, href)?.result ?? null);
  };
  useEffect(() => {
    if (!key) return;
    shown.current = true;
    setPlan(null);
    recalled.current = Promise.resolve(null);
    const kept = tasks.take<Verification>(key);
    // A check of the answer only that ended while nobody looked: shown unless the full one's outcome is here.
    const taken = [live.current.quickKey, live.current.paymentKey].map((k) => (k ? tasks.take<Verification>(k) : null));
    const keptQuick = taken.find((t) => t && "value" in t) ?? null;
    let gone = false;
    if (kept && "error" in kept) setError(kept.error);
    else if (kept) setVerification(kept.value);
    else {
      if (keptQuick && "value" in keptQuick) setVerification(keptQuick.value);
      live.current.join();
      // A trace of this app run checked on an earlier visit (a reload, its link opened
      // again): the service keeps that check, so this page and every export say it
      // (before: a check lost to the PDF after a reload). A saved trace's is kept beside it, and
      // answered only while its files are the ones that were checked.
      if (!watching.current && !keptQuick && targetRef.current && recallable(targetRef.current)) {
        recalled.current = call("verify_recall", targetRef.current).catch(() => null);
        void recalled.current.then((v) => {
          if (!gone && v) setVerification((now) => now ?? v);
        });
      }
    }
    // How long a check takes, said before it starts; where it cannot be said, nothing is.
    if (targetRef.current)
      void call("verify_plan", targetRef.current).then(
        (p) => {
          if (!gone) setPlan(p);
        },
        () => {},
      );
    const off = tasks.subscribe(() => live.current.join());
    return () => {
      gone = true;
      shown.current = false;
      off();
      watching.current?.();
      watching.current = null;
    };
    // Once per trace (the board is keyed by it).
  }, [key]);
  return { target, verification, verifying, plan, error, start, known, startQuick, run, runQuick };
}
