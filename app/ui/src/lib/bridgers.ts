// A payment into Bridgers, a swap service, or on a backward trace out of it (ADR-0147). The service's
// Bitcoin payments carry a note of their own (a payment into its contract on Tron an order, ADR-0177): on the way in the coin and the address to pay on the other
// chain, on the way out what was paid in and by whom. Kinds of knowledge are kept apart: that the payment
// carries the note is a fact of the ledger, what the note says is its writer's statement, the payment on
// the other chain is a fact there, and that it is the one meant is an inference, said as one.

import type { SwapOutView, SwapView } from "../api/types";
import { formatUnits, formatUnitsShort, formatUtcDate, shortId } from "./format";
import type { Trace } from "./model";
import { chainName, paidIn, swapRoute, timeSpan, type SwapNote, type SwapOutLine } from "./swaps";

export const BRIDGERS = "Bridgers";
/** A payment into the service's contract on Tron writes an order into the ledger as an event; a Bitcoin
 * payment carries a note (ADR-0177). */
const CONTRACT = "TPwezUWpEGmFBENNWJHwXHRG1D2NCEEt5s";
const ordered = (s: SwapView): boolean => s.address === CONTRACT;
const word = (s: SwapView): string => (ordered(s) ? "order" : "note");
const WHAT = "a service that swaps coins across chains";

/** "3,050.25 USDT on Tron", or without an amount where the note names none. */
function wanted(o: SwapOutView): string {
  const amount = o.recorded && typeof o.decimals === "number" ? `${formatUnitsShort(o.recorded, o.decimals)} ` : "";
  return `${amount}${o.symbol} on ${chainName(o)}`;
}

function says(s: SwapView, o: SwapOutView): string {
  if (ordered(s)) return `asks for ${o.recorded ? "at least " : ""}${wanted(o)} to ${shortId(o.recipient)}`;
  return s.back ? `says it was made for ${wanted(o)}, paid in by ${shortId(o.recipient)}` : `asks for ${wanted(o)} to ${shortId(o.recipient)}`;
}

function line(s: SwapView, o: SwapOutView): SwapOutLine {
  const where = chainName(o);
  const note = `The payment's own ${word(s)} ${says(s, o)}.`;
  const open = (text: string): SwapOutLine => ({ out: o, text, state: "open", inferred: false, next: null });
  const seen = o.shown;
  if (o.chain === null) return open(`${note} This app does not read ${where}: look the address up in an explorer of that chain.`);
  if (seen.seen === "not_read") return open(`${note} The payment on ${where} was not looked for: ${seen.reason}.`);
  if (seen.seen === "unclear") return open(`${note} Which payment there that was is not known: ${seen.reason}.`);
  if (seen.seen === "differs") return { ...open(`${note} ${where} does not show that payment: ${seen.reason}.`), state: "differs" };
  const m = seen.matched;
  const paid = `${formatUnitsShort(seen.amount, seen.asset.decimals)} ${seen.asset.symbol}`;
  const when = `${seen.time !== null ? ` on ${formatUtcDate(seen.time)}` : ""}${m ? `, ${timeSpan(m.seconds)} ${m.before ? "before" : "after"} the ${ordered(s) ? "" : "Bitcoin "}payment's block` : ""}`;
  const who = s.back ? `from that address to ${shortId(m?.payee ?? "")}` : `from the service's wallet ${shortId(m?.payer ?? "")} to that address`;
  const why = ordered(s) ? "the wallet, the address, the coin, the time and the amount asked for" : s.back ? "the address, the coin, the exact amount and the time" : "the wallet, the address, the coin, the time and what the bitcoin was worth then";
  const route = swapRoute(s, o);
  return {
    out: o,
    text: `${note} ${where} shows a payment that fits: ${paid} ${who}${when}. The ${word(s)} does not name the transaction: that it is this one is inferred from ${why}.`,
    state: "shown",
    inferred: true,
    next: route ? { route, label: `Continue ${s.back ? "back " : ""}on ${where}` } : null,
  };
}

export function bridgersNote(t: Trace, found: SwapView): SwapNote[] {
  const r = found.record;
  const back = found.back === true;
  const moved = `${paidIn(found)} ${back ? "came out of" : "went into"} ${BRIDGERS}, ${WHAT}`;
  const leads = found.leads.filter((i) => i < t.leads.length);
  const basis = `the payment's own ${word(found)}`;
  if (r.status !== "recorded") {
    const why = r.status === "not_read" ? `The payment's own ${word(found)}, which says where it went, could not be read: ${r.reason}` : `The payment's transaction holds no ${word(found)} that says where it went`;
    return [{ found, short: `${moved}. ${why}.`, cell: `${BRIDGERS}: ${r.status === "not_read" ? `${word(found)} not read` : `no ${word(found)} found`}`, basis, outs: [], means: ["No amount and no end in this result was changed by this note."], leads }];
  }
  const outs = r.outs.map((o) => line(found, o));
  const first = outs[0];
  if (!first) return [];
  const o = first.out;
  const fits = first.state === "shown" ? `, and ${chainName(o)} shows a payment that fits` : "";
  const means = [
    ordered(found)
      ? `What was read: the event the service's contract wrote in the payment ${shortId(found.deposit_tx)}. It names the coin wanted (“${r.memo}”), the address to pay it to and the least amount. That the ledger holds it is a fact. What it asks for is the word of whoever ordered the swap.`
      : `What was read: the note in the Bitcoin payment ${shortId(found.deposit_tx)}, which reads “${r.memo}”. That the payment carries it is a fact of the Bitcoin ledger. What it says is the word of whoever wrote it.`,
    ...(first.inferred
      ? ["This app read the payment on the other chain from that chain itself, and it is a fact there. That it belongs to this one is an inference: it is the only payment in the hours looked at that fits."]
      : []),
    back
      ? "The service pays out from money it holds: what was paid in is what this payment was made for, not the same coins. The ledgers do not say who holds the address that paid in."
      : `The service pays out from money it holds: the payment out is what it paid for this payment, not the same coins. The address paid is the one the ${word(found)} asks for; the ledgers do not say who holds it.`,
    ...(first.next && BigInt(found.traced) < BigInt(found.amount)
      ? [
          `This trace followed ${formatUnits(found.traced, found.asset.decimals)} of the ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} paid ${back ? "out" : "in"}; “${first.next.label}” follows the same part of the payment there.`,
        ]
      : []),
    `The payment on the other chain is not among the facts "Check secondary source" checks here. No amount and no end in this result was changed by this note.`,
  ];
  return [
    {
      found,
      short: `${moved}. The payment's own ${word(found)} ${says(found, o)}${fits}.`,
      cell: `${BRIDGERS}: its ${word(found)} ${says(found, o)}`,
      basis,
      outs,
      means,
      leads,
    },
  ];
}
