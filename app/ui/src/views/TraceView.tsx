// The trace workspace: form, graph, leads and details.

import { OtherChains, isNotFound } from "../components/OtherChains";
import { ChangeWarning } from "../components/ChangeWarning";
import { addRecent, recentEntry } from "../lib/recent";
import { type FormEvent, useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import type { TraceProgress, TraceRequest, TraceView as View } from "../api/types";
import { asksInDemo, call, isMock, startTrace } from "../api/client";
import { Btc, ErrorBox } from "../components/bits";
import { FoldedForm, RetraceAsk } from "../components/FoldedForm";
import { asksBeforeRetrace, runningText, waitNote } from "../lib/formFold";
import { askedHere, noteIntent } from "../lib/linkIntent";
import { TraceBoard, type ViewState, savedViewState } from "../components/TraceBoard";
import { ChainSwitch } from "../components/account";
import { partialNotes } from "../lib/export";
import { toTrace } from "../lib/model";
import { startAutoLook } from "../components/AutoLook";
import { finishedSummary } from "../lib/story";
import { loadLevel } from "../lib/level";
import { invalidProps, showFieldError } from "../lib/formError";
import { tasks } from "../lib/tasks";
import { extractId, formatBtc, formatElapsed, formatInt, formatUnitsShort, shortSeed } from "../lib/format";
import {
  DEFAULT_MAX_TXS,
  type TraceParams,
  href,
  paramsForSeed,
  parseRoute,
  sameTrace,
  moreUnreadable,
} from "../lib/route";
import { openedTraces } from "../lib/openedTraces";
import { type BitcoinField, DEFAULT_LIMITS, type FormState, customLimits, filledRows, fromParams, toRequest } from "../lib/btcForm";
import { MoreBitcoinPayments } from "../components/MorePayments";

/** Traces opened in this window, newest last: Back and Forward reopen them at once. */
const recent = openedTraces<View>();
const RECENT_MAX = 6;

function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}

