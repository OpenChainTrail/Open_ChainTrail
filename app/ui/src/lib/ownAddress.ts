// A payment into a bridge, a swap service or a contract whose records this app cannot read (ADR-0184): soon after,
// the payer's own address on another chain got nearly the same worth. The receipt is a fact of that chain; that it is
// this payment's money is an inference, said as "likely" or "possibly" with its chance, never as a fact.

import type { SwapView } from "../api/types";
import { formatUnits, formatUnitsShort, formatUtcDate, shortId } from "./format";
import type { Trace } from "./model";
import { chainName, paidIn, swapRoute, type SwapNote, type SwapOutLine } from "./swaps";

/** What the service files these notes under, in the place of a service's name. */
export const OWN_ADDRESS = "the payer's own address";

export function ownAddressNote(t: Trace, found: SwapView): SwapNote[] {
  const r = found.record;
  if (r.status !== "own_address" || r.out.shown.seen !== "paid" || r.claim.kind !== "inference") return [];
  const { out, percent, claim } = r;
  const likely = claim.confidence === "medium" || claim.confidence === "high";
  const word = likely ? "likely" : "possibly";
  const where = chainName(out);
  const seen = r.out.shown;
  const got = `${formatUnitsShort(seen.amount, seen.asset.decimals)} ${seen.asset.symbol}`;
  const route = swapRoute(found, out);
  const next = route ? { route, label: `Continue on ${where}` } : null;
  const line: SwapOutLine = {
    out,
    text: `${where} shows ${got} paid to ${shortId(out.recipient)}${seen.time !== null ? ` on ${formatUtcDate(seen.time)}` : ""}${out.tx ? ` (transaction ${shortId(out.tx)})` : ""}. That it is this payment's money is inferred, with a chance of about ${percent} in 100.`,
    state: "shown",
    inferred: true,
    ...(likely ? {} : { possible: true }),
    next,
  };
  return [
    {
      found,
      label: `${likely ? "Likely" : "Possibly"} moved on to ${where}`,
      heading: `${likely ? "Likely" : "Possibly"} moved on to ${where}, to the payer's own address`,
      basis: "the payer's own address on other chains",
      short: `${paidIn(found)} went in here, and the payer's own address got ${got} on ${where} at about the same time: ${word} the same money (inferred).`,
      cell: `${word} moved on to ${where}: ${got} to the payer's own address (inferred)`,
      outs: [line],
      means: [
        `What was read: what the address that sent the payment ${shortId(found.deposit_tx)} got on the other chains this app reads, in the hour before and the hour after it.`,
        `Why ${word}: ${claim.evidence.join("; ")}.`,
        ...(next && BigInt(found.traced) < BigInt(found.amount)
          ? [`This trace followed ${formatUnits(found.traced, found.asset.decimals)} of the ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} paid in; “${next.label}” follows the same part of what arrived.`]
          : []),
      ],
      leads: found.leads.filter((i) => i < t.leads.length),
    },
  ];
}
