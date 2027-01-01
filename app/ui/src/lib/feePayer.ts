// A forward Tron trace ended at an address no label names, and the wallet that lent it energy for its
// fees lends to the deposit addresses of one company only (ADR-0150, TRACING.md §4.13): the words said
// under the Story's answer, at the end's details and in a report. The loan is a fact "Check secondary source"
// reads again; that the address is that company's is an inference, worded "possibly" wherever it is
// shown. It never replaces the end's name and changes no amount, and it never says who the customer is.

import type { FeePayerView } from "../api/types";
import { formatInt, formatShare, formatUtcDate, shortId, whose } from "./format";
import type { Trace } from "./model";

export interface FeePayerNote {
  found: FeePayerView;
  /** "Possibly a deposit address of HTX". */
  title: string;
  /** Two or three short sentences for the screen. */
  short: string;
  /** For a table cell beside the end. */
  cell: string;
  /** What was seen, what it does not say, and what to do. */
  means: string[];
  /** The money still lies there. */
  resting: boolean;
  /** The trace's leads at the address (indexes into `Trace.leads`). */
  leads: number[];
}

/** A company that runs payments or wallets for others: the address is its customer's customer's. */
function runsForOthers(found: FeePayerView): boolean {
  return found.category === "payment_processor" || found.category === "wallet_service";
}

/** "possibly a deposit address of HTX": the reading, never without its first word. */
export function feePayerReading(found: FeePayerView): string {
  return runsForOthers(found) ? `possibly a payment address run with ${found.entity}` : `possibly a deposit address of ${found.entity}`;
}

export function feePayerNotes(t: Trace): FeePayerNote[] {
  if (t.direction !== "forward" || t.source.kind !== "account") return [];
  return (t.source.view.fee_payer ?? []).flatMap((found): FeePayerNote[] => {
    const leads = found.leads.filter((i) => i < t.leads.length && t.leads[i]!.address === found.address);
    if (leads.length === 0 || found.claim.kind !== "inference") return [];
    const e = found.entity;
    const others = runsForOthers(found);
    const share = formatShare(leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n), t.shareBase);
    const resting = leads.every((i) => t.leads[i]!.kind.kind === "at_rest");
    const reading = feePayerReading(found);
    const title = reading[0]!.toUpperCase() + reading.slice(1);
    const at = shortId(found.address);
    const why = `Its fees are paid by a wallet that serves only ${whose(e)} addresses.`;
    const shop = others ? ` The shop or service behind it is not known. ${e} can say who it is.` : "";
    const customers = others ? reading : `possibly a customer's deposit address at ${e}`;
    const short = resting
      ? `The money (${share} of this) still lies at ${at}, an address that is ${customers} (inferred). ${why} It has not been moved on yet.${shop} Ask ${e} soon.`
      : `${at} (${share} of this) is ${reading} (inferred). ${why}${shop} Ask ${e} first.`;
    const cell = `${reading} (inferred, ${found.claim.confidence} confidence): ask ${e} ${resting ? "soon" : "first"}`;
    const means = [
      `A new address on Tron cannot pay fees by itself. Companies lend energy to the addresses they give to customers, from a wallet of their own. ${shortId(found.lender)} lent to this address on ${formatUtcDate(found.loan_time)}: a fact read from the ledger.`,
      `That lender was seen in ${formatInt(found.periods)} period${found.periods === 1 ? "" : "s"} between ${formatUtcDate(found.first_time)} and ${formatUtcDate(found.last_time)}. It lent to ${formatInt(found.served)} addresses that pay USDT, and at least 95 of 100 of them paid only ${whose(e)} wallets.`,
      others
        ? `What that usually is: an address ${e} runs for a shop or another service, given to one of that shop's customers. The ledger does not say which shop.`
        : `What that usually is: a deposit address ${e} gave one of its customers. The ledger does not say which customer.`,
      `What to do: ${e} can see whose account a payment to this address belongs to. Give them this address, the payment into it and the lender's transaction. ${resting ? "Until the money is moved on it may still be possible to hold it, so ask soon." : "Ask them before anyone the money went to later."}`,
      `The name is the label the lender has, so this is never surer than that label. "Check secondary source" reads the loan again, not the name. ${e} has not confirmed it, and no amount and no end in this result was changed by this note.`,
    ];
    return [{ found, title, short, cell, means, resting, leads }];
  });
}

/** The note at a lead's address, if any. */
export function feePayerAt(notes: FeePayerNote[], leadIndex: number): FeePayerNote | null {
  return notes.find((n) => n.leads.includes(leadIndex)) ?? null;
}
