import { useRef, useState } from "react";
import { basisTag, labelTooltip } from "../lib/labelBasis";
import { call } from "../api/client";
import type { LabelView } from "../api/types";
import { SourceLine } from "../components/Advanced";
import { Btc, CategoryTag, CautionTag, CopyButton, ErrorBox, LabelPer, Loading, Meter, labelKind, useLoad } from "../components/bits";
import { Term } from "../components/Term";
import { Why } from "../components/Why";
import { formatInt, formatUtc, shortId } from "../lib/format";
import { href } from "../lib/route";
import { useFocusLater } from "../lib/focus";
import { txReasons } from "../lib/rules";

function Who({ address, label, script }: { address: string | null; label: LabelView | null; script: string | null }) {
  return (
    <div style={{ display: "grid", gap: 3 }}>
      {address ? (
        <a className="mono small" href={href({ page: "address", address })} title={address}>
          {address}
        </a>
      ) : (
        <span className="muted small">No address ({script ?? "unknown"} script)</span>
      )}
      {label && (
        <div className="lead-meta" title={labelTooltip(label)}>
          <span className="basis attribution">{basisTag(label)}</span>
          <strong style={{ color: "var(--ink)" }}>{label.entity}</strong>
          <CategoryTag category={label.category} words={labelKind(label.category)} />
          <Meter confidence={label.confidence} />
          <CautionTag label={label} />
          <LabelPer label={label} />
        </div>
      )}
    </div>
  );
}

const SHOW = 25;

/** Payments offered as buttons where an output is likely change; the rest are in the list. */
const PAYMENTS_SHOWN = 4;

function ShowAll({ total, shown, onClick }: { total: number; shown: number; onClick: () => void }) {
  if (total <= shown) return null;
  return (
    <button type="button" className="btn subtle" onClick={onClick} style={{ marginTop: 8 }}>
      Show all {total}
    </button>
  );
}

