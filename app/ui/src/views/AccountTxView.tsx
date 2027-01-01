// An Ethereum or Tron transaction: who sent it, whether it succeeded, its fee and method, and
// every value movement in it (native, internal and token transfers), each traceable.

import { type ReactNode, type RefObject, useEffect, useRef, useState } from "react";
import { call } from "../api/client";
import type { AccountChain, AccountTxView as View, TransferView } from "../api/types";
import { AccountWho, AssetTag, OtherEvmChains, transferKindHelp, transferKindName } from "../components/account";
import { FLOW_SHOWN, PaymentFlow } from "../components/PaymentFlow";
import { SourceLine } from "../components/Advanced";
import { Amount, CopyButton, ErrorBox, Loading, useLoad } from "../components/bits";
import { CHAIN_NAMES, sameAsset } from "../lib/assets";
import { describeMethod, formatAmount, formatInt, formatUnitsShort, formatUtc, shortId } from "../lib/format";
import { calledText, movedByCall, standardMethod } from "../lib/methods";
import { href, ownRoute } from "../lib/route";
import { useAdvanced } from "../lib/level";
import { type TxStart, startRoute, togetherPlan, txStarts } from "../lib/txStarts";

/** Net change per asset for one address in the transaction (from its transfers). */
function netChanges(tx: View, address: string): { asset: TransferView["asset"]; net: bigint }[] {
  const out: { asset: TransferView["asset"]; net: bigint }[] = [];
  for (const t of tx.transfers) {
    if (t.from === t.to) continue;
    const sign = t.to === address ? 1n : t.from === address ? -1n : 0n;
    if (sign === 0n) continue;
    let row = out.find((r) => sameAsset(r.asset, t.asset));
    if (!row) {
      row = { asset: t.asset, net: 0n };
      out.push(row);
    }
    row.net += sign * BigInt(t.amount);
  }
  return out.filter((r) => r.net !== 0n);
}

/** Transfers in the same transaction that a trace seeded at `t` follows together with it. */
function seedSiblings(tx: View, t: TransferView): number {
  return tx.transfers.filter((x) => x !== t && x.to === t.to && x.from !== x.to && sameAsset(x.asset, t.asset)).length;
}

function TraceButtons({ chain, tx, t, own }: { chain: AccountChain; tx: View; t: TransferView; own: boolean }) {
  if (t.from === t.to) return <span className="muted small">Paid to itself</span>;
  const params = (direction: "forward" | "backward") => ({
    chain,
    hash: tx.hash,
    to: t.to,
    token: t.asset.contract ?? undefined,
    direction,
    run: true,
    own,
  });
  const more = seedSiblings(tx, t);
  const together = more > 0 ? ` (with the other ${more} ${t.asset.symbol} transfer${more === 1 ? "" : "s"} to this address in this transaction)` : "";
  return (
    <>
      <a
        className="btn subtle"
        href={href({ page: "atrace", chain, params: params("forward") })}
        title={`Follow the ${t.asset.symbol} this transaction paid to ${t.to}${together}`}
      >
        Where it went
      </a>
      <a
        className="btn subtle"
        href={href({ page: "atrace", chain, params: params("backward") })}
        title={`Trace back where the ${t.asset.symbol} paid to ${t.to} came from${together}`}
      >
        Where it came from
      </a>
    </>
  );
}

/** "Follow it" and "Where it came from" for one payment; the first one's takes the focus. */
const buttonsOf = (chain: AccountChain, tx: View, own: boolean, primary: RefObject<HTMLAnchorElement | null>) =>
  function Buttons(s: TxStart, first: boolean) {
    return (
    <span className="follow-actions">
      <a ref={first ? primary : undefined} className={first ? "btn primary" : "btn"} data-act="follow" href={href(ownRoute(startRoute(chain, tx, s, "forward"), own))} title={`Follow the ${s.asset.symbol} this transaction paid to ${s.to}`}>
        Follow it
      </a>
      <a className="btn" data-act="came-from" href={href(ownRoute(startRoute(chain, tx, s, "backward"), own))} title={`Trace back where the ${s.asset.symbol} paid to ${s.to} came from`}>
        Where it came from
      </a>
    </span>
  );
  };

