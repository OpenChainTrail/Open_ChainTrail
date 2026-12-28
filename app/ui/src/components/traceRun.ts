// Running a trace on its own page, for both trace pages (`views/TraceView.tsx`,
// `views/AccountTraceView.tsx`): the address bar, the results kept for Back and Forward, the
// app's own memory of a finished trace, the ask before a second run, and the strip of running
// work. A page says what its form asks for (`TraceAsk`); this says what is on screen.
//
// The rule that matters most here: a result is shown with the form that made it (`shown`), so the
// line above a result always names the trace below it, and a link to another trace drops the
// result before anything else is drawn.

import { useCallback, useEffect, useRef, useState } from "react";
import { asksInDemo, isMock } from "../api/client";
import type { AccountTraceView, TraceProgress, TraceView } from "../api/types";
import { partialNotes } from "../lib/export";
import { asksBeforeRetrace } from "../lib/formFold";
import { loadLevel } from "../lib/level";
import { askedHere, noteIntent } from "../lib/linkIntent";
import { toTrace } from "../lib/model";
import { openedTraces } from "../lib/openedTraces";
import { addRecent, recentEntry } from "../lib/recent";
import { type Route, href, parseRoute } from "../lib/route";
import { finishedSummary, leadsCountText } from "../lib/story";
import { tasks } from "../lib/tasks";
import { startAutoLook } from "./AutoLook";
import { readWorth } from "../lib/worth";
import { markFresh } from "../lib/carryOn";
import { type ViewState, savedViewState } from "./TraceBoard";

/** What a form asks for: the request, and the link that reproduces it. */
export interface TraceAsk<Req, View> {
  req: Req;
  /** The command, which names the work in the strip and the results kept. */
  command: "btc_trace" | "account_trace";
  target: Route;
  /** Whether an address already names this trace. */
  same: (current: Route) => boolean;
  /** The transaction traced, for a not-found. */
  id: string;
  /** The transactions or addresses the trace may read, for the progress line. */
  budget: number;
  /** Its name in the strip, given how the start page lists it. */
  title: (listed: string | undefined) => string;
  start: (onProgress: (p: TraceProgress) => void) => ReturnType<Parameters<typeof tasks.start<View>>[0]["run"]>;
  recall: () => Promise<View | null>;
}

export interface Shown<Form, Req, View> {
  view: View;
  /** The request that made it (to save it into a case). */
  req: Req;
  /** The form that made it: the line above the result is written from this. */
  form: Form;
  /** When it was traced, if it is shown from memory; else null. */
  again: number | null;
}

/** Results opened in this window, newest last: Back and Forward reopen them at once. */
const recent = openedTraces<TraceView | AccountTraceView>();
const RECENT_MAX = 6;

/** Whether what is on screen belongs under a link that does not run by itself: only the very
 * trace the link names may stay. */
export function staysUnder<Req>(shown: { req: Req } | null, asked: Req | null): boolean {
  return shown !== null && asked !== null && JSON.stringify(shown.req) === JSON.stringify(asked);
}

function wasStopped(v: TraceView | AccountTraceView): boolean {
  return v.report.leads.some((l) => l.kind.kind === "unexplored" && l.kind.stop.reason === "stopped");
}

