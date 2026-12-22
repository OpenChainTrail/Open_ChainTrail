// A forward trace paid into THORChain, a network that swaps coins from one chain to another
// (ADR-0104): the words said under the Story's answer, at the lead's details and in a report.
// Three kinds of knowledge are kept apart wherever this is said: what the network's own record
// states (its statement, read from one of its nodes), what the chain paid out on shows (a fact
// of that chain, read by this app's own reader of it), and on Bitcoin whether the paying
// transaction's memo names the payment it answers. Nothing here changes a lead, an amount or an
// end of the trace: the trace still stops at the network, and "Continue on …" starts a new
// trace on the other chain at the payment the record names.

import type { Chain, SwapOutView, SwapView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { formatUnits, formatUnitsShort, formatUtcDate, shortId } from "./format";
import type { Trace } from "./model";
import type { Route } from "./route";

/** The record's amounts: hundred-millionths of a coin, whatever the coin (ADR-0104). */
const RECORD_DECIMALS = 8;

export interface SwapOutLine {
  out: SwapOutView;
  /** One sentence: what the record states and what the chain shows. */
  text: string;
  /** "shown": the chain shows the payment; "open": not read or not there yet; "differs". */
  state: "shown" | "open" | "differs";
  /** The trace to carry on with, where the chain shows the payment and this app reads that chain. */
  next: { route: Route; label: string } | null;
}

export interface SwapNote {
  found: SwapView;
  /** One short sentence for the screen. */
  short: string;
  /** For a table cell beside the end. */
  cell: string;
  outs: SwapOutLine[];
  /** What was read, from whom, and what it does not establish. */
  means: string[];
  /** The trace's leads at the address paid (indexes into `Trace.leads`). */
  leads: number[];
}

function paidIn(s: SwapView): string {
  return `${formatUnitsShort(s.amount, s.asset.decimals)} ${s.asset.symbol}`;
}

function recorded(o: SwapOutView): string {
  return `${formatUnitsShort(o.recorded, RECORD_DECIMALS)} ${o.symbol}`;
}

/** The trace on the other chain: at the paying transaction and its recipient, with the traced
 * part of the payment as its share where the trace followed only a part of the payment in. */
export function swapRoute(s: SwapView, o: SwapOutView): Route | null {
  if (o.shown.seen !== "paid" || o.chain === null || o.tx === null) return null;
  const part = BigInt(s.traced) < BigInt(s.amount) ? o.shown.traced : undefined;
  if (part !== undefined && BigInt(part) <= 0n) return null;
  if (o.chain === "bitcoin") {
    const share = part === undefined ? undefined : Number(part);
    if (share !== undefined && !Number.isSafeInteger(share)) return null;
    return { page: "trace", params: { txid: o.tx, to: o.recipient, direction: "forward", share, run: true } };
  }
  const chain = o.chain;
  return {
    page: "atrace",
    chain,
    params: { chain, hash: o.tx, to: o.recipient, token: o.shown.asset.contract ?? undefined, direction: "forward", share: part, run: true },
  };
}

function chainName(o: SwapOutView): string {
  return o.chain === null ? o.chain_name : CHAIN_NAMES[o.chain as Chain];
}

function outLine(s: SwapView, o: SwapOutView): SwapOutLine {
  const where = chainName(o);
  const what = o.refund ? `gave back ${recorded(o)}` : `paid out ${recorded(o)}`;
  const says = `${s.service}'s record says it ${what} on ${where} to ${shortId(o.recipient)}`;
  if (o.tx === null) {
    return { out: o, text: `${says}, on its own ledger, which this app does not read.`, state: "open", next: null };
  }
  if (o.chain === null) {
    return { out: o, text: `${says}. This app does not read ${where}: look the address up in an explorer of that chain.`, state: "open", next: null };
  }
  const seen = o.shown;
  if (seen.seen === "not_read") {
    return { out: o, text: `${says}. ${where} was not read to confirm it: ${seen.reason}`, state: "open", next: null };
  }
  if (seen.seen === "differs") {
    return { out: o, text: `${says}, but ${where} does not show that payment as recorded: ${seen.reason}`, state: "differs", next: null };
  }
  const paid = `${formatUnitsShort(seen.amount, seen.asset.decimals)} ${seen.asset.symbol}`;
  const when = seen.time !== null ? ` on ${formatUtcDate(seen.time)}` : "";
  const settled = seen.confirmed ? "" : " (not yet in a block when read)";
  const names = seen.names_deposit === true ? " The paying transaction itself names this payment as the one it answers." : "";
  const route = swapRoute(s, o);
  return {
    out: o,
    text: `${says}. ${where} shows that payment: ${paid} to that address${when}${settled}.${names}`,
    state: "shown",
    next: route ? { route, label: `Continue on ${where}` } : null,
  };
}

export function swapNotes(t: Trace): SwapNote[] {
  if (t.direction !== "forward") return [];
  return (t.source.view.swaps ?? []).flatMap((found): SwapNote[] => {
    const leads = found.leads.filter((i) => i < t.leads.length);
    const e = found.service;
    const into = `${paidIn(found)} went into ${e}, a network that swaps coins across chains`;
    const r = found.record;
    let short: string;
    let cell: string;
    let outs: SwapOutLine[] = [];
    if (r.status === "no_record") {
      short = `${into} (labelled address). ${e} has no record of this payment, so where it went on is not known.`;
      cell = `${e}: no record of this payment`;
    } else if (r.status === "not_read") {
      short = `${into} (labelled address). Its record of this payment could not be read: ${r.reason}`;
      cell = `${e}: record not read`;
    } else {
      outs = r.outs.map((o) => outLine(found, o));
      const shown = outs.filter((o) => o.state === "shown");
      const first = shown[0] ?? outs[0];
      if (!first) {
        short = `${into}. ${e}'s record ${r.pending ? "says the swap is not finished" : "names no payment out"}.`;
        cell = `${e}: ${r.pending ? "swap not finished" : "no payment out recorded"}`;
      } else {
        const o = first.out;
        const where = chainName(o);
        const did = o.refund ? "gave it back" : `paid out ${recorded(o)}`;
        const confirmed = first.state === "shown" ? `, and ${where} shows that payment` : first.state === "differs" ? `, but ${where} does not show it as recorded` : "";
        const rest = outs.length > 1 ? ` (${outs.length} payments out in all)` : "";
        short = `${into}. Its record says it ${did} on ${where} to ${shortId(o.recipient)}${confirmed}${rest}.${r.pending ? " The record says the swap is not finished." : ""}`;
        cell = `${e}'s record: ${did} on ${where} to ${shortId(o.recipient)}`;
      }
    }
    const means = [
      `What was read: ${e}'s own record of the payment ${shortId(found.deposit_tx)}, from one of the network's nodes. What the record says is the network's statement, not a fact of the ledger this trace reads.`,
      ...(r.status === "recorded" && r.memo ? [`The instruction the payment carried, as the network read it: ${r.memo}`] : []),
      ...(outs.some((o) => o.state === "shown")
        ? ["Where it says a chain shows the payment out, this app read the paying transaction from that chain itself: that it pays the address the recorded amount is a fact of that chain."]
        : []),
      "A swap pays out from the network's pooled funds: the payment out is what the network paid for this payment, in another coin, not the same coins. The address paid is the one the sender of the payment in asked for; the ledgers do not say who holds it.",
      ...(BigInt(found.traced) < BigInt(found.amount)
        ? [`This trace followed ${formatUnits(found.traced, found.asset.decimals)} of the ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} paid in; "Continue" follows the same part of the payment out.`]
        : []),
      `The network's record is not among the facts "Verify facts" checks. No amount and no end in this result was changed by this note.`,
    ];
    return [{ found, short, cell, outs, means, leads }];
  });
}

/** The note at a lead's address, if any. */
export function swapAt(notes: SwapNote[], leadIndex: number): SwapNote | null {
  return notes.find((n) => n.leads.includes(leadIndex)) ?? null;
}
