// An Ethereum or Tron address: what it is (contract or not, verified name), its labels, its
// activity counts and native balance, and its movements newest first (paged), each traceable.

import { useEffect, useMemo, useState } from "react";
import { call } from "../api/client";
import type { AccountChain, AddressTransferView, TokenBalanceView } from "../api/types";
import { AccountWho, AssetTag, OtherEvmChains, transferKindHelp, transferKindName } from "../components/account";
import { SourceLine } from "../components/Advanced";
import { Amount, ErrorBox, Id, Loading, useLoad } from "../components/bits";
import { FreezeLists } from "../components/FreezeLists";
import { FreezeRouteNote } from "../components/FreezeRoute";
import { LookalikeNotice } from "../components/Lookalike";
import { Why } from "../components/Why";
import { CHAIN_NAMES, tokenStatus } from "../lib/assets";
import { formatCount, formatUtc, shortId } from "../lib/format";
import { lookalikeMarks } from "../lib/lookalike";
import { href } from "../lib/route";
import { TickBar } from "../components/TickBar";
import { accountKey, accountPlan } from "../lib/tickStarts";
import { reasons, ruleById } from "../lib/rules";
import { LabelList } from "./AddressView";

/** Current token balances: official tokens first; look-alikes flagged; the rest folded (anyone
 * can create a token and send it to any address, so most are spam). */
function TokenBalances({ chain, tokens, error }: { chain: AccountChain; tokens?: TokenBalanceView[] | null; error?: string | null }) {
  if (error) return <p className="small muted">Token balances could not be listed ({error}).</p>;
  if (!tokens) return null;
  if (tokens.length === 0) return <p className="small muted">No token balances.</p>;
  const rank = (t: TokenBalanceView) => ({ official: 0, lookalike: 1, other: 2, native: 3 })[tokenStatus(chain, t.asset)];
  const known = tokens.filter((t) => rank(t) < 2).sort((a, b) => rank(a) - rank(b));
  const other = tokens.filter((t) => rank(t) >= 2);
  const row = (t: TokenBalanceView, i: number) => (
    <tr key={`${t.asset.contract}-${i}`}>
      <td>
        <AssetTag chain={chain} asset={t.asset} />
      </td>
      <td className="num">
        <Amount units={t.amount} asset={t.asset} />
      </td>
    </tr>
  );
  return (
    <div style={{ marginTop: 10 }}>
      <h3 className="small">Token balances now</h3>
      {known.length > 0 && (
        <table className="ledger">
          <tbody>{known.map(row)}</tbody>
        </table>
      )}
      {other.length > 0 && (
        <details>
          <summary className="small">
            {other.length} other token{other.length === 1 ? "" : "s"} (anyone can create a token and send it to any address: most are
            worthless)
          </summary>
          <table className="ledger">
            <tbody>{other.map(row)}</tbody>
          </table>
        </details>
      )}
    </div>
  );
}

function TraceLinks({ chain, address, t, own }: { chain: AccountChain; address: string; t: AddressTransferView; own: boolean }) {
  if (t.direction === "self") return <span className="muted small">Paid itself</span>;
  // A trace starts from what the transaction paid one address in one asset: this address for
  // a payment in, the counterparty for a payment out.
  const to = t.direction === "in" ? address : t.counterparty;
  const params = (direction: "forward" | "backward") => ({
    chain,
    hash: t.tx_hash,
    to,
    token: t.asset.contract ?? undefined,
    direction,
    run: true,
    own,
  });
  const incoming = t.direction === "in";
  return (
    <>
      <a
        className="btn subtle"
        href={href({ page: "atrace", chain, params: params("forward") })}
        title={incoming ? `Follow the ${t.asset.symbol} this address received here` : `Follow this payment onward from ${t.counterparty}`}
      >
        Where it went
      </a>
      <a
        className="btn subtle"
        href={href({ page: "atrace", chain, params: params("backward") })}
        title={incoming ? `Trace back where this payment to the address came from` : `Trace back where the funds this address paid came from`}
      >
        Where it came from
      </a>
    </>
  );
}

