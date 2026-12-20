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
   * police", ADR-0089); null when the trace has nothing to check. Throws when too much runs. */
  run: () => Promise<Verification> | null;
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
  const follow = (t: Task<Verification>) => {
    const left = (p: TraceProgress | null) => (p ? verifyLeftText(p, Date.now() - t.started) : null);
    const first = t.progress();
    setVerifying({ progress: first, left: left(first), stop: t.stop });
    onRef.current.said?.("Checking the facts started.");
    const unwatch = t.watch((p) => setVerifying((v) => (v ? { ...v, progress: p, left: left(p) } : v)));
    watching.current = unwatch;
    // Only the page still showing this check takes its outcome.
    const mine = () => watching.current === unwatch;
    t.result.then(
      (v) => {
        if (!mine()) return;
        setVerification((now) => (v.scope === "answer" && now && now.scope !== "answer" ? now : v));
        setVerifying(null);
        onRef.current.said?.(verifySpoken(v));
        onRef.current.verified?.(v);
      },
      (e: unknown) => {
        if (!mine()) return;
        setError(e);
        setVerifying(null);
        onRef.current.said?.("The check of the facts did not finish; the reason is shown.");
      },
    );
  };
  /** Starts the check (or finds the one running for this trace) and shows it on this page. The
   * quick check (ADR-0093) is its own task, never joined as the full one. */
  const launch = (scope: CheckScope): Task<Verification> | null => {
    if (!target || !key) return null;
    const quick = scope === "answer" && trace.chain !== "bitcoin";
    const asked: VerifyRequest = quick ? { ...target, scope: "answer" } : target;
    const taskKey = quick ? checkKeyOf(trace, asked)! : key;
    const running = tasks.find<Verification>(taskKey);
    if (running) return running;
    setError(null);
    const t = tasks.start<Verification>({
      key: taskKey,
      kind: "verify",
      title: `${quick ? "Facts behind the answer" : "Facts"} of ${trace.direction === "backward" ? "backward" : "forward"} from ${shortId(trace.seed)}, ${CHAIN_NAMES[trace.chain]}`,
      href: window.location.hash || "#/",
      run: (onProgress) => startTrace("verify_trace", asked, onProgress),
      // The verdict says it where the check was stopped: it is then not a full check.
      summary: (v) => verdict(v).title,
    });
    follow(t);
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
  const run = () => launch("all")?.result ?? null;
  useEffect(() => {
    if (!key) return;
    const kept = tasks.take<Verification>(key);
    let gone = false;
    if (kept && "error" in kept) setError(kept.error);
    else if (kept) setVerification(kept.value);
    else {
      const running = tasks.find<Verification>(key);
      if (running) follow(running);
      // A trace of this app run checked on an earlier visit (a reload, its link opened
      // again): the service keeps that check, so this page and every export say it (an outside
      // review: a check lost to the PDF after a reload). A saved trace's are in its case's log.
      else if (targetRef.current && recallable(targetRef.current))
        void call("verify_recall", targetRef.current).then(
          (v) => {
            if (!gone && v) setVerification((now) => now ?? v);
          },
          () => {},
        );
    }
    return () => {
      gone = true;
      watching.current?.();
      watching.current = null;
    };
    // Once per trace (the board is keyed by it).
  }, [key]);
  return { target, verification, verifying, error, start, startQuick, run };
}
