// A forward Tron, Ethereum or Bitcoin trace ended at a busy wallet no label names, and that wallet's own
// payments (its first on Tron, its latest on Bitcoin, where only wallets the exchange publishes
// itself count) went to wallets one exchange lists as its own (ADR-0100, TRACING.md §4.7): the words
// said under the Story's answer, at the end's details and in a report. The payments are facts
// read from one page of the wallet's history; that the address is held at the exchange is an
// inference, always Low, and worded "possibly" wherever it is shown. It never replaces the
// end's name and changes no amount: a person forwarding everything to their own account at the
// exchange gives the same picture, and only the exchange can say whose account it is.

import type { PaysIntoView } from "../api/types";
import { formatInt, formatShare, formatUnitsShort, formatUtcDate, shortId, whose } from "./format";
import type { Trace } from "./model";

export interface PaysIntoNote {
  found: PaysIntoView;
  /** One short sentence for the screen. */
  short: string;
  /** For a table cell beside the end: "possibly an address at Binance (inferred, low confidence): ask Binance first". */
  cell: string;
  /** What was seen, both readings, and what to do. */
  means: string[];
  /** The trace's leads at the wallet (indexes into `Trace.leads`). */
  leads: number[];
}

function wallets(n: number): string {
  return `${formatInt(n)} wallet${n === 1 ? "" : "s"}`;
}

/** "possibly an address at Binance": the reading, never without its first word. */
export function paysIntoReading(entity: string): string {
  return `possibly an address at ${entity}`;
}

export function paysIntoNotes(t: Trace): PaysIntoNote[] {
  if (t.direction !== "forward") return [];
  return (t.source.view.pays_into ?? []).flatMap((found): PaysIntoNote[] => {
    const which = found.newest ? "latest" : "first";
    const lists = found.newest ? "publishes" : "lists";
    const leads = found.leads.filter((i) => i < t.leads.length && t.leads[i]!.address === found.address);
    if (leads.length === 0) return [];
    const e = found.entity;
    const equiv = leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
    const share = formatShare(equiv, t.shareBase);
    const all = found.payments_to === found.payments;
    const counted = all
      ? `all ${formatInt(found.payments)} of its ${which} payments`
      : `${formatInt(found.payments_to)} of its ${which} ${formatInt(found.payments)} payments`;
    const short = `The busy wallet ${shortId(found.address)} (${share} of this) is ${paysIntoReading(e)} (inferred): ${counted} of ${found.asset.symbol} went to ${wallets(found.wallets)} ${e} ${lists} as its own. Ask ${e} first.`;
    const cell = `${paysIntoReading(e)} (inferred, low confidence): ask ${e} first`;
    const paid = `${formatUnitsShort(found.amount_to, found.asset.decimals)} of ${formatUnitsShort(found.amount, found.asset.decimals)} ${found.asset.symbol}`;
    const when =
      found.first_time !== null && found.last_time !== null ? ` between ${formatUtcDate(found.first_time)} and ${formatUtcDate(found.last_time)}` : "";
    const means = [
      `What was read: the ${found.newest ? "newest" : "first"} page of this wallet's ${found.asset.symbol} history${found.more ? " (its history goes on after it)" : ""}. Of the ${formatInt(found.payments)} payments it made there${when}, ${formatInt(found.payments_to)} went to ${wallets(found.wallets)} that ${e} ${lists} as its own: ${paid}. These are facts read from the ledger and the label data.`,
      ...(found.newest
        ? ["A payment here is an output of a transaction that spends from this address, to an address that transaction does not spend from. Wallets only a third party names were not counted."]
        : []),
      `What that usually is: a deposit address ${e} gave one of its customers, which forwards what it receives to ${whose(e)} wallets, or a wallet of ${whose(e)} own.`,
      `The other reading: a person's own wallet that forwards everything to their account at ${e} looks the same. The ledger does not say whose account it is, and no label names this address.`,
      `What to do is the same in each case: the money went to ${e} next, and only ${whose(e)} records say whose account was credited. Ask ${e} first, with this address and the payment into it.`,
      "Payments this wallet received were not counted: an exchange pays its customers from its own wallets too, so they say nothing about whose wallet this is.",
      "This page of history is not among the facts \"Verify facts\" checks. No amount and no end in this result was changed by this note: the end is still a busy wallet whose owner is unknown.",
    ];
    return [{ found, short, cell, means, leads }];
  });
}

/** The note at a lead's wallet, if any. */
export function paysIntoAt(notes: PaysIntoNote[], leadIndex: number): PaysIntoNote | null {
  return notes.find((n) => n.leads.includes(leadIndex)) ?? null;
}
