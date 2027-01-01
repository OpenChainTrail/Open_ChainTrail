import { useRef, useState } from "react";
import { basisTag, labelTooltip } from "../lib/labelBasis";
import { call } from "../api/client";
import type { LabelView, TxView as TxDetail } from "../api/types";
import { SourceLine } from "../components/Advanced";
import { Btc, CategoryTag, CautionTag, CopyButton, ErrorBox, Loading, Meter, labelKind, useLoad } from "../components/bits";
import { SpentIn } from "../components/SpentIn";
import { Term } from "../components/Term";
import { useAdvanced } from "../lib/level";
import { formatBtc, formatInt, formatUtc, shortId } from "../lib/format";
import { href } from "../lib/route";
import { useFocusLater } from "../lib/focus";

/** Who is behind an address: its name first, then the address; what is thought of it on a line between them. */
function Who({ address, label, script }: { address: string | null; label: LabelView | null; script: string | null }) {
  const advanced = useAdvanced();
  return (
    <div className="who">
      {label && (
        <div className="who-name" title={labelTooltip(label)}>
          {/* The number only tells one case from another: for who compares them, at Advanced. */}
          <strong>{advanced ? label.entity : label.entity.replace(/, our no\. \d+/, "")}</strong>
          <div className="lead-meta">
            <CategoryTag category={label.category} words={labelKind(label.category)} />
            <span className="basis attribution">{basisTag(label)}</span>
            <Meter confidence={label.confidence} />
            <CautionTag label={label} />
          </div>
        </div>
      )}
      {address ? (
        <a className="mono small" href={href({ page: "address", address })} title={address}>
          {address}
        </a>
      ) : (
        <span className="muted small">No address{advanced ? ` (${script ?? "unknown"} script)` : ""}</span>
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

/** What the transaction looks like, in one sentence; what that rests on is `WorkedOut`'s. */
function LooksLike({ tx }: { tx: TxDetail }) {
  return (
    <section className="panel looks-like">
      <h2>What this transaction looks like</h2>
      {tx.peel && !tx.shape.coinjoin_confidence ? (
        <p>
          This looks like a <Term id="peel-chain">peel chain</Term>: a small payment split off a large balance, the rest moved on.
        </p>
      ) : (
        <p>
          {tx.shape.description.charAt(0).toUpperCase() + tx.shape.description.slice(1)}
          {tx.shape.coinjoin_confidence && <> <Meter confidence={tx.shape.coinjoin_confidence} /></>}
          {tx.shape.service_confidence && (
            <span className="small muted"> suggests a service wallet <Meter confidence={tx.shape.service_confidence} /></span>
          )}
        </p>
      )}
      {useAdvanced() && <WorkedOut tx={tx} />}
    </section>
  );
}

/** At Advanced, one line: the signs the page's words rest on (ADR-0188). */
function WorkedOut({ tx }: { tx: TxDetail }) {
  const why = [...tx.shape.evidence, ...(tx.change?.evidence ?? [])];
  if (why.length === 0) return null;
  return (
    <p className="small muted">
      {tx.change && (
        <>
          Change: output #{tx.change.output} <Meter confidence={tx.change.confidence} />.{" "}
        </>
      )}
      Signs: {why.join("; ")}.
    </p>
  );
}

/** An amount as it is said: "1.20 BTC", without the zeros a ledger lines up. */
const plainBtc = (sats: number) => `${formatBtc(sats)} BTC`;

/** An amount on this page: to the last satoshi with its zeros at Advanced, else as it is said. */
function Sum({ sats }: { sats: number }) {
  return useAdvanced() ? <Btc sats={sats} /> : <span className="btc">{plainBtc(sats)}</span>;
}

export function TxView({ txid, own = false }: { txid: string; own?: boolean }) {
  const { data: tx, error, loading, again } = useLoad(() => call("btc_tx", { txid }), [txid]);
  const advanced = useAdvanced();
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
        <ErrorBox error={error} onRetry={again} />
        {tx && (
          <>
            {payments.length > 0 && tx.change ? (
              // A likely change output: tracing every output would follow the sender's own change
              // too and count it as traced funds (ADR-0081). The payment is the main choice.
              <section className="panel which-paid" aria-labelledby="which-paid">
                <h2 id="which-paid">Which address did you pay?</h2>
                <p>
                  {payments.length === 1
                    ? "The money in this transaction went to two addresses. One is likely the sender’s own change, like the coins you get back when you pay cash. The other is likely the payment:"
                    : `The money in this transaction went to ${formatInt(payments.length + 1)} addresses. One is likely the sender’s own change, like the coins you get back when you pay cash, so it is not in this list:`}
                </p>
                <div className="actions">
                  {payments.slice(0, PAYMENTS_SHOWN).map((o, k) => (
                    <a
                      key={o.index}
                      className={k === 0 ? "btn primary" : "btn"}
                      href={href({ page: "trace", params: { txid: tx.txid, vout: o.index, direction: "forward", run: true, own } })}
                      title={o.address!}
                    >
                      Follow {plainBtc(o.value)} to {shortId(o.address!, 8, 6)}
                    </a>
                  ))}
                </div>
                {payments.length > PAYMENTS_SHOWN && (
                  <p className="small muted">Not in this list? Each address below has its own “Follow this money”.</p>
                )}
                <div className="actions other-ways">
                  <a className="btn subtle" href={href({ page: "trace", params: { txid: tx.txid, direction: "forward", run: true, own } })}>
                    {payments.length === 1 ? "Follow both, the likely change too" : "Follow all of them, the likely change too"}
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
                  <dd>{tx.block ? `${formatUtc(tx.block.time)}${advanced ? `, block ${formatInt(tx.block.height)}` : ""}` : "Not yet"}</dd>
                </div>
                <div className="fact">
                  <dt>Moved</dt>
                  <dd>
                    <Sum sats={tx.total_out} />
                  </dd>
                </div>
                <div className="fact">
                  <dt>Fee</dt>
                  <dd>
                    <Sum sats={tx.fee} /> {advanced && <span className="muted small" title="The transaction's size in virtual bytes: the fee is paid for the size, not for the amount">for {formatInt(tx.vsize)} bytes</span>}
                  </dd>
                </div>
              </dl>
            </section>
            <LooksLike tx={tx} />
            <div className="io">
              <section className="panel">
                <div className="panel-head">
                  <h2>From</h2>
                  <Sum sats={tx.total_in} />
                </div>
                <table className="ledger io-rows" ref={inTable}>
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
                          <Sum sats={i.value} />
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
                  <Sum sats={tx.total_out} />
                </div>
                <table className="ledger io-rows" ref={outTable}>
                  <thead className="sr-only">
                    <tr>
                      <th scope="col">Output and address</th>
                      <th scope="col">Amount (BTC)</th>
                    </tr>
                  </thead>
                  <tbody>
                    {(allOut ? tx.outputs : tx.outputs.slice(0, SHOW)).map((o) => (
                      <tr key={o.index} className={tx.change?.output === o.index ? "io-change" : undefined}>
                        <td>
                          {(advanced || tx.change?.output === o.index) && (
                            <p className="io-note">
                              {advanced && <span className="muted small">#{o.index} </span>}
                              {tx.change?.output === o.index && <span className="basis inference">{advanced ? "Likely change" : "Likely the sender’s change"}</span>}
                            </p>
                          )}
                          <Who address={o.address} label={o.label} script={o.script_type} />
                          <div className="row-actions small">
                            {!o.spendable ? (
                              <span className="muted">{advanced ? "Data, cannot be spent" : "A note, no money"}</span>
                            ) : advanced || (o.spent && !o.spent_by) ? (
                              <SpentIn output={o} />
                            ) : (
                              <span className="muted">{o.spent ? "Moved on" : "Still here"}</span>
                            )}
                            {o.spendable && o.spent && (
                              <a
                                className="btn subtle"
                                href={href({ page: "trace", params: { txid: tx.txid, vout: o.index, direction: "forward", run: true, own } })}
                              >
                                Follow this money
                              </a>
                            )}
                          </div>
                        </td>
                        <td className="num">
                          <Sum sats={o.value} />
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
