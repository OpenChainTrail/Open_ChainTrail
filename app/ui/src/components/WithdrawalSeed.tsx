import { type FormEvent, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { call } from "../api/client";
import type { Chain, WithdrawalSeedRequest, WithdrawalSeedView } from "../api/types";
import { seedSummary, seedWalletLine, WITHDRAWAL_CHAINS } from "../lib/withdrawalSeed";
import { ErrorBox } from "./bits";

/** "Label an exchange from my own withdrawal" (ADR-0050): the app reads which wallet paid the
 *  user's withdrawal; that the wallet is the exchange's stays the user's statement. Nothing is
 *  saved before the user has seen what would be labelled. `chain`: the page was opened from the
 *  end of a trace on that chain (ADR-0086): the form starts on it, scrolled into view. */
export function WithdrawalSeed({ chain }: { chain?: Chain } = {}) {
  const asked = chain && WITHDRAWAL_CHAINS.some(([id]) => id === chain) ? chain : undefined;
  const [form, setForm] = useState<WithdrawalSeedRequest>({ chain: asked ?? "ethereum", hash: "", to: "", exchange: "" });
  const [open, setOpen] = useState(asked !== undefined);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!asked) return;
    flushSync(() => setOpen(true));
    panel.current?.scrollIntoView({ block: "start" });
    panel.current?.querySelector<HTMLInputElement>("input")?.focus({ preventScroll: true });
  }, [asked]);
  const [found, setFound] = useState<WithdrawalSeedView | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);

  const run = async (save: boolean) => {
    setBusy(true);
    setError(null);
    try {
      setFound(
        await call("label_from_withdrawal", {
          chain: form.chain,
          hash: form.hash.trim(),
          to: form.to.trim(),
          exchange: form.exchange.trim(),
          save,
        }),
      );
    } catch (e) {
      setFound(null);
      setError(e);
    } finally {
      setBusy(false);
    }
  };
  const change = (patch: Partial<WithdrawalSeedRequest>) => {
    setForm({ ...form, ...patch });
    setFound(null);
  };
  const fresh = found?.wallets.filter((w) => w.status === "new").length ?? 0;

  return (
    <section ref={panel} id="withdrawal">
      <h2>Took money out of an exchange?</h2>
      <p>Your own withdrawal shows which wallet the exchange paid you from.</p>
      <details className="fold" open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
        <summary>Label it from a withdrawal</summary>
        <div className="seed-form">
          <p className="muted small">
            Use only a withdrawal you made yourself. The label is kept on this computer only, and says that the name is your
            statement, not the exchange's.
          </p>
      <form
        style={{ display: "grid", gap: 12 }}
        onSubmit={(e: FormEvent) => {
          e.preventDefault();
          void run(false);
        }}
      >
        <div className="form-grid">
          <label className="field">
            <span>Chain</span>
            <select value={form.chain} onChange={(e) => change({ chain: e.target.value as Chain })}>
              {WITHDRAWAL_CHAINS.map(([id, name]) => (
                <option key={id} value={id}>
                  {name}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>Exchange you withdrew from</span>
            <input value={form.exchange} onChange={(e) => change({ exchange: e.target.value })} placeholder="e.g. Kraken" required />
          </label>
          <label className="field" style={{ gridColumn: "1 / -1" }}>
            <span>Withdrawal transaction</span>
            <input className="mono" value={form.hash} onChange={(e) => change({ hash: e.target.value })} placeholder="transaction hash" spellCheck={false} required />
          </label>
          <label className="field" style={{ gridColumn: "1 / -1" }}>
            <span>Your address it arrived at</span>
            <input className="mono" value={form.to} onChange={(e) => change({ to: e.target.value })} spellCheck={false} required />
          </label>
        </div>
        <div className="actions">
          <button className="btn primary" type="submit" disabled={busy}>
            {busy ? "Reading…" : "See who paid"}
          </button>
        </div>
      </form>
      <ErrorBox error={error} />
      {found && (
        <div style={{ display: "grid", gap: 8 }}>
          <p className="small">{seedSummary(found)}</p>
          <ul className="leads">
            {found.wallets.map((w) => (
              <li key={w.address}>
                <span className="mono small">{w.address}</span>
                <br />
                <span className="small muted">{seedWalletLine(w, found.exchange, found.saved > 0)}</span>
              </li>
            ))}
          </ul>
          {found.saved === 0 && fresh > 0 && (
            <div className="actions">
              <button className="btn" type="button" disabled={busy} onClick={() => void run(true)}>
                Save {fresh === 1 ? "this wallet" : `these ${fresh} wallets`} as {found.exchange}
              </button>
            </div>
          )}
        </div>
      )}
        </div>
      </details>
    </section>
  );
}
