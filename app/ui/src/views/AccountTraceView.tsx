// The trace workspace for Ethereum and Tron: a form for what one transaction paid one
// address in one asset, the allocation rule and the limits; the results are the same board
// as for Bitcoin (components/TraceBoard), fed through the trace model.

import { OtherChains, isNotFound } from "../components/OtherChains";
import { type FormEvent, useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { call, isMock, startTrace } from "../api/client";
import type {
  AccountChain,
  AccountTraceRequest,
  AccountTraceView as View,
  AccountTxView,
  AllocationRule,
} from "../api/types";
import { ChainSwitch } from "../components/account";
import { Amount, ErrorBox } from "../components/bits";
import { KeySetup } from "../components/KeySetup";
import { useKeys } from "../components/useKeys";
import { isKeyRequired, onKeysChanged } from "../lib/keys";
import { FoldedForm, RetraceAsk } from "../components/FoldedForm";
import { factsOfResult, formAsTraced, runningText, waitNote } from "../lib/formFold";
import { TraceBoard } from "../components/TraceBoard";
import { CHAIN_NAMES, isEvm, knownDecimals, NATIVE, sameAsset } from "../lib/assets";
import {
  extractId,
  formatElapsed,
  formatWait,
  formatInt,
  formatUnits,
  formatUnitsShort,
  isAccountTxHash,
  shortId,
  shortSeed,
  tokenSymbol,
} from "../lib/format";
import { useAdvanced } from "../lib/level";
import { type HistorySeen, historyLeft, historySeen, readingNow } from "../lib/progress";
import { type AccountField, DEFAULT_LIMITS, type FormState, customLimits, filledRows, fromParams, toAccountRequest } from "../lib/accountForm";
import { MoreAccountPayments } from "../components/MorePayments";
import { useTraceRun } from "../components/traceRun";
import { addressPage } from "../lib/addressTyped";
import { invalidProps, showFieldError } from "../lib/formError";
import { RULE_HELP, RULE_NAMES, toTrace, traceTokens } from "../lib/model";
import {
  type AccountTraceParams,
  DEFAULT_MAX_ADDRESSES,
  href,
  bareSeed,
  paramsForAccountSeed,
  parseRoute,
  sameAccountTrace,
  moreUnreadable,
} from "../lib/route";

const RULES: AllocationRule[] = ["pro_rata", "fifo", "lifo", "libr", "poison"];

export function AccountTraceView({ chain, params }: { chain: AccountChain; params: AccountTraceParams | null }) {
  const [form, setForm] = useState<FormState>(() => fromParams(params));
  const page = useTraceRun<FormState, AccountTraceRequest, View>();
  const { shown, askAgain, error, failedId, running, progress, started, now, editing, setEditing, mark, keepOnly, clear } = page;
  const view = shown?.view ?? null;
  /** A problem with what was typed: shown under the form, the results stay as they were. */
  const [formError, setFormError] = useState("");
  // The field the error is about: marked, opened and focused.
  const keys = useKeys();
  const [errorField, setErrorField] = useState<AccountField | null>(null);
  const fieldError = formError ? { field: errorField, message: formError } : null;
  const errorId = useId();
  const formEl = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (formError) showFieldError(formEl.current, { field: errorField, message: formError });
  }, [formError, errorField]);
  // The allocation rule is an investigator's choice: Standard shows it only when a link set
  // another rule than the default (Advanced always).
  const advanced = useAdvanced();
  const showRule = advanced || form.rule !== "pro_rata";
  /** The transaction in the hash field, to pick a transfer from (and know its decimals). */
  const [tx, setTx] = useState<AccountTxView | null>(null);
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

  const start = page.run;
  const run = useCallback(
    async (f: FormState, fresh = false, pressed = false, heldOnly = false) => {
      let decimals = decimalsFor(f, txRef.current);
      if (decimals === null && f.min.trim()) {
        // A link with a minimum for an unknown token: the transaction says its decimals.
        const still = mark();
        const t = await call("account_tx", { chain, hash: extractId(f.hash) }).catch(() => null);
        // The page was left, or another trace started, while it was read: this one is not wanted.
        if (!still()) return;
        decimals = decimalsFor(f, t);
      }
      const req = toAccountRequest(chain, f, decimals);
      if ("message" in req) {
        setErrorField(req.field);
        setFormError(req.message);
        return;
      }
      setFormError("");
      const params: AccountTraceParams = {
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
        chained: f.chained,
        matched: f.matched,
        own: f.own,
        run: true,
      };
      const limits = customLimits(f, f.token.trim() ? "of the token" : NATIVE[chain].symbol);
      await start(
        f,
        {
          req,
          command: "account_trace",
          target: { page: "atrace", chain, params },
          same: (r) => r.page === "atrace" && r.params !== null && sameAccountTrace(r.params, params),
          id: req.hash,
          budget: req.max_addresses ?? DEFAULT_MAX_ADDRESSES,
          // The limits that are not the defaults are part of its name: the same payment traced
          // twice with different limits is two lines in the strip.
          title: (listed) => `${listed ?? "Trace"}, ${CHAIN_NAMES[chain]}${limits.length ? ` (${limits.join(", ")})` : ""}`,
          start: (onProgress) => startTrace("account_trace", req, onProgress),
          recall: () => call("account_trace_recall", req),
        },
        fresh,
        pressed,
        heldOnly,
      );
    },
    [chain, decimalsFor, start, mark],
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
    } else if (params) {
      // A link that names a trace without running it: another trace's result never stays under it.
      const req = toAccountRequest(chain, f, decimalsFor(f, txRef.current));
      keepOnly("message" in req ? null : req);
      // Its result is shown where it is still held (nothing is read for that); otherwise the form
      // stays, with "Trace" to press.
      if (!("message" in req)) void run(f, false, false, true);
    } else {
      clear();
    }
  }, [chain, params, run, keepOnly, clear, decimalsFor]);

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
        ...(seedChanged ? { share: undefined, mixed: undefined, from: undefined, asOf: undefined, look: undefined, through: undefined, chained: undefined, matched: undefined } : {}),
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
  const firstTrace = trail.length > 1 ? paramsForAccountSeed(bareSeed(trail[0]!), chain, form.direction, tokens) : null;
  const elapsed = (now - started) / 1000;
  const pace = progress && elapsed >= 5 && progress.txs_examined >= 2 ? progress.txs_examined / elapsed : null;
  const left = pace && progress ? Math.max(0, page.budget - progress.txs_examined) / pace : null;
  // One busy address's history can be the whole wait: its own bound, from its own pages.
  const historyAt = useRef<HistorySeen | null>(null);
  historyAt.current = historySeen(historyAt.current, progress, now);
  const ofHistory = historyLeft(historyAt.current, progress, now);

  // Many small branches were not followed: trace again with a tenth of the minimum.
  const lowerMinimum = () => {
    if (!view) return;
    const r = view.report;
    const m = BigInt(r.min_amount) / 10n;
    const min = formatUnits(m > 0n ? m : 1n, r.seed_asset.decimals, 0);
    const current = parseRoute(window.location.hash);
    void run({ ...fromParams(current.page === "atrace" ? current.params : null), min }, false, true);
  };

  // What the folded line says, and what "Edit" opens the form with: the result's own facts.
  const shownFacts = trace && shown ? factsOfResult({ chain: CHAIN_NAMES[chain], direction: shown.form.direction, id: shown.form.hash.trim(), to: shown.form.to.trim() || null, more: filledRows(shown.form).length, amount: `${formatUnitsShort(trace.seedAmount, trace.seedAsset.decimals)} ${trace.seedAsset.symbol}` }, { direction: trace.direction, start: trace.starts[0] }) : null;
  return (
    <div className="workspace">
      <button type="button" className="skip-link" onClick={() => document.querySelector<HTMLElement>(".side-scroll")?.focus()}>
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
            setForm((f) => formAsTraced(f, shownFacts!));
            setEditing(true);
            requestAnimationFrame(() => document.querySelector<HTMLInputElement>(".trace-form input")?.focus());
          }}
          again={shown.again !== null ? { tracedAt: shown.again, run: () => void run(shown.form, true) } : null}
        />
      ) : (
      <form className="trace-form" onSubmit={submit} aria-label="Trace settings" ref={formEl}>
        <ChainSwitch chain={chain} />
        <label className="field">
          <span>Transaction id (hash)</span>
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
                setForm((f) => ({ ...f, to: t.to, token: t.asset.contract ?? "", share: undefined, mixed: undefined, from: undefined, asOf: undefined, look: undefined, through: undefined, chained: undefined, matched: undefined }));
              }}
            >
              <option value="" disabled>
                Choose what this transaction paid…
              </option>
              {[...new Map(picks.map((t) => [pickKey(t.to, t.asset.contract), t])).values()].map((t) => (
                <option key={pickKey(t.to, t.asset.contract)} value={pickKey(t.to, t.asset.contract)}>
                  {formatUnits(t.amount, t.asset.decimals)} {tokenSymbol(t.asset.symbol)} → {shortId(t.to, 8, 6)}
                  {t.to_label ? ` (${t.to_label.entity})` : ""}
                </option>
              ))}
            </select>
          </label>
        )}
        <label className="field">
          <span>Address paid</span>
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
          <span>Token (its contract)</span>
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
              <span>Most steps from the start</span>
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
                <span className="muted small">Detects contracts, busy wallets and deposit addresses.</span>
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
                limit is treated as a busy wallet, owner unknown, and not followed.
              </p>
            </details>
          </div>
        </details>
        {formError && (
          <p className="form-error" role="alert" id={errorId}>
            {formError}
            {errorField === "hash" && addressPage(form.hash, chain) && (
              <>
                {" "}
                <a href={addressPage(form.hash, chain)!}>Look up this address</a>
              </>
            )}
          </p>
        )}
      </form>
      )}

      <TraceBoard
        trace={trace}
        own={form.own === true}
        save={shown ? { kind: "account", request: shown.req, view: shown.view, own: form.own === true } : null}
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
                <h2>Follow a payment on {CHAIN_NAMES[chain]}</h2>
                {/* Asked for as soon as the chain is chosen, not after a form is filled in; the demo needs none. */}
                {!isMock && !error && isEvm(chain) && keys?.alchemy_key_set === false && (
                  <KeySetup which="alchemy" title={`${CHAIN_NAMES[chain]} needs one free key first, about three minutes`} />
                )}
                <p>
                  Enter a transaction id (hash), then choose the transfer to follow. To see what an answer looks like, <a href={href({ page: "home" })}>examples</a> are on the start page.
                </p>
                <details className="fold">
                  <summary>How it works</summary>
                  <p>
                    Choose the address the transfer paid, and the token if it was not {NATIVE[chain].symbol}. OpenChainTrail replays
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
              {ofHistory !== null && <span className="small">At most about {formatWait(ofHistory)} more for this address at this pace.</span>}
              <span className="muted small">
                {runningText(
                  "account",
                  progress && { read: progress.txs_examined, waiting: progress.pending, leads: progress.leads },
                  page.budget,
                )}
              </span>
              {/* Not while only the last lookups are left: "often takes a few minutes" beside them read as a contradiction. */}
              {progress?.reading?.kind !== "finishing" && <span className="small">{waitNote(chain === "tron" ? "tron" : chain === "ethereum" ? "ethereum" : "rollup", now - started)}</span>}
              {pace !== null && left !== null && left > 0 && (
                <span className="muted small">
                  At most about {formatWait(left)} left at this pace (it often ends sooner).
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
