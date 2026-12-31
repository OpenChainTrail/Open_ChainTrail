// A forward Bitcoin trace from every output of a transaction where one output is likely change
// (ADR-0081): said on the trace page, above the form or the folded form, with the payments to
// trace instead. Tracing every output follows the sender's own change too and counts it as
// traced funds; a victim who pressed the obvious button got a trace and a report many times
// their loss.

import { useEffect, useState } from "react";
import { call } from "../api/client";
import type { TxView } from "../api/types";
import { formatInt, shortId } from "../lib/format";
import { href } from "../lib/route";
import { Btc, Meter } from "./bits";
import { Term } from "./Term";

/** Transactions read for the warning, by id: one request per transaction while the app runs. */
const read = new Map<string, Promise<TxView | null>>();

function readTx(txid: string): Promise<TxView | null> {
  let p = read.get(txid);
  if (!p) {
    p = call("btc_tx", { txid }).then(
      (tx) => tx,
      () => null,
    );
    read.set(txid, p);
  }
  return p;
}

/** Whether the form asks for every output of a transaction, forward. */
export function tracesEveryOutput(txid: string, direction: string, vout: string, to: string): boolean {
  return /^[0-9a-f]{64}$/i.test(txid) && direction === "forward" && vout === "" && to === "";
}

/** Payments to offer where an output is likely change. */
const SHOWN = 3;

export function ChangeWarning({ txid, direction, vout, to }: { txid: string; direction: string; vout: string; to: string }) {
  const asks = tracesEveryOutput(txid, direction, vout, to);
  const [tx, setTx] = useState<TxView | null>(null);
  useEffect(() => {
    if (!asks) return;
    let live = true;
    void readTx(txid.toLowerCase()).then((t) => {
      if (live) setTx(t);
    });
    return () => {
      live = false;
    };
  }, [asks, txid]);
  // Only an answer for this transaction (never one read for an id typed before).
  if (!asks || !tx || tx.txid.toLowerCase() !== txid.toLowerCase() || !tx.change) return null;
  const change = tx.change;
  const changeOut = tx.outputs.find((o) => o.index === change.output);
  const payments = tx.outputs.filter((o) => o.spendable && o.address !== null && o.index !== change.output);
  if (payments.length === 0) return null;
  return (
    <div className="callout small change-warning" role="note">
      <p>
        <strong>
          Output #{change.output} looks like <Term id="change">change</Term> back to the sender
        </strong>
        {changeOut && (
          <>
            {" "}
            (<Btc sats={changeOut.value} />)
          </>
        )}
        : <span className="basis inference">Inferred</span> <Meter confidence={change.confidence} />. Tracing every output follows that change too
        and counts it as traced funds. If you paid someone, trace only that payment:
      </p>
      <div className="actions">
        {payments.slice(0, SHOWN).map((o) => (
          <a key={o.index} className="btn" href={href({ page: "trace", params: { txid: tx.txid, vout: o.index, direction: "forward", run: true } })} title={o.address!}>
            Trace output #{o.index} to {shortId(o.address!, 8, 6)} (<Btc sats={o.value} />)
          </a>
        ))}
        {payments.length > SHOWN && (
          <a className="btn subtle" href={href({ page: "tx", txid: tx.txid })}>
            See all {formatInt(payments.length)} payments
          </a>
        )}
      </div>
    </div>
  );
}