/** A transaction with one payment, drawn: who paid, and whom (ADR-0202). */
function OnePayment({ chain, tx, s, buttons }: { chain: AccountChain; tx: View; s: TxStart; buttons: ReactNode }) {
  const moved = tx.transfers.filter((t) => t.to === s.to && t.from !== t.to && sameAsset(t.asset, s.asset));
  const payers = [...new Map(moved.map((t) => [t.from, t])).values()];
  const amount = (
    <strong className="flow-sum" title={formatAmount(s.amount, s.asset)}>
      {formatUnitsShort(s.amount, s.asset.decimals)} {s.asset.symbol}
    </strong>
  );
  return (
    <PaymentFlow
      from={
        <>
          <h2 className="flow-word">From</h2>
          {amount}
          {payers.slice(0, FLOW_SHOWN).map((t) => (
            <AccountWho key={t.from} chain={chain} address={t.from} label={t.from_label} />
          ))}
          {payers.length > FLOW_SHOWN && <p className="small muted">and {formatInt(payers.length - FLOW_SHOWN)} more, in the transfers below</p>}
        </>
      }
      to={[
        {
          key: s.key,
          part: 1,
          main: true,
          body: (
            <>
              <div className="flow-top">
                <strong className="flow-main-word">The payment{s.transfers > 1 ? `, in ${formatInt(s.transfers)} transfers` : ""}</strong>
                {amount}
              </div>
              <AccountWho chain={chain} address={s.to} label={moved[0]?.to_label ?? null} />
              {buttons}
            </>
          ),
        },
      ]}
    />
  );
}

/** The box that opens the page (as the Bitcoin page's "Which address did you pay?", ADR-0081):
 * what the transaction paid, with "Follow it" as the main action. One start: said in a
 * sentence. Several: a row each, and the ticked ones together as one trace (ADR-0095). */
function FollowBox({ chain, tx, own }: { chain: AccountChain; tx: View; own: boolean }) {
  const starts = txStarts(chain, tx);
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());
  const primary = useRef<HTMLAnchorElement>(null);
  const one = starts.length === 1;
  // A looked-up transaction with one payment: the focus is on "Follow it", ready for Enter.
  // Nothing starts by itself; a focus the person put somewhere on the page is left alone.
  useEffect(() => {
    const at = document.activeElement;
    if (one && (!at || at === document.body || at.id === "main" || !at.closest(".page"))) primary.current?.focus({ preventScroll: true });
  }, [one, tx.hash]);
  if (starts.length === 0) return null;
  if (one) return <OnePayment chain={chain} tx={tx} s={starts[0]!} buttons={buttonsOf(chain, tx, own, primary)(starts[0]!, true)} />;
  const buttons = buttonsOf(chain, tx, own, primary);
  const plan = togetherPlan(chain, tx, starts, ticked);
  const tick = (key: string, on: boolean) => {
    const next = new Set(ticked);
    if (on) next.add(key);
    else next.delete(key);
    setTicked(next);
  };
  const paid = (s: TxStart) => (
    <>
      <strong>
        {formatUnitsShort(s.amount, s.asset.decimals)} {s.asset.symbol}
      </strong>{" "}
      to{" "}
      <span className="mono nowrap" title={s.to}>
        {shortId(s.to, 8, 6)}
      </span>
      {s.transfers > 1 ? ` in ${formatInt(s.transfers)} transfers` : ""}
    </>
  );
  return (
    <section className="panel which-paid follow-box" aria-label="The payments">
          <p>
            Follow the one you made; tick two or more of one asset to follow them
            together as one trace.
          </p>
          <ul className="follow-rows">
            {starts.map((s, k) => (
              <li key={s.key}>
                <label className="follow-tick">
                  <input type="checkbox" checked={ticked.has(s.key)} onChange={(e) => tick(s.key, e.target.checked)} />
                  <span>{paid(s)}</span>
                </label>
                {buttons(s, k === 0)}
              </li>
            ))}
          </ul>
          {plan.count > 0 && (
            <div className="tick-bar" role="status" aria-label="Payments ticked">
              {plan.forward && plan.backward ? (
                <>
                  <a className="btn primary" data-act="trace-together" href={href(ownRoute(plan.forward, own))}>
                    Follow these {formatInt(plan.count)} payments together
                  </a>
                  <a className="btn" data-act="together-came-from" href={href(ownRoute(plan.backward, own))}>
                    Where they came from
                  </a>
                  <span className="small tick-bar-line">{plan.line}</span>
                </>
              ) : (
                <span className="small tick-bar-line">{plan.refusal ?? `${formatInt(plan.count)} payment ticked. Tick one more to follow them together.`}</span>
              )}
              <button type="button" className="btn subtle" onClick={() => setTicked(new Set())}>
                Clear ticks
              </button>
            </div>
          )}
    </section>
  );
}

