import { useEffect, useRef, useState } from "react";
import { call } from "../api/client";
import type { LabelView, TxBrief } from "../api/types";
import { SourceLine } from "../components/Advanced";
import { Btc, CategoryTag, CopyButton, ErrorBox, LinkedCompanies, Loading, Meter, labelKind, useLoad } from "../components/bits";
import { KeyNameNote, SameKeyNote, VaultNote } from "../components/KeyName";
import { Why } from "../components/Why";
import { findOlderPayments, listNote, mergeRows, shownRows } from "../lib/addressPage";
import { TickBar } from "../components/TickBar";
import { bitcoinPlan, bitcoinTickable } from "../lib/tickStarts";
import { formatInt, formatUtc, shortId } from "../lib/format";
import { basisTag, groupLabels, labelStatement, reportLabelHref, sourcesCount } from "../lib/labelBasis";
import { externalHref, href } from "../lib/route";
import { reasons, ruleById } from "../lib/rules";

export function LabelList({ labels, address }: { labels: LabelView[]; address?: string }) {
  if (labels.length === 0) {
    return <p className="muted">No labels for this address. That means unknown, not innocent.</p>;
  }
  // Labels that read the same are one line with their sources counted; every source
  // is listed under "Who says so".
  return (
    <ul className="leads">
      {groupLabels(labels).map((g) => {
        const l = g.head;
        const many = g.sources.length > 1;
        return (
          <li key={`${l.pack}|${l.entity}|${l.category}|${l.confidence}`} style={{ display: "grid", gap: 4, padding: "8px 0" }}>
            <div className="lead-meta" style={{ color: "var(--ink)", fontSize: "var(--text-m)" }}>
              <strong>{l.entity}</strong>
              <CategoryTag category={l.category} words={labelKind(l.category)} />
              <Meter confidence={l.confidence} />
              <span className="basis attribution">{basisTag(l)}</span>
              {many && <span className="small muted label-sources">{sourcesCount(g)}</span>}
            </div>
            {g.cautions.map((c) => (
              <p key={c} className="small label-caution" role="note">
                <span className="basis caution">Caution</span> {c}
              </p>
            ))}
            {/* Name, category, confidence, basis and the caution stay on the screen; who says so and
                where to check it opens in place (ADR-0055). */}
            <details className="fold">
              <summary>{many ? `Who says so (${sourcesCount(g)})` : "Who says so"}</summary>
              {many ? (
                <ul className="label-source-list">
                  {g.sources.map((x, i) => (
                    <li key={`${x.pack}|${i}`}>
                      <LabelSource l={x} address={address} />
                    </li>
                  ))}
                </ul>
              ) : (
                <LabelSource l={l} address={address} />
              )}
            </details>
          </li>
        );
      })}
    </ul>
  );
}

/** One source of a label: who says so, its pack and date, where to check it, its note. */
function LabelSource({ l, address }: { l: LabelView; address?: string }) {
  return (
    <>
      <p className="small">{labelStatement(l)}</p>
      <LinkedCompanies links={l.links} />
      <p className="small muted">
        From the “{l.pack}” pack{l.as_of ? `, as of ${l.as_of}` : ""}.{" "}
        {externalHref(l.source) ? (
          <a href={externalHref(l.source)} target="_blank" rel="noreferrer noopener">
            Check the source
          </a>
        ) : (
          <span>Source: {l.source}</span>
        )}
      </p>
      {l.note && <p className="small">{l.note}</p>}
      {address && l.basis !== "user" && (
        <p className="small muted">
          <a href={reportLabelHref(l, address)} target="_blank" rel="noreferrer noopener">
            Report this label as wrong
          </a>{" "}
          (opens an issue form on github.com: the link tells GitHub this address, and the issue is public
          under your GitHub account once you send it)
        </p>
      )}
    </>
  );
}

