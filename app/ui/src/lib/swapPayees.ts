// A swap that did not pay back the address that gave the coins paid the other coin to somebody else in
// the same transaction ("swap and send", TRACING.md §4.3). The trace ends at the contract; who got the
// other coin is a fact of the transactions it read, said beside it. Nothing here changes an end or an
// amount: the money goes on as a trace of its own, from those payments.

import type { SwapPayeeView } from "../api/types";
import { formatInt, formatShare, formatUnitsShort, shortId } from "./format";
import type { Trace } from "./model";
import { quoted } from "./names";
import { MAX_STARTS, type Route } from "./route";

export interface SwapPayeeNote {
  found: SwapPayeeView;
  /** One or two short sentences. */
  text: string;
  /** The trace that goes on from there. */
  next: Route;
}

export const SWAP_PAYEES_HEADING = "Swapped, and the other coin sent on";
export const SWAP_PAYEES_MEANS =
  "The swaps took in the traced money and paid the other coin to another address in the same transaction. That is read from the ledger; who holds that address is not known from it. Of each payment only a part stands for the traced money, said first; the rest is other people's money, and a trace from there follows that part alone.";

export function swapPayeeNotes(t: Trace): SwapPayeeNote[] {
  if (t.source.kind !== "account" || t.direction !== "forward" || t.chain === "bitcoin") return [];
  const chain = t.chain;
  return (t.source.view.swap_payees ?? []).flatMap((found): SwapPayeeNote[] => {
    const starts = found.paid.filter((p) => BigInt(p.share) > 0n).slice(0, MAX_STARTS);
    const [first, ...more] = starts;
    if (!first) return [];
    const at = t.leads[found.leads[0] ?? -1]?.title ?? "A contract";
    const amount = (n: bigint) => `${formatUnitsShort(n, found.asset.decimals)} ${found.asset.symbol}`;
    // The traced money's own part first: the whole payments can be many times it.
    const own = found.paid.reduce((s, p) => s + BigInt(p.share), 0n);
    const n = found.paid.length;
    const who = `${shortId(found.address)}${found.name ? `, labelled ${quoted(found.name)}` : ""}`;
    return [
      {
        found,
        text: `${at} paid the other coin to ${who}: ${amount(own)} for the traced money, out of ${amount(BigInt(found.amount))} in ${formatInt(n)} payment${n === 1 ? "" : "s"}.`,
        next: {
          page: "atrace",
          chain,
          params: {
            chain,
            hash: first.tx_hash,
            to: found.address,
            ...(found.asset.contract ? { token: found.asset.contract } : {}),
            direction: "forward",
            // What came out of a swap stands for a share of it, so amounts stay allocations.
            share: first.share,
            mixed: first.tx_hash,
            from: t.seed,
            ...(more.length > 0 ? { more: more.map((p) => ({ hash: p.tx_hash, to: found.address, share: p.share, mixed: p.tx_hash })) } : {}),
            run: true,
          },
        },
      },
    ];
  });
}

/** All of them in one sentence, under the answer's bars and in the short report: what share it is of the
 * traced money, and no amount of the other coin, which is the whole payments'. */
export function swapPayeesLine(t: Trace, notes: readonly SwapPayeeNote[], whole = false): string | null {
  if (notes.length === 0) return null;
  // Not the whole of the ends they are at: other payments into the same contract may have paid nobody else.
  const known = notes.every((n) => n.found.stands_for !== undefined);
  const share = known ? formatShare(notes.reduce((s, n) => s + BigInt(n.found.stands_for!), 0n), t.shareBase) : "Some of it";
  const places = new Set(notes.map((n) => n.found.address)).size;
  const to = places === 1 ? `another address, ${whole ? notes[0]!.found.address : shortId(notes[0]!.found.address)}` : `${formatInt(places)} other addresses`;
  return `${share} was swapped, and the other coin was paid to ${to} in the same transaction${notes.reduce((n, x) => n + x.found.paid.length, 0) === 1 ? "" : "s"}.`;
}
