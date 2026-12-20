// Ticking payments on an address page to trace them together (ADR-0095): which rows can be
// ticked, what the ticked ones start, and the one line that says it. Pure; the pages
// (`views/AddressView.tsx`, `views/AccountAddressView.tsx`) and `components/TickBar.tsx` lay it out.
//
// A ticked row is a start of one forward trace with one accounting:
// - Bitcoin: what the transaction paid this address (`{txid, to: address}`); only rows where
//   the address received.
// - Account chains: a payment in is what the transaction paid this address, a payment out
//   what it paid the recipient; all ticked rows in one asset, and all in or all out. A payment
//   out may carry the money of a payment in: such a set is for the trace form, where each
//   start is typed and seen.

import type { AccountChain, AddressTransferView, TxBrief } from "../api/types";
import { isEvm } from "./assets";
import { formatInt } from "./format";
import { MAX_STARTS, type Route } from "./route";

export interface TickPlan {
  /** Distinct payments ticked. */
  count: number;
  /** The trace of them together; null until two are ticked, or where they cannot be. */
  route: Route | null;
  /** What will be traced, in one short line; empty where there is no route. */
  line: string;
  /** Why these cannot be traced together, in plain words; else null. */
  refusal: string | null;
}

const NONE: TickPlan = { count: 0, route: null, line: "", refusal: null };

function tooMany(count: number): string {
  return `A trace takes at most ${formatInt(MAX_STARTS)} payments: untick ${formatInt(count - MAX_STARTS)}.`;
}

/** A Bitcoin row that can be ticked: the address received in it. */
export function bitcoinTickable(t: TxBrief): boolean {
  return t.net > 0;
}

/** The ticked Bitcoin rows as one trace, the earliest payment first. `rows`: newest first. */
export function bitcoinPlan(address: string, rows: readonly TxBrief[], ticked: ReadonlySet<string>): TickPlan {
  const chosen = rows.filter((t) => ticked.has(t.txid) && bitcoinTickable(t)).reverse();
  const count = chosen.length;
  if (count === 0) return NONE;
  if (count < 2) return { count, route: null, line: "", refusal: null };
  if (count > MAX_STARTS) return { count, route: null, line: "", refusal: tooMany(count) };
  const [first, ...rest] = chosen;
  return {
    count,
    route: {
      page: "trace",
      params: { txid: first!.txid, to: address, more: rest.map((t) => ({ txid: t.txid, to: address })), direction: "forward", run: true },
    },
    line: `Follows what these ${formatInt(count)} transactions paid this address, as one trace.`,
    refusal: null,
  };
}

/** The recipient a row's trace starts at: this address for a payment in, the counterparty for
 * a payment out; null for a payment to itself. */
function recipient(address: string, t: AddressTransferView): string | null {
  return t.direction === "in" ? address : t.direction === "out" ? t.counterparty : null;
}

/** A row's key: its start (transaction and recipient) in its asset. Rows of one transaction to
 * one recipient in one asset are one start and tick together. Null: the row cannot be ticked. */
export function accountKey(chain: AccountChain, address: string, t: AddressTransferView): string | null {
  const to = recipient(address, t);
  if (to === null) return null;
  const fold = (x: string) => (isEvm(chain) ? x.toLowerCase() : x);
  return `${fold(t.tx_hash)}|${fold(to)}|${fold(t.asset.contract ?? "")}`;
}

/** The ticked account rows as one trace, the earliest payment first. `rows`: newest first. */
export function accountPlan(chain: AccountChain, address: string, rows: readonly AddressTransferView[], ticked: ReadonlySet<string>): TickPlan {
  const seen = new Set<string>();
  const chosen: AddressTransferView[] = [];
  for (const t of [...rows].reverse()) {
    const key = accountKey(chain, address, t);
    if (key === null || !ticked.has(key) || seen.has(key)) continue;
    seen.add(key);
    chosen.push(t);
  }
  const count = chosen.length;
  if (count === 0) return NONE;
  const refuse = (refusal: string): TickPlan => ({ count, route: null, line: "", refusal });
  const assets = [...new Map(chosen.map((t) => [t.asset.contract ?? "", t.asset.symbol])).values()];
  if (assets.length > 1)
    return refuse(`The ticked payments are in ${assets.length === 2 ? "two" : "several"} assets (${assets.slice(0, 3).join(", ")}). One trace follows one asset: untick the others.`);
  const incoming = chosen.filter((t) => t.direction === "in").length;
  if (incoming > 0 && incoming < count)
    return refuse(
      "Tick either payments this address received or payments it made, not both: a payment it made may carry the money of one it received. To trace such a set together, type the payments into the trace form.",
    );
  if (count < 2) return { count, route: null, line: "", refusal: null };
  if (count > MAX_STARTS) return refuse(tooMany(count));
  const [first, ...rest] = chosen;
  return {
    count,
    route: {
      page: "atrace",
      chain,
      params: {
        chain,
        hash: first!.tx_hash,
        to: recipient(address, first!)!,
        token: first!.asset.contract ?? undefined,
        more: rest.map((t) => ({ hash: t.tx_hash, to: recipient(address, t)! })),
        direction: "forward",
        run: true,
      },
    },
    line:
      incoming > 0
        ? `Follows what these ${formatInt(count)} transactions paid this address in ${first!.asset.symbol}, as one trace.`
        : `Follows what this address paid out in these ${formatInt(count)} transactions in ${first!.asset.symbol}, as one trace.`,
    refusal: null,
  };
}
