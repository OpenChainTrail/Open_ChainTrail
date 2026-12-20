// "Verify facts" (ADR-0016) for one trace on a board: every fact the trace read, checked against
// independent sources. The check goes on when its page is left (ADR-0036 stage 6): it is listed
// in the strip at the bottom of the window, and coming back joins it or finds how it ended. A
// board checks its first trace with it, and each trace followed from it (ADR-0074) with its own.

import { useEffect, useRef, useState } from "react";
import { call, isMock, startTrace } from "../api/client";
import type { CheckScope, TraceProgress, Verification, VerifyRequest } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { shortId } from "./format";
import type { Trace } from "./model";
import { type Task, tasks } from "./tasks";
import { verdict, verifyLeftText, verifySpoken } from "./verification";

export interface FactCheck {
  /** What is checked: the trace's kept evidence (null: it has none to check). */
  target: VerifyRequest | null;
  verification: Verification | null;
  /** While it runs: its progress, the time left at its pace so far, and Stop. */
  verifying: { progress: TraceProgress | null; left: string | null; stop: () => void } | null;
  error: unknown;
  start: () => void;
  /** Starts the check, or joins the one running, and gives its result (for "Report for the
   * police", ADR-0089); null when the trace has nothing to check. Throws when too much runs.
   * `href`: the page that shows it, where the caller may no longer be on it. */
  run: (href?: string) => Promise<Verification> | null;
  /** The quick check, started the same way; null also while the full check runs (never both at
   * once: they ask the same hosts) and on Bitcoin, whose check is always whole. */
  runQuick: (href?: string) => Promise<Verification> | null;
  /** The quick check (ADR-0093): only the facts behind the answer, said as such. Bitcoin's
   * check is always whole, so there it is the full check. A quick result never takes the place
   * of a full check already shown. */
  startQuick: () => void;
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

/** The quick check's own key (ADR-0093); null where the check is always whole (Bitcoin). */
export function quickKeyOf(trace: Trace, target: VerifyRequest | null): string | null {
  return target && trace.chain !== "bitcoin" ? checkKeyOf(trace, { ...target, scope: "answer" }) : null;
}

/** Whether the service may hold an earlier check of this target: a trace of this app run's. */
export function recallable(target: VerifyRequest): boolean {
  return Boolean(target.evidence) && !target.case && target.evidence !== "demo";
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
  const watching = useRef<(() => void) | null>(null);
  const onRef = useRef(on);
  onRef.current = on;
  // The target is a new object each render; the effect below runs once per key (which names it).
  const targetRef = useRef(target);
  targetRef.current = target;
  // Whether this page is still shown: a check started for it after it was left (the full check
  // that follows a police report's quick one) is listed in the strip, not shown here.
  const shown = useRef(false);
  const quickKey = quickKeyOf(trace, target);
  const follow = (t: Task<Verification>) => {
    const left = (p: TraceProgress | null) => (p ? verifyLeftText(p, Date.now() - t.started) : null);
    const first = t.progress();
    setVerifying({ progress: first, left: left(first), stop: t.stop });
    onRef.current.said?.("Checking the facts started.");
    // Held before `watch`, which tells the store's listeners (`join` below among them).
    const hold: { unwatch: () => void } = { unwatch: () => {} };
    const mark = () => hold.unwatch();
    watching.current = mark;
    hold.unwatch = t.watch((p) => setVerifying((v) => (v ? { ...v, progress: p, left: left(p) } : v)));
    // Only the page still showing this check takes its outcome.
    const mine = () => watching.current === mark;
    t.result.then(
      (v) => {
        if (!mine()) return;
        watching.current = null;
        setVerification((now) => (v.scope === "answer" && now && now.scope !== "answer" ? now : v));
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
   * this page was left and opened again): the full one, else the quick one. */
  const join = () => {
    if (!shown.current || !key || watching.current) return;
    const running = tasks.find<Verification>(key) ?? (quickKey ? tasks.find<Verification>(quickKey) : null);
    if (running) follow(running);
  };
  /** Starts the check (or finds the one running for this trace) and shows it on this page. The
   * quick check (ADR-0093) is its own task, never joined as the full one. */
  const launch = (scope: CheckScope, href?: string): Task<Verification> | null => {
    if (!target || !key) return null;
    const quick = scope === "answer" && quickKey !== null;
    const asked: VerifyRequest = quick ? { ...target, scope: "answer" } : target;
    const taskKey = quick ? quickKey : key;
    const running = tasks.find<Verification>(taskKey);
    if (running) return running;
    if (shown.current) setError(null);
    const t = tasks.start<Verification>({
      key: taskKey,
      kind: "verify",
      title: `${quick ? "Facts behind the answer" : "Facts"} of ${trace.direction === "backward" ? "backward" : "forward"} from ${shortId(trace.seed)}, ${CHAIN_NAMES[trace.chain]}`,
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
  const startQuick = () => begin("answer");
  // The effect below runs once per key; it joins by this render's keys.
  const live = useRef({ join, quickKey });
  live.current = { join, quickKey };
  const run = (href?: string) => launch("all", href)?.result ?? null;
  const runQuick = (href?: string) => (!key || !quickKey || tasks.find(key) ? null : (launch("answer", href)?.result ?? null));
  useEffect(() => {
    if (!key) return;
    shown.current = true;
    const kept = tasks.take<Verification>(key);
    // A quick check that ended while nobody looked: shown unless the full one's outcome is here.
    const quickKey = live.current.quickKey;
    const keptQuick = quickKey ? tasks.take<Verification>(quickKey) : null;
    let gone = false;
    if (kept && "error" in kept) setError(kept.error);
    else if (kept) setVerification(kept.value);
    else {
      if (keptQuick && "value" in keptQuick) setVerification(keptQuick.value);
      live.current.join();
      // A trace of this app run checked on an earlier visit (a reload, its link opened
      // again): the service keeps that check, so this page and every export say it (an outside
      // review: a check lost to the PDF after a reload). A saved trace's are in its case's log.
      if (!watching.current && !keptQuick && targetRef.current && recallable(targetRef.current))
        void call("verify_recall", targetRef.current).then(
          (v) => {
            if (!gone && v) setVerification((now) => now ?? v);
          },
          () => {},
        );
    }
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
  return { target, verification, verifying, error, start, startQuick, run, runQuick };
}
