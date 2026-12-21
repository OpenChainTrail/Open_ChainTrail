// The trace workspace for Ethereum and Tron: a form for what one transaction paid one
// address in one asset, the allocation rule and the limits; the results are the same board
// as for Bitcoin (components/TraceBoard), fed through the trace model.

import { OtherChains, isNotFound } from "../components/OtherChains";
import { addRecent, recentEntry } from "../lib/recent";
import { type FormEvent, useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { asksInDemo, call, isMock, startTrace } from "../api/client";
import { tasks } from "../lib/tasks";
import type {
  AccountChain,
  AccountTraceRequest,
  AccountTraceView as View,
  AccountTxView,
  AllocationRule,
  TraceProgress,
} from "../api/types";
import { ChainSwitch } from "../components/account";
import { Amount, ErrorBox } from "../components/bits";
import { isKeyRequired, onKeysChanged } from "../lib/keys";
import { FoldedForm, RetraceAsk } from "../components/FoldedForm";
import { asksBeforeRetrace, runningText, waitNote } from "../lib/formFold";
import { askedHere, noteIntent } from "../lib/linkIntent";
import { TraceBoard, type ViewState, savedViewState } from "../components/TraceBoard";
import { CHAIN_NAMES, isEvm, knownDecimals, NATIVE, sameAsset } from "../lib/assets";
import { partialNotes } from "../lib/export";
import {
  extractId,
  formatElapsed,
  formatInt,
  formatUnits,
  formatUnitsShort,
  isAccountTxHash,
  shortId,
  shortSeed,
} from "../lib/format";
import { loadLevel, useAdvanced } from "../lib/level";
import { startAutoLook } from "../components/AutoLook";
import { finishedSummary } from "../lib/story";
import { readingNow } from "../lib/progress";
import { type AccountField, DEFAULT_LIMITS, type FormState, customLimits, filledRows, fromParams, toAccountRequest } from "../lib/accountForm";
import { MoreAccountPayments } from "../components/MorePayments";
import { invalidProps, showFieldError } from "../lib/formError";
import { RULE_HELP, RULE_NAMES, toTrace, traceTokens } from "../lib/model";
import {
  type AccountTraceParams,
  DEFAULT_MAX_ADDRESSES,
  href,
  paramsForAccountSeed,
  parseRoute,
  sameAccountTrace,
  moreUnreadable,
} from "../lib/route";
import { openedTraces } from "../lib/openedTraces";

/** Traces opened in this window, newest last: Back and Forward reopen them at once. */
const recent = openedTraces<View>();
const RECENT_MAX = 6;

const RULES: AllocationRule[] = ["pro_rata", "fifo", "lifo", "libr", "poison"];

function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}

