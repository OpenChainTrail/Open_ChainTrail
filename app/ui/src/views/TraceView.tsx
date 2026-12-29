// The trace workspace: form, graph, leads and details.

import { OtherChains, isNotFound } from "../components/OtherChains";
import { ChangeWarning } from "../components/ChangeWarning";
import { type FormEvent, useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import type { TraceRequest, TraceView as View } from "../api/types";
import { call, startTrace } from "../api/client";
import { Btc, ErrorBox } from "../components/bits";
import { FoldedForm, RetraceAsk } from "../components/FoldedForm";
import { factsOfResult, formAsTraced, runningText, stillToRead, waitNote } from "../lib/formFold";
import { TraceBoard } from "../components/TraceBoard";
import { ChainSwitch } from "../components/account";
import { toTrace } from "../lib/model";
import { addressPage } from "../lib/addressTyped";
import { invalidProps, showFieldError } from "../lib/formError";
import { extractId, formatBtc, formatElapsed, formatWait, formatInt, formatUnitsShort, shortSeed } from "../lib/format";
import {
  DEFAULT_MAX_TXS,
  type TraceParams,
  href,
  bareSeed,
  paramsForSeed,
  parseRoute,
  sameTrace,
  moreUnreadable,
} from "../lib/route";
import { type BitcoinField, DEFAULT_LIMITS, type FormState, customLimits, filledRows, fromParams, toRequest } from "../lib/btcForm";
import { MoreBitcoinPayments } from "../components/MorePayments";
import { useTraceRun } from "../components/traceRun";
import { readingNow } from "../lib/progress";

export function TraceView({ params }: { params: TraceParams | null }) {
  const [form, setForm] = useState<FormState>(() => fromParams(params));
  const page = useTraceRun<FormState, TraceRequest, View>();
  const { shown, askAgain, error, failedId, running, progress, started, now, editing, setEditing, keepOnly, clear } = page;
  const view = shown?.view ?? null;
  /** A problem with what was typed: shown under the form, the results stay as they were. */
  const [formError, setFormError] = useState("");
  // The field the error is about: marked, opened and focused.
  const [errorField, setErrorField] = useState<BitcoinField | null>(null);
  const fieldError = formError ? { field: errorField, message: formError } : null;
  const errorId = useId();
  const formEl = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (formError) showFieldError(formEl.current, { field: errorField, message: formError });
  }, [formError, errorField]);
  /** `fresh`: asked for with the Trace button, so never answered from this window's memory. */
  const start = page.run;
  const run = useCallback(
    async (f: FormState, fresh = false, pressed = false, heldOnly = false) => {
      const req = toRequest(f);
      if ("message" in req) {
        setErrorField(req.field);
        setFormError(req.message);
        return;
      }
      setFormError("");
      const params: TraceParams = {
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
        pastStart: f.pastStart,
        chained: f.chained,
        matched: f.matched,
        own: f.own,
        run: true,
      };
      const limits = customLimits(f);
      await start(
        f,
        {
          req,
          command: "btc_trace",
          target: { page: "trace", params },
          same: (r) => r.page === "trace" && r.params !== null && sameTrace(r.params, params),
          id: req.txid,
          budget: req.max_txs ?? DEFAULT_MAX_TXS,
          // The limits that are not the defaults are part of its name: the same payment traced
          // twice with different limits is two lines in the strip.
          title: (listed) => `${listed ?? "Trace"}, Bitcoin${limits.length ? ` (${limits.join(", ")})` : ""}`,
          start: (onProgress) => startTrace("btc_trace", req, onProgress),
          recall: () => call("btc_trace_recall", req),
        },
        fresh,
        pressed,
        heldOnly,
      );
    },
    [start],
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
    } else if (params) {
      // A link that names a trace without running it: another trace's result never stays under it.
      const req = toRequest(f);
      keepOnly("message" in req ? null : req);
      // Its result is shown where it is still held (nothing is read for that); otherwise the form
      // stays, with "Trace" to press.
      if (!("message" in req)) void run(f, false, false, true);
    } else {
      clear();
    }
  }, [params, run, keepOnly, clear]);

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
        ...(seedChanged ? { share: undefined, mixed: undefined, from: undefined, asOf: undefined, look: undefined, through: undefined, pastStart: undefined, chained: undefined, matched: undefined } : {}),
        ...(limit ? { linkLimits: false } : {}),
      };
    });
  };
  const custom = customLimits(form);
  const trace = useMemo(() => (view ? toTrace(view) : null), [view]);
  const trail = form.from ? form.from.split(" > ") : [];
  const firstTrace = trail.length > 1 ? paramsForSeed(bareSeed(trail[0]!), form.direction) : null;
  const elapsed = (now - started) / 1000;
  const pace =
    progress && elapsed >= 5 && progress.txs_examined >= 5 ? progress.txs_examined / elapsed : null;
  const most = progress?.to_read ? stillToRead(progress.to_read) : Math.max(0, page.budget - (progress?.txs_examined ?? 0));
  const left = pace ? most / pace : null;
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

  // What the folded line says, and what "Edit" opens the form with: the result's own facts.
  const shownFacts = trace && shown ? factsOfResult({ chain: "Bitcoin", direction: shown.form.direction, id: shown.form.txid.trim(), to: shown.form.to.trim() || null, vout: shown.form.vout.trim() ? Number(shown.form.vout.trim()) : null, more: filledRows(shown.form).length, amount: `${formatUnitsShort(trace.seedAmount, trace.seedAsset.decimals)} ${trace.seedAsset.symbol}` }, { direction: trace.direction, start: trace.starts[0] }) : null;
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
        {page.announce}
      </p>
      {askAgain && !running && <RetraceAsk onRun={() => void run(form, true)} />}
      {trace && shown && !running && !editing && !formError ? (
        <FoldedForm
          facts={shownFacts!}
          onEdit={() => {
            setForm(formAsTraced(shown.form, shownFacts!));
            setEditing(true);
            requestAnimationFrame(() => document.querySelector<HTMLInputElement>(".trace-form input")?.focus());
          }}
          again={shown.again !== null ? { tracedAt: shown.again, run: () => void run(shown.form, true) } : null}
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
        {/* The address first: it is what a person knows of the payment they mean. */}
        <div className="field-pair">
          <label className="field">
            <span>The address paid</span>
            <input
              data-field="to"
              {...invalidProps(fieldError, "to", errorId)}
              value={form.to}
              onChange={(e) => set("to", e.target.value)}
              placeholder="optional"
              spellCheck={false}
              style={{ width: "19ch", fontFamily: "var(--mono)", fontSize: "var(--text-s)" }}
            />
          </label>
          <label className="field" title="A transaction can make several payments. Its outputs are numbered from 0, in the order an explorer lists them; empty traces them all">
            <span>or output number</span>
            <input className="narrow" data-field="vout" {...invalidProps(fieldError, "vout", errorId)} value={form.vout} onChange={(e) => set("vout", e.target.value)} inputMode="numeric" placeholder="all" />
          </label>
        </div>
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
              <span>Most steps from the start</span>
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
            {errorField === "txid" && addressPage(form.txid) && (
              <>
                {" "}
                <a href={addressPage(form.txid)!}>Look up this address</a>
              </>
            )}
          </p>
        )}
        {changeWarning}
      </form>
      )}

      <TraceBoard
        trace={trace}
        own={form.own === true}
        save={shown ? { kind: "bitcoin", request: shown.req, view: shown.view, own: form.own === true } : null}
        running={running}
        error={error}
        restore={page.restore}
        onLowerMinimum={running ? undefined : lowerMinimum}
        canvasEmpty={
          <div className="canvas-empty">
            <div>
              {/* A not-found says what it found where the prompt would be: the prompt is left out then. */}
              {!(isNotFound(error) && failedId) && (
                <>
                <h2>Follow a payment</h2>
                <p>
                  Enter a transaction id above, or see what an answer looks like: <a href={href({ page: "home" })}>examples</a> are on the start page.
                </p>
                <details className="fold">
                  <summary>How it works</summary>
                  <p>
                    To follow one payment, add the output number or the address it paid. OpenChainTrail follows the money until it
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
              {readingNow(progress) && <span className="small">{readingNow(progress)}</span>}
              <span className="muted small">
                {runningText(
                  "bitcoin",
                  progress && { read: progress.txs_examined, waiting: progress.pending, leads: progress.leads, toRead: progress.to_read },
                  page.budget,
                )}
              </span>
              <span className="small">{waitNote("bitcoin", now - started)}</span>
              {pace !== null && (
                <span className="muted small">
                  {pace.toFixed(1)} transactions a second
                  {left !== null && left > 0
                    ? `; at most about ${formatWait(left)} left at this pace (it often ends sooner)`
                    : ""}
                  .
                </span>
              )}
              <button type="button" className="btn" onClick={() => page.stop()}>
                Stop and show what was found
              </button>
            </div>
          </div>
        }
      />
    </div>
  );
}
