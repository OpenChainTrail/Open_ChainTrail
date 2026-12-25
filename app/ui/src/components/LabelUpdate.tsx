// New address labels between versions (ADR-0130): Settings' "Address labels", and the start page's
// line that says, before the first time, what ChainTrail is going to do by itself. The words are in
// `lib/labelUpdate.ts`; the service looks (`ct-service/src/label_update.rs`).

import { useCallback, useEffect, useId, useRef, useState } from "react";
import { call, isMock } from "../api/client";
import type { LabelUpdateView } from "../api/types";
import {
  ADDRESS_LABELS,
  BEFORE_FIRST_LOOK_SPOKEN,
  NOT_AVAILABLE,
  WHAT_IT_SENDS,
  afterAnswer,
  beforeFirstLook,
  inUseText,
  lastLookText,
  nextLookText,
  notReadText,
} from "../lib/labelUpdate";
import { href } from "../lib/route";
import { Announce } from "./Announce";
import { ErrorBox } from "./bits";

export interface LabelUpdates {
  view: LabelUpdateView | null;
  /** A look this page asked for is running. */
  busy: boolean;
  error: unknown;
  lookNow: () => Promise<void>;
  setAutomatic: (on: boolean) => Promise<void>;
}

/** The state of the label updates, read again while it can change by itself. */
export function useLabelUpdates(): LabelUpdates {
  const [view, setView] = useState<LabelUpdateView | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  // An answer to an earlier question never replaces a later one's.
  const asked = useRef(0);

  const read = useCallback(async () => {
    const n = ++asked.current;
    try {
      const v = await call("label_update_status", {});
      if (n === asked.current) setView(v);
    } catch (e) {
      if (n === asked.current) setError(e);
    }
  }, []);
  useEffect(() => void read(), [read]);

  const waits = view?.next_look != null;
  const looking = view?.looking === true;
  useEffect(() => {
    if (busy || (!looking && !waits)) return;
    const timer = setInterval(() => void read(), looking ? 2_000 : 60_000);
    return () => clearInterval(timer);
  }, [busy, looking, waits, read]);

  const lookNow = async () => {
    const n = ++asked.current;
    setBusy(true);
    setError(null);
    try {
      const v = await call("label_update_now", {});
      if (n === asked.current) setView(v);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  const setAutomatic = async (on: boolean) => {
    const n = ++asked.current;
    const before = view;
    setError(null);
    setView((v) => v && { ...v, automatic: on, next_look: on ? v.next_look : null });
    try {
      const v = await call("settings_label_updates", { automatic: on });
      if (n === asked.current) setView(v);
    } catch (e) {
      if (n === asked.current) setView(before);
      setError(e);
    }
  };
  return { view, busy, error, lookNow, setAutomatic };
}

const nowSeconds = () => Math.floor(Date.now() / 1000);

/** Settings' "Address labels". */
export function LabelSection({ labels }: { labels: LabelUpdates }) {
  const { view, error } = labels;
  const title = useId();
  const [pressed, setPressed] = useState(false);
  const busy = labels.busy || view?.looking === true;
  const now = nowSeconds();
  const notRead = view && notReadText(view);
  return (
    <section className="panel" style={{ display: "grid", gap: 10 }} aria-labelledby={title} id={ADDRESS_LABELS}>
      <h2 id={title}>Address labels</h2>
      {view && (
        <>
          <p className="small">{inUseText(view)}</p>
          {notRead && <p className="small">{notRead}</p>}
          {!view.available ? (
            <p className="small">{NOT_AVAILABLE}</p>
          ) : (
            <>
              {view.by_itself && (
                <label className="check">
                  <input type="checkbox" checked={view.automatic} onChange={(e) => void labels.setAutomatic(e.target.checked)} />
                  <span>Look for new labels once a week</span>
                </label>
              )}
              <p className="small">
                {lastLookText(view, now)} {nextLookText(view, now)}
              </p>
              <Announce text={pressed && !busy && !error ? lastLookText(view, now) : ""} />
              <div className="actions">
                <button
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() => {
                    setPressed(true);
                    void labels.lookNow();
                  }}
                >
                  {busy ? "Looking…" : "Look for new labels now"}
                </button>
              </div>
            </>
          )}
          {isMock && <p className="muted small">This is the demo: these dates are made up, and nothing is asked of GitHub.</p>}
        </>
      )}
      <ErrorBox error={error} />
      {view?.available && (
        <details className="fold">
          <summary>What this sends</summary>
          <ul className="small" style={{ display: "grid", gap: 4, margin: 0, paddingLeft: 20, maxWidth: "75ch" }}>
            {WHAT_IT_SENDS.map((t) => (
              <li key={t}>{t}</li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}

/** The start page's line before the first look; after one of its buttons, what came of it, for as
 * long as the page is open. */
export function LabelLine({ labels }: { labels: LabelUpdates }) {
  const { view, error } = labels;
  const words = useId();
  const [pressed, setPressed] = useState(false);
  const [done, setDone] = useState(false);
  const settings = useRef<HTMLAnchorElement>(null);
  // The button that had the focus is gone: the link in its place takes it, and nothing else's.
  useEffect(() => {
    if (done && document.activeElement === document.body) settings.current?.focus({ preventScroll: true });
  }, [done]);
  const answer = async (act: () => Promise<void>) => {
    setPressed(true);
    await act();
    setDone(true);
  };
  const shown = view !== null && view.available && view.by_itself && (view.to_say || pressed);
  const answered = shown && done && !error ? `${afterAnswer(view)}${isMock ? " This is the demo: nothing was asked of GitHub." : ""}` : null;
  return (
    <>
      <Announce text={answered ?? (shown && !pressed ? BEFORE_FIRST_LOOK_SPOKEN : "")} />
      {shown && (
        <section className="label-line small" aria-label="New address labels">
          {error ? <ErrorBox error={error} /> : <p id={words}>{answered ?? beforeFirstLook(view, nowSeconds())}</p>}
          {done ? (
            <a ref={settings} href={href({ page: "settings", section: ADDRESS_LABELS })}>
              Address labels in Settings
            </a>
          ) : (
            <div className="actions">
              <button type="button" className="btn small" aria-describedby={words} disabled={pressed} onClick={() => void answer(labels.lookNow)}>
                {labels.busy ? "Getting them…" : "Get them now"}
              </button>
              <button type="button" className="btn small" aria-describedby={words} disabled={pressed} onClick={() => void answer(() => labels.setAutomatic(false))}>
                Turn this off
              </button>
            </div>
          )}
        </section>
      )}
    </>
  );
}
