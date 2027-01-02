// Details of the selected node, edge or lead, with every claim explained in plain words.
//
// Works on the trace model for every chain. Bitcoin-only parts (coins and outputs, the
// records and freeze blocks that look transactions up) and account-only parts (assets,
// swaps, allocation rules, transfers as on chain) are chosen by `trace.source.kind`.

import { routeTable } from "../lib/routeTable";
import { mainRouteHops, routeLengthText } from "../lib/story";
import { useEffect, useRef } from "react";
import type { AccountChain, Claim, CompanyLinkView, LabelView, LeadKind } from "../api/types";
import { useAdvanced } from "../lib/level";
import { exactText } from "../lib/spoken";
import { formatInt, formatShare, formatUnitsShort, formatUtc, shortId, plural } from "../lib/format";
import { type Display, edgeById, isGroupId, leadPath, nodeById, nodeForLead } from "../lib/graph";
import { CRIME_CATEGORIES, categoryName, describeClaim, historyLimit, hopsBeyond, roleText } from "../lib/meaning";
import { isBatchPayer, isBusyOnly, leadCategory } from "../lib/leadNames";
import {
  type MEdge,
  type MLead,
  type MNode,
  type Trace,
  RULE_NAMES,
  addressHref,
  allocationTag,
  assetKey,
  certainPart,
  foundBySpend,
  groupByAsset,
  isAllocated,
  isAtStart,
  isCertain,
  labelRecord,
  leadMeaning,
  leadName,
  leadShare,
  seedAmountAt,
  seedOutputTime,
  txHref,
  changeAlsoEnd,
  saysConfidence,
} from "../lib/model";
import { kindWords, sameplaceWords, shareTag } from "../lib/panelWords";
import { DEFAULT_MAX_HISTORY, MAX_STARTS, type Route, continuationTrail, href, markTrail } from "../lib/route";
import { LONG_GAP, days } from "../lib/routeTable";
import { edgeMixed } from "../lib/rules";
import { AccountFreezeBlock, AccountRequestBlock } from "./AccountBlocks";
import { ListingNotice } from "./LabelNotes";
import { Amount, Basis, CategoryTag, CautionTag, Id, LinkedCompanies, Meter } from "./bits";
import { basisTag, labelStatement } from "../lib/labelBasis";
import { MemoryActions } from "./CaseMemory";
import { ItemNote } from "./CaseNotes";
import { CrossDetails } from "./CrossDetails";
import { heldAfterSwap, heldMeaning } from "../lib/swaps";
import { goesOn } from "../lib/goesOn";
import { FreezeBlock } from "./FreezeBlock";
import { BEHIND_SERVICE_CAUTION, recordsFrom } from "../lib/nextSteps";
import { payoutChainNotes } from "../lib/payoutChain";
import { NextStepsBlock, pastService } from "./NextSteps";
import { RequestBlock, useOnChainAmount } from "./RequestBlock";
import type { Selection } from "./GraphCanvas";
import { Glossed, Term } from "./Term";
import { nameFromText } from "../lib/namedBy";
import { linksAt } from "../lib/links";
import { MARK_WORDS, type MarkColour } from "../lib/workspace";
import { ownPageLabel } from "../lib/pointMenu";
import { confidenceOf } from "../lib/shortAnswer";

/** The glossary entry for a kind of lead. */
function leadKindTerm(kind: LeadKind, bitcoin: boolean): string {
  switch (kind.kind) {
    case "endpoint":
      return "endpoint";
    case "at_rest":
      return "at-rest";
    case "mined":
      return bitcoin ? "mining" : "origin";
    case "burned":
      return "burned";
    case "unexplored":
      return kind.stop.reason === "at_start" ? "several-starts" : "not-followed";
  }
}

/** Words a lead's explanation can use that the glossary explains. */
const EXPLANATION_TERMS = ["coinjoin", "deposit-address", "contract", "token-issuer", "sanctioned", "unexplained-credit", "mining", "utxo", "allocation"];