export function AddressView({ address, own = false }: { address: string; own?: boolean }) {
  const { data, error, loading } = useLoad(() => call("btc_address", { address, pages: 2 }), [address]);
  /** Older pages loaded with "Show older transactions". */
  const [older, setOlder] = useState<TxBrief[]>([]);
  const [more, setMore] = useState(false);
  const [moreError, setMoreError] = useState<unknown>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  /** Automatically seek older payment-out rows only until found, stopped, or the history ends. */
  const [findingPayments, setFindingPayments] = useState(false);
  const [searchedPages, setSearchedPages] = useState(0);
  const [stoppedSearching, setStoppedSearching] = useState(false);
  const stopFindingPayments = useRef(false);
  /** Only the rows that spent from the address. */
  const [outOnly, setOutOnly] = useState(false);
  /** Payments ticked to trace together (ADR-0095), by transaction id. */
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    setOlder([]);
    setMoreError(null);
    setMore(data?.more ?? false);
    setTicked(new Set());
    setFindingPayments(false);
    setSearchedPages(0);
    setStoppedSearching(false);
    stopFindingPayments.current = false;
  }, [data]);
  useEffect(() => () => {
    stopFindingPayments.current = true;
  }, [address]);
  const rows = data ? mergeRows(data.transactions, older) : [];
  const plan = bitcoinPlan(address, rows, ticked);
  const tick = (txid: string, on: boolean) =>
    setTicked((old) => {
      const next = new Set(old);
      if (on) next.add(txid);
      else next.delete(txid);
      return next;
    });
  const shown = shownRows(rows, outOnly);
  const loadOlder = async () => {
    const last = rows[rows.length - 1];
    if (!last) return;
    setLoadingMore(true);
    setMoreError(null);
    try {
      const v = await call("btc_address", { address, pages: 2, after: last.txid });
      setOlder((o) => mergeRows(o, v.transactions));
      setMore(v.more);
    } catch (e) {
      setMoreError(e);
    } finally {
      setLoadingMore(false);
    }
  };
  const findPaymentsOut = async () => {
    stopFindingPayments.current = false;
    setFindingPayments(true);
    setSearchedPages(0);
    setStoppedSearching(false);
    setMoreError(null);
    try {
      const result = await findOlderPayments(
        rows,
        async (after) => {
          const v = await call("btc_address", { address, pages: 2, after });
          setOlder((o) => mergeRows(o, v.transactions));
          setMore(v.more);
          setSearchedPages((n) => n + 1);
          return { transactions: v.transactions, more: v.more };
        },
        () => stopFindingPayments.current,
      );
      setStoppedSearching(result.stopped);
    } catch (e) {
      setMoreError(e);
    } finally {
      setFindingPayments(false);
    }
  };
  return (
    <div className="page">
      <div className="page-inner">
        <header style={{ display: "grid", gap: 6 }}>
          <p className="muted small">Bitcoin address</p>
          <div className="page-id">
            <h1 className="mono" style={{ fontSize: "var(--text-xl)" }}>
              {address}
            </h1>
            <CopyButton text={address} />
          </div>
          <p className="small">
            <a href={href({ page: "connect", addresses: [address] })}>Compare with other wallets</a>
          </p>
        </header>
        {loading && <Loading what="Loading address…" />}
        <ErrorBox error={error} />
        {data && (
          <>
            <section className="panel">
              <div className="panel-head">
                <h2>Who owns it</h2>
                <a className="btn subtle" href={href({ page: "labels", address })}>
                  Add a label
                </a>
              </div>
              {!((data.by_key || data.swap_vault) && data.labels.length === 0) && <LabelList labels={data.labels} address={address} />}
              {data.by_key && <KeyNameNote found={data.by_key} />}
              {data.swap_vault && !data.by_key && <VaultNote found={data.swap_vault} />}
              {data.labels.length > 0 && <Why reasons={reasons(ruleById("label"))} />}
              <SameKeyNote chain="bitcoin" found={data.same_key} />
            </section>
            <section className="panel">
              <dl className="facts">
                <div className="fact">
                  <dt>Balance</dt>
                  <dd>
                    <Btc sats={data.balance} />
                  </dd>
                </div>
                <div className="fact">
                  <dt>Received</dt>
                  <dd>
                    <Btc sats={data.summary.received} />
                  </dd>
                </div>
                <div className="fact">
                  <dt>Sent</dt>
                  <dd>
                    <Btc sats={data.summary.spent} />
                  </dd>
                </div>
                <div className="fact">
                  <dt>Transactions</dt>
                  <dd>{formatInt(data.summary.tx_count)}</dd>
                </div>
              </dl>
            </section>
            <section className="panel">
              <div className="panel-head">
                <h2>Transactions</h2>
                <label className="small check-inline">
                  <input type="checkbox" checked={outOnly} onChange={(e) => setOutOnly(e.target.checked)} /> Only payments out
                </label>
              </div>
              <p className="muted small" role="status">
                {listNote(rows.length, data.summary.tx_count, more, outOnly, shown.length)}
                {rows.some(bitcoinTickable) ? " Tick payments to trace several together." : ""}
              </p>
              {outOnly && more && shown.length === 0 && (
                <div className="actions" style={{ marginTop: 8 }}>
                  {findingPayments ? (
                    <>
                      <button type="button" className="btn subtle" onClick={() => { stopFindingPayments.current = true; }}>
                        Stop looking
                      </button>
                      <p className="small muted" role="status">
                        Searched {formatInt(searchedPages)} older page{searchedPages === 1 ? "" : "s"}.
                      </p>
                    </>
                  ) : (
                    <button type="button" className="btn" onClick={() => void findPaymentsOut()}>
                      Find older payments out
                    </button>
                  )}
                </div>
              )}
              {outOnly && !findingPayments && searchedPages > 0 && shown.length === 0 && (
                <p className="small muted" role="status">
                  {stoppedSearching
                    ? `Stopped after ${formatInt(searchedPages)} older page${searchedPages === 1 ? "" : "s"}.`
                    : `Searched ${formatInt(searchedPages)} older page${searchedPages === 1 ? "" : "s"}; no payment out found.`}
                </p>
              )}
              <table className="ledger stack">
                <thead>
                  <tr>
                    <th className="tick-cell">
                      <span className="sr-only">Trace together</span>
                    </th>
                    <th>Date</th>
                    <th>Transaction</th>
                    <th className="num">Change for this address</th>
                    <th>
                      <span className="sr-only">Actions</span>
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {shown.map((t) => (
                    <tr key={t.txid}>
                      <td className="tick-cell">
                        {bitcoinTickable(t) && (
                          <input
                            type="checkbox"
                            checked={ticked.has(t.txid)}
                            onChange={(e) => tick(t.txid, e.target.checked)}
                            aria-label={`Trace together: the payment ${t.net > 0 ? "in" : "out"} of ${formatUtc(t.time, "an unconfirmed transaction")}, transaction ${shortId(t.txid, 8, 6)}`}
                          />
                        )}
                      </td>
                      <td className="small when">{formatUtc(t.time, "unconfirmed")}</td>
                      <td>
                        <a className="mono small nowrap" href={href({ page: "tx", txid: t.txid })} title={t.txid}>
                          {shortId(t.txid, 12, 8)}
                        </a>
                      </td>
                      <td className="num">
                        <Btc sats={t.net} signed />
                      </td>
                      <td className="num">
                        {/* Both directions on every row: a payment in can be followed on or
                            back; a payment out can be followed to its recipients or back. */}
                        <div className="row-actions">
                        {t.net > 0 ? (
                          <>
                            <a
                              className="btn subtle"
                              href={href({ page: "trace", params: { txid: t.txid, to: address, direction: "forward", run: true, own } })}
                              title="Follow what this transaction paid to this address"
                            >
                              Where it went
                            </a>
                            <a
                              className="btn subtle"
                              href={href({ page: "trace", params: { txid: t.txid, to: address, direction: "backward", run: true, own } })}
                              title="Trace back where this payment to this address came from"
                            >
                              Where it came from
                            </a>
                          </>
                        ) : (
                          <>
                            <a
                              className="btn subtle"
                              href={href({ page: "trace", params: { txid: t.txid, direction: "forward", run: true, own } })}
                              title="Follow every output of this transaction (the change back to this address too)"
                            >
                              Where it went
                            </a>
                            <a
                              className="btn subtle"
                              href={href({ page: "trace", params: { txid: t.txid, direction: "backward", run: true, own } })}
                              title="Trace back where this transaction's funds came from"
                            >
                              Where it came from
                            </a>
                          </>
                        )}
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <TickBar plan={plan} own={own} onClear={() => setTicked(new Set())} />
              <ErrorBox error={moreError} />
              {more && (
                <button type="button" className="btn" onClick={() => void loadOlder()} disabled={loadingMore} style={{ marginTop: 10 }}>
                  {loadingMore ? "Loading…" : "Show older transactions"}
                </button>
              )}
              {!more && rows.length > 0 && (
                <p className="small muted" style={{ marginTop: 8 }}>
                  That is all of its transactions.
                </p>
              )}
            </section>
            <SourceLine chain="bitcoin" loaded={data} />
          </>
        )}
      </div>
    </div>
  );
}