export function AccountAddressView({ chain, address, own = false }: { chain: AccountChain; address: string; own?: boolean }) {
  const { data, error, loading } = useLoad(() => call("account_address", { chain, address }), [chain, address]);
  /** Older pages loaded with "Show older". */
  const [older, setOlder] = useState<AddressTransferView[]>([]);
  const [next, setNext] = useState<string | null>(null);
  const [moreError, setMoreError] = useState<unknown>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  /** Payments ticked to trace together (ADR-0095), by `accountKey`. */
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    setOlder([]);
    setMoreError(null);
    setNext(data?.next ?? null);
    setTicked(new Set());
  }, [data]);
  const tick = (key: string, on: boolean) =>
    setTicked((old) => {
      const next = new Set(old);
      if (on) next.add(key);
      else next.delete(key);
      return next;
    });
  const more = async () => {
    if (!next) return;
    setLoadingMore(true);
    setMoreError(null);
    try {
      const v = await call("account_address", { chain, address, cursor: next });
      setOlder((o) => [...o, ...v.transfers]);
      setNext(v.next);
    } catch (e) {
      setMoreError(e);
    } finally {
      setLoadingMore(false);
    }
  };
  const rows = data ? [...data.transfers, ...older] : [];
  // ADR-0059: counterparties of the first page that begin and end like another one, or like this address.
  const marks = useMemo(() => lookalikeMarks(data?.lookalikes), [data]);
  const shown = data?.address ?? address;
  const plan = accountPlan(chain, shown, rows, ticked);
  return (
    <div className="page">
      <div className="page-inner">
        <header style={{ display: "grid", gap: 6 }}>
          <p className="muted small">{CHAIN_NAMES[chain]} address</p>
          <h1 className="mono" style={{ fontSize: "var(--text-xl)", overflowWrap: "anywhere" }}>
            {shown}
          </h1>
          <OtherEvmChains chain={chain} address={shown} />
        </header>
        {loading && <Loading what="Loading address…" />}
        <ErrorBox error={error} />
        {data && (
          <>
            <section className="panel">
              <div className="panel-head">
                <h2>Who owns it</h2>
                <a className="btn subtle" href={href({ page: "labels", address: shown, chain })}>
                  Add a label
                </a>
              </div>
              <LabelList labels={data.labels} address={shown} />
              {data.labels.length > 0 && <Why reasons={reasons(ruleById("label"))} />}
            </section>
            <section className="panel">
              <dl className="facts">
                <div className="fact">
                  <dt>Kind</dt>
                  <dd>{data.summary.is_contract ? "Contract" : "Account (not a contract)"}</dd>
                </div>
                {data.summary.contract_name && (
                  <div className="fact">
                    <dt>Verified contract name</dt>
                    <dd>
                      <span className="mono">{data.summary.contract_name}</span>
                      {data.summary.contract_name_source && (
                        <span className="muted small"> (from {data.summary.contract_name_source})</span>
                      )}
                    </dd>
                  </div>
                )}
                <div className="fact">
                  <dt>{data.native.symbol} balance</dt>
                  <dd>
                    <Amount units={data.summary.balance} asset={data.native} />
                  </dd>
                </div>
                <div className="fact">
                  <dt>Transactions</dt>
                  <dd>{formatCount(data.summary.tx_count, data.summary.tx_count_at_least)}</dd>
                </div>
                <div className="fact">
                  <dt>Token transfers</dt>
                  <dd>
                    {formatCount(
                      data.summary.token_transfer_count,
                      data.summary.token_transfer_count_at_least,
                    )}
                  </dd>
                </div>
                <div className="fact">
                  <dt>Active</dt>
                  <dd className="small">
                    {activeText(data.summary.first_seen, data.summary.last_seen)}
                  </dd>
                </div>
              </dl>
              {data.summary.is_contract && (
                <details className="fold" style={{ marginTop: 10 }}>
                <summary>What a contract means for a trace</summary>
                <p className="small muted">
                  A contract holds code; funds sent to it are pooled by that code, so a trace stops here (or, for a swap,
                  continues in the asset received).
                  {data.summary.contract_name &&
                    " The verified name is what its source code calls it: a fact about the code, not about who runs it."}
                </p>
                </details>
              )}
              {/* A token its issuer can freeze, still here and not frozen: said first (ADR-0084). */}
              <FreezeRouteNote chain={chain} view={data} who="This address" />
              <TokenBalances chain={chain} tokens={data.tokens} error={data.tokens_error} />
              <FreezeLists freezes={data.freezes} error={data.freezes_error} />
            </section>
            {(data.lookalikes ?? []).map((l) => (
              <LookalikeNotice
                key={l.address}
                chain={chain}
                found={l}
              />
            ))}
            <section className="panel">
              <div className="panel-head">
                <h2>Activity</h2>
                <span className="muted small">
                  {rows.length === 0
                    ? "No movements found."
                    : `${rows.length} most recent movement${rows.length === 1 ? "" : "s"}, newest first${rows.length > 1 ? ". Tick payments to trace several together." : ""}`}
                </span>
              </div>
              {rows.length > 0 && (
                <table className="ledger activity stack">
                  <thead>
                    <tr>
                      <th className="tick-cell">
                        <span className="sr-only">Trace together</span>
                      </th>
                      <th>Transaction and date</th>
                      <th>With</th>
                      <th>What</th>
                      <th className="num">Change for this address</th>
                      <th>
                        <span className="sr-only">Trace</span>
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {rows.map((t, i) => (
                      <tr key={`${t.tx_hash}-${i}`}>
                        <td className="tick-cell" data-label="Trace together">
                          {accountKey(chain, shown, t) !== null && (
                            <input
                              type="checkbox"
                              checked={ticked.has(accountKey(chain, shown, t)!)}
                              onChange={(e) => tick(accountKey(chain, shown, t)!, e.target.checked)}
                              aria-label={`Trace together: the payment ${t.direction === "in" ? "in" : "out"} of ${formatUtc(t.time)}, transaction ${shortId(t.tx_hash, 8, 6)}, ${t.asset.symbol}`}
                            />
                          )}
                        </td>
                        {/* The date over the hash: a column each pushed the last one past the card. */}
                        <td className="small when">
                          {formatUtc(t.time)}
                          <br />
                          <a className="mono small nowrap" href={href({ page: "atx", chain, hash: t.tx_hash })} title={t.tx_hash}>
                            {shortId(t.tx_hash, 10, 8)}
                          </a>
                        </td>
                        <td>
                          <span className="small muted">{t.direction === "in" ? "from " : t.direction === "out" ? "to " : "itself "}</span>
                          {t.direction !== "self" && <AccountWho chain={chain} address={t.counterparty} label={t.counterparty_label} short />}
                          {t.direction !== "self" && marks.has(t.counterparty) && (
                            <span className="tag alike-tag" title={`${marks.get(t.counterparty)!.title}: the two begin and end with the same characters (see above)`}>
                              {marks.get(t.counterparty)!.tag}
                            </span>
                          )}
                        </td>
                        <td>
                          <span className="small" title={transferKindHelp(chain, t.kind)}>
                            {transferKindName(chain, t.kind)}
                          </span>
                          <br />
                          <AssetTag chain={chain} asset={t.asset} />
                        </td>
                        <td className="num" data-label="Change">
                          {t.direction === "self" ? (
                            <Amount units={t.amount} asset={t.asset} />
                          ) : (
                            <Amount units={t.direction === "in" ? t.amount : `-${t.amount}`} asset={t.asset} signed />
                          )}
                        </td>
                        <td>
                          <div className="row-actions">
                            <TraceLinks chain={chain} address={shown} t={t} own={own} />
                          </div>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
              <TickBar plan={plan} own={own} onClear={() => setTicked(new Set())} />
              <ErrorBox error={moreError} />
              {next && (
                <button type="button" className="btn" onClick={() => void more()} disabled={loadingMore} style={{ marginTop: 10 }}>
                  {loadingMore ? "Loading…" : "Show older movements"}
                </button>
              )}
              {!next && rows.length > 0 && <p className="small muted" style={{ marginTop: 8 }}>That is all of its activity.</p>}
            </section>
            <p className="small muted">
              <Id value={shown} copy />
            </p>
            <SourceLine chain={chain} loaded={data} />
          </>
        )}
      </div>
    </div>
  );
}

/** When an address was active, in words where an end is not known (before: "… to ?"). */
export function activeText(first: number | null, last: number | null): string {
  if (first && last) return first === last ? `once, ${formatUtc(first)}` : `${formatUtc(first)} to ${formatUtc(last)}`;
  if (first) return `from ${formatUtc(first)}; its latest activity is not known`;
  if (last) return `until ${formatUtc(last)}; its first activity is not known`;
  return "not known";
}
