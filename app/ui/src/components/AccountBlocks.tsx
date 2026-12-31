// Ethereum and Tron versions of the records and freeze blocks (RequestBlock, FreezeBlock
// are Bitcoin's). The models differ: there are no outputs to look up; every traced transfer
// already says how much moved on chain (`transfer`) and how much of it is traced; funds at
// rest are a balance of one asset at an address, not unspent outputs; token issuers can
// freeze balances in their contracts.

import { Fragment, useEffect, useMemo, useState } from "react";
import { call } from "../api/client";
import type { FreezeView, LabelView } from "../api/types";
import { copyable } from "../lib/demo";
import { isEvm, knownToken } from "../lib/assets";
import { formatShare, formatUnits, formatUtc, tokenSymbol } from "../lib/format";
import { freezeSummaryLines } from "../lib/freezes";
import { labelLookupRequest } from "../lib/labelLookup";
import { categoryName, describeClaim } from "../lib/meaning";
import { leadCategory, sweptInto } from "../lib/leadNames";
import { suggestedOwner } from "../lib/story";
import { type MAsset, type MLead, type MNode, type Trace, RULE_NAMES, assetKey, isAllocated, txHref } from "../lib/model";
import { Amount, Id } from "./bits";
import { FreezeLists } from "./FreezeLists";

function amountText(a: MAsset, units: bigint): string {
  return `${formatUnits(units, a.decimals)} ${tokenSymbol(a.symbol)}`;
}

