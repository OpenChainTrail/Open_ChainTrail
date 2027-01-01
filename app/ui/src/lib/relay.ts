// A payment into Relay, a service that moves and swaps coins across chains (ADR-0180). Every payment into its
// contract carries a number of its own, and the transaction that pays out for it ends with the same number: both
// are facts of their ledgers, and nothing is matched by amount or time. What the ledgers do not say is who holds
// the address paid.

import type { SwapOutView, SwapView } from "../api/types";
import { formatUnits, formatUnitsShort, formatUtcDate, shortId } from "./format";
import type { Trace } from "./model";
import { chainName, paidIn, swapRoute, type SwapNote, type SwapOutLine } from "./swaps";

export const RELAY = "Relay";
const WHAT = "a service that moves and swaps coins across chains";

function amountOut(o: SwapOutView): string {
  return o.shown.seen === "paid" ? `${formatUnitsShort(o.shown.amount, o.shown.asset.decimals)} ${o.shown.asset.symbol}` : "";
}

function line(s: SwapView, o: SwapOutView): SwapOutLine {
  const open = (text: string, state: SwapOutLine["state"] = "open"): SwapOutLine => ({ out: o, text, state, inferred: false, next: null });
  const at = o.tx ? ` (transaction ${shortId(o.tx)} on ${chainName(o)})` : "";
  const seen = o.shown;
  if (seen.seen === "not_read") return open(`The payment out was not read${at}: ${seen.reason}.`);
  if (seen.seen === "unclear") return open(`Where it was paid out is not known${at}: ${seen.reason}.`);
  if (seen.seen === "differs") return open(`It was not paid out as its number says${at}: ${seen.reason}.`, "differs");
  const where = chainName(o);
  const when = seen.time !== null ? ` on ${formatUtcDate(seen.time)}` : "";
  const route = swapRoute(s, o);
  return {
    out: o,
    text: `${where} shows the payment out: ${amountOut(o)} to ${shortId(o.recipient)}${when}${seen.confirmed ? "" : " (not yet in a block when read)"}. Its transaction carries this payment's own number.`,
    state: "shown",
    inferred: false,
    next: route ? { route, label: `Continue on ${where}` } : null,
  };
}

export function relayNote(t: Trace, found: SwapView): SwapNote[] {
  const r = found.record;
  const moved = `${paidIn(found)} went into ${RELAY}, ${WHAT}`;
  const leads = found.leads.filter((i) => i < t.leads.length);
  const note = { found, label: `Moved on through ${RELAY}`, basis: "the payment's own number", leads };
  if (r.status !== "recorded") {
    const read = r.status === "not_read";
    const why = read ? `The number the payment carries, by which its payment out is found, could not be read: ${r.reason}` : "Its transaction holds no single record of this payment, so where it went on is not known";
    return [{ ...note, short: `${moved}. ${why}.`, cell: `${RELAY}: ${read ? "number not read" : "no record of this payment"}`, outs: [], means: ["No amount and no end in this result was changed by this note."] }];
  }
  const outs = r.outs.map((o) => line(found, o));
  const first = outs[0];
  if (!first) return [];
  const o = first.out;
  const shown = first.state === "shown";
  const paid = `paid out ${amountOut(o)} on ${chainName(o)} to ${shortId(o.recipient)}`;
  const means = [
    `What was read: the record ${RELAY}'s contract wrote of the payment ${shortId(found.deposit_tx)}. It gives the payment a number: ${r.memo}. ${RELAY} ends the transaction that pays out for it with the same number.`,
    ...(shown
      ? [
          `The number stands on both ledgers, so which payment out is this one's is a fact and not a guess from amounts or times. ${RELAY} pays out from money it holds: these are not the same coins, and the ledgers do not say who holds the address paid.`,
          `"Check secondary source" reads the number on both chains again, from another source.`,
        ]
      : []),
    ...(first.next && BigInt(found.traced) < BigInt(found.amount)
      ? [
          `This trace followed ${formatUnits(found.traced, found.asset.decimals)} of the ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} paid in; “${first.next.label}” follows the same part of the payment out.`,
        ]
      : []),
    "No amount and no end in this result was changed by this note.",
  ];
  const short = shown ? `${moved}. It ${paid}; both payments carry the same number.` : `${moved}. ${first.text}`;
  return [{ ...note, short, cell: shown ? `${RELAY}: ${paid}` : `${RELAY}: payment out not known`, outs, means }];
}