export function TraceView({ params }: { params: TraceParams | null }) {
  const [form, setForm] = useState<FormState>(() => fromParams(params));
  const [view, setView] = useState<View | null>(null);
  /** When the result on screen was traced, if it is shown from memory; else null. */
  const [shownAgain, setShownAgain] = useState<number | null>(null);
  /** A reopened trace whose result is no longer held waits for "Trace again" (review 5, m9). */
  const [askAgain, setAskAgain] = useState(false);
  /** The request that made the trace on screen (to save it into a case). */
  const [shownRequest, setShownRequest] = useState<TraceRequest | null>(null);
  const [error, setError] = useState<unknown>(null);
  // The id of a trace that failed, for "look it up on the other chains" under a not-found (ADR-0089).
  const [failedId, setFailedId] = useState("");
  /** A problem with what was typed: shown under the form, the results stay as they were. */
  const [formError, setFormError] = useState("");
  // The field the error is about: marked, opened and focused (audit A11Y-12).
  const [errorField, setErrorField] = useState<BitcoinField | null>(null);
  const fieldError = formError ? { field: errorField, message: formError } : null;
  const errorId = useId();
  const formEl = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (formError) showFieldError(formEl.current, { field: errorField, message: formError });
  }, [formError, errorField]);
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<TraceProgress | null>(null);
  /** The budget of the trace running now, for the progress line. */
  const [runningTxs, setRunningTxs] = useState(DEFAULT_MAX_TXS);
  const [started, setStarted] = useState(0);
  const [now, setNow] = useState(0);
  /** What was on screen for the trace being shown, when it is reopened (Back, reload). */
  const [restore, setRestore] = useState<ViewState | null>(null);
  /** Said to screen readers when a trace finishes or fails. */
  const [announce, setAnnounce] = useState("");
  /** The form is open again after a run (it folds to one line once a trace is shown). */
  const [editing, setEditing] = useState(false);
  const runId = useRef(0);

  /** `fresh`: asked for with the Trace button, so never answered from this window's memory. */
  const run = useCallback(async (f: FormState, fresh = false, pressed = false) => {
    const req = toRequest(f);
    if ("message" in req) {
      setErrorField(req.field);
      setFormError(req.message);
      return;
    }
    setFormError("");
    // Every trace gets its own history entry and a link that reproduces it: Back and
    // Forward re-open earlier traces (instantly, from the local cache), and reloading or
    // sharing the link shows the same results.
    const target: TraceParams = {
      txid: req.txid,
      vout: req.vout ?? undefined,
      to: req.to ?? undefined,
      ...(req.more && req.more.length > 0
        ? { more: req.more.map((m) => ({ txid: m.txid, ...(m.vout !== null && m.vout !== undefined ? { vout: m.vout } : {}), ...(m.to ? { to: m.to } : {}) })) }
        : {}),
      direction: req.direction,
      maxHops: req.max_hops ?? undefined,
      maxTxs: req.max_txs ?? undefined,
      minBtc: f.minBtc.trim() || undefined,
      checkAddresses: req.check_addresses ?? undefined,
      share: f.share,
      mixed: f.mixed,
      from: f.from,
      asOf: f.asOf,
      look: f.look,
      through: f.through,
      own: f.own,
      run: true,
    };
    const current = parseRoute(window.location.hash);
    const url = href({ page: "trace", params: target });
    // Whether the person asked for this trace here, now: a button of this page, or the link that
    // led here. Read before the address bar takes the trace's full link, which is spelled
    // differently from the link clicked (limits, direction), and noted under the new spelling so
    // a second look within the moment answers the same.
    const asked = fresh || pressed || askedHere(window.location.hash);
    // Reopening the same trace (Back, Forward, reload) keeps what was on screen.
    let restore: ViewState | null = null;
    if (current.page === "trace" && current.params && sameTrace(current.params, target)) {
      restore = savedViewState();
      history.replaceState(history.state, "", url);
    } else {
      history.pushState(null, "", url);
    }
    if (asked) noteIntent(url);
    // Listed on the start page (the address bar changed without a page change).
    const listed = recentEntry({ page: "trace", params: target });
    const limits = customLimits(f);
    if (listed) addRecent(listed);
    const id = ++runId.current;
    setRunning(true);
    // Said once; the box with the running counts is not a live region (audit A11Y-6).
    setAnnounce("Trace started.");
    setEditing(false);
    setError(null);
    // Old results never stay on screen under a new request (it may fail).
    setView(null);
      setShownAgain(null);
      setAskAgain(false);
    setProgress(null);
    setStarted(Date.now());
    setRunningTxs(req.max_txs ?? DEFAULT_MAX_TXS);
    // A trace this page was showing goes on without it: it stays listed in the strip at the
    // bottom of the window, where it can be stopped or opened again (ADR-0036 stage 6).
    release();
    try {
      const key = JSON.stringify(req);
      const work = `btc_trace:${key}`;
      let v = !fresh ? recent.get(key) : undefined;
      // Shown from memory (this window's or the app's): the page says so, with "Trace again".
      let again = v !== undefined;
      if (!v && !fresh) {
        // It ended while no page was showing it: taken as it ended, a failure too.
        const kept = tasks.take<View>(work);
        if (kept && "error" in kept) throw kept.error;
        if (kept) v = kept.value;
      }
      if (!v && !fresh && !tasks.find(work)) {
        // Its link opened again (a reload, a new window): the app still holds the finished
        // result, so nothing is read a second time. A partial result is traced anew.
        const earlier = await call("btc_trace_recall", req).catch(() => null);
        if (id !== runId.current) return;
        if (earlier && partialNotes(earlier).length === 0) {
          v = earlier;
          again = true;
        }
      }
      if (!v && !fresh && !tasks.find(work) && asksBeforeRetrace(asked, false, isMock && !asksInDemo())) {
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
          key: work,
          kind: "trace",
          // The limits that are not the defaults are part of its name: the same payment traced
          // twice with different limits is two lines in the strip.
          title: `${listed?.label ?? "Trace"}, Bitcoin${limits.length ? ` (${limits.join(", ")})` : ""}`,
          href: url,
          run: (onProgress) => startTrace("btc_trace", req, onProgress),
          stopped: (r) => r.report.leads.some((l) => l.kind.kind === "unexplored" && l.kind.stop.reason === "stopped"),
          summary: (r) => plural(r.report.leads.length, "lead"),
        });
        setStarted(t.started);
        setProgress(t.progress());
        const unwatch = t.watch((p) => id === runId.current && setProgress(p));
        held.current = { stop: t.stop, unwatch };
        try {
          v = await t.result;
        } finally {
          if (held.current?.unwatch === unwatch) release();
        }
      }
      if (id !== runId.current) return;
      const stopped = v.report.leads.some((l) => l.kind.kind === "unexplored" && l.kind.stop.reason === "stopped");
      recent.delete(key);
      // A partial trace (stopped, or branches lost to data errors) is shown but not kept for
      // reopening: Back or reload traces it again.
      if (partialNotes(v).length === 0) recent.set(key, v);
      if (recent.size > RECENT_MAX) recent.delete(recent.keys().next().value!);
      setRestore(restore);
      setView(v);
      setShownAgain(again ? (v.generated_at ?? null) : null);
      setShownRequest(req);
      setAnnounce(finishedSummary(toTrace(v), stopped, loadLevel() === "advanced"));
      // ADR-0077 addendum: where the answer is a swept deposit address, the look one step past it
      // starts by itself, as its own task; shown again from memory, only a look already held.
      startAutoLook(toTrace(v), !again && partialNotes(v).length === 0);
    } catch (e) {
      if (id === runId.current) {
        setError(e);
        setFailedId(req.txid);
        setAnnounce("The trace failed; the reason is shown under the form.");
      }
    } finally {
      if (id === runId.current) setRunning(false);
    }
  }, []);
  /** The running trace this page is showing: how to stop it, and how to let go of it. */
  const held = useRef<{ stop: () => void; unwatch: () => void } | null>(null);
  const release = () => {
    held.current?.unwatch();
    held.current = null;
  };
  // Leaving the page lets go of a running trace without stopping it: it stays in the strip
  // (closing or reloading the window stops everything, `App.tsx`).
  useEffect(
    () => () => {
      runId.current += 1;
      release();
    },
    [],
  );

  // Start immediately when opened from a "Trace…" link.
  useEffect(() => {
    const f = fromParams(params);
    setForm(f);
    // More payments the link does not give whole (a link cut off on the way): said, never
    // run as a trace of fewer payments than it named.
    if (params && moreUnreadable(window.location.hash)) {
      setErrorField(null);
      setFormError("This link names more payments to trace together, but they could not be read (the link may be cut off). Nothing was traced: add the payments below, or open the whole link.");
    }
    if (params?.run) {
      void run(f);
    } else if (!params) {
      // A fresh trace page: drop the previous result. A trace still running goes on in the strip.
      runId.current += 1;
      release();
      setRunning(false);
      setView(null);
      setError(null);
    }
  }, [params, run]);

  useEffect(() => {
    if (!running) return;
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, [running]);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    void run(form, true);
  };
  // Changing what is traced ends a continuation: its share belongs to that seed only. A new
  // transaction id also drops limits that came with a link (an example's 3 hops).
  const set = <K extends keyof FormState>(k: K, v: FormState[K]) => {
    setFormError("");
    setForm((f) => {
      const seedChanged = k === "txid" || k === "vout" || k === "to" || k === "direction" || k === "more";
      const limit = k === "maxHops" || k === "maxTxs" || k === "minBtc" || k === "checkAddresses";
      const reset = k === "txid" && f.linkLimits && extractId(String(v)) !== extractId(f.txid);
      return {
        ...f,
        ...(reset ? { ...DEFAULT_LIMITS, linkLimits: false } : {}),
        [k]: v,
        ...(seedChanged ? { share: undefined, mixed: undefined, from: undefined, asOf: undefined, look: undefined, through: undefined } : {}),
        ...(limit ? { linkLimits: false } : {}),
      };
    });
  };
  const custom = customLimits(form);
  const trace = useMemo(() => (view ? toTrace(view) : null), [view]);
  const trail = form.from ? form.from.split(" > ") : [];
  const firstTrace = trail.length > 1 ? paramsForSeed(trail[0]!, form.direction) : null;
  const elapsed = (now - started) / 1000;
  const pace =
    progress && elapsed >= 5 && progress.txs_examined >= 5 ? progress.txs_examined / elapsed : null;
  const left = pace && progress ? Math.max(0, runningTxs - progress.txs_examined) / pace : null;
  // Many small branches were not followed: trace again with a tenth of the minimum.
  const lowerMinimum = () => {
    if (!view) return;
    const min = Math.max(1, Math.floor(view.report.min_amount / 10));
    const current = parseRoute(window.location.hash);
    void run({ ...fromParams(current.page === "trace" ? current.params : null), minBtc: formatBtc(min, 8) }, false, true);
  };

  // Every output of a transaction with likely change: the payment to trace instead (ADR-0081),
  // in the form's own row.
  const changeWarning = <ChangeWarning txid={form.txid.trim()} direction={form.direction} vout={form.vout.trim()} to={form.to.trim()} />;

  return (
    <div className="workspace">
      <button
        type="button"
        className="skip-link"
        onClick={() => document.querySelector<HTMLElement>(".side-scroll")?.focus()}
      >
        Skip to results
      </button>
      <h1 className="sr-only">Trace</h1>
      <p className="sr-only" role="status" aria-live="polite">
        {announce}
      </p>
      {askAgain && !running && <RetraceAsk onRun={() => void run(form, true)} />}
      {trace && !running && !editing && !formError ? (
        <FoldedForm
          facts={{ chain: "Bitcoin", direction: form.direction, id: form.txid.trim(), to: form.to.trim() || null, vout: form.vout.trim() ? Number(form.vout.trim()) : null, more: filledRows(form).length, amount: `${formatUnitsShort(trace.seedAmount, trace.seedAsset.decimals)} ${trace.seedAsset.symbol}` }}
          onEdit={() => {
            setEditing(true);
            requestAnimationFrame(() => document.querySelector<HTMLInputElement>(".trace-form input")?.focus());
          }}
          again={shownAgain !== null ? { tracedAt: shownAgain, run: () => void run(form, true) } : null}
        >
          {changeWarning}
        </FoldedForm>
      ) : (
      <form className="trace-form" onSubmit={submit} aria-label="Trace settings" ref={formEl}>
        <ChainSwitch chain="bitcoin" />
        <label className="field">
          <span>Transaction id</span>
          <input
            name="txid"
            data-field="txid"
            {...invalidProps(fieldError, "txid", errorId)}
            value={form.txid}
            onChange={(e) => set("txid", e.target.value)}
            placeholder="64-character transaction id"
            spellCheck={false}
            autoComplete="off"
          />
        </label>
        <label className="field">
          <span>Output #</span>
          <input className="narrow" data-field="vout" {...invalidProps(fieldError, "vout", errorId)} value={form.vout} onChange={(e) => set("vout", e.target.value)} inputMode="numeric" placeholder="all" />
        </label>
        <label className="field">
          <span>or paid to address</span>
          <input
            data-field="to"
            {...invalidProps(fieldError, "to", errorId)}
            value={form.to}
            onChange={(e) => set("to", e.target.value)}
            placeholder="optional"
            spellCheck={false}
            style={{ width: "22ch", fontFamily: "var(--mono)", fontSize: "var(--text-s)" }}
          />
        </label>
        <div className="field">
          <span>Direction</span>
          <div className="segmented" role="group" aria-label="Direction">
            <button type="button" aria-pressed={form.direction === "forward"} onClick={() => set("direction", "forward")}>
              Where did it go?
            </button>
            <button type="button" aria-pressed={form.direction === "backward"} onClick={() => set("direction", "backward")}>
              Where did it come from?
            </button>
          </div>
        </div>
        <button type="submit" className="btn primary" disabled={running}>
          {running ? "Tracing…" : "Trace"}
        </button>
        <MoreBitcoinPayments rows={form.more ?? []} onChange={(rows) => set("more", rows)} error={fieldError} errorId={errorId} />
        {custom.length > 0 && (
          <p className="custom-limits small" role="note">
            Not the default limits: {custom.join(", ")}.{" "}
            <button
              type="button"
              className="btn subtle"
              disabled={running}
              onClick={() => setForm((f) => ({ ...f, ...DEFAULT_LIMITS, linkLimits: false }))}
            >
              Use the defaults
            </button>
          </p>
        )}
        {form.asOf !== undefined && (
          <p className="continuation" role="note">
            <strong>As of block {formatInt(form.asOf)}:</strong> spends in later blocks are ignored, so funds are shown where
            they were then. Address activity (busy-wallet checks) and labels are today's.{" "}
            <button type="button" className="btn subtle" disabled={running} onClick={() => void run({ ...form, asOf: undefined }, false, true)}>
              Trace on today's chain instead
            </button>
          </p>
        )}
        {form.share !== undefined && (
          <p className="continuation" role="note">
            Continuing{" "}
            {trail.length > 0 ? (
              <>
                the trace from <span className="mono">{shortSeed(trail[trail.length - 1]!)}</span>
                {trail.length > 1 && (
                  <>
                    {" "}
                    (step {trail.length} of a trail that started at{" "}
                    {firstTrace ? (
                      <a className="mono" href={href({ page: "trace", params: firstTrace })}>
                        {shortSeed(trail[0]!)}
                      </a>
                    ) : (
                      <span className="mono">{shortSeed(trail[0]!)}</span>
                    )}
                    )
                  </>
                )}
              </>
            ) : (
              "an earlier trace"
            )}
            : following only <Btc sats={form.share} /> of this output, the share that came from it
            {form.mixed ? " (already mixed with other funds, so amounts are proportional shares)" : ""}.{" "}
            <button
              type="button"
              className="btn subtle"
              disabled={running}
              onClick={() => void run({ ...form, share: undefined, mixed: undefined }, false, true)}
            >
              Trace the whole output instead
            </button>
          </p>
        )}
        <details>
          <summary>Limits and options</summary>
          <div className="more">
            <label className="field">
              <span>Max hops</span>
              <input className="narrow" data-field="maxHops" {...invalidProps(fieldError, "maxHops", errorId)} value={form.maxHops} onChange={(e) => set("maxHops", e.target.value)} inputMode="numeric" />
            </label>
            <label className="field">
              <span>Max transactions to fetch</span>
              <input className="narrow" data-field="maxTxs" {...invalidProps(fieldError, "maxTxs", errorId)} value={form.maxTxs} onChange={(e) => set("maxTxs", e.target.value)} inputMode="numeric" />
            </label>
            <label className="field">
              <span>Ignore branches under (BTC)</span>
              <input data-field="minBtc" {...invalidProps(fieldError, "minBtc", errorId)} value={form.minBtc} onChange={(e) => set("minBtc", e.target.value)} placeholder="0.1% of the amount" style={{ width: "16ch" }} />
            </label>
            <label className="check">
              <input type="checkbox" checked={form.checkAddresses} onChange={(e) => set("checkAddresses", e.target.checked)} />
              <span>
                Check address activity
                <br />
                <span className="muted small">Detects busy exchange and service wallets. Slower on first run.</span>
              </span>
            </label>
            <label className="check">
              <input type="checkbox" checked={form.own === true} onChange={(e) => set("own", e.target.checked)} />
              <span>This is my own payment</span>
            </label>
          </div>
        </details>
        {formError && (
          <p className="form-error" role="alert" id={errorId}>
            {formError}
          </p>
        )}
        {changeWarning}
      </form>
      )}

      <TraceBoard
        trace={trace}
        own={form.own === true}
        save={view && shownRequest ? { kind: "bitcoin", request: shownRequest, view } : null}
        running={running}
        error={error}
        restore={restore}
        onLowerMinimum={running ? undefined : lowerMinimum}
        canvasEmpty={
          <div className="canvas-empty">
            <div>
              {/* A not-found says what it found where the prompt would be: the prompt is left out then. */}
              {!(isNotFound(error) && failedId) && (
                <>
                <h2>Follow a payment</h2>
                <p>Enter a transaction id above.</p>
                <details className="fold">
                  <summary>How it works</summary>
                  <p>
                    To follow one payment, add the output number or the address it paid. ChainTrail follows the money until it
                    reaches an exchange, a mixer or another service, or until the limits you set.
                  </p>
                </details>
                </>
              )}
              <ErrorBox error={error} />
              {isNotFound(error) && failedId && <OtherChains id={failedId} chain="bitcoin" />}
            </div>
          </div>
        }
        canvasRunning={
          <div className="canvas-empty">
            <div className="progress">
              <div className="track" />
              <strong>Following the funds… {formatElapsed(now - started)}</strong>
              <span className="muted small">
                {runningText(
                  "bitcoin",
                  progress && { read: progress.txs_examined, waiting: progress.pending, leads: progress.leads },
                  runningTxs,
                )}
              </span>
              <span className="small">{waitNote("bitcoin")}</span>
              {pace !== null && (
                <span className="muted small">
                  {pace.toFixed(1)} transactions a second
                  {left !== null && left > 0
                    ? `; at most about ${formatElapsed(left * 1000)} left at this pace (it often ends sooner)`
                    : ""}
                  .
                </span>
              )}
              <button type="button" className="btn" onClick={() => held.current?.stop()}>
                Stop and show what was found
              </button>
            </div>
          </div>
        }
      />
    </div>
  );
}