function assetLine(t: Trace, a: MAsset): string {
  if (!a.contract) return `${a.symbol} (the native coin)`;
  const known = t.chain !== "bitcoin" ? knownToken(t.chain, a.contract) : undefined;
  return `${tokenSymbol(a.symbol)}, token contract ${a.contract}${known ? ` (${known.issuer}'s official contract)` : " (check this is the token you expect: anyone can name a token)"}`;
}

/** One transfer into the endpoint (forward) or out of the source (backward). */
interface Deposit {
  txid: string;
  time: number | null;
  /** Traced part, and the whole transfer as on chain. */
  traced: bigint;
  onChain: bigint;
}

const SHOWN = 6;

export function AccountRequestBlock({ trace: t, node, lead }: { trace: Trace; node: MNode; lead: MLead }) {
  const forward = t.direction === "forward";
  const a = node.asset ?? lead.asset;
  const address = node.address;
  // Every transfer that reached the endpoint (forward) or left the source (backward), oldest
  // first: a records request names all of them, not just the largest.
  const deposits = useMemo(() => {
    const by = new Map<string, Deposit>();
    for (const f of t.flows) {
      if (assetKey(f.asset) !== assetKey(a)) continue;
      if (forward ? f.to !== address : f.from !== address) continue;
      if (f.from === f.to) continue;
      const d = by.get(f.txid) ?? { txid: f.txid, time: f.time, traced: 0n, onChain: 0n };
      d.traced += f.amount;
      d.onChain += f.transfer ?? 0n;
      by.set(f.txid, d);
    }
    if (by.size === 0 && lead.txid) by.set(lead.txid, { txid: lead.txid, time: lead.first_time, traced: lead.amount, onChain: 0n });
    const time = (d: Deposit) => d.time ?? Number.MAX_SAFE_INTEGER;
    return [...by.values()].sort((x, y) => time(x) - time(y) || (y.traced > x.traced ? 1 : -1));
  }, [t, address, a, forward, lead]);
  const [labels, setLabels] = useState<LabelView[]>([]);
  const [copied, setCopied] = useState(false);
  const [all, setAll] = useState(false);
  useEffect(() => {
    let live = true;
    setLabels([]);
    setCopied(false);
    setAll(false);
    // With the trace's chain: on a rollup the same hex address can be another party's, and
    // without the chain the lookup answers for Ethereum.
    if (address)
      call("label_lookup", labelLookupRequest(address, node.chain))
        .then((ls) => live && setLabels(ls))
        .catch(() => {});
    return () => {
      live = false;
    };
  }, [address, node.chain]);
  if (deposits.length === 0) return null;
  const claim = describeClaim(lead.claim);
  const unknownOwner = lead.category === "unknown_service" || lead.category === null;
  const suggested = unknownOwner ? suggestedOwner(labels) : null;
  const deposit = /deposit address/.test(lead.title);
  // The wallet, or wallets, a deposit address forwards to (named in the evidence).
  const sweptTo = deposit ? sweptInto(claim.evidence) : [];
  const contract = /^Sent to a contract/.test(lead.title);
  const sanctions = labels.filter((l) => l.category === "sanctioned");
  const sanctioned = lead.category === "sanctioned" || sanctions.length > 0;
  const tracedTotal = deposits.reduce((s, d) => s + d.traced, 0n);
  const single = deposits.length === 1 ? deposits[0]! : null;
  const paid = forward ? "Paid to" : "Paid from";
  const line = (d: Deposit) =>
    d.onChain > 0n
      ? `${paid.toLowerCase()} this address ${amountText(a, d.onChain)}, traced share ${amountText(a, d.traced)} (${formatShare(d.traced, d.onChain)})`
      : `traced share ${amountText(a, d.traced)}`;
  const text = [
    "OpenChainTrail trace summary. This is a lead, not proof: check it before acting on it.",
    `Generated: ${formatUtc(Date.now() / 1000)}`,
    `Trace: ${forward ? "forward" : "backward"} on ${t.chain} from ${t.seed} (${amountText(t.seedAsset, t.seedAmount)}); allocation rule ${RULE_NAMES[t.rule]}`,
    `Lead: ${lead.title}${lead.category ? ` (${leadCategory(lead)})` : ""}`,
    ...(unknownOwner && !contract ? [suggested ?? "Owner: unknown (service detected by behaviour, not named): identify it before sending a request"] : []),
    ...(sanctioned
      ? [
          `SANCTIONS: ${sanctions.map((l) => l.entity).join("; ") || "listed"}. Check legal and reporting obligations (e.g. OFAC blocking and reporting rules) with your legal or compliance team before acting.`,
        ]
      : []),
    ...(labels.length > 0 ? [`Labels on this address: ${labels.map((l) => `${l.entity} (${l.category_name}, ${l.confidence} confidence)`).join("; ")}`] : []),
    `Basis: ${claim.kind}. ${claim.headline}`,
    ...claim.evidence.map((e) => `  - ${e}`),
    ...(address ? [`${forward ? (deposit ? "Deposit address" : "Receiving address") : "Sending address"}: ${address}`] : []),
    ...(sweptTo.length > 0 ? [`Forwards to (service wallet${sweptTo.length > 1 ? "s" : ""}): ${sweptTo.join(", ")}`] : []),
    `Asset: ${assetLine(t, a)}`,
    single
      ? `Transaction: ${single.txid} (${formatUtc(single.time)}): ${line(single)}`
      : `Transactions (${deposits.length}, oldest first):`,
    ...(single ? [] : deposits.map((d) => `  - ${d.txid} (${formatUtc(d.time)}): ${line(d)}`)),
    `Traced total: ${amountText(a, tracedTotal)}${assetKey(a) === assetKey(t.seedAsset) ? `, ${formatShare(tracedTotal, t.shareBase)} of the traced amount` : ` (after a swap; ${formatShare(lead.equiv, t.shareBase)} of the traced amount)`}`,
    `Shortest route (transactions from the start): ${lead.path.join(" -> ")}`,
    `Amounts follow the ${RULE_NAMES[t.rule]} rule: where traced funds were mixed with other funds (or swapped), amounts are allocations, not on-chain facts.`,
  ].join("\n");

  return (
    <section className="request" aria-label="For a records request">
      <h3 tabIndex={-1}>For a records request</h3>
      {contract && (
        <p className="callout small">
          A contract, not a service account: funds sent to it are pooled by its code. If it belongs to a company (a bridge,
          a lending protocol, a token issuer), that company may hold records; a verified contract name says what the code
          is, not who runs it.
        </p>
      )}
      {unknownOwner && !contract && suggested && <p className="callout small">{suggested}</p>}
      {unknownOwner && !contract && !suggested && (
        <p className="callout small">
          Owner unknown: this wallet was found by its behaviour, not named. Identify who runs it (labels, its other
          activity) before sending a request.
        </p>
      )}
      {sanctioned && (
        <p className="callout small sanctions" role="note">
          <strong>On a sanctions list</strong>
          {sanctions.length > 0 && <>: {sanctions.map((l) => l.entity).join("; ")}</>}. Dealings with listed persons and
          entities are restricted, and blocked funds may have to be reported (for example under OFAC rules). Check your legal
          and reporting obligations with your legal or compliance team before contacting anyone.
        </p>
      )}
      {labels.length > 1 && (
        <p className="small">
          Labels on this address:{" "}
          {labels.map((l, i) => (
            <Fragment key={`${l.pack}-${l.entity}`}>
              {i > 0 && "; "}
              {l.entity} <span className="muted">({l.category_name}, {l.confidence} confidence)</span>
            </Fragment>
          ))}
        </p>
      )}
      <div className="request-actions">
        {!single && deposits.length > SHOWN && (
          <button type="button" className="btn subtle" onClick={() => setAll((x) => !x)}>
            {all ? "Show fewer" : `Show all ${deposits.length}`}
          </button>
        )}
        <button
          type="button"
          className="btn"
          onClick={() =>
            navigator.clipboard?.writeText(copyable(text)).then(
              () => setCopied(true),
              () => setCopied(false),
            )
          }
        >
          {copied ? "Copied" : deposits.length > 1 ? `Copy what to report (all ${deposits.length})` : "Copy what to report"}
        </button>
      </div>
      <dl className="request-list">
        {address && (
          <>
            <dt>{forward ? (deposit ? "Deposit address" : "Receiving address") : "Sending address"}</dt>
            <dd>
              <Id value={address} />
            </dd>
          </>
        )}
        {sweptTo.length > 0 && (
          <>
            <dt>Forwards to</dt>
            <dd>
              {sweptTo.map((w) => (
                <Id key={w} value={w} />
              ))}
            </dd>
          </>
        )}
        <dt>Asset</dt>
        <dd className="small">{assetLine(t, a)}</dd>
        {single ? (
          <>
            <dt>Transaction</dt>
            <dd>
              <Id value={single.txid} short href={txHref(t, single.txid)} />
            </dd>
            <dt>Time</dt>
            <dd>{formatUtc(single.time)}</dd>
            {single.onChain > 0n && (
              <>
                <dt>{paid} this address</dt>
                <dd>
                  <Amount units={single.onChain} asset={a} />
                </dd>
              </>
            )}
            <dt>Traced share</dt>
            <dd>
              <Amount units={single.traced} asset={a} />
              {single.onChain > 0n && <span className="muted small"> {formatShare(single.traced, single.onChain)} of that transfer</span>}
            </dd>
          </>
        ) : (
          <>
            <dt>Transactions</dt>
            <dd>{deposits.length}, oldest first</dd>
            <dt>Traced total</dt>
            <dd>
              <Amount units={tracedTotal} asset={a} />
            </dd>
          </>
        )}
      </dl>
      {!single && (
        <ol className="request-deposits" aria-label="Transactions">
          {(all ? deposits : deposits.slice(0, SHOWN)).map((d) => (
            <li key={d.txid}>
              <div className="request-deposit-head">
                <span>{formatUtc(d.time)}</span>
                <Id value={d.txid} short href={txHref(t, d.txid)} />
              </div>
              <div className="small">
                {d.onChain > 0n && (
                  <>
                    {paid} address <Amount units={d.onChain} asset={a} />
                    {" · "}
                  </>
                )}
                traced <Amount units={d.traced} asset={a} />
              </div>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}

/**
 * Funds still held: what to ask a custodian, a court or the token's issuer to freeze. The
 * balance of the asset (native or token) is checked again now, from the address page's data.
 */
export function AccountFreezeBlock({ trace: t, node, leads }: { trace: Trace; node: MNode; leads: MLead[] }) {
  const a = node.asset ?? leads[0]?.asset ?? t.seedAsset;
  const address = node.address;
  const held = leads.reduce((s, l) => s + l.amount, 0n);
  const [balance, setBalance] = useState<bigint | null>(null);
  const [checkedAt, setCheckedAt] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const [copied, setCopied] = useState(false);
  const [freezes, setFreezes] = useState<FreezeView[] | null>(null);
  const native = !a.contract;
  useEffect(() => {
    let live = true;
    setBalance(null);
    setCheckedAt(null);
    setFailed(false);
    setCopied(false);
    setFreezes(null);
    if (address && t.chain !== "bitcoin") {
      const place = { chain: t.chain, address };
      Promise.all([call("account_holdings", place), native ? call("account_facts", place) : null])
        .then(([v, facts]) => {
          if (!live) return;
          setFreezes(v.freezes ?? null);
          if (facts) setBalance(BigInt(facts.balance));
          else if (v.tokens) {
            // Ethereum addresses ignore letter case; Tron's (Base58) do not.
            const norm = (c: string | null) => (isEvm(t.chain) ? (c ?? "").toLowerCase() : (c ?? ""));
            const own = v.tokens.filter((x) => norm(x.asset.contract) === norm(a.contract));
            // Not listed: the address holds none of it now, unless the list was cut before it.
            if (own.length === 0 && v.tokens_more && !knownToken(place.chain, a.contract)) {
              setFailed(true);
              return;
            }
            setBalance(own.reduce((s, x) => s + BigInt(x.amount), 0n));
          } else {
            setFailed(true);
            return;
          }
          setCheckedAt(Math.floor(Date.now() / 1000));
        })
        .catch(() => live && setFailed(true));
    }
    return () => {
      live = false;
    };
  }, [address, native, t.chain, a.contract]);
  if (leads.length === 0 || !address) return null;
  const known = t.chain !== "bitcoin" ? knownToken(t.chain, a.contract) : undefined;
  const label = t.labelsSeen.find((l) => l.address === address);
  const custodian = node.entity ?? label?.entity ?? null;
  const moved = balance !== null && balance < held;
  const allocated = leads.some((l) => isAllocated(t, l));
  const text = [
    "OpenChainTrail summary for a freeze request. This is a lead, not proof: check it before acting on it.",
    `Generated: ${formatUtc(Date.now() / 1000)}`,
    `Trace: ${t.direction} on ${t.chain} from ${t.seed} (${amountText(t.seedAsset, t.seedAmount)})${t.generatedAt ? `, run ${formatUtc(t.generatedAt)}` : ""}; allocation rule ${RULE_NAMES[t.rule]}`,
    `Address: ${address}`,
    `Asset: ${assetLine(t, a)}`,
    ...(known ? [`The issuer (${known.issuer}) can freeze balances in this token contract: a request can go to the issuer.`] : []),
    ...freezeSummaryLines(freezes),
    ...(custodian ? [`Possible custodian (label or inference, not proof): ${custodian}`] : ["Custodian: unknown (no label)"]),
    `Traced funds still held at the time of the trace: ${amountText(a, held)}${allocated ? ` (an allocation under the ${RULE_NAMES[t.rule]} rule, not an on-chain fact)` : ""}`,
    checkedAt && balance !== null
      ? `Balance checked at ${formatUtc(checkedAt)}: ${amountText(a, balance)}${moved ? " (LESS than the traced amount: funds have moved since the trace)" : ""}`
      : "Balance not re-checked: confirm it before acting",
  ].join("\n");
  return (
    <section className="request" aria-label="For a freeze request">
      <h3>For a freeze request</h3>
      <div className="request-actions">
        <button
          type="button"
          className="btn"
          onClick={() =>
            navigator.clipboard?.writeText(copyable(text)).then(
              () => setCopied(true),
              () => setCopied(false),
            )
          }
        >
          {copied ? "Copied" : "Copy what to report"}
        </button>
      </div>
      {moved && (
        <p className="callout small" role="alert">
          The address now holds less than the traced amount: funds have moved since the trace. Trace again before asking for
          a freeze.
        </p>
      )}
      {known && (
        <p className="small">
          {known.issuer} can freeze balances in the official {known.symbol} contract: a freeze request can go to the issuer as
          well as to whoever controls the address.
        </p>
      )}
      <FreezeLists freezes={freezes} />
      <dl className="request-list">
        <dt>Custodian</dt>
        <dd>{custodian ? `${custodian}${label ? ` (${categoryName(label.category)}, label)` : ""}` : "Unknown: no label"}</dd>
        <dt>Asset</dt>
        <dd className="small">{assetLine(t, a)}</dd>
        <dt>Traced, still held</dt>
        <dd>
          <Amount units={held} asset={a} />{" "}
          {allocated && <span className="muted small">{t.rule === "poison" ? "upper bound" : "allocation"}</span>}
        </dd>
        <dt>Balance now</dt>
        <dd>
          {balance !== null ? (
            <>
              <Amount units={balance} asset={a} /> <span className="muted small">checked {formatUtc(checkedAt)}</span>
            </>
          ) : failed ? (
            "could not be checked: confirm it before acting"
          ) : (
            "checking…"
          )}
        </dd>
      </dl>
    </section>
  );
}
