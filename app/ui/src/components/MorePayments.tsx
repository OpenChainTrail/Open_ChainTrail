// "Add another payment" on the trace forms (ADR-0095): more starts of the same trace, each
// typed like the first (a transaction with the output number or the address it paid on Bitcoin;
// a transaction and its recipient on the account chains) and checked like it by the form
// modules (`lib/btcForm.ts`, `lib/accountForm.ts`). An empty row is no payment.

import type { MoreRow as AccountRow } from "../lib/accountForm";
import type { MoreRow as BitcoinRow } from "../lib/btcForm";
import { type FieldError, invalidProps } from "../lib/formError";
import { MAX_STARTS } from "../lib/route";

const MONO = { fontFamily: "var(--mono)", fontSize: "var(--text-s)" } as const;

function Shell({
  count,
  note,
  onAdd,
  children,
}: {
  count: number;
  note: string | null;
  onAdd: () => void;
  children: React.ReactNode;
}) {
  return (
    <div className={`more-payments${count > 0 ? " open" : ""}`} role="group" aria-label="More payments traced together">
      {count > 0 && (
        <>
          <p className="small more-payments-head">
            <strong>
              Traced together with the payment above: {count} more payment{count === 1 ? "" : "s"}
            </strong>
          </p>
          {note && <p className="muted small more-payments-note">{note}</p>}
          <ol className="more-payments-list">{children}</ol>
        </>
      )}
      <button
        type="button"
        className="btn subtle"
        data-act="add-payment"
        disabled={count + 1 >= MAX_STARTS}
        onClick={onAdd}
        title="Trace several payments as one trace, with one accounting: money that passes from one of them into another is counted once"
      >
        Add another payment
      </button>
    </div>
  );
}

export function MoreBitcoinPayments({
  rows,
  onChange,
  error,
  errorId,
}: {
  rows: BitcoinRow[];
  onChange: (rows: BitcoinRow[]) => void;
  error: FieldError | null;
  errorId: string;
}) {
  const edit = (i: number, patch: Partial<BitcoinRow>) => onChange(rows.map((r, k) => (k === i ? { ...r, ...patch } : r)));
  return (
    <Shell
      count={rows.length}
      note="Several payments are traced forward only, and each needs the address it paid or its number in the transaction (the first one too)."
      onAdd={() => onChange([...rows, { txid: "", vout: "", to: "" }])}
    >
      {rows.map((r, i) => (
        <li key={i} className="more-payment">
          <label className="field">
            <span>Payment {i + 2}: transaction id</span>
            <input
              name="txid"
              data-field={`more-${i}`}
              {...invalidProps(error, `more-${i}`, errorId)}
              value={r.txid}
              onChange={(e) => edit(i, { txid: e.target.value })}
              placeholder="64-character transaction id"
              spellCheck={false}
              autoComplete="off"
            />
          </label>
          <label className="field">
            <span>The address paid</span>
            <input value={r.to} onChange={(e) => edit(i, { to: e.target.value })} spellCheck={false} autoComplete="off" style={{ width: "22ch", ...MONO }} />
          </label>
          <label className="field">
            <span>or output number</span>
            <input className="narrow" value={r.vout} onChange={(e) => edit(i, { vout: e.target.value })} inputMode="numeric" />
          </label>
          <button type="button" className="btn subtle" aria-label={`Remove payment ${i + 2}`} onClick={() => onChange(rows.filter((_, k) => k !== i))}>
            Remove
          </button>
        </li>
      ))}
    </Shell>
  );
}

export function MoreAccountPayments({
  rows,
  onChange,
  error,
  errorId,
  evm,
}: {
  rows: AccountRow[];
  onChange: (rows: AccountRow[]) => void;
  error: FieldError | null;
  errorId: string;
  evm: boolean;
}) {
  // A row changed by hand is a whole payment again: a share and mixing point belong to the
  // transfer a follow-up named, not to another one.
  const edit = (i: number, patch: Partial<AccountRow>) => onChange(rows.map((r, k) => (k === i ? { hash: r.hash, to: r.to, ...patch } : r)));
  return (
    <Shell count={rows.length} note="Every payment is traced in the same asset as the first." onAdd={() => onChange([...rows, { hash: "", to: "" }])}>
      {rows.map((r, i) => (
        <li key={i} className="more-payment">
          <label className="field">
            <span>Payment {i + 2}: transaction id (hash)</span>
            <input
              name="txid"
              data-field={`more-${i}`}
              {...invalidProps(error, `more-${i}`, errorId)}
              value={r.hash}
              onChange={(e) => edit(i, { hash: e.target.value })}
              placeholder={evm ? "0x… (66 characters)" : "64-character transaction hash"}
              spellCheck={false}
              autoComplete="off"
            />
          </label>
          <label className="field">
            <span>Paid to address</span>
            <input value={r.to} onChange={(e) => edit(i, { to: e.target.value })} placeholder="recipient" spellCheck={false} autoComplete="off" style={{ width: "22ch", ...MONO }} />
          </label>
          <button type="button" className="btn subtle" aria-label={`Remove payment ${i + 2}`} onClick={() => onChange(rows.filter((_, k) => k !== i))}>
            Remove
          </button>
        </li>
      ))}
    </Shell>
  );
}
