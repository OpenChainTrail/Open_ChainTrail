// The look one step past a sweep, made without being asked (ADR-0077 addendum): where a forward
// trace's answer is an unnamed deposit address a service sweeps, the one-step trace the button
// "Look one step past the sweep" starts is started when the trace finishes. It is the very same
// request, run through `lib/tasks.ts` as its own listed task (it can be stopped there), and its
// result is a lead said in one line under the headline; the trace's own amounts, ends and report
// stay as they are.

import { useSyncExternalStore } from "react";
import { type FollowRoute, type FollowView, recallFollow, startFollow } from "./follow";
import { type MLead, type Trace, toTrace } from "./model";
import { lookPastResult, offersLookPast } from "./nextSteps";
import { labelName } from "./names";
import { partialNotes } from "./export";

/** The answer's lead the look is made for: the first lead of the answer's first bar, and only
 * where the button itself is offered there (a sweep of deposits, never a busy wallet). */
export function autoLookLead(t: Trace, first: number | null | undefined): number | null {
  if (first === null || first === undefined) return null;
  const l: MLead | undefined = t.leads[first];
  return l && offersLookPast(t, l) ? first : null;
}

/** What the look found, in one line for under the headline. A label is said as a label. */
export function autoLookLine(result: Trace): { reached: boolean; line: string; text: string } {
  const r = lookPastResult(result);
  if (r.reached) {
    const names = [...new Set(r.leads.map((i) => labelName(result.leads[i]!.title)))];
    return {
      reached: true,
      line: `Looked one step further: it was swept into a wallet labelled ${names.join(", ")} (a label, not proof).`,
      text: r.text,
    };
  }
  if (r.split)
    return { reached: false, line: "Looked one step further: it was paid on to several places, which does not show who runs it, so it stays unnamed.", text: r.text };
  if (r.tooBusy) return { reached: false, line: "Looked one step further: the wallet is too busy for a short look, so it stays unnamed.", text: r.text };
  return { reached: false, line: "Looked one step further: the wallet it was swept into is not labelled either.", text: r.text };
}

/** What a finished look found, as kept with a saved trace and printed in a report made from it. */
export interface KeptLook {
  reached: boolean;
  line: string;
  text: string;
  /** The wallet the deposit was swept into, where the sweep went to one place. */
  address: string | null;
}

export type Look =
  | { state: "running"; stop: () => void }
  | { state: "done"; view: FollowView }
  /** Made before the trace was saved: what it found, kept with the saved trace. */
  | { state: "kept"; found: KeptLook }
  | { state: "stopped" }
  | { state: "failed" };

// Kept by the trace's own result (the object the page shows), so a look belongs to one run of a
// trace and goes when its result does.
const looks = new WeakMap<object, Look>();
const listeners = new Set<() => void>();
const set = (of: object, l: Look) => {
  looks.set(of, l);
  for (const f of listeners) f();
};

export function lookOf(of: object): Look | null {
  return looks.get(of) ?? null;
}

/** The look of a trace's result, as it changes. */
export function useLook(of: object): Look | null {
  return useSyncExternalStore(
    (f) => {
      listeners.add(f);
      return () => listeners.delete(f);
    },
    () => lookOf(of),
  );
}

/** Starts the look for a trace that has just finished, once. A result already held (the same
 * look made before) is taken without a request. `start` false: only a held result is taken
 * (a trace shown again from memory reads nothing on its own). */
export function beginLook(of: object, route: FollowRoute, start = true): void {
  if (looks.has(of)) return;
  // Held while the recall is asked, so a second call starts nothing.
  set(of, { state: "running", stop: () => {} });
  void recallFollow(route).then((held) => {
    if (held) return set(of, { state: "done", view: held });
    if (!start) {
      looks.delete(of);
      for (const f of listeners) f();
      return;
    }
    let task;
    try {
      task = startFollow(route, "One step past the sweep");
    } catch {
      // As many as may run are running: the button stays, nothing is queued unseen.
      return set(of, { state: "failed" });
    }
    if (!task) return set(of, { state: "failed" });
    set(of, { state: "running", stop: task.stop });
    const unwatch = task.watch();
    task.result.then(
      (v) => {
        unwatch();
        set(of, partialNotes(v).length === 0 ? { state: "done", view: v } : { state: "stopped" });
      },
      () => {
        unwatch();
        set(of, { state: "failed" });
      },
    );
  });
}

/** What a trace's look found, once it is finished: for the reports, and to keep with a saved trace. */
export function lookFound(of: object): KeptLook | null {
  const l = lookOf(of);
  if (l?.state === "kept") return l.found;
  if (l?.state !== "done") return null;
  const result = toTrace(l.view);
  const paid = new Set(result.flows.filter((f) => f.hop <= 1).map((f) => f.to));
  return { ...autoLookLine(result), address: paid.size === 1 ? [...paid][0]! : null };
}

/** Shows a saved trace's look again as it was kept (before: the saved trace offered the same look
 * again, and a report made from it left out the wallet the money was swept into). Nothing is read. */
export function restoreLook(of: object, kept: unknown): void {
  const k = kept as Partial<KeptLook> | null | undefined;
  if (looks.has(of) || typeof k?.line !== "string" || typeof k.text !== "string") return;
  // Before anything shows it, while the saved trace is first drawn: nobody to tell.
  looks.set(of, { state: "kept", found: { reached: k.reached === true, line: k.line, text: k.text, address: typeof k.address === "string" ? k.address : null } });
}

/** A finished look as the line under the headline. */
export function lookLine(l: Look | null): ReturnType<typeof autoLookLine> | null {
  return l?.state === "kept" ? l.found : l?.state === "done" ? autoLookLine(toTrace(l.view)) : null;
}
