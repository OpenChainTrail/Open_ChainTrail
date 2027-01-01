// A forward Bitcoin trace went on through what is possibly a service's automated payout chain
// (ADR-0098, TRACING.md §3.4a): the words said under the Story's answer and printed in a
// report. The run's transactions are facts; whose run it is cannot be read from it, so the
// reading is "possibly", both meanings are said, and nothing here changes a lead or an amount.
// The Story counts these ends apart from those reached another way (ADR-0099, `lib/story.ts`).

import type { PayoutChainView } from "../api/types";
import { formatInt, formatShare, formatUnitsShort, shortId } from "./format";
import { leadName, type Trace } from "./model";

export interface PayoutChainNote {
  found: PayoutChainView;
  /** One short sentence for the screen. */
  short: string;
  /** What was seen, the two readings, and what each means for the ends below. */
  means: string[];
  /** The ends reached through the run (indexes into `Trace.leads`). */
  leads: number[];
}

/** The names of the ends reached through the run, each once, largest first; at most four. */
function endNames(t: Trace, leads: number[]): string[] {
  const byEquiv = [...leads].sort((a, b) => (t.leads[b]!.equiv > t.leads[a]!.equiv ? 1 : t.leads[b]!.equiv < t.leads[a]!.equiv ? -1 : 0));
  return [...new Set(byEquiv.filter((i) => t.leads[i]!.kind.kind === "endpoint").map((i) => leadName(t.leads[i]!, false)))].slice(0, 4);
}

export function payoutChainNotes(t: Trace): PayoutChainNote[] {
  if (t.source.kind !== "bitcoin" || t.direction !== "forward") return [];
  return (t.source.view.payout_chains ?? []).map((found): PayoutChainNote => {
    const leads = found.leads.filter((i) => i < t.leads.length);
    const equiv = leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
    const share = formatShare(equiv, t.shareBase);
    const amount = `${formatUnitsShort(equiv, t.seedAsset.decimals)} ${t.seedAsset.symbol}`;
    const ends = `${formatInt(leads.length)} end${leads.length === 1 ? "" : "s"}`;
    const names = endNames(t, leads);
    const minutes = Math.max(1, Math.round(found.longest_gap / 60));
    const short = `${share} of the payment (${amount}) went on from the address ${shortId(found.address)} through what is possibly a service's payout chain (inferred). If it is one, the ${ends} after it are that service's payments to other people.`;
    const means = [
      found.joined
        ? `The coin paid to this address was gathered with coins of other addresses, ${formatInt(found.joined)} in all, and a part of it then went through a run of ${formatInt(found.steps)} payments, each made from one coin with the rest moved on as change, no more than ${formatInt(minutes)} minute${minutes === 1 ? "" : "s"} apart. The gathering and the run were made at one fee rate, the payment to the address at another. These are facts read from the transactions.`
        : `From this address the trace followed a run of ${formatInt(found.steps)} payments, each made from one coin with the rest moved on as change, no more than ${formatInt(minutes)} minute${minutes === 1 ? "" : "s"} apart and all at the same fee rate. The payment to the address was made at another fee rate. These are facts read from the transactions.`,
      "A swap service's or an exchange's wallet paying its customers looks like this. One holder paying out in parts by script looks the same, and the transactions cannot tell which.",
      `If it is a service: the ${ends} reached ${found.joined ? "past the address" : "through the run"}${names.length > 0 ? ` (${names.join(", ")}${leads.length > names.length ? " and others" : ""})` : ""} are where the service paid other people, not where this money went. What to ask about is this address and the payment to it: only the service's records say what the money was exchanged for and for whom.`,
      "If it is one holder: the ends below stand as they are.",
      "No amount and no end in this result was changed by this note. The answer counts these ends apart, as money that went on through this chain, so its first figure does not rest on them.",
    ];
    return { found, short, means, leads };
  });
}

/** Whether a lead was reached through a run said in a note. */
export function behindPayoutChain(notes: PayoutChainNote[], leadIndex: number): PayoutChainNote | null {
  return notes.find((n) => n.leads.includes(leadIndex)) ?? null;
}
