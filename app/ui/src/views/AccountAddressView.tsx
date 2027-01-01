// An Ethereum or Tron address: what it is (contract or not, verified name), its labels, its
// activity counts and native balance, and its movements newest first (paged), each traceable.

import { useEffect, useMemo, useState } from "react";
import { call } from "../api/client";
import type { AccountChain, AccountSummaryView, AddressTransferView, AssetView, TokenBalanceView } from "../api/types";
import { AccountWho, AssetTag, OtherEvmChains, transferKindHelp, transferKindName } from "../components/account";
import { SourceLine } from "../components/Advanced";
import { Amount, CopyButton, ErrorBox, Loading, useLoad } from "../components/bits";
import { DepositCodeNote } from "../components/DepositCode";
import { FreezeLists } from "../components/FreezeLists";
import { FreezeRouteNote } from "../components/FreezeRoute";
import { KeyNameNote, SameKeyNote } from "../components/KeyName";
import { LookalikeNotice } from "../components/Lookalike";
import { Whose, WHOSE_CHAINS } from "../components/Whose";
import { WatchButton } from "../components/Watch";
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
 * can create a token and send it to any address, so most are spam). `more`: it holds others that
 * are not listed, none of them official. */
function TokenBalances({ chain, tokens, more, error }: { chain: AccountChain; tokens?: TokenBalanceView[] | null; more?: boolean; error?: string | null }) {
  if (error) return <p className="small muted">Token balances could not be listed ({error}).</p>;
  if (!tokens) return null;
  if (tokens.length === 0 && !more) return <p className="small muted">No token balances.</p>;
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
            {more ? `The first ${other.length} of its other tokens` : `${other.length} other token${other.length === 1 ? "" : "s"}`} (anyone can
            create a token and send it to any address: most are worthless)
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

/** What takes the chain longest to answer, asked for once the payments are on screen (ADR-0124):
 * the address as a whole, then what it holds. Each shows as it comes and may fail alone.
 * `onFacts`: the first of them, for what the page says above it. */
function AddressFacts({
  chain,
  address,
  native,
  onFacts,
}: {
  chain: AccountChain;
  address: string;
  native: AssetView;
  onFacts: (facts: AccountSummaryView | null) => void;
}) {
  const { data: facts, error, loading, again } = useLoad(() => call("account_facts", { chain, address }), [chain, address]);
  useEffect(() => onFacts(facts), [facts, onFacts]);
  const { data: held, error: heldError, loading: reading } = useLoad(() => call("account_holdings", { chain, address }), [chain, address]);
  return (
    // Room kept while it reads, so the payments under it move little when it arrives.
    <section className="panel" style={reading ? { minHeight: 220, display: "grid", gap: 14, alignContent: "start" } : undefined}>
      {loading && <Loading what="Reading its balance and how much it has moved…" />}
      <ErrorBox error={error} onRetry={again} />
      {facts && (
        <>
          <dl className="facts">
            <div className="fact">
              <dt>Kind</dt>
              <dd>{facts.is_contract ? "Contract" : "Account (not a contract)"}</dd>
            </div>
            {facts.contract_name && (
              <div className="fact">
                <dt>Verified contract name</dt>
                <dd>
                  <span className="mono">{facts.contract_name}</span>
                </dd>
              </div>
            )}
            <div className="fact">
              <dt>{native.symbol} balance</dt>
              <dd>
                <Amount units={facts.balance} asset={native} />
              </dd>
            </div>
            <div className="fact">
              <dt>Transactions</dt>
              <dd>{formatCount(facts.tx_count, facts.tx_count_at_least)}</dd>
            </div>
            <div className="fact">
              <dt>Token transfers</dt>
              <dd>
                {formatCount(
                  facts.token_transfer_count,
                  facts.token_transfer_count_at_least,
                )}
              </dd>
            </div>
            <div className="fact">
              <dt>Active</dt>
              <dd className="small">
                {activeText(facts.first_seen, facts.last_seen)}
              </dd>
            </div>
          </dl>
          {facts.is_contract && (
            <details className="fold" style={{ marginTop: 10 }}>
            <summary>What a contract means for a trace</summary>
            <p className="small muted">
              {facts.deposit_code
                ? "A contract holds code. This one is made like a service's deposit contracts, so a trace stops here as at that service."
                : "A contract holds code; funds sent to it are pooled by that code, so a trace stops here (or, for a swap, continues in the asset received)."}
              {facts.contract_name &&
                " The verified name is what its source code calls it: a fact about the code, not about who runs it."}
            </p>
            </details>
          )}
        </>
      )}
      {reading && <Loading what="Reading its tokens and the issuers' freeze lists…" />}
      <ErrorBox error={heldError} />
      {held && (
        <>
          {/* A token its issuer can freeze, still here and not frozen: said first (ADR-0084). */}
          <FreezeRouteNote chain={chain} view={held} who="This address" />
          <TokenBalances chain={chain} tokens={held.tokens} more={held.tokens_more} error={held.tokens_error} />
          <FreezeLists freezes={held.freezes} error={held.freezes_error} />
        </>
      )}
    </section>
  );
}

export function AccountAddressView({ chain, address, own = false }: { chain: AccountChain; address: string; own?: boolean }) {
  const { data, error, loading, again } = useLoad(() => call("account_address", { chain, address }), [chain, address]);
  const named = useLoad(() => call("label_lookup", { chain, address }), [chain, address]).data;
  const labels = data?.labels ?? named;
  /** Older pages loaded with "Show older". */
  const [older, setOlder] = useState<AddressTransferView[]>([]);
  const [next, setNext] = useState<string | null>(null);
  const [moreError, setMoreError] = useState<unknown>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  /** Payments ticked to trace together (ADR-0095), by `accountKey`. */
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());
  /** The address as a whole, once it has come: its code can say whose it likely is (ADR-0127). */
  const [facts, setFacts] = useState<AccountSummaryView | null>(null);
  const byCode = facts?.deposit_code ?? null;
  const byKey = facts?.by_key ?? null;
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
          <div className="page-id">
            <h1 className="mono" style={{ fontSize: "var(--text-xl)", overflowWrap: "anywhere" }}>
              {shown}
            </h1>
            <CopyButton text={shown} />
          </div>
          <OtherEvmChains chain={chain} address={shown} />
          <WatchButton chain={chain} address={shown} />
        </header>
        {/* From the label data in the program: there at once, before anything is asked of the chain. */}
        {labels && (
          <section className="panel">
            <div className="panel-head">
              <h2>Who owns it</h2>
              <a className="btn subtle" href={href({ page: "labels", address: shown, chain })}>
                Add a label
              </a>
            </div>
            {/* "No labels: unknown" does not stand beside what its code or its key says. */}
            {labels.length > 0 || !WHOSE_CHAINS.includes(chain) ? (
              (labels.length > 0 || !(byCode || byKey)) && <LabelList labels={labels} address={shown} />
            ) : (
              // Asked once its payments are on screen, and not where its code or its key names it.
              data && !byCode && !byKey && <Whose chain={chain} address={shown} />
            )}
            {byCode && <DepositCodeNote chain={chain} found={byCode} />}
            {byKey && <KeyNameNote found={byKey} />}
            {labels.length > 0 && <Why reasons={reasons(ruleById("label"))} />}
            <SameKeyNote chain={chain} found={facts?.same_key} />
          </section>
        )}
        {loading && <Loading what="Reading its latest payments…" />}
        <ErrorBox error={error} onRetry={again} />
        {data && (
          <>
            <AddressFacts chain={chain} address={address} native={data.native} onFacts={setFacts} />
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