export function AccountTxView({ chain, hash, own = false }: { chain: AccountChain; hash: string; own?: boolean }) {
  const { data: tx, error, loading, again } = useLoad(() => call("account_tx", { chain, hash }), [chain, hash]);
  const sender = tx ? netChanges(tx, tx.from) : [];
  const gave = sender.filter((r) => r.net < 0n);
  const got = sender.filter((r) => r.net > 0n);
  const method = tx?.method_name ? describeMethod(tx.method_name) : null;
  const advanced = useAdvanced();
  const starts = tx ? txStarts(chain, tx).length : 0;
  return (
    <div className="page">
      <div className="page-inner">
        <header className="tx-head">
          <h1>{starts === 0 ? `${CHAIN_NAMES[chain]} transaction` : starts === 1 ? "Follow this payment" : "Which payment do you want to follow?"}</h1>
          {starts > 1 && <p className="tx-lede">This transaction made {formatInt(starts)} payments.</p>}
          <div className="page-id">
            {starts > 0 && <span className="muted">{CHAIN_NAMES[chain]} transaction</span>}
            <p className="mono">{hash}</p>
            <CopyButton text={hash} />
          </div>
          <OtherEvmChains chain={chain} hash={hash} />
        </header>
        {loading && <Loading what="Loading transaction…" />}
        <ErrorBox error={error} onRetry={again} />
        {tx && (
          <>
            <FollowBox chain={chain} tx={tx} own={own} />
            <section className="facts-strip" aria-label="In figures">
              <dl className="facts">
                <div className="fact">
                  <dt>Confirmed</dt>
                  <dd>{tx.block ? `${formatUtc(tx.block.time)}${advanced ? `, block ${formatInt(tx.block.height)}` : ""}` : "Not yet"}</dd>
                </div>
                <div className="fact">
                  <dt>Result</dt>
                  <dd>
                    {!tx.block ? (
                      <span className="muted">Not known yet: not in a block</span>
                    ) : tx.success ? (
                      <span className="status-ok">Succeeded</span>
                    ) : (
                      <span className="status-failed">Failed</span>
                    )}
                  </dd>
                </div>
                <div className="fact">
                  <dt>Fee</dt>
                  <dd>
                    {tx.block ? (
                      <>
                        <Amount units={tx.fee} asset={tx.fee_asset} />
                        <span className="muted small"> paid by the sender</span>
                      </>
                    ) : (
                      <span className="muted">None yet: a fee is paid only once the transaction is in a block</span>
                    )}
                  </dd>
                </div>
                <div className="fact">
                  <dt>What it did</dt>
                  <dd className="small">
                    {method ? (
                      <>
                        <span className="mono">{method.text}</span>
                        {advanced && <span className="muted small" style={{ display: "block", overflowWrap: "anywhere" }}>
                          <span className="mono" title={method.signature}>
                            {shortSignature(method.signature)}
                          </span>
                          : {method.why}
                        </span>}
                      </>
                    ) : tx.method && standardMethod(tx.method) ? (
                      // No source name (Tron has none): the token standard's own method ids.
                      <span>
                        {movedByCall(tx) ? standardMethod(tx.method)!.replace("probably ", "") : standardMethod(tx.method)}
                        {advanced && <span className="muted small mono"> ({tx.method})</span>}
                      </span>
                    ) : tx.method && !advanced ? (
                      // Standard level: no raw method id (Advanced shows it).
                      <span>a contract call, not named</span>
                    ) : (
                      <span className="mono">{tx.method ?? (tx.to ? "none (a plain payment)" : "contract creation")}</span>
                    )}
                  </dd>
                </div>
              </dl>
              {!tx.block ? (
                <p className="callout small" role="note">
                  This transaction is not in a block yet: it has moved nothing so far and may never be included. A
                  trace can start from it once it is confirmed.
                </p>
              ) : (
                !tx.success && (
                  <p className="callout small" role="note">
                    This transaction failed: it paid its fee but moved no value. There is nothing to trace in it.
                  </p>
                )
              )}
            </section>
            <div className="io plain-parts">
              <section>
                <div className="panel-head">
                  <h2>Sent by</h2>
                </div>
                <AccountWho chain={chain} address={tx.from} label={tx.from_label} />
              </section>
              <section>
                <div className="panel-head">
                  <h2>{tx.method ? "The contract it used" : "To"}</h2>
                </div>
                <AccountWho chain={chain} address={tx.to} label={tx.to_label} />
                {tx.method && <p className="small muted" style={{ marginTop: 6 }}>{calledText(chain, tx, method?.text ?? null, advanced)}</p>}
              </section>
            </div>
            {gave.length > 0 && got.length > 0 && (
              <p className="callout small" role="note">
                In this transaction the sender gave {gave.map((r) => formatAmount(-r.net, r.asset)).join(" and ")} and
                received {got.map((r) => formatAmount(r.net, r.asset)).join(" and ")}: an exchange of one asset for
                another (a swap, when made through a DEX contract). A trace follows the value into the asset received.
              </p>
            )}
            <section className="payments">
              <div className="panel-head">
                <h2>Transfers</h2>
                <span className="muted small">
                  {tx.transfers.length === 0
                    ? tx.success
                      ? tx.internal_unlisted
                        ? "None listed."
                        : "This transaction moved no value."
                      : tx.block
                        ? "None: the transaction failed."
                        : "None yet: the transaction is not in a block."
                    : `${tx.transfers.length} in this transaction, in order`}
                </span>
              </div>
              {tx.internal_unlisted && (
                <details className="fold">
                  <summary>Ether paid by contracts while it ran is not listed</summary>
                  <p className="muted small">
                    Ether paid by contracts while it ran (internal transfers) is not listed: the free data source does
                    not give them on {CHAIN_NAMES[chain]}. Traces check each address against its balance and stop
                    where ether moved that the list does not show.
                  </p>
                </details>
              )}
              {tx.transfers.length > 0 && (
                <div className="table-scroll">
                  <table className="ledger transfers stack payments-list">
                    <thead>
                      <tr>
                        <th>#</th>
                        <th>What</th>
                        <th>From → to</th>
                        <th className="num">Amount</th>
                        <th>
                          <span className="sr-only">Trace</span>
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {tx.transfers.map((t) => (
                        <tr key={t.index}>
                          <td className="small muted" data-label="#">
                            {t.index}
                          </td>
                          <td>
                            <span className="small" title={transferKindHelp(chain, t.kind)}>
                              {transferKindName(chain, t.kind)}
                            </span>
                            <br />
                            <AssetTag chain={chain} asset={t.asset} />
                          </td>
                          <td>
                            <div className="from-to">
                              <AccountWho chain={chain} address={t.from} label={t.from_label} short />
                              <span className="muted">
                                <span aria-hidden="true">→</span>
                                <span className="sr-only">to</span>
                              </span>
                              <AccountWho chain={chain} address={t.to} label={t.to_label} short />
                            </div>
                          </td>
                          <td className="num" data-label="Amount">
                            <Amount units={t.amount} asset={t.asset} />
                          </td>
                          <td>
                            <div className="row-actions">
                              <TraceButtons chain={chain} tx={tx} t={t} own={own} />
                            </div>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>
            {advanced && tx.block?.hash && <p className="small muted">Block hash {shortId(tx.block.hash)}</p>}
            <SourceLine chain={chain} loaded={tx} />
          </>
        )}
      </div>
    </div>
  );
}

// A long signature (tuples of tuples) cut to its name and first types; the whole of it is in the tooltip.
function shortSignature(sig: string): string {
  return sig.length <= 60 ? sig : `${sig.slice(0, 57)}…`;
}