export function AccountTraceView({ chain, params }: { chain: AccountChain; params: AccountTraceParams | null }) {
  const [form, setForm] = useState<FormState>(() => fromParams(params));
  const [view, setView] = useState<View | null>(null);
  /** When the result on screen was traced, if it is shown from memory; else null. */
  const [shownAgain, setShownAgain] = useState<number | null>(null);
  /** A reopened trace whose result is no longer held waits for "Trace again" (review 5, m9). */
  const [askAgain, setAskAgain] = useState(false);
  /** The request that made the trace on screen (to save it into a case). */
  const [shownRequest, setShownRequest] = useState<AccountTraceRequest | null>(null);
  const [error, setError] = useState<unknown>(null);
  // The id of a trace that failed, for "look it up on the other chains" under a not-found (ADR-0089).
  const [failedId, setFailedId] = useState("");
  /** A problem with what was typed: shown under the form, the results stay as they were. */
  const [formError, setFormError] = useState("");
  // The field the error is about: marked, opened and focused (audit A11Y-12).
  const [errorField, setErrorField] = useState<AccountField | null>(null);
  const fieldError = formError ? { field: errorField, message: formError } : null;
  const errorId = useId();
  const formEl = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (formError) showFieldError(formEl.current, { field: errorField, message: formError });
  }, [formError, errorField]);
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<TraceProgress | null>(null);
  const [runningBudget, setRunningBudget] = useState(DEFAULT_MAX_ADDRESSES);
  const [started, setStarted] = useState(0);
  const [now, setNow] = useState(0);
  const [restore, setRestore] = useState<ViewState | null>(null);
  const [announce, setAnnounce] = useState("");
  /** The form is open again after a run (it folds to one line once a trace is shown). */
  const [editing, setEditing] = useState(false);
  // The allocation rule is an investigator's choice: Standard shows it only when a link set
  // another rule than the default (Advanced always).
  const advanced = useAdvanced();
  const showRule = advanced || form.rule !== "pro_rata";
  /** The transaction in the hash field, to pick a transfer from (and know its decimals). */
  const [tx, setTx] = useState<AccountTxView | null>(null);
  const runId = useRef(0);
  /** The running trace this page is showing: how to stop it, and how to let go of it. */
  const held = useRef<{ stop: () => void; unwatch: () => void } | null>(null);
  const release = () => {
    held.current?.unwatch();
    held.current = null;
  };
  const txRef = useRef<AccountTxView | null>(null);
  txRef.current = tx;

  // Load the transaction typed in, so its transfers can be picked.
  const typedHash = extractId(form.hash);
  useEffect(() => {
    setTx(null);
    if (!isAccountTxHash(typedHash)) return;
    let live = true;
    const t = setTimeout(() => {
      call("account_tx", { chain, hash: typedHash })
        .then((v) => live && setTx(v))
        .catch(() => {});
    }, 350);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [chain, typedHash]);

  /** Decimals of the traced asset: native, a known token, or from the loaded transaction. */
  const decimalsFor = useCallback(
    (f: FormState, t: AccountTxView | null): number | null => {
      const token = f.token.trim() || null;
      const known = knownDecimals(chain, token);
      if (known !== null) return known;
      const tr = t?.transfers.find((x) => sameAsset(x.asset, { contract: isEvm(chain) ? token?.toLowerCase() ?? null : token }));
      return tr?.asset.decimals ?? null;
    },
    [chain],
  );

  const run = useCallback(
    async (f: FormState, fresh = false, pressed = false) => {
      let decimals = decimalsFor(f, txRef.current);
      if (decimals === null && f.min.trim()) {
        // A link with a minimum for an unknown token: the transaction says its decimals.
        const asked = runId.current;
        const t = await call("account_tx", { chain, hash: extractId(f.hash) }).catch(() => null);
        // The page was left, or another trace started, while it was read: this one is not wanted.
        if (asked !== runId.current) return;
        decimals = decimalsFor(f, t);
      }
      const req = toAccountRequest(chain, f, decimals);
      if ("message" in req) {
        setErrorField(req.field);
        setFormError(req.message);
        return;
      }
      setFormError("");
      const target: AccountTraceParams = {
        chain,
        hash: req.hash,
        to: req.to,
        token: req.token ?? undefined,
        ...(req.more && req.more.length > 0
          ? { more: req.more.map((m) => ({ hash: m.hash, to: m.to, ...(m.share_units ? { share: m.share_units } : {}), ...(m.mixed_in ? { mixed: m.mixed_in } : {}) })) }
          : {}),
        direction: req.direction,
        rule: req.rule ?? undefined,
        maxHops: req.max_hops ?? undefined,
        maxAddresses: req.max_addresses ?? undefined,
        maxHistory: req.max_history ?? undefined,
        min: f.min.trim() || undefined,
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
      const url = href({ page: "atrace", chain, params: target });
      // Whether the person asked for this trace here, now: a button of this page, or the link that
      // led here. Read before the address bar takes the trace's full link, which is spelled
      // differently from the link clicked (limits, direction), and noted under the new spelling so
      // a second look within the moment answers the same.
      const asked = fresh || pressed || askedHere(window.location.hash);
      let restoreState: ViewState | null = null;
      if (current.page === "atrace" && current.params && sameAccountTrace(current.params, target)) {
        restoreState = savedViewState();
        history.replaceState(history.state, "", url);
      } else {
        history.pushState(null, "", url);
      }
      if (asked) noteIntent(url);
      // Listed on the start page (the address bar changed without a page change).
      const listed = recentEntry({ page: "atrace", chain, params: target });
      const limits = customLimits(f, f.token.trim() ? "of the token" : NATIVE[chain].symbol);
      if (listed) addRecent(listed);
      const id = ++runId.current;
      setRunning(true);
      // Said once; the box with the running counts is not a live region (audit A11Y-6).
      setAnnounce("Trace started.");
    setEditing(false);
      setError(null);
      setView(null);
      setShownAgain(null);
      setAskAgain(false);
      setProgress(null);
      setStarted(Date.now());
      setRunningBudget(req.max_addresses ?? DEFAULT_MAX_ADDRESSES);
      // A trace this page was showing goes on without it: it stays listed in the strip at the
      // bottom of the window, where it can be stopped or opened again (ADR-0036 stage 6).
      release();
      try {
        const key = JSON.stringify(req);
        const work = `account_trace:${key}`;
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
          const earlier = await call("account_trace_recall", req).catch(() => null);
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
            title: `${listed?.label ?? "Trace"}, ${CHAIN_NAMES[chain]}${limits.length ? ` (${limits.join(", ")})` : ""}`,
            href: url,
            run: (onProgress) => startTrace("account_trace", req, onProgress),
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
        if (partialNotes(v).length === 0) recent.set(key, v);
        if (recent.size > RECENT_MAX) recent.delete(recent.keys().next().value!);
        setRestore(restoreState);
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
          setFailedId(req.hash);
          setAnnounce("The trace failed; the reason is shown under the form.");
        }
      } finally {
        if (id === runId.current) setRunning(false);
      }
    },
    [chain, decimalsFor],
  );

  // Leaving the page lets go of a running trace without stopping it: it stays in the strip
  // (closing or reloading the window stops everything, `App.tsx`).
  useEffect(
    () => () => {
      runId.current += 1;
      release();
    },
    [],
  );

  // A trace that stopped for a missing key runs again once the key is saved in place (ADR-0042).
  const formRef = useRef(form);
  formRef.current = form;
  const stoppedForKey = isKeyRequired(error);
  useEffect(() => {
    if (!stoppedForKey) return;
    return onKeysChanged((which) => {
      if (which === "alchemy") void run(formRef.current, true);
    });
  }, [stoppedForKey, run]);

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
      // A trace still running goes on in the strip.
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
  // Changing what is traced ends a continuation: its share belongs to that seed only.
  const set = <K extends keyof FormState>(k: K, v: FormState[K]) => {
    setFormError("");
    setForm((f) => {
      const seedChanged = k === "hash" || k === "to" || k === "token" || k === "direction";
      const limit = k === "maxHops" || k === "maxAddresses" || k === "maxHistory" || k === "min" || k === "checkAddresses";
      const reset = k === "hash" && f.linkLimits && extractId(String(v)) !== extractId(f.hash);
      return {
        ...f,
        ...(reset ? { ...DEFAULT_LIMITS, linkLimits: false } : {}),
        [k]: v,
        // The other payments of a continuation lose their shares with it: every start is whole again.
        ...(seedChanged ? { share: undefined, mixed: undefined, from: undefined, asOf: undefined, look: undefined, through: undefined } : {}),
        ...(seedChanged && f.more ? { more: f.more.map((m) => ({ hash: m.hash, to: m.to })) } : {}),
        ...(limit ? { linkLimits: false } : {}),
      };
    });
  };

  const trace = useMemo(() => (view ? toTrace(view) : null), [view]);
  // A continuation of a whole lead (ADR-0095): the other transfers' shares, with the first's.
  const shared = (form.more ?? []).filter((m) => m.share).length;
  const shareOfAll = ((form.more ?? []).reduce((s, m) => s + BigInt(m.share ?? "0"), BigInt(form.share ?? "0"))).toString();
  // The transfers of the typed transaction that can be traced (not to itself).
  const picks = (tx?.transfers ?? []).filter((t) => t.from !== t.to);
  const pickKey = (to: string, token: string | null) => `${isEvm(chain) ? to.toLowerCase() : to}|${(token ?? "").toLowerCase()}`;
  const chosen = pickKey(form.to.trim(), form.token.trim() || null);
  const decimals = decimalsFor(form, tx);
  const symbol =
    (form.token.trim()
      ? tx?.transfers.find((t) => pickKey(t.to, t.asset.contract) === chosen)?.asset.symbol
      : NATIVE[chain].symbol) ?? "units of the token";
  const custom = customLimits(form, symbol);
  const trail = form.from ? form.from.split(" > ") : [];
  const tokens = trace ? traceTokens(trace) : [];
  const firstTrace = trail.length > 1 ? paramsForAccountSeed(trail[0]!, chain, form.direction, tokens) : null;
  const elapsed = (now - started) / 1000;
  const pace = progress && elapsed >= 5 && progress.txs_examined >= 2 ? progress.txs_examined / elapsed : null;
  const left = pace && progress ? Math.max(0, runningBudget - progress.txs_examined) / pace : null;

  // Many small branches were not followed: trace again with a tenth of the minimum.
  const lowerMinimum = () => {
    if (!view) return;
    const r = view.report;
    const m = BigInt(r.min_amount) / 10n;
    const min = formatUnits(m > 0n ? m : 1n, r.seed_asset.decimals, 0);
    const current = parseRoute(window.location.hash);
    void run({ ...fromParams(current.page === "atrace" ? current.params : null), min }, false, true);
  };

  return (
    <div className="workspace">
      <button type="button" className="skip-link" onClick={() => document.querySelector<HTMLElement>(".side-scroll")?.focus()}>
        Skip to results
      </button>
      <h1 className="sr-only">Trace</h1>
      <p className="sr-only" role="status" aria-live="polite">
        {announce}
      </p>
      {askAgain && !running && <RetraceAsk onRun={() => void run(form, true)} />}
      {trace && !running && !editing && !formError ? (
        <FoldedForm
          facts={{ chain: CHAIN_NAMES[chain], direction: form.direction, id: form.hash.trim(), to: form.to.trim() || null, more: filledRows(form).length, amount: `${formatUnitsShort(trace.seedAmount, trace.seedAsset.decimals)} ${trace.seedAsset.symbol}` }}
          onEdit={() => {
            setEditing(true);
            requestAnimationFrame(() => document.querySelector<HTMLInputElement>(".trace-form input")?.focus());
          }}
          again={shownAgain !== null ? { tracedAt: shownAgain, run: () => void run(form, true) } : null}
        />
      ) : (
      <form className="trace-form" onSubmit={submit} aria-label="Trace settings" ref={formEl}>
        <ChainSwitch chain={chain} />
        <label className="field">
          <span>Transaction hash</span>
          <input
            name="hash"
            data-field="hash"
            {...invalidProps(fieldError, "hash", errorId)}
            value={form.hash}
            onChange={(e) => set("hash", e.target.value)}
            placeholder={isEvm(chain) ? "0x… (66 characters)" : "64-character transaction hash"}
            spellCheck={false}
            autoComplete="off"
          />
        </label>
        {picks.length > 0 && (
          <label className="field">
            <span>Transfer</span>
            <select
              className="transfer-pick"
              value={picks.some((t) => pickKey(t.to, t.asset.contract) === chosen) ? chosen : ""}
              onChange={(e) => {
                const t = picks.find((x) => pickKey(x.to, x.asset.contract) === e.target.value);
                if (!t) return;
                setFormError("");
                setForm((f) => ({ ...f, to: t.to, token: t.asset.contract ?? "", share: undefined, mixed: undefined, from: undefined, asOf: undefined, look: undefined, through: undefined }));
              }}
            >
              <option value="" disabled>
                Choose what this transaction paid…
              </option>
              {[...new Map(picks.map((t) => [pickKey(t.to, t.asset.contract), t])).values()].map((t) => (
                <option key={pickKey(t.to, t.asset.contract)} value={pickKey(t.to, t.asset.contract)}>
                  {formatUnits(t.amount, t.asset.decimals)} {t.asset.symbol} → {shortId(t.to, 8, 6)}
                  {t.to_label ? ` (${t.to_label.entity})` : ""}
                </option>
              ))}
            </select>
          </label>
        )}
        <label className="field">
          <span>Paid to address</span>
          <input
            data-field="to"
            {...invalidProps(fieldError, "to", errorId)}
            value={form.to}
            onChange={(e) => set("to", e.target.value)}
            placeholder="recipient"
            spellCheck={false}
            autoComplete="off"
            style={{ width: "22ch", fontFamily: "var(--mono)", fontSize: "var(--text-s)" }}
          />
        </label>
        <label className="field">
          <span>Token contract</span>
          <input
            data-field="token"
            {...invalidProps(fieldError, "token", errorId)}
            value={form.token}
            onChange={(e) => set("token", e.target.value)}
            placeholder={`empty: ${NATIVE[chain].symbol}`}
            spellCheck={false}
            autoComplete="off"
            style={{ width: "18ch", fontFamily: "var(--mono)", fontSize: "var(--text-s)" }}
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
        {showRule && (
        <label className="field">
          <span>Allocation</span>
          <select value={form.rule} onChange={(e) => set("rule", e.target.value as AllocationRule)} aria-describedby="rule-help">
            {RULES.map((r) => (
              <option key={r} value={r}>
                {RULE_NAMES[r]}
                {r === "pro_rata" ? " (default)" : r === "poison" ? " (upper bound)" : ""}
              </option>
            ))}
          </select>
        </label>
        )}
        <button type="submit" className="btn primary" disabled={running}>
          {running ? "Tracing…" : "Trace"}
        </button>
        <MoreAccountPayments rows={form.more ?? []} onChange={(rows) => set("more", rows)} error={fieldError} errorId={errorId} evm={isEvm(chain)} />
        {showRule && (
        <div id="rule-help" className={form.rule === "poison" ? "upper-bound rule-help" : "rule-help"}>
          {/* An upper bound is said on the screen; what the rule does opens in place (ADR-0055). */}
          {form.rule === "poison" && <strong>Poison rule: amounts are an upper bound, not shares. </strong>}
          <details className="fold">
            <summary>What the {RULE_NAMES[form.rule]} rule does</summary>
            <p className="rule-help">
              {RULE_HELP[form.rule]} The rule only matters where traced funds meet other funds in one address; amounts moved by
              an address that held only traced funds are on-chain facts under every rule.
            </p>
          </details>
        </div>
        )}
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
            <strong>As of block {formatInt(form.asOf)}:</strong> movements in later blocks are ignored, so funds are shown
            where they were then. Address activity, contract checks and labels are today's.{" "}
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
                      <a className="mono" href={href({ page: "atrace", chain, params: firstTrace })}>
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
            : following only{" "}
            {decimals !== null ? <Amount units={shareOfAll} asset={{ symbol, decimals }} /> : `${shareOfAll} base units`} of{" "}
            {shared > 0 ? `these ${shared + 1} transfers together, the shares that came from it` : "this transfer, the share that came from it"}
            {form.mixed ? ` (already mixed with other funds or swapped, so amounts are allocations under the ${RULE_NAMES[form.rule]} rule)` : ""}.{" "}
            <button
              type="button"
              className="btn subtle"
              disabled={running}
              onClick={() => void run({ ...form, share: undefined, mixed: undefined, ...(form.more ? { more: form.more.map((m) => ({ hash: m.hash, to: m.to })) } : {}) }, false, true)}
            >
              {shared > 0 ? "Trace the whole transfers instead" : "Trace the whole transfer instead"}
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
              <span>Max addresses (histories read)</span>
              <input className="narrow" data-field="maxAddresses" {...invalidProps(fieldError, "maxAddresses", errorId)} value={form.maxAddresses} onChange={(e) => set("maxAddresses", e.target.value)} inputMode="numeric" />
            </label>
            <label className="field">
              <span>History limit per address</span>
              <input className="narrow" data-field="maxHistory" {...invalidProps(fieldError, "maxHistory", errorId)} value={form.maxHistory} onChange={(e) => set("maxHistory", e.target.value)} inputMode="numeric" />
            </label>
            <label className="field">
              <span>Ignore branches under ({symbol})</span>
              <input data-field="min" {...invalidProps(fieldError, "min", errorId)} value={form.min} onChange={(e) => set("min", e.target.value)} placeholder="0.1% of the amount" style={{ width: "16ch" }} />
            </label>
            <label className="check">
              <input type="checkbox" checked={form.checkAddresses} onChange={(e) => set("checkAddresses", e.target.checked)} />
              <span>
                Check address activity
                <br />
                <span className="muted small">Detects contracts, busy service wallets and deposit addresses.</span>
              </span>
            </label>
            <label className="check">
              <input type="checkbox" checked={form.own === true} onChange={(e) => set("own", e.target.checked)} />
              <span>This is my own payment</span>
            </label>
            <details className="fold" style={{ flexBasis: "100%" }}>
              <summary>About the history limit</summary>
              <p className="small muted" style={{ margin: 0 }}>
                Following an address reads its whole history of the asset. An address with more movements than the history
                limit is treated as a likely service (busy wallet) and not followed.
              </p>
            </details>
          </div>
        </details>
        {formError && (
          <p className="form-error" role="alert" id={errorId}>
            {formError}
          </p>
        )}
      </form>
      )}

      <TraceBoard
        trace={trace}
        own={form.own === true}
        save={view && shownRequest ? { kind: "account", request: shownRequest, view } : null}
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
                <h2>Follow a payment on {CHAIN_NAMES[chain]}</h2>
                <p>Enter a transaction hash, then choose the transfer to follow.</p>
                <details className="fold">
                  <summary>How it works</summary>
                  <p>
                    Choose the address the transfer paid, and the token if it was not {NATIVE[chain].symbol}. ChainTrail replays
                    each address's history in order and follows the money until it reaches an exchange, a contract or another
                    service, or until the limits you set. Swaps continue in the asset received.
                  </p>
                  <p>Easiest: open a transaction from the search at the top and use “Where it went” on one of its transfers.</p>
                </details>
                </>
              )}
              <ErrorBox error={error} />
              {isNotFound(error) && failedId && <OtherChains id={failedId} chain={chain} />}
            </div>
          </div>
        }
        canvasRunning={
          <div className="canvas-empty">
            <div className="progress">
              <div className="track" />
              <strong>Following the funds… {formatElapsed(now - started)}</strong>
              {readingNow(progress) && (
                <span className="small" data-reading={progress?.reading?.kind}>
                  {readingNow(progress)}
                </span>
              )}
              <span className="muted small">
                {runningText(
                  "account",
                  progress && { read: progress.txs_examined, waiting: progress.pending, leads: progress.leads },
                  runningBudget,
                )}
              </span>
              <span className="small">{waitNote(chain === "tron" ? "tron" : chain === "ethereum" ? "ethereum" : "rollup")}</span>
              {pace !== null && left !== null && left > 0 && (
                <span className="muted small">
                  At most about {formatElapsed(left * 1000)} left at this pace (it often ends sooner).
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