export function TxView({ txid, own = false }: { txid: string; own?: boolean }) {
  const { data: tx, error, loading } = useLoad(() => call("btc_tx", { txid }), [txid]);
  const [allIn, setAllIn] = useState(false);
  const [allOut, setAllOut] = useState(false);
  // "Show all" goes away: the focus goes to the first row it brought.
  const focusLater = useFocusLater();
  const inTable = useRef<HTMLTableElement>(null);
  const outTable = useRef<HTMLTableElement>(null);
  // The outputs a payment can be: every output with an address, but the likely change.
  const payments = tx?.change ? tx.outputs.filter((o) => o.spendable && o.address !== null && o.index !== tx.change!.output) : [];
  const firstNew = (t: HTMLTableElement | null) => () =>
    t?.querySelector<HTMLElement>(`tbody tr:nth-child(${SHOW + 1}) a[href], tbody tr:nth-child(${SHOW + 1}) button`);
  return (
    <div className="page">
      <div className="page-inner">
        <header style={{ display: "grid", gap: 6 }}>
          <p className="muted small">Bitcoin transaction</p>
          {/* The id once, in full, with its Copy beside it (before: it was printed again below). */}
          <div className="page-id">
            <h1 className="mono" style={{ fontSize: "var(--text-l)" }}>
              {txid}
            </h1>
            <CopyButton text={txid} />
          </div>
        </header>
        {loading && <Loading what="Loading transaction…" />}
        <ErrorBox error={error} />
        {tx && (
          <>
            {payments.length > 0 && tx.change ? (
              // A likely change output: tracing every output would follow the sender's own change
              // too and count it as traced funds (ADR-0081). The payment is the main choice.
              <section className="panel which-paid" aria-labelledby="which-paid">
                <h2 id="which-paid">Which address did you pay?</h2>
                <p className="small">
                  Output #{tx.change.output} looks like <Term id="change">change</Term> back to the sender{" "}
                  <span className="basis inference">Inferred</span> <Meter confidence={tx.change.confidence} />. Tracing every output would follow
                  that change too and count it as traced funds. Trace the payment you made:
                </p>
                <div className="actions">
                  {payments.slice(0, PAYMENTS_SHOWN).map((o, k) => (
                    <a
                      key={o.index}
                      className={k === 0 ? "btn primary" : "btn"}
                      href={href({ page: "trace", params: { txid: tx.txid, vout: o.index, direction: "forward", run: true, own } })}
                      title={o.address!}
                    >
                      Follow the payment to {shortId(o.address!, 8, 6)} (<Btc sats={o.value} />)
                    </a>
                  ))}
                </div>
                {payments.length > PAYMENTS_SHOWN && (
                  <p className="small muted">Another output? Each one in the list below has its own “Trace this output”.</p>
                )}
                <div className="actions">
                  <a className="btn subtle" href={href({ page: "trace", params: { txid: tx.txid, direction: "forward", run: true, own } })}>
                    Trace every output, the likely change too
                  </a>
                  <a className="btn subtle" href={href({ page: "trace", params: { txid: tx.txid, direction: "backward", run: true, own } })}>
                    Where it came from
                  </a>
                </div>
              </section>
            ) : (
              <div className="actions">
                <a className="btn primary" href={href({ page: "trace", params: { txid: tx.txid, direction: "forward", run: true, own } })}>
                  Follow it
                </a>
                <a className="btn" href={href({ page: "trace", params: { txid: tx.txid, direction: "backward", run: true, own } })}>
                  Where it came from
                </a>
              </div>
            )}
            <section className="panel">
              <dl className="facts">
                <div className="fact">
                  <dt>Confirmed</dt>
                  <dd>{tx.block ? `${formatUtc(tx.block.time)}, block ${formatInt(tx.block.height)}` : "Not yet"}</dd>
                </div>
                <div className="fact">
                  <dt>Moved</dt>
                  <dd>
                    <Btc sats={tx.total_out} />
                  </dd>
                </div>
                <div className="fact">
                  <dt>Fee</dt>
                  <dd>
                    <Btc sats={tx.fee} /> <span className="muted small" title="The transaction's size in virtual bytes: the fee is paid for the size, not for the amount">for {formatInt(tx.vsize)} bytes</span>
                  </dd>
                </div>
              </dl>
            </section>
            <section className="panel" style={{ display: "grid", gap: 10 }}>
              <h2>What this transaction looks like</h2>
              <p>
                <strong>{tx.shape.description.charAt(0).toUpperCase() + tx.shape.description.slice(1)}</strong>{" "}
                {tx.shape.coinjoin_confidence && <Meter confidence={tx.shape.coinjoin_confidence} />}
                {tx.shape.service_confidence && (
                  <span className="small muted"> suggests a service wallet <Meter confidence={tx.shape.service_confidence} /></span>
                )}
              </p>
              {tx.shape.evidence.length > 0 && (
                <details className="fold">
                  <summary>What it rests on</summary>
                  <ul className="evidence">
                    {tx.shape.evidence.map((e, i) => (
                      <li key={i}>{e}</li>
                    ))}
                  </ul>
                </details>
              )}
              {tx.change ? (
                <div>
                  <p>
                    Output #{tx.change.output} is likely <Term id="change">change</Term> returned to the sender{" "}
                    <Meter confidence={tx.change.confidence} term />{" "}
                    <Term id="inference">
                      <span className="basis inference">Inferred</span>
                    </Term>
                  </p>
                  <details className="fold">
                    <summary>What it rests on</summary>
                    <ul className="evidence">
                      {tx.change.evidence.map((e, i) => (
                        <li key={i}>{e}</li>
                      ))}
                    </ul>
                  </details>
                </div>
              ) : (
                <p className="muted small">No output stands out as change.</p>
              )}
              {tx.peel && (
                <p className="small">
                  Looks like a step in a <Term id="peel-chain">peel chain</Term>: a small payment split off a large balance.
                </p>
              )}
              <Why reasons={txReasons(tx)} />
            </section>
            <div className="io">
              <section className="panel">
                <div className="panel-head">
                  <h2>From</h2>
                  <Btc sats={tx.total_in} />
                </div>
                <table className="ledger" ref={inTable}>
                  <thead className="sr-only">
                    <tr>
                      <th scope="col">Address</th>
                      <th scope="col">Amount (BTC)</th>
                    </tr>
                  </thead>
                  <tbody>
                    {(allIn ? tx.inputs : tx.inputs.slice(0, SHOW)).map((i, n) => (
                      <tr key={n}>
                        <td>
                          {i.coinbase ? (
                            <span>Newly mined coins</span>
                          ) : (
                            <Who address={i.address} label={i.label} script={i.script_type} />
                          )}
                        </td>
                        <td className="num">
                          <Btc sats={i.value} unit={false} />
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {!allIn && (
                  <ShowAll
                    total={tx.inputs.length}
                    shown={SHOW}
                    onClick={() => {
                      focusLater(firstNew(inTable.current));
                      setAllIn(true);
                    }}
                  />
                )}
              </section>
              <section className="panel">
                <div className="panel-head">
                  <h2>To</h2>
                  <Btc sats={tx.total_out} />
                </div>
                <table className="ledger" ref={outTable}>
                  <thead className="sr-only">
                    <tr>
                      <th scope="col">Output and address</th>
                      <th scope="col">Amount (BTC)</th>
                    </tr>
                  </thead>
                  <tbody>
                    {(allOut ? tx.outputs : tx.outputs.slice(0, SHOW)).map((o) => (
                      <tr key={o.index}>
                        <td>
                          <span className="muted small">#{o.index} </span>
                          {tx.change?.output === o.index && <span className="basis inference">Likely change</span>}
                          <Who address={o.address} label={o.label} script={o.script_type} />
                          <div className="row-actions small">
                            {!o.spendable ? (
                              <span className="muted">Data, cannot be spent</span>
                            ) : o.spent && o.spent_by ? (
                              <span className="muted">
                                Spent in{" "}
                                <a className="mono" href={href({ page: "tx", txid: o.spent_by })}>
                                  {shortId(o.spent_by)}
                                </a>
                                {o.spent_height ? ` (block ${formatInt(o.spent_height)})` : " (unconfirmed)"}
                              </span>
                            ) : (
                              <span>Unspent: funds at rest</span>
                            )}
                            {o.spendable && o.spent && (
                              <a
                                className="btn subtle"
                                href={href({ page: "trace", params: { txid: tx.txid, vout: o.index, direction: "forward", run: true, own } })}
                              >
                                Trace this output
                              </a>
                            )}
                          </div>
                        </td>
                        <td className="num">
                          <Btc sats={o.value} unit={false} />
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {!allOut && (
                  <ShowAll
                    total={tx.outputs.length}
                    shown={SHOW}
                    onClick={() => {
                      focusLater(firstNew(outTable.current));
                      setAllOut(true);
                    }}
                  />
                )}
              </section>
            </div>
            <SourceLine chain="bitcoin" loaded={tx} />
          </>
        )}
      </div>
    </div>
  );
}
