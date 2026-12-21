// What an account transaction paid, as the starts a trace can take (ADR-0081 addendum: the
// account pages open with the same box the Bitcoin page has). A start is what the transaction
// paid one address in one asset: the transfers to that address in that asset are followed
// together, as the trace does. Pure; `views/AccountTxView.tsx` lays it out.
//
// Several starts of one transaction can be traced together (ADR-0095) where they are in one
// asset and none pays on what another received inside the transaction: such a pair is one
// payment passed along, and tracing its first step alone follows all of it.

import type { AccountChain, AccountTxView, AssetView, LabelView } from "../api/types";
import { isEvm, sameAsset } from "./assets";
import { formatInt, formatUnitsShort, shortId } from "./format";
import { MAX_STARTS, type Route } from "./route";

export interface TxStart {
  /** Its place in the list and its tick. */
  key: string;
  to: string;
  toLabel: LabelView | null;
  /** Who paid it; several senders: the first, with `senders` their number. */
  from: string;
  senders: number;
  asset: AssetView;
  /** Base units: the sum of the transfers to `to` in `asset`. */
  amount: bigint;
  /** How many transfers that is. */
  transfers: number;
}

/** The starts of a transaction, in the order of their first transfer. None for a transaction
 * that moved nothing: not in a block yet, or failed. A payment to itself is no start. */
export function txStarts(chain: AccountChain, tx: AccountTxView): TxStart[] {
  if (!tx.block || !tx.success) return [];
  const fold = (x: string) => (isEvm(chain) ? x.toLowerCase() : x);
  const out: TxStart[] = [];
  const senders = new Map<string, Set<string>>();
  for (const t of tx.transfers) {
    if (t.from === t.to) continue;
    const key = `${fold(t.to)}|${fold(t.asset.contract ?? "")}`;
    let s = out.find((x) => x.key === key);
    if (!s) {
      s = { key, to: t.to, toLabel: t.to_label, from: t.from, senders: 0, asset: t.asset, amount: 0n, transfers: 0 };
      out.push(s);
      senders.set(key, new Set());
    }
    s.amount += BigInt(t.amount);
    s.transfers += 1;
    senders.get(key)!.add(fold(t.from));
    s.senders = senders.get(key)!.size;
  }
  return out;
}

/** "2,000.00 USDT to THQKabcd…123456", with "in 3 transfers" where it is several. */
export function startText(s: TxStart): string {
  return `${formatUnitsShort(s.amount, s.asset.decimals)} ${s.asset.symbol} to ${shortId(s.to, 8, 6)}${s.transfers > 1 ? ` in ${formatInt(s.transfers)} transfers` : ""}`;
}

/** The trace of one start. */
export function startRoute(chain: AccountChain, tx: AccountTxView, s: TxStart, direction: "forward" | "backward"): Route {
  return { page: "atrace", chain, params: { chain, hash: tx.hash, to: s.to, token: s.asset.contract ?? undefined, direction, run: true } };
}

export interface TogetherPlan {
  count: number;
  /** The traces of the ticked starts together; null until two are ticked or where they cannot be. */
  forward: Route | null;
  backward: Route | null;
  line: string;
  /** Why these cannot be traced together, in plain words; else null. */
  refusal: string | null;
}

/** The ticked starts as one trace (ADR-0095). */
export function togetherPlan(chain: AccountChain, tx: AccountTxView, starts: readonly TxStart[], ticked: ReadonlySet<string>): TogetherPlan {
  const chosen = starts.filter((s) => ticked.has(s.key));
  const count = chosen.length;
  const none = (refusal: string | null): TogetherPlan => ({ count, forward: null, backward: null, line: "", refusal });
  if (count < 2) return none(null);
  const first = chosen[0]!;
  const assets = [...new Map(chosen.map((s) => [s.asset.contract ?? "", s.asset.symbol])).values()];
  if (!chosen.every((s) => sameAsset(s.asset, first.asset)))
    return none(`The ticked payments are in ${assets.length === 2 ? "two" : "several"} assets (${assets.slice(0, 3).join(", ")}). One trace follows one asset: untick the others.`);
  // One pays on what another received in this transaction: the same money, passed along.
  const fold = (x: string) => (isEvm(chain) ? x.toLowerCase() : x);
  const paid = new Set(chosen.map((s) => fold(s.to)));
  const passed = chosen.find((s) => tx.transfers.some((t) => t.from !== t.to && fold(t.to) === fold(s.to) && sameAsset(t.asset, s.asset) && paid.has(fold(t.from))));
  if (passed)
    return none(
      `The payment to ${shortId(passed.to, 8, 6)} was paid by an address another ticked payment went to: inside this transaction it may be the same money, passed along. Follow the first of them alone; its trace goes on through the others.`,
    );
  if (count > MAX_STARTS) return none(`A trace takes at most ${formatInt(MAX_STARTS)} payments: untick ${formatInt(count - MAX_STARTS)}.`);
  const route = (direction: "forward" | "backward"): Route => ({
    page: "atrace",
    chain,
    params: { chain, hash: tx.hash, to: first.to, token: first.asset.contract ?? undefined, more: chosen.slice(1).map((s) => ({ hash: tx.hash, to: s.to })), direction, run: true },
  });
  return {
    count,
    forward: route("forward"),
    backward: route("backward"),
    line: `What this transaction paid these ${formatInt(count)} addresses in ${first.asset.symbol}, as one trace with one accounting.`,
    refusal: null,
  };
}