function ClaimExplained({ claim, record, from, links }: { claim: Claim; record?: LabelView | null; from?: ReturnType<typeof nameFromText>; links?: readonly CompanyLinkView[] }) {
  const t = describeClaim(claim);
  return (
    <div>
      <p className="small">
        <Basis claim={claim} term /> {t.headline}
      </p>
      {/* What the label says of the address (ADR-0083). */}
      {record && <p className="small">{labelStatement(record)}</p>}
      {/* An inferred name: the label it rests on is on another address, with its own caution. */}
      {from && <p className="small">{from.says}</p>}
      {from?.caution && <p className="small">Caution: {from.caution}</p>}
      <LinkedCompanies links={links} />
      {t.evidence.length > 0 && (
        <ul className="evidence">
          {t.evidence.map((e, i) => (
            <li key={i}>{e}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** Beside a label's badge: what kind of label it is, where that says more than "Label", and its
 * caution, which opens in place (ADR-0083). */
function RecordTags({ record }: { record: LabelView | null }) {
  if (!record) return null;
  const tag = basisTag(record);
  return (
    <>
      {tag !== "Label" && <span className="basis attribution">{tag}</span>}
      <CautionTag label={record} />
    </>
  );
}

/** Compact amounts in their assets: "1.20 ETH", "1.20 ETH + 300.00 USDT". */
function shortAmounts(xs: { asset: { symbol: string; decimals: number; contract: string | null }; amount: bigint }[]): string {
  return groupByAsset(xs)
    .map((x) => `${formatUnitsShort(x.amount, x.asset.decimals)} ${x.asset.symbol}`)
    .join(" + ");
}

/** The trace on from a point. Where the point is made of several transfers the route follows
 * all of them as one trace from several starts (ADR-0095; `all`: how many), and `others` are
 * the single transfers, each a trace of its own. Past the most starts a trace takes, the route
 * follows the largest and `others` are the rest (ADR-0088 part C). */
export type Next = { route: Route; label: string; caution?: string; all?: number; others?: { label: string; route: Route }[] };

/** "Follow from here" on a card (ADR-0074): what the board followed, and how to follow more.
 * Ids are the points' own ids in the trace the card is of. */
export interface FollowHooks {
  /** The number of the trace already followed from this point, if any. */
  here: (id: string) => number | null;
  /** As many traces are followed on this board as it takes. */
  full: boolean;
  /** `leadIndex`: the lead of the card, the one the next trace is worked out for. */
  start: (id: string, next: Next, leadIndex: number | null) => void;
  /** Brings that followed trace's section into view. */
  show: (n: number) => void;
}

/** Where to continue the trace from a node. The new trace follows only the share of the
 * funds this trace followed there (not the whole output or transfer) and keeps any earlier
 * mixing, so its amounts stay comparable with this one. */
export function nextTrace(t: Trace, node: MNode, lead: MLead | undefined): Next | null {
  // Money counted at another start is followed from that start already (ADR-0095).
  if (lead && isAtStart(lead)) return null;
  // Never a trace the history limit stops at once (ADR-0088 part C): `tooBusyToFollow` says why.
  if (tooBusyToFollow(t, lead)) return null;
  // Known to have gone on to another chain: that is the way on (`goesOn`), never through the pool.
  if (goesOn(t, lead).length > 0) return null;
  const n = t.source.kind === "bitcoin" ? nextBitcoin(t, node, lead) : nextAccount(t, node, lead);
  // Onward from a trace past a service, the trace is still past it (ADR-0077); one through a
  // service from here is marked by the way itself.
  const past = pastService(t);
  // Past a wallet that pays many people in batches the ends are only possibly other people's (ADR-0156).
  if (past === null && n !== null && lead && isBatchPayer(lead)) return onward(n, "chain");
  if (past === "service" || past === "sweep" || (n !== null && isThrough(n.route))) return onward(n, "service");
  // From an end behind what is possibly a service's payout chain (ADR-0098) the same doubt holds:
  // the new trace no longer sees the chain, so it carries the word with it.
  return past === "chain" || (t.direction === "forward" && behindChain(t, node, lead)) ? onward(n, "chain") : n;
}

const isThrough = (r: Route) => (r.page === "trace" || r.page === "atrace") && r.params?.through === true;

/** Whether what reached this point came through a possible payout chain: its lead did, or, for an
 * address on the way, every lead it goes on to. The address the chain starts at is before it. */
function behindChain(t: Trace, node: MNode, lead: MLead | undefined): boolean {
  if (lead) return lead.pastChain === true;
  if (!t.leads.some((l) => l.pastChain) || payoutChainNotes(t).some((n) => n.found.address === node.address)) return false;
  const seen = new Set([node.id]);
  const ends: MLead[] = [];
  for (const id of seen) {
    const at = t.graph.nodes.find((n) => n.id === id);
    if (at?.lead) for (const i of [at.lead.index, ...at.lead.others]) ends.push(t.leads[i]!);
    for (const e of t.graph.edges) if (e.source === id) seen.add(e.target);
  }
  return ends.length > 0 && ends.every((l) => l.pastChain);
}

/** The same continuation, marked as taken on through a service (ADR-0077): its story says that
 * every end is the service's own payment, and asks no one there to hold funds. Backward too:
 * further back from a trace behind a service is still behind it. "chain": only possibly. The
 * mark is in the link and in the trail, which a saved trace and its report keep. */
function onward(n: Next | null, mark: "service" | "chain"): Next | null {
  if (!n) return n;
  const say = mark === "service" ? { through: true } : { chained: true };
  const as = (r: Route): Route =>
    r.page === "trace" && r.params
      ? { ...r, params: { ...r.params, ...say, from: markTrail(r.params.from, mark) } }
      : r.page === "atrace" && r.params
        ? { ...r, params: { ...r.params, ...say, from: markTrail(r.params.from, mark) } }
        : r;
  return { ...n, route: as(n.route), ...(n.others ? { others: n.others.map((o) => ({ ...o, route: as(o.route) })) } : {}) };
}

/** Going on past an address a label links to crime: whose wallet it is, a label says, and no pool of
 * customers' money. A market or a sanctioned address may be a service, so those keep a service's words. */
const ownWallet = (lead: MLead) => lead.category !== null && lead.category !== "darknet" && CRIME_CATEGORIES.has(lead.category);

/** What going on past an end says before it is pressed: `service` where a service pools the money. */
function pastCaution(lead: MLead, service: string): string {
  if (isBatchPayer(lead))
    return "This wallet pays many people. If a company runs it, its next payments go to other people and do not show where this money went. If it is one person dividing their own money, they do. ";
  // Nothing says a service runs it (ADR-0138): the caution says what holds if one does.
  if (isBusyOnly(lead)) {
    const pooled = "Nobody knows who runs this wallet. If a service does, it mixes many customers' money, and the app can only estimate which payments";
    return service === BEHIND_SERVICE_CAUTION
      ? `${pooled} in were this money: the result then shows the wallet's own sources. `
      : `${pooled} on are this money. `;
  }
  if (ownWallet(lead)) return `A label links this address to crime (${categoryName(lead.category).toLowerCase()}). Where the traced funds met other money there, each payment on is a share, not the same coins. `;
  const listed = lead.category === "sanctioned" ? "This address is on a sanctions list: check legal and reporting obligations before acting on these funds. If a service runs it: " : "";
  if (lead.listed) return `This address is on a sanctions list (${lead.listed.person}): check legal and reporting obligations before acting on these funds. ${service}`;
  return listed + (listed ? service.charAt(0).toLowerCase() + service.slice(1) : service);
}

const ONWARD_CAUTION =
  "A service mixes many customers' money, so past it the app can only estimate which payments are this money. The service's own records are better. ";

/** The label of a trace on past an end. */
const onwardLabel = (lead: MLead) => (ownWallet(lead) || lead.category === "sanctioned" ? "Trace onward from this address" : isBusyOnly(lead) ? "Trace onward through this wallet" : "Trace onward through this service");

/** A backward continuation from an end at a service: named and marked as behind it (ADR-0077). */
function behindService(n: Next | null, lead: MLead): Next | null {
  if (!n || n.route.page !== "trace" || !n.route.params) return null;
  return {
    ...n,
    label: "Trace further back anyway",
    caution: pastCaution(lead, BEHIND_SERVICE_CAUTION) + (n.caution ?? ""),
    route: { ...n.route, params: { ...n.route.params, ...(ownWallet(lead) ? {} : { through: true }) } },
  };
}

function nextBitcoin(t: Trace, node: MNode, lead: MLead | undefined): Next | null {
  if (t.source.kind !== "bitcoin") return null;
  const r = t.source.view.report;
  const forward = t.direction === "forward";
  const again = forward ? "Trace onward from here" : "Trace further back";
  const sats = (x: bigint) => Number(x);
  if (lead) {
    const k = lead.kind.kind;
    // At rest: nothing moved. Mined: the origin. Mixer: following through is unreliable.
    if (k === "at_rest" || k === "mined" || k === "burned" || lead.category === "mixer") return null;
    if (k === "unexplored" && lead.txid && lead.vout !== null && lead.vout !== undefined) {
      return {
        label: again,
        route: {
          page: "trace",
          params: {
            txid: lead.txid,
            vout: lead.vout,
            direction: t.direction,
            share: sats(lead.amount),
            mixed: lead.mixed_in ?? undefined,
            from: continuationTrail(r),
            run: true,
          },
        },
      };
    }
    if (k === "endpoint") {
      if (!node.address) return null;
      // Spent by the service in a payout to somebody else (ADR-0125): there is nothing of this
      // payment to follow, and the same trace from here would end here again.
      if (lead.claim.kind === "inference" && lead.claim.heuristic === "label.change_address") return null;
      // Backward, an endpoint is where the funds came from. Further back lies the service
      // wallet's own sources: the coin it spent on the way, followed with that said first.
      if (!forward) return behindService(nextBitcoin(t, node, undefined), lead);
      // One deposit transaction: the traced funds it paid to the address (all routes in
      // that transaction), with that deposit's own mixing, not the lead's total.
      const deposits = new Map<string, bigint>();
      for (const f of t.flows) if (f.to === node.address) deposits.set(f.txid, (deposits.get(f.txid) ?? 0n) + f.amount);
      // Paid by the start itself (a trace of all a payment's outputs): the seed transaction is
      // the deposit, with what the trace followed of its outputs there.
      if (deposits.size === 0)
        for (const o of r.seed_outputs)
          if (o.address?.value === node.address) deposits.set(o.txid, (deposits.get(o.txid) ?? 0n) + BigInt(o.traced || o.amount));
      const [txid, share] = [...deposits].sort((a, b) => (b[1] > a[1] ? 1 : b[1] < a[1] ? -1 : 0))[0] ?? [];
      if (!txid || !share) return null;
      const flows = t.flows.filter((f) => f.txid === txid && f.to === node.address);
      const others = deposits.size - 1;
      return {
        label: onwardLabel(lead),
        caution:
          pastCaution(lead, ONWARD_CAUTION).trim() +
          (others > 0
            ? ` This follows the largest deposit (transaction ${shortId(txid)}); the ${others} other${others === 1 ? "" : "s"} would be separate traces.`
            : ""),
        route: {
          page: "trace",
          params: {
            txid,
            to: node.address,
            direction: "forward",
            share: sats(share),
            // That deposit's own mixing; the service's own spends then mix (the engine marks it).
            mixed: flows.find((f) => f.mixed_in)?.mixed_in ?? undefined,
            from: continuationTrail(r),
            ...(ownWallet(lead) || isBatchPayer(lead) ? {} : { through: true }),
            // The new trace starts at this very address: it must not end there again (ADR-0162).
            pastStart: true,
            run: true,
          },
        },
      };
    }
  }
  if (!node.address) return null;
  // An address on the way: continue from the largest transfer into it (forward) or out of
  // it (backward), with that transfer's traced amount.
  const edges = t.graph.edges
    .filter((e) => e.source !== e.target && (forward ? e.target === node.id : e.source === node.id))
    .sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
  const edge = edges[0];
  if (!edge) return null;
  const others = new Set(edges.map((e) => e.txid)).size - 1;
  const caution =
    others > 0
      ? `Continues from the largest transfer ${forward ? "into" : "out of"} this address (transaction ${shortId(edge.txid)}) only; the ${others} other${others === 1 ? "" : "s"} would be separate traces.`
      : undefined;
  const flows = t.flows.filter((f) => f.txid === edge.txid && (forward ? f.to === node.address : f.from === node.address));
  if (forward) {
    // Everything this transaction's traced funds paid to the address (all its outputs
    // there), so an output traced in full is continued in full.
    return {
      label: again,
      caution,
      route: {
        page: "trace",
        params: {
          txid: edge.txid,
          to: node.address,
          direction: "forward",
          share: sats(flows.reduce((sum, f) => sum + f.amount, 0n) || edge.amount),
          mixed: flows.find((f) => f.mixed_in)?.mixed_in ?? undefined,
          from: continuationTrail(r),
          run: true,
        },
      },
    };
  }
  // Backward: one coin the address spent in that transaction, with that coin's own share
  // (the address may have spent several coins there).
  const coins = new Map<string, bigint>();
  for (const f of flows) if (f.from_coin) coins.set(f.from_coin, (coins.get(f.from_coin) ?? 0n) + f.amount);
  const [coinRef, coinShare] = [...coins].sort((a, b) => (b[1] > a[1] ? 1 : b[1] < a[1] ? -1 : 0))[0] ?? [];
  const coin = coinRef?.split(":");
  if (!coin || coin.length !== 2 || !coinShare) return null;
  const moreCoins = coins.size - 1;
  return {
    label: again,
    caution:
      [caution, moreCoins > 0 ? `Follows the largest of the ${coins.size} coins this address spent there.` : null]
        .filter(Boolean)
        .join(" ") || undefined,
    route: {
      page: "trace",
      params: {
        txid: coin[0]!,
        vout: Number(coin[1]),
        direction: "backward",
        share: sats(coinShare),
        mixed: flows.find((f) => f.from_coin === coinRef && f.mixed_in)?.mixed_in ?? undefined,
        from: continuationTrail(r),
        run: true,
      },
    },
  };
}

/** The other transfers of a point whose trace on follows the largest (ADR-0088 part C): each a
 * trace of its own, opened on its own page. */
export function OtherTransfers({ next }: { next: Next }) {
  const others = next.others ?? [];
  if (others.length === 0) return null;
  return (
    <details className="fold other-transfers">
      <summary>
        {next.all
          ? "One transfer on its own"
          : `The other ${others.length} ${others.length === 1 ? "transfer" : "transfers"}, each a trace of its own`}
      </summary>
      <ul>
        {others.map((o) => (
          <li key={href(o.route)}>
            <a href={href(o.route)}>{o.label}</a>
          </li>
        ))}
      </ul>
    </details>
  );
}

/** Why no trace on is offered here, with the trace form filled in to raise the limit first. */
export function TooBusy({ text, form }: { text: string; form: Route | null }) {
  return (
    <p className="small too-busy" data-busy="history">
      {text}
      {form && (
        <>
          {" "}
          <a href={href(form)}>Open the trace form</a>
        </>
      )}
    </p>
  );
}

/** One transfer a lead or a point is made of: one transaction, to one recipient, in the point's
 * asset, with what this trace followed of it there. */
interface Part {
  txid: string;
  to: string;
  amount: bigint;
  mixed: string | null;
}

/** The parts, largest first (then by transaction, so the order is the same every time). */
function largestFirst(parts: Map<string, Part>): Part[] {
  return [...parts.values()].sort((x, y) => (y.amount > x.amount ? 1 : y.amount < x.amount ? -1 : x.txid < y.txid ? -1 : x.txid > y.txid ? 1 : 0));
}

/** The history limit a trace of `t` reads per address (account chains). */
function historyLimitOf(t: Trace): number {
  return t.source.kind === "account" ? t.source.view.report.config.max_history : DEFAULT_MAX_HISTORY;
}

/**
 * Why no trace is offered on from this point: the address has more movements than the trace
 * reads (its history limit), so a trace from it with the same limit stops at once (ADR-0088
 * part C). Known when this trace stopped there at its limit, or found the busy wallet by its
 * limit; likely when the source counts more transfers there than the limit. Null where a trace
 * on can work.
 */
export function tooBusyToFollow(t: Trace, lead: MLead | undefined): string | null {
  if (t.source.kind !== "account" || !lead) return null;
  const limit = historyLimitOf(t);
  const reads = `more than this trace reads (its history limit, ${formatInt(limit)} movements per address)`;
  const stop = lead.kind.kind === "unexplored" ? historyLimit(lead.kind.stop) : null;
  const evidence = lead.claim.kind === "inference" && lead.claim.heuristic === "service.busy_wallet" ? lead.claim.evidence : [];
  const found = stop ?? evidence.map((e) => BUSY_BY_LIMIT.exec(e)).map((m) => (m ? { limit: Number(m[1]), symbol: m[2]! } : null)).find((m) => m !== null) ?? null;
  if (found && found.limit >= limit)
    return `Too busy to follow: this address has more than ${formatInt(found.limit)} movements of ${found.symbol}, ${reads}. A trace on from here would stop at once, so none is offered. To try, raise the history limit on the trace form (slower, and the funds are pooled there).`;
  if (lead.kind.kind !== "endpoint") return null;
  // The source's own counts of the whole address (every asset): more than the limit makes a
  // trace on most likely stop at once, though not certainly (they count other assets too).
  for (const e of evidence) {
    const m = BUSY_BY_COUNTS.exec(e);
    if (!m) continue;
    const token = lead.asset.contract !== null;
    const count = Number(token ? m[4] : m[2]);
    const atLeast = Boolean(token ? m[3] : m[1]);
    if (count > limit)
      return `Most likely too busy to follow: the source counts ${atLeast ? "at least " : ""}${formatInt(count)} ${token ? "token transfers" : "transactions"} at this address, ${reads}. A trace on from here would most likely stop at once, so none is offered. To try, raise the history limit on the trace form (slower, and the funds are pooled there).`;
  }
  return null;
}

/** The engine's busy-wallet evidence when an address's history is past the trace's limit. */
const BUSY_BY_LIMIT = /^the address has more than (\d+) movements of (.+) \(busy wallet\)$/;
/** The account busy-wallet rule's evidence, from the source's counts of the address. */
const BUSY_BY_COUNTS = /^address has (at least )?(\d+) transactions and (at least )?(\d+) token transfers \(busy wallet\)$/;

/** The trace form for the next trace where the address is too busy to follow: filled in, not
 * run, so the person can raise the history limit first. */
export function busyForm(t: Trace, node: MNode, lead: MLead | undefined): Route | null {
  if (!tooBusyToFollow(t, lead) || (lead && isAtStart(lead))) return null;
  const n = t.source.kind === "account" ? nextAccount(t, node, lead) : null;
  const r = n?.route;
  return r?.page === "atrace" && r.params ? { ...r, params: { ...r.params, run: undefined } } : null;
}

/**
 * Account chains: a continuation starts from one transfer (transaction, recipient, asset)
 * with the traced part of it as its share, the trace's rule, its history limit, and the
 * earlier mixing. A lead or point made of several transfers continues from all of them as one
 * trace from several starts ("all 7 transfers", ADR-0095), each with its own share and mixing
 * point; the single transfers are offered below it. Only past the most starts a trace takes
 * does it continue from the largest alone ("1 of 250 transfers", ADR-0088 part C).
 */
function nextAccount(t: Trace, node: MNode, lead: MLead | undefined): Next | null {
  if (t.source.kind !== "account" || t.chain === "bitcoin") return null;
  const chain: AccountChain = t.chain;
  const r = t.source.view.report;
  const forward = t.direction === "forward";
  const again = forward ? "Trace onward from here" : "Trace further back";
  const trail = continuationTrail(r);
  const rule = t.rule === "pro_rata" ? undefined : t.rule;
  // The same history limit, so a busy address is found busy again, and nothing more.
  const maxHistory = r.config.max_history !== DEFAULT_MAX_HISTORY ? r.config.max_history : undefined;
  // A continuation always carries its share: without one the new trace would follow the
  // whole transfer, more than this trace followed there. Nothing traced: nothing to continue.
  const seed = (hash: string, to: string, token: string | null, share: bigint, mixed: string | null, direction = t.direction): Route | null =>
    share > 0n
      ? {
          page: "atrace",
          chain,
          params: {
            chain,
            hash,
            to,
            token: token ?? undefined,
            direction,
            rule,
            maxHistory,
            share: share.toString(),
            mixed: mixed ?? undefined,
            from: trail,
            run: true,
          },
        }
      : null;
  // Through a service: every payment past it is the service's own (ADR-0077).
  const through = (r: Route | null): Route | null => (r?.page === "atrace" && r.params ? { ...r, params: { ...r.params, through: true } } : r);
  if (node.kind === "swap" || !node.address || !node.asset) return null;
  const a = node.asset;
  const address = node.address;
  const same = (f: { asset: { contract: string | null } }) => assetKey(f.asset) === assetKey(a);
  const amount = (x: bigint) => `${formatUnitsShort(x, a.decimals)} ${a.symbol}`;
  // The transfers of `flows`, one part per transaction and recipient.
  const partsOf = (flows: { txid: string; to: string | null; amount: bigint; mixed_in?: string | null }[]): Part[] => {
    const m = new Map<string, Part>();
    for (const f of flows) {
      if (f.to === null) continue;
      const key = `${f.txid}|${f.to}`;
      const p = m.get(key) ?? { txid: f.txid, to: f.to, amount: 0n, mixed: null };
      p.amount += f.amount;
      p.mixed ??= f.mixed_in ?? null;
      m.set(key, p);
    }
    return largestFirst(m);
  };
  // Several transfers: all of them as one trace from several starts (ADR-0095), the largest the
  // first start, each other one in `more` with its own share and mixing point; the single
  // transfers stay on offer below it. More than a trace takes: the largest, said as 1 of N.
  const choose = (label: string, noun: string, parts: Part[], make: (p: Part) => Route | null, before = ""): Next | null => {
    const first = parts[0];
    const route = first ? make(first) : null;
    if (!first || !route) return null;
    if (parts.length === 1) return { label, route, ...(before ? { caution: before.trim() } : {}) };
    const total = parts.reduce((s, p) => s + p.amount, 0n);
    const n = parts.length;
    const single = (p: Part) => {
      const to = make(p);
      return to ? [{ label: `Transaction ${shortId(p.txid)}: ${amount(p.amount)} (${formatShare(p.amount, total)})`, route: to }] : [];
    };
    const rest = parts.slice(1).map((p) => make(p));
    if (n <= MAX_STARTS && route.page === "atrace" && route.params && rest.every((x) => x?.page === "atrace" && x.params)) {
      const more = rest.map((x) => {
        const q = (x as Extract<Route, { page: "atrace" }>).params!;
        return { hash: q.hash, to: q.to, ...(q.share ? { share: q.share } : {}), ...(q.mixed ? { mixed: q.mixed } : {}) };
      });
      return {
        label: `${label} (all ${n} ${noun}s)`,
        route: { ...route, params: { ...route.params, more } },
        caution: `${before}Follows all ${n} ${noun}s together: ${amount(total)}.`,
        all: n,
        others: parts.flatMap(single),
      };
    }
    return {
      label: `${label} (1 of ${n} ${noun}s)`,
      route,
      caution:
        `${before}Follows 1 of ${n} ${noun}s: ${amount(first.amount)} of the ${amount(total)} here (${formatShare(first.amount, total)}), ` +
        `the largest, in transaction ${shortId(first.txid)}. The other ${n - 1} ${n - 1 === 1 ? "is" : "are"} not in that trace; each can be traced on its own.`,
      others: parts.slice(1).flatMap(single),
    };
  };
  if (lead) {
    const k = lead.kind.kind;
    if (k === "at_rest" || k === "mined" || k === "burned" || lead.category === "mixer") return null;
    // Funds sent to a contract are pooled by it: there is nothing to follow.
    if (/^Sent to a contract/.test(lead.title)) return null;
    // Ether the data source does not list: tracing again would stop at the same place.
    if (lead.kind.kind === "unexplored" && lead.kind.stop.reason === "unlisted") return null;
    if (k === "unexplored" && lead.txid) {
      if (forward) {
        // Every transfer of the lead into this address (each its own transaction).
        const parts = partsOf(t.flows.filter((f) => f.to === address && same(f)));
        const all = parts.length > 0 ? parts : [{ txid: lead.txid, to: address, amount: lead.amount, mixed: null }];
        return choose(again, "transfer", all, (p) => seed(p.txid, address, a.contract, p.amount, lead.mixed_in ?? p.mixed));
      }
      // Backward: the transfers this address made on the way (to `via`), each traced further back.
      const via = lead.via;
      if (!via) return null;
      const parts = partsOf(t.flows.filter((f) => f.from === address && f.to === via && same(f)));
      const all = parts.length > 0 ? parts : [{ txid: lead.txid, to: via, amount: lead.amount, mixed: null }];
      return choose(again, "transfer", all, (p) => seed(p.txid, via, a.contract, p.amount, lead.mixed_in ?? p.mixed));
    }
    if (k === "endpoint") {
      const past = ownWallet(lead) ? (r: Route | null) => r : through;
      if (!forward) {
        // Backward, an end is where the funds came from. Behind a service's wallet lie its own
        // sources, pooled: offered with that said first, and marked so its result says it too.
        const via = lead.via;
        if (!via) return null;
        const made = partsOf(t.flows.filter((f) => f.from === address && f.to === via && same(f)));
        const all = made.length > 0 ? made : lead.txid ? [{ txid: lead.txid, to: via, amount: lead.amount, mixed: null }] : [];
        return choose(
          "Trace further back anyway",
          "transfer",
          all,
          (p) => past(seed(p.txid, via, a.contract, p.amount, lead.mixed_in ?? p.mixed)),
          pastCaution(lead, BEHIND_SERVICE_CAUTION),
        );
      }
      const parts = partsOf(t.flows.filter((f) => f.to === address && same(f)));
      return choose(
        onwardLabel(lead),
        "deposit",
        parts,
        (p) => past(seed(p.txid, address, a.contract, p.amount, p.mixed, "forward")),
        pastCaution(lead, ONWARD_CAUTION),
      );
    }
  }
  // An address on the way: each transfer into it (forward) or out of it (backward).
  const edges = t.graph.edges.filter((e) => e.source !== e.target && e.role.role !== "seed" && (forward ? e.target === node.id : e.source === node.id));
  if (forward) {
    // What each transaction paid this address in this asset (a swap's payout too).
    const m = new Map<string, Part>();
    for (const e of edges) {
      if (m.has(e.txid)) continue;
      const paid = t.flows.filter((f) => f.txid === e.txid && f.to === address && same(f)).reduce((s, f) => s + f.amount, 0n);
      m.set(e.txid, { txid: e.txid, to: address, amount: paid || e.amount, mixed: e.mixed_in });
    }
    return choose(again, "transfer", largestFirst(m), (p) => seed(p.txid, address, a.contract, p.amount, p.mixed));
  }
  // Backward: each transfer this address made (to a swap contract too), traced further back.
  const parts = partsOf(edges.flatMap((e) => (e.to ? [{ txid: e.txid, to: e.to, amount: e.amount, mixed_in: e.mixed_in }] : [])));
  return choose(again, "transfer", parts, (p) => seed(p.txid, p.to, a.contract, p.amount, p.mixed));
}

function GroupDetails({
  trace,
  display,
  id,
  onExpand,
  onClose,
}: {
  trace: Trace;
  display: Display;
  id: string;
  onExpand: (id: string) => void;
  onClose: () => void;
}) {
  const g = display.groups.get(id);
  if (!g) return null;
  const chain = g.kind === "chain";
  // Points the person gathered (ADR-0146) come apart whole; the app's own groups a route at a time.
  const bundle = g.kind === "bundle" && !g.own;
  const points = trace.chain === "bitcoin" ? "addresses" : "points";
  const members = g.members.map((m) => nodeById(trace, m)).filter((n): n is MNode => !!n);
  const single = g.amounts.length === 1 ? g.amounts[0]! : null;
  const lost = g.equivOut < g.equiv;
  return (
    <section className="details" aria-label="Selected group">
      <div className="details-head">
        <h2>{chain ? `${members.length} addresses in a row` : g.own ? `${members.length} ${points} gathered by you` : bundle ? `${members.length} ${points} drawn as one` : display.mainOnly ? `${members.length} ends drawn as one` : `${members.length} smaller branches`}</h2>
        <button type="button" className="btn subtle" onClick={onClose}>
          Close
        </button>
      </div>
      <p>
        {single ? <Amount units={single.amount} asset={single.asset} /> : shortAmounts(g.amounts)}{" "}
        <span className="muted small">{formatShare(g.equiv, trace.shareBase)} of the traced amount</span>
      </p>
      <p className="small muted">
        {chain ? (
          <>
            The funds passed through these unlabelled addresses one after another; they are drawn as one step to keep the
            graph readable. {shortAmounts(g.amounts)} entered the first and {shortAmounts(g.amountsOut)} continued from the
            last.
            {lost &&
              g.amounts.length === 1 &&
              g.amountsOut.length === 1 &&
              assetKey(g.amounts[0]!.asset) === assetKey(g.amountsOut[0]!.asset) &&
              ` The other ${shortAmounts([{ asset: g.amounts[0]!.asset, amount: g.amounts[0]!.amount - g.amountsOut[0]!.amount }])} left in smaller branches (hidden at the current setting) or went to transaction fees.`}
          </>
        ) : g.own ? (
          `You gathered these ${points} into one. Nothing about the trace changed, and each end is still in the list of places.`
        ) : bundle ? (
          `These ${points} are drawn as one to keep the graph readable: ${shortAmounts(g.amounts)} went on to them from here. A chosen end can have smaller paths of its own through them. ${g.labelled ? `A label names ${g.labelled} of them. ` : ""}Opened, the route to the largest end in it is drawn, and the rest is one again. Each end is still in the list of places.`
        ) : (
          display.mainOnly ? "These ends read the same here, so they are drawn as one point beside the main route. Each is still in the list of places." : "These branches are drawn as one point to keep the graph readable. Each is still in the list of places."
        )}
      </p>
      <ul className="evidence evidence-box">
        {members.slice(0, 50).map((n) => (
          <li key={n.id}>
            <span className="mono">{n.label}</span>{" "}
            {shortAmounts([
              {
                asset: n.asset ?? trace.seedAsset,
                amount: n.lead ? n.leadAmount : n.amountIn > n.amountOut ? n.amountIn : n.amountOut,
              },
            ])}
            {n.lead ? ` (${n.lead.title})` : ""}
          </li>
        ))}
        {members.length > 50 && <li>and {members.length - 50} more</li>}
      </ul>
      <div className="actions">
        <button type="button" className="btn primary" onClick={() => onExpand(id)}>
          {chain ? "Show each address" : bundle ? "Show its largest route" : `Show all ${members.length}`}
        </button>
      </div>
    </section>
  );
}

/** Keeps the details in sight when something on the graph is clicked. */
export function DetailsPanel(props: Parameters<typeof DetailsBody>[0]) {
  const ref = useRef<HTMLDivElement>(null);
  const { selection } = props;
  useEffect(() => {
    if (!selection) return;
    ref.current?.scrollIntoView?.({ block: "start", behavior: "auto" });
  }, [selection]);
  return (
    <div ref={ref} className="details-anchor">
      <DetailsBody {...props} />
    </div>
  );
}

function DetailsBody({
  trace,
  display,
  onExpand,
  selection,
  selectedLead,
  onClose,
  onShowRoute,
  marks,
  onUnmark,
  follow,
}: {
  trace: Trace;
  display: Display | null;
  onExpand: (id: string) => void;
  selection: Selection;
  selectedLead: number | null;
  onClose: () => void;
  /** Open the selected lead's route as a table (the board's Route view). */
  onShowRoute?: () => void;
  /** The investigator's marks (ADR-0073), said on the point's card. */
  marks?: Readonly<Record<string, MarkColour>>;
  onUnmark?: (id: string) => void;
  /** The board can draw the next trace on from a point (ADR-0074). */
  follow?: FollowHooks;
}) {
  const t = trace;

  if (selection?.type === "node" && isGroupId(selection.id) && display) {
    return <GroupDetails trace={t} display={display} id={selection.id} onExpand={onExpand} onClose={onClose} />;
  }

  if (selection?.type === "edge" && selection.id.startsWith("agg|") && display) {
    const el = display.elements.find((e) => e.data.id === selection.id);
    if (!el) return null;
    const label = (id: unknown) => {
      const s = String(id);
      const g = display.groups.get(s);
      if (g) return g.kind === "chain" ? `${g.members.length} addresses in a row` : `${g.members.length} ${g.kind === "bundle" ? "drawn as one" : display.mainOnly ? "ends drawn as one" : "smaller branches"}`;
      return nodeById(t, s)?.label ?? s;
    };
    const ids = new Set(display.edgeMembers.get(selection.id) ?? []);
    const members = t.graph.edges.filter((e) => ids.has(e.id)).sort((a, b) => (a.time ?? 0) - (b.time ?? 0));
    // Cross-chain links to one point drawn as one line: the details of that point.
    const crossAt =
      members.length > 0 && members.every((e) => e.cross && e.target === members[0]!.target) ? nodeById(t, members[0]!.target) : undefined;
    if (crossAt?.cross) return <CrossDetails trace={t} node={crossAt} onClose={onClose} />;
    const loop = el.data.source === el.data.target;
    const equiv = loop ? members.reduce((m, e) => (e.equiv > m ? e.equiv : m), 0n) : members.reduce((s, e) => s + e.equiv, 0n);
    const amounts = loop
      ? members.filter((e) => e.equiv === equiv).slice(0, 1).map((e) => ({ asset: e.asset, amount: e.amount }))
      : groupByAsset(members.map((e) => ({ asset: e.asset, amount: e.amount })));
    return (
      <section className="details" aria-label="Selected flow">
        <div className="details-head">
          <h2>{loop ? "Funds moved to the same address" : "Funds moved (combined)"}</h2>
          <button type="button" className="btn subtle" onClick={onClose}>
            Close
          </button>
        </div>
        <p>
          {amounts.length === 1 ? <Amount units={amounts[0]!.amount} asset={amounts[0]!.asset} /> : shortAmounts(amounts)}{" "}
          <span className="muted small">{formatShare(equiv, t.shareBase)} of the traced amount</span>
        </p>
        <p className="small">
          From <span className="mono">{label(el.data.source)}</span> to <span className="mono">{label(el.data.target)}</span>
        </p>
        <p className="small muted">
          {loop
            ? `The address paid itself ${members.length} time${members.length === 1 ? "" : "s"}. Each time the same coins moved again, so the amount is the largest single move, not a total.`
            : members.length === 1
              ? "One transfer."
              : `${members.length} transfers drawn as one line; the amount is their total.`}
        </p>
        <ul className="evidence evidence-box">
          {members.slice(0, 30).map((e) => (
            <li key={e.id}>
              {shortAmounts([{ asset: e.asset, amount: e.amount }])}, {formatUtc(e.time)}{" "}
              <Id value={e.txid} short href={txHref(t, e.txid)} />
            </li>
          ))}
          {members.length > 30 && <li>and {members.length - 30} more</li>}
        </ul>
      </section>
    );
  }

  if (selection?.type === "edge") {
    const e = edgeById(t, selection.id);
    if (!e) return null;
    if (e.cross) {
      const at = nodeById(t, e.target);
      return at ? <CrossDetails trace={t} node={at} only={e.cross} onClose={onClose} /> : null;
    }
    return t.source.kind === "bitcoin" ? (
      <EdgeDetails trace={t} edgeId={e.id} onClose={onClose} />
    ) : (
      <AccountEdgeDetails trace={t} edge={e} onClose={onClose} />
    );
  }

  return (
    <NodeDetails
      trace={t}
      selection={selection}
      selectedLead={selectedLead}
      onClose={onClose}
      onShowRoute={onShowRoute}
      marks={marks}
      onUnmark={onUnmark}
      follow={follow}
    />
  );
}

/** Bitcoin: the whole payment is looked up (the traced share is part of an output). */
function EdgeDetails({ trace, edgeId, onClose }: { trace: Trace; edgeId: string; onClose: () => void }) {
  const t = trace;
  const e = edgeById(t, edgeId)!;
  const from = nodeById(t, e.source);
  const to = nodeById(t, e.target);
  // The whole on-chain payment this traced share is part of.
  const whole = useOnChainAmount(e.txid, to?.address ?? null, "to");
  // Traced funds can reach the payment from several input addresses (one line each).
  const siblings = t.graph.edges.filter((x) => x.txid === e.txid && x.target === e.target && x.source !== x.target);
  const tracedInPayment = siblings.reduce((s, x) => s + x.amount, 0n);
  const mixed = edgeMixed(t, e);
  return (
    <section className="details" aria-label="Selected flow">
      <div className="details-head">
        <h2>Funds moved</h2>
        <button type="button" className="btn subtle" onClick={onClose}>
          Close
        </button>
      </div>
      <p>
        <Amount units={e.amount} asset={e.asset} />{" "}
        <span className="muted small">{formatShare(e.equiv, t.shareBase)} of the traced amount</span>
      </p>
      {whole.amount !== null && whole.amount > 0 && (
        <p className="small">
          The transaction paid <Amount units={whole.amount} asset={e.asset} /> to this address.{" "}
          {siblings.length > 1 && (
            <>
              Traced funds reached it from {siblings.length} input addresses, <Amount units={tracedInPayment} asset={e.asset} />{" "}
              in all; this line is the part from {from?.label ?? e.source}.{" "}
            </>
          )}
          {tracedInPayment >= BigInt(whole.amount) ? (
            "All of it is traced funds."
          ) : (
            <>
              The other <Amount units={BigInt(whole.amount) - tracedInPayment} asset={e.asset} />{" "}
              {mixed ? "came from other funds mixed in this transaction." : "is not part of the funds traced here."}
            </>
          )}
        </p>
      )}
      <p className="small">
        From <span className="mono">{from?.label ?? e.source}</span> to <span className="mono">{to?.label ?? e.target}</span>
      </p>
      {e.role.role !== "swap" && e.role.role !== "seed" && e.role.role !== "bridge" && (
        <p className="small">
          <Glossed text={roleText(e.role) + changeAlsoEnd(trace, e.role, to?.address)} terms={["change"]} />
        </p>
      )}
      {e.note && <p className="small muted">{e.note}</p>}
      <p className="small">
        {formatUtc(e.time)}
        {e.peel && (
          <>
            . Part of a <Term id="peel-chain">peel chain</Term>: a large amount repeatedly splits off a smaller payment and moves
            the rest on, to a new address or back to the same one.
          </>
        )}
      </p>
      <p className="small">
        Transaction <Id value={e.txid} short href={txHref(t, e.txid)} />
      </p>
      <ItemNote chain={t.chain} target="transaction" item={e.txid} />
      <MemoryActions chain={t.chain} target="transaction" item={e.txid} />
    </section>
  );
}

/** Account chains: the transfer as on chain, and the traced part of it. */
function AccountEdgeDetails({ trace, edge: e, onClose }: { trace: Trace; edge: MEdge; onClose: () => void }) {
  const t = trace;
  const from = nodeById(t, e.source);
  const to = nodeById(t, e.target);
  const flows = t.flows.filter(
    (f) => f.txid === e.txid && (e.from === undefined || f.from === e.from) && (e.to === undefined || f.to === e.to) && assetKey(f.asset) === assetKey(e.asset),
  );
  const onChain = flows.reduce((s, f) => s + (f.transfer ?? 0n), 0n);
  const role = e.role.role;
  const title =
    role === "seed"
      ? "The payment traced back"
      : role === "swap"
        ? to?.kind === "swap"
          ? "Given in a swap"
          : "Received from a swap"
        : role === "source"
          ? "Funds came from here"
          : "Funds moved";
  return (
    <section className="details" aria-label="Selected flow">
      <div className="details-head">
        <h2>{title}</h2>
        <button type="button" className="btn subtle" onClick={onClose}>
          Close
        </button>
      </div>
      <p>
        <Amount units={e.amount} asset={e.asset} />{" "}
        <span className="muted small">{formatShare(e.equiv, t.shareBase)} of the traced amount</span>
      </p>
      {assetKey(e.asset) !== assetKey(t.seedAsset) && (
        <p className="small muted">
          Stands for <Amount units={e.equiv} asset={t.seedAsset} /> of the traced {t.seedAsset.symbol}.
        </p>
      )}
      {onChain > 0n && role !== "seed" && (
        <p className="small">
          The transfer {flows.length > 1 ? `(${flows.length} transfers)` : ""} was <Amount units={onChain} asset={e.asset} /> on
          chain.{" "}
          {e.amount >= onChain
            ? "All of it is traced funds."
            : e.mixed_in
              ? `The traced part is an allocation under the ${RULE_NAMES[t.rule]} rule: the sender also held other funds.`
              : "The rest is not part of the funds traced here."}
        </p>
      )}
      <p className="small">
        From <span className="mono">{e.from ? shortId(e.from) : (from?.label ?? e.source)}</span> to{" "}
        <span className="mono">{e.to ? shortId(e.to) : (to?.label ?? e.target)}</span>
        {role === "swap" && to?.kind === "swap" && " (the swap contract)"}
        {role === "swap" && from?.kind === "swap" && " (paid out by the swap contract)"}
      </p>
      {role === "payment" && <p className="small">Payment (funds moved to another address)</p>}
      {role === "source" && <p className="small">Source (funds came from this address)</p>}
      {role === "seed" && (
        <p className="small">The payment this trace starts from: everything to its left is where these funds came from.</p>
      )}
      {role === "seed" && e.carried && (
        <p className="small">
          This is the share of it that an earlier trace counted, not what the transaction moved
          {(() => {
            const whole = t.starts.find((s) => s.txid === e.txid && s.address === e.to)?.amount;
            return whole !== undefined ? (
              <>
                : that was <Amount units={whole} asset={e.asset} />
              </>
            ) : null;
          })()}
          .
        </p>
      )}
      {e.note && role !== "seed" && <p className="small muted">{e.note}</p>}
      {e.mixed_in && isCertain(e) && (
        <p className="small muted">
          Other funds reached the sender (mixing point: transaction{" "}
          <Id value={e.mixed_in} short href={txHref(t, e.mixed_in)} copy={false} />), but too little to replace any of the
          traced funds: this amount is an on-chain fact under every rule.
        </p>
      )}
      {e.mixed_in && !isCertain(e) && (
        <p className="small muted">
          Amounts here are <Term id="allocation">allocations</Term> ({allocationTag(t)}): the traced funds were mixed with other
          funds or swapped in transaction <Id value={e.mixed_in} short href={txHref(t, e.mixed_in)} copy={false} />.
          {certainPart(e) !== null && (
            <>
              {" "}
              <Term id="lower-bound">Whatever the rule</Term>, at least <Amount units={certainPart(e)!} asset={e.asset} /> of it is
              traced funds.
            </>
          )}
        </p>
      )}
      <p className="small">{formatUtc(e.time, "time not recorded")}</p>
      <p className="small">
        Transaction <Id value={e.txid} short href={txHref(t, e.txid)} />
      </p>
      <ItemNote chain={t.chain} target="transaction" item={e.txid} />
      <MemoryActions chain={t.chain} target="transaction" item={e.txid} />
    </section>
  );
}

/** A swap: what was given and what came back, and through which contracts. */
function SwapDetails({ trace, node, onClose }: { trace: Trace; node: MNode; onClose: () => void }) {
  const s = node.swap!;
  const address = trace.graph.edges.find((e) => e.target === node.id)?.from ?? null;
  return (
    <section className="details" aria-label="Selected swap">
      <div className="details-head">
        <h2>Swap via {s.via}</h2>
        <button type="button" className="btn subtle" onClick={onClose}>
          Close
        </button>
      </div>
      <p>
        Swapped {shortAmounts(s.gave)} for {shortAmounts(s.got)}
      </p>
      <dl className="request-list">
        <dt>Gave</dt>
        <dd>
          {groupByAsset(s.gave).map((x) => (
            <div key={assetKey(x.asset)}>
              <Amount units={x.amount} asset={x.asset} />
            </div>
          ))}
        </dd>
        <dt>Received</dt>
        <dd>
          {groupByAsset(s.got).map((x) => (
            <div key={assetKey(x.asset)}>
              <Amount units={x.amount} asset={x.asset} />
            </div>
          ))}
        </dd>
        {address && (
          <>
            <dt>By</dt>
            <dd>
              <Id value={address} short href={addressHref(trace, address)} />
            </dd>
          </>
        )}
        <dt>Contracts</dt>
        <dd>
          {s.contracts.map((c) => (
            <div key={c}>
              <Id value={c} short href={addressHref(trace, c)} />
            </div>
          ))}
        </dd>
        <dt>Transaction</dt>
        <dd>
          <Id value={s.txid} short href={txHref(trace, s.txid)} />
        </dd>
      </dl>
      <p className="small muted">
        These are the traced parts: the traced share of what was given, applied to what came back. Amounts after a{" "}
        <Term id="swap">swap</Term> are <Term id="allocation">allocations</Term> (medium confidence), not on-chain facts; the trace continues {trace.direction === "forward" ? "in the asset received" : "back through the asset given"}.
        The DEX is named from a label or the contract's verified name.
      </p>
    </section>
  );
}

/** When traced funds reached this address and when they left it. */
function NodeTimes({ trace, node }: { trace: Trace; node: MNode }) {
  if (!node.address) return null;
  const a = node.address;
  const mine = (f: { asset: { contract: string | null } }) => !node.asset || trace.chain === "bitcoin" || assetKey(f.asset) === assetKey(node.asset);
  const ins = trace.flows.filter((f) => f.to === a && f.from !== a && f.time !== null && mine(f)).map((f) => f.time!);
  const outs = trace.flows.filter((f) => f.from === a && f.to !== a && f.time !== null && mine(f)).map((f) => f.time!);
  if (ins.length === 0 && outs.length === 0) return null;
  const first = ins.length ? Math.min(...ins) : null;
  const last = outs.length ? Math.max(...outs) : null;
  const left = outs.length ? Math.min(...outs) : null;
  return (
    <p className="small">
      {first !== null && <>Traced funds first arrived {formatUtc(first)}. </>}
      {left !== null && (
        <>
          They left {formatUtc(left)}
          {last !== null && last !== left ? ` (last ${formatUtc(last)})` : ""}
          {first !== null && left >= first ? `, ${days(left - first)} later` : ""}.
        </>
      )}
    </p>
  );
}

/** The route to a lead as dated steps, with long pauses pointed out. */
function RouteTimeline({ trace, lead, onShowRoute }: { trace: Trace; lead: MLead; onShowRoute?: () => void }) {
  // A step's time; "unconfirmed" only for a transaction the trace fetched without a block,
  // "not fetched" for one beyond the limits (only its id is known).
  const timeOf = (txid: string): { time: number | null; fetched: boolean } => {
    const fs = trace.flows.filter((f) => f.txid === txid);
    const t = fs.filter((f) => f.time !== null).map((f) => f.time!);
    if (t.length) return { time: Math.min(...t), fetched: true };
    const seed = seedOutputTime(trace, txid);
    if (seed) return { time: seed.time, fetched: true };
    return { time: null, fetched: fs.length > 0 };
  };
  const steps = lead.path.map((txid) => ({ txid, ...timeOf(txid) }));
  return (
    <details className="route-timeline" open={steps.length <= 6}>
      <summary className="small">
        Route in time ({plural(steps.length, "transaction")}{steps[0]?.time && steps.at(-1)?.time ? `, ${days(Math.abs(steps.at(-1)!.time! - steps[0]!.time!))}` : ""})
      </summary>
      <ol className="evidence">
        {steps.map((st, i) => {
          const prev = i > 0 ? steps[i - 1]!.time : null;
          const gap = st.time !== null && prev !== null ? Math.abs(st.time - prev) : null;
          return (
            <li key={`${st.txid}-${i}`}>
              {st.time !== null
                ? formatUtc(st.time)
                : st.fetched
                  ? trace.chain === "bitcoin"
                    ? "unconfirmed"
                    : "time not recorded"
                  : "not fetched (beyond the trace's limits)"}{" "}
              <Id value={st.txid} short href={txHref(trace, st.txid)} />
              {gap !== null && gap >= LONG_GAP && <strong className="small"> · funds sat {days(gap)} before this</strong>}
            </li>
          );
        })}
      </ol>
      {onShowRoute && (
        <button type="button" className="linklike small" onClick={onShowRoute}>
          Open the route as a list: every transfer, with how each amount is known
        </button>
      )}
    </details>
  );
}

/** What the money did at a point, beside its share: where the trace only stopped following, it reached the address and may be gone. */
export function hereWords(direction: Trace["direction"], ends: readonly Pick<MLead, "kind">[]): string {
  if (direction === "backward") return "came from here";
  return ends.some((l) => l.kind.kind === "unexplored") ? "reached this address" : "ended here";
}

function NodeDetails({
  trace,
  selection,
  selectedLead,
  onClose,
  onShowRoute,
  marks,
  onUnmark,
  follow,
}: {
  trace: Trace;
  selection: Selection;
  selectedLead: number | null;
  onClose: () => void;
  onShowRoute?: () => void;
  marks?: Readonly<Record<string, MarkColour>>;
  onUnmark?: (id: string) => void;
  follow?: FollowHooks;
}) {
  const t = trace;
  const advanced = useAdvanced();
  const node =
    selection?.type === "node" ? nodeById(t, selection.id) : selectedLead !== null ? nodeForLead(t, selectedLead) : undefined;
  if (!node) return null;
  if (node.swap) return <SwapDetails trace={t} node={node} onClose={onClose} />;
  if (node.cross) return <CrossDetails trace={t} node={node} onClose={onClose} />;
  // Several leads can end at one address: show the chosen one, and list the others.
  // Money counted at another start (ADR-0095) is no end of the point it is shown at, the start it
  // reached: chosen in the leads panel, its card is its own.
  const twice =
    selectedLead !== null && t.leads[selectedLead] !== undefined && isAtStart(t.leads[selectedLead]) && nodeForLead(t, selectedLead)?.id === node.id
      ? selectedLead
      : null;
  const here = twice !== null ? [twice] : node.lead ? [node.lead.index, ...node.lead.others] : [];
  // ADR-0077: a trace past a service, from the page's address.
  const past = pastService(t);
  const leadIndex = selectedLead !== null && here.includes(selectedLead) ? selectedLead : here[0];
  const lead = leadIndex !== undefined ? t.leads[leadIndex] : undefined;
  const otherLeads = here.filter((i) => i !== leadIndex);
  const account = t.chain !== "bitcoin";
  // The highlighted route is one route; say so when it carries only part of the amount.
  const routeEquiv =
    lead && leadIndex !== undefined
      ? (() => {
          const p = leadPath(t, leadIndex);
          const forward = t.direction === "forward";
          return t.graph.edges
            .filter((e) => p.edges.has(e.id) && e.source !== e.target && (forward ? e.target : e.source) === node.id)
            .reduce((s, e) => s + e.equiv, 0n);
        })()
      : 0n;
  const routeAmount =
    lead && leadIndex !== undefined
      ? (() => {
          const p = leadPath(t, leadIndex);
          const forward = t.direction === "forward";
          return t.graph.edges
            .filter((e) => p.edges.has(e.id) && e.source !== e.target && (forward ? e.target : e.source) === node.id)
            .reduce((s, e) => s + e.amount, 0n);
        })()
      : 0n;
  const partRoute = lead !== undefined && lead.hops > 0 && routeEquiv > 0n && routeEquiv * 100n < lead.equiv * 99n;
  const spend = lead ? foundBySpend(t, lead) : null;
  const seen = t.labelsSeen.find((l) => l.address === node.address);
  // The label data's own record of the label shown here (ADR-0083): its basis and caution.
  const record = labelRecord(t, node.address, lead?.claim ?? seen?.claim ?? { kind: "fact" });
  const next = nextTrace(t, node, lead);
  const ways = goesOn(t, lead);
  // No trace on where the history limit would stop it at once (ADR-0088 part C): why not.
  const busy = tooBusyToFollow(t, lead);
  // "Follow from here" (ADR-0074): at an end or a stopped point, never at a point on the way
  // (the trace already goes on from there).
  const followedHere = follow && lead ? follow.here(node.id) : null;
  const canFollow = Boolean(next && lead && follow && followedHere === null && !follow.full);
  // Same address drawn in another asset (account chains, after a swap).
  const twins = account && node.address ? t.graph.nodes.filter((n) => n.address === node.address && n.id !== node.id) : [];
  // The chosen lead's own title: several leads can end at one address (one per sweep, say),
  // and the node's name is only one of them.
  // The start opens as the start, what is still there after it (before: "Funds at rest", 1.83%, for a press on the
  // point the whole amount was paid to).
  const startWithRest = node.seed && lead !== undefined && lead.kind.kind === "at_rest" && lead.hops === 0;
  const title = startWithRest
    ? "Start of the trace"
    : (lead ? leadName(lead) : null) ?? node.entity ?? (node.seed ? "Start of the trace" : node.kind === "transaction" ? "Transaction" : "Address");
  const plainLead = advanced || startWithRest || (lead !== undefined && isAtStart(lead)) ? undefined : lead;
  /** "… (this trace's limit; the money may have moved on)": the reason is a line of its own. */
  const limited = plainLead ? /^(.+) \((this trace's limit;.+)\)$/.exec(title) : null;
  // All that ended at this point in the lead's asset, as the picture and the answer count it.
  const alike = plainLead ? here.map((i) => t.leads[i]!).filter((l) => !isAtStart(l) && assetKey(l.asset) === assetKey(plainLead.asset)) : [];
  const sumHere = { count: alike.length, amount: alike.reduce((s, l) => s + l.amount, 0n), equiv: alike.reduce((s, l) => s + l.equiv, 0n) };
  const btcView = t.source.kind === "bitcoin" ? t.source.view : null;
  const btcNode = btcView?.graph.nodes.find((n) => n.id === node.id);
  const nodeAsset = node.asset ?? t.seedAsset;
  const nameClaim = (lead?.stopLabel ?? lead?.possibly)?.claim;
  // Whether the records request is on this card, and whether it is what to do first: at a
  // service's own address the request is the main button and going on through it a quiet one.
  const hasRequest = lead?.kind.kind === "endpoint" && lead.category !== "mixer" && past !== "service" && (account || Boolean(btcView && btcNode));
  const asks = hasRequest && ways.length === 0 && recordsFrom(lead, past) !== null;

  return (
    <section className="details" aria-label="Selected item">
      {plainLead && (
        // The Standard level (ADR-0202): how much ended here comes first.
        <p className="details-figure">
          {leadShare(t, plainLead) !== null && (
            <span className="muted">
              {formatShare(sumHere.equiv, t.shareBase)} {hereWords(t.direction, alike)}
              {sumHere.count > 1 && `, in ${plural(sumHere.count, t.chain === "bitcoin" ? "coin" : "payment")}`}
            </span>
          )}
          <strong title={exactText(t, sumHere.amount, plainLead.asset)}>
            {formatUnitsShort(sumHere.amount, plainLead.asset.decimals)} {plainLead.asset.symbol}
          </strong>
        </p>
      )}
      <div className="details-head">
        <h2>{limited ? limited[1] : title}</h2>
        <button type="button" className="btn subtle" onClick={onClose}>
          Close
        </button>
      </div>
      {limited && <p className="small muted">{`${limited[2]!.charAt(0).toUpperCase()}${limited[2]!.slice(1)}.`}</p>}
      {node.address && <Id value={node.address} block />}
      {node.txid && <Id value={node.txid} short href={txHref(t, node.txid)} />}
      {startWithRest && (
        <p className="details-start">
          <Amount units={seedAmountAt(t, node)} asset={t.seedAsset} /> traced from here. Of it, <Amount units={lead.amount} asset={lead.asset} />
          {leadShare(t, lead) !== null && <> ({leadShare(t, lead)})</>} is still at this address.
        </p>
      )}
      {/* One confidence on the card: the lead's (with its basis) when this is a lead, else
          how sure the identification of this address is. */}
      {lead ? (
        <div className="lead-meta">
          {(lead.category ?? lead.stopLabel?.category ?? node.category) && <CategoryTag category={(lead.category ?? lead.stopLabel?.category ?? node.category)!} words={isBusyOnly(lead) ? leadCategory(lead) : undefined} busy={isBusyOnly(lead)} />}
          {/* A label names it and the trace led here: two things, each with how sure it is. */}
          {saysConfidence(lead) && nameClaim && (
            <span className="small">
              Name: <Meter confidence={confidenceOf(nameClaim)} term />
            </span>
          )}
          {saysConfidence(lead) && (
            <span className={nameClaim ? "small" : undefined}>
              {nameClaim && (lead.stopLabel ? "Route: " : "Kind: ")}
              <Meter confidence={lead.confidence} term />
            </span>
          )}
          {saysConfidence(lead) && <Basis claim={lead.claim} term />}
          <RecordTags record={record} />
          {isAllocated(t, lead) && (
            <span className="small muted">
              <Term id="allocation">{shareTag(t)}</Term>
            </span>
          )}
        </div>
      ) : (
        // An address without a name has nothing identified: that money rests there is certain, whose it is is not.
        (node.category || node.entity) && (
          <div className="lead-meta">
            {node.category && <CategoryTag category={node.category} />}
            {node.entity && node.confidence && (
              <>
                <Meter confidence={node.confidence} term />
                <span className="small muted">identification</span>
              </>
            )}
            <RecordTags record={record} />
          </div>
        )
      )}
      {/* The investigator's own mark (ADR-0073): their note, never a label. */}
      {marks?.[node.id] && (
        <p className="your-mark small">
          <span className={`mark-dot mark-${marks[node.id]}`} aria-hidden="true" /> Marked {MARK_WORDS[marks[node.id]!].toLowerCase()} by you
          {onUnmark && (
            <>
              {" "}
              <button type="button" className="linklike" onClick={() => onUnmark(node.id)}>
                Remove the mark
              </button>
            </>
          )}
        </p>
      )}
      {/* A sanctions label's listing dates beside the traced transfers' dates here. */}
      {node.address && <ListingNotice trace={t} addresses={[node.address]} />}
      {/* A trace the person followed on from this point (ADR-0074): its own result, apart. */}
      {followedHere !== null && (
        <p className="small followed-line">
          Followed on by you: trace {followedHere}, with its own results.{" "}
          <button type="button" className="linklike" onClick={() => follow?.show(followedHere)}>
            Show them
          </button>
        </p>
      )}
      {/* Actions first: the card scrolls, and these are what an investigator does next. */}
      <div className="actions">
        {asks && (
          <button
            type="button"
            className="btn"
            onClick={(e) => {
              const h = e.currentTarget.closest(".details")?.querySelector<HTMLElement>(".request > h3");
              h?.focus();
              h?.scrollIntoView?.({ block: "start" });
            }}
          >
            Records request
          </button>
        )}
        {next && canFollow && (
          <button
            type="button"
            className="btn"
            data-act="follow"
            onClick={() => follow?.start(node.id, next, leadIndex ?? null)}
            title={`${next.label} and draw it on from this point on this graph, as a trace of its own: its own places and amounts, apart from this one's`}
          >
            Follow from here, on this board
          </button>
        )}
        {next && (
          <a className="btn" href={href(next.route)} title={next.caution}>
            {canFollow || followedHere !== null ? ownPageLabel(next.label) : next.label}
          </a>
        )}
        {/* A deposit into a bridge or a swap network that the other chain shows: the trace goes on there. */}
        {ways.map((w) => (
          <a key={href(w.route)} className="btn continue-on" href={href(w.route)} title="Start a forward trace on that chain at the recipient, with the traced part of this payment">
            {w.label}
          </a>
        ))}
        {node.address && (
          <a className="btn" href={addressHref(t, node.address)}>
            Open address
          </a>
        )}
        {node.address && (
          <a className="btn subtle" href={href({ page: "labels", address: node.address, chain: t.chain })}>
            Labels
          </a>
        )}
      </div>
      {next?.caution && <p className="small muted">{next.caution}</p>}
      {next && <OtherTransfers next={next} />}
      {busy && <TooBusy text={busy} form={busyForm(t, node, lead)} />}
      {(node.address || node.txid) && (
        <>
          <ItemNote chain={t.chain} target={node.address ? "address" : "transaction"} item={(node.address ?? node.txid)!} />
          <MemoryActions
            chain={t.chain}
            target={node.address ? "address" : "transaction"}
            item={(node.address ?? node.txid)!}
            lead={leadIndex}
          />
        </>
      )}
      {lead && !plainLead && (
        <p className="details-amount">
          <strong>
            <Term id={leadKindTerm(lead.kind, t.chain === "bitcoin")}>{kindWords(t, lead)}</Term>:
          </strong>{" "}
          <Amount units={lead.amount} asset={lead.asset} />{" "}
          {leadShare(t, lead) !== null && <span className="muted small">{leadShare(t, lead)}</span>}
        </p>
      )}
      {/* Answer first, details on click (ADR-0055): what to do and what it means open in place. */}
      {lead && (
        <details className="fold details-fold">
          <summary>What you can do now</summary>
          <NextStepsBlock trace={t} lead={lead} node={node} />
        </details>
      )}
      {/* What the investigator sends out comes next, before the explanations. */}
      {/* Past a service the ends are the service's own payments (ADR-0077): no records or freeze
          request goes to whoever it paid. One step past a sweep keeps the records request: it
          names the deposit address the sweep came from. */}
      {lead &&
        hasRequest &&
        (btcView && btcNode && leadIndex !== undefined ? (
          <RequestBlock view={btcView} node={btcNode} lead={btcView.report.leads[leadIndex]!} />
        ) : account ? (
          <AccountRequestBlock trace={t} node={node} lead={lead} />
        ) : null)}
      {here.some((i) => t.leads[i]?.kind.kind === "at_rest") &&
        past === null &&
        // A coin a swap service holds and has paid out for: freezing it would stop nothing (ADR-0125).
        heldAfterSwap(t, here.filter((i) => t.leads[i]?.kind.kind === "at_rest")) === null &&
        (btcView && btcNode ? (
          <FreezeBlock view={btcView} node={btcNode} leads={here.map((i) => btcView.report.leads[i]!).filter(Boolean)} />
        ) : account ? (
          <AccountFreezeBlock trace={t} node={node} leads={here.map((i) => t.leads[i]!).filter((l) => l.kind.kind === "at_rest")} />
        ) : null)}
      {lead && (
        <details className="fold details-fold">
          <summary>What this means</summary>
          <div style={{ display: "grid", gap: 6 }}>
          {assetKey(lead.asset) !== assetKey(t.seedAsset) && (
            <p className="small muted">
              Reached after a swap: stands for <Amount units={lead.equiv} asset={t.seedAsset} /> of the traced amount.
            </p>
          )}
          <p className="small muted">
            <Glossed text={(leadIndex !== undefined ? heldMeaning(t, leadIndex) : null) ?? leadMeaning(t, lead)} terms={EXPLANATION_TERMS} />
          </p>
          {lead.category && (
            <p className="small">
              <Term id="category">Category</Term>: {leadCategory(lead)}
            </p>
          )}
          <ClaimExplained claim={lead.claim} record={record} from={nameFromText(t, lead)} links={linksAt(t, lead)} />
          {certainPart(lead) !== null && (
            <p className="small">
              <Term id="lower-bound">Whatever the rule</Term>, at least <Amount units={certainPart(lead)!} asset={lead.asset} /> of
              it is traced funds: the other funds the addresses on the way held could not have covered more of it.
            </p>
          )}
          {lead.mixed_in && isCertain(lead) && (
            <p className="small muted">
              Other funds reached an address on the way (mixing point: transaction {shortId(lead.mixed_in)}), but too little to
              replace any of these funds (for example dust from a look-alike address): the amount is an on-chain fact under
              every rule.
            </p>
          )}
          {account && isAllocated(t, lead) && lead.claim.kind !== "inference" && (
            <p className="small muted">
              The amount is {t.rule === "poison" ? "an upper bound under the Poison rule" : `${t.rule === "pro_rata" ? "a share, split in proportion to value" : `an allocation under the ${RULE_NAMES[t.rule]} rule`}`}
              {lead.mixed_in ? `: the traced funds were mixed with other funds (or swapped); mixing point: transaction ${shortId(lead.mixed_in)}` : ""}
              . The identification above has its own confidence.
            </p>
          )}
          <p className="small muted">
            {lead.hops === 0 ? (
              "At the start of the trace"
            ) : (
              <>
                {spend ? "Found after" : "Reached after"}{" "}
                <Term id="hop">{routeLengthText(lead.hops, leadIndex !== undefined ? mainRouteHops(routeTable(t, leadIndex)?.rows ?? []) : 0, "step")}</Term>
                {hopsBeyond(lead.hops, t.config.maxHops)}
              </>
            )}
            {spend
              ? // The last hop is the transaction that moved the funds on and showed a service
                // (ADR-0068): when it was, and when the funds arrived, each said as what it is.
                `: the funds arrived${spend.arrived !== null ? ` on ${formatUtc(spend.arrived)}` : ""}, and transaction ${shortId(spend.txid)}${spend.time !== null ? ` on ${formatUtc(spend.time)}` : ""} moved them on and shows it is a service`
              : lead.first_time !== null
                ? `, first on ${formatUtc(lead.first_time)}`
                : ""}
            .
          </p>
          {partRoute && (
            <p className="small muted">
              The highlighted <Term id="route">route</Term> carries {shortAmounts([{ asset: lead.asset, amount: routeAmount }])} of these{" "}
              {shortAmounts([{ asset: lead.asset, amount: lead.amount }])}; the rest moved by other routes (smaller ones may be
              hidden on the graph).
            </p>
          )}
          {otherLeads.length > 0 && (
            <div className="small">
              Funds also reached this address by {otherLeads.length === 1 ? "another route" : `${otherLeads.length} other routes`} (in
              all, <Amount units={here.reduce((sum, i) => sum + (t.leads[i]?.amount ?? 0n), 0n)} asset={lead.asset} /> in{" "}
              {sameplaceWords(t, here.length)} here):
              <ul className="evidence">
                {[
                  ...otherLeads
                    .reduce((m, i) => {
                      const l = t.leads[i]!;
                      const g = m.get(l.title) ?? { title: l.title, amount: 0n, n: 0, asset: l.asset };
                      g.amount += l.amount;
                      g.n += 1;
                      return m.set(l.title, g);
                    }, new Map<string, { title: string; amount: bigint; n: number; asset: MLead["asset"] }>())
                    .values(),
                ].map((g) => (
                  <li key={g.title}>
                    {g.title}: <Amount units={g.amount} asset={g.asset} />
                    {g.n > 1 && <span className="muted"> ({sameplaceWords(t, g.n)})</span>}
                  </li>
                ))}
              </ul>
            </div>
          )}
          </div>
        </details>
      )}
      {!lead && seen && (
        <>
          <ClaimExplained claim={seen.claim} record={record} />
        </>
      )}
      {twins.length > 0 && (
        <p className="small muted">
          This address is also drawn for its traced {twins.map((n) => n.asset?.symbol ?? "").filter(Boolean).join(" and ")}: the
          engine follows each asset of an address separately (a swap turns one into the other).
        </p>
      )}
      <details className="fold details-fold">
        <summary>Times and amounts</summary>
      <NodeTimes trace={t} node={node} />
      {lead && lead.path.length > 1 && <RouteTimeline trace={t} lead={lead} onShowRoute={onShowRoute} />}
      {/* The start has no traced funds coming in (forward) or going out (backward): a zero
          there would read as "this received nothing", so it is left out. */}
      <dl className="facts" hidden={node.equivIn === 0n && node.equivOut === 0n}>
        {!(node.seed && node.equivIn === 0n) && (
          <div className="fact">
            <dt>Traced funds in</dt>
            <dd>
              <Amount units={node.amountIn} asset={nodeAsset} />
            </dd>
          </div>
        )}
        {!(node.seed && node.equivOut === 0n) && (
          <div className="fact">
            <dt>Traced funds out</dt>
            <dd>
              <Amount units={node.amountOut} asset={nodeAsset} />
            </dd>
          </div>
        )}
      </dl>
      </details>
    </section>
  );
}