export function useTraceRun<Form, Req, View extends TraceView | AccountTraceView>() {
  const [shown, setShown] = useState<Shown<Form, Req, View> | null>(null);
  /** A reopened trace whose result is no longer held waits for "Trace again". */
  const [askAgain, setAskAgain] = useState(false);
  const [error, setError] = useState<unknown>(null);
  // The id of a trace that failed, for "look it up on the other chains" under a not-found (ADR-0089).
  const [failedId, setFailedId] = useState("");
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<TraceProgress | null>(null);
  /** The budget of the trace running now, for the progress line. */
  const [budget, setBudget] = useState(0);
  const [started, setStarted] = useState(0);
  const [now, setNow] = useState(0);
  /** What was on screen for the trace being shown, when it is reopened (Back, reload). */
  const [restore, setRestore] = useState<ViewState | null>(null);
  /** Said to screen readers when a trace finishes or fails. */
  const [announce, setAnnounce] = useState("");
  /** The form is open again after a run (it folds to one line once a trace is shown). */
  const [editing, setEditing] = useState(false);
  const runId = useRef(0);
  const shownNow = useRef(shown);
  shownNow.current = shown;
  /** The running trace this page is showing: how to stop it, and how to let go of it. */
  const held = useRef<{ stop: () => void; unwatch: () => void } | null>(null);
  const release = useCallback(() => {
    held.current?.unwatch();
    held.current = null;
  }, []);

  /** A mark of now: `still()` says whether nothing else was asked for since. */
  const mark = useCallback(() => {
    const at = runId.current;
    return () => at === runId.current;
  }, []);

  /** Drops the result on screen. A trace still running goes on in the strip. */
  const clear = useCallback(() => {
    runId.current += 1;
    release();
    setRunning(false);
    setShown(null);
    setError(null);
    setAskAgain(false);
    setEditing(false);
    setAnnounce("");
  }, [release]);

  /** The page's link changed to one that does not run by itself: the result on screen stays only
   * if it is that link's own. */
  const keepOnly = useCallback(
    (req: Req | null) => {
      if (!staysUnder(shownNow.current, req)) clear();
    },
    [clear],
  );

  /** `fresh`: asked for with the Trace button, so never answered from this window's memory.
   * `heldOnly`: a link that names a trace without running it (the start page's "Recently opened"):
   * its result is shown where this window or the app still holds it, and nothing is read otherwise. */
  const run = useCallback(
    async (form: Form, ask: TraceAsk<Req, View>, fresh = false, pressed = false, heldOnly = false) => {
      const { req } = ask;
      // Every trace gets its own history entry and a link that reproduces it: Back and
      // Forward re-open earlier traces (instantly, from the local cache), and reloading or
      // sharing the link shows the same results.
      const url = href(ask.target);
      // Whether the person asked for this trace here, now: a button of this page, or the link that
      // led here. Read before the address bar takes the trace's full link, which is spelled
      // differently from the link clicked (limits, direction), and noted under the new spelling so
      // a second look within the moment answers the same.
      const asked = fresh || pressed || askedHere(window.location.hash);
      // Reopening the same trace (Back, Forward, reload) keeps what was on screen.
      let kept: ViewState | null = null;
      if (heldOnly) {
        kept = savedViewState();
      } else if (ask.same(parseRoute(window.location.hash))) {
        kept = savedViewState();
        history.replaceState(history.state, "", url);
      } else {
        history.pushState(null, "", url);
      }
      if (asked) noteIntent(url);
      // Listed on the start page (the address bar changed without a page change).
      const listed = recentEntry(ask.target);
      if (listed && !heldOnly) addRecent(listed);
      const id = ++runId.current;
      setRunning(true);
      // Said once; the box with the running counts is not a live region.
      setAnnounce("Trace started.");
      setEditing(false);
      setError(null);
      // Old results never stay on screen under a new request (it may fail).
      setShown(null);
      setAskAgain(false);
      setProgress(null);
      const begun = Date.now();
      setStarted(begun);
      // The clock with it: a page that counts from a clock still at 0 (1970) worked out millions of minutes.
      setNow(begun);
      setBudget(ask.budget);
      // A trace this page was showing goes on without it: it stays listed in the strip at the
      // bottom of the window, where it can be stopped or opened again (ADR-0036 stage 6).
      release();
      try {
        const key = `${ask.command}:${JSON.stringify(req)}`;
        let v = !fresh ? (recent.get(key) as View | undefined) : undefined;
        // Shown from memory (this window's or the app's): the page says so, with "Trace again".
        let again = v !== undefined;
        if (!v && !fresh) {
          // It ended while no page was showing it: taken as it ended, a failure too.
          const ended = tasks.take<View>(key);
          if (ended && "error" in ended) throw ended.error;
          if (ended) v = ended.value;
        }
        if (!v && !fresh && !tasks.find(key)) {
          // Its link opened again (a reload, a new window): the app still holds the finished
          // result, so nothing is read a second time. A partial result is traced anew; one that met a
          // wallet too busy to read through is whole (`limitNotes`): a second run gives the same.
          const earlier = await ask.recall().catch(() => null);
          if (id !== runId.current) return;
          if (earlier && partialNotes(earlier).length === 0) {
            v = earlier;
            again = true;
          }
        }
        if (!v && !tasks.find(key) && heldOnly) {
          // The link names the trace without running it and nothing holds its result: the form
          // filled in, with "Trace" to press.
          setAskAgain(true);
          setEditing(true);
          setAnnounce("The result of this trace is not held here any more. Nothing has been read: press Trace to run it.");
          return;
        }
        if (!v && !fresh && !tasks.find(key) && asksBeforeRetrace(asked, false, isMock && !asksInDemo())) {
          // Not asked for in this window just now, and its result is not held: the form filled in,
          // with "Trace" to press; nothing is sent unasked.
          setAskAgain(true);
          setEditing(true);
          setAnnounce("This link names a trace whose result is not held here. Nothing has been read: press Trace to run it.");
          return;
        }
        if (!v) {
          // Started here, or joined where the same trace is already running.
          const t = tasks.start<View>({
            key,
            kind: "trace",
            title: ask.title(listed?.label),
            href: url,
            run: ask.start,
            stopped: wasStopped,
            summary: (r) => leadsCountText(toTrace(r), loadLevel() === "advanced"),
          });
          setStarted(t.started);
          setProgress(t.progress() as TraceProgress | null);
          const unwatch = t.watch((p) => id === runId.current && setProgress(p as TraceProgress));
          held.current = { stop: t.stop, unwatch };
          try {
            v = await t.result;
          } finally {
            if (held.current?.unwatch === unwatch) release();
          }
        }
        if (id !== runId.current) return;
        const whole = partialNotes(v).length === 0;
        recent.delete(key);
        // A partial trace (stopped, or branches lost to data errors) is shown but not kept for
        // reopening: Back or reload traces it again.
        if (whole) recent.set(key, v);
        if (recent.size > RECENT_MAX) recent.delete(recent.keys().next().value!);
        // ADR-0104 addendum: a trace that has just finished here, whole, carries on by itself on
        // the other chain where a bridge delivered it or a swap's payment out is shown.
        // In the demo any id shows a recorded trace, so the trace carried on would be an unrelated
        // one: only with `&carry=1` (the swap's demo and its browser check).
        if (!again && whole && (!isMock || new URLSearchParams(window.location.search).has("carry"))) markFresh(v);
        setRestore(kept);
        setShown({ view: v, req, form, again: again ? (v.generated_at ?? null) : null });
        const trace = toTrace(v);
        setAnnounce(finishedSummary(trace, wasStopped(v), loadLevel() === "advanced"));
        // ADR-0077 addendum: where the answer is a swept deposit address, the look one step past it
        // starts by itself, as its own task; shown again from memory, only a look already held.
        startAutoLook(trace, !again && whole);
        readWorth(trace);
      } catch (e) {
        if (id === runId.current) {
          setError(e);
          setFailedId(ask.id);
          setAnnounce("The trace failed; the reason is shown under the form.");
        }
      } finally {
        if (id === runId.current) setRunning(false);
      }
    },
    [release],
  );

  // Leaving the page lets go of a running trace without stopping it: it stays in the strip
  // (closing or reloading the window stops everything, `App.tsx`).
  useEffect(
    () => () => {
      runId.current += 1;
      release();
    },
    [release],
  );

  useEffect(() => {
    if (!running) return;
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, [running]);

  const stop = useCallback(() => held.current?.stop(), []);

  return { shown, askAgain, error, failedId, running, progress, budget, started, now, restore, announce, editing, setEditing, mark, clear, keepOnly, run, stop };
}
