// A forward trace paid into FixedFloat or SideShift, which take one coin and pay out another
// (ADR-0134, TRACING.md §4.10): the words said under the Story's answer, at the lead's details and
// in a report about which of the service's own payments out was possibly made for it. That the
// payment out was made is a fact of its chain; that it was made for this money is an inference
// from its worth and its time, said as "possibly" with its chance wherever it is shown. The trace
// ends at the service as before, and goes on at the payment out only when the person presses
// "Follow it": never by itself, because no ledger joins the two payments.

import type { PayoutFound, PayoutMatchView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { formatInt, formatUnits, formatUnitsShort, formatUtc, shortId } from "./format";
import type { Trace } from "./model";
import type { Route } from "./route";

type Named = Extract<PayoutFound, { status: "named" }>;

export interface PayoutMatchNote {
  found: PayoutMatchView;
  /** The payment out, where one was named. */
  named: Named | null;
  /** One short sentence or two for the screen. */
  short: string;
  /** For a table cell beside the end. */
  cell: string;
  /** What was compared, what it does not establish and what to do. */
  means: string[];
  /** The trace that starts at the payment out, for "Follow it"; null where none can. */
  follow: Route | null;
  /** The trace's leads at the service (indexes into `Trace.leads`). */
  leads: number[];
}

/** What is said first on a trace that "Follow it" started, and in its reports. */
export const MATCHED_START_TITLE = "Starts at a payment only possibly made for this money.";
export const MATCHED_START_TEXT =
  "The money went into a swap service. The payment out this trace starts at fits it by amount and time, but no ledger joins the two. Everything below is about that payment out: it is a lead until the service confirms it.";

/** A named payment out has the same said by the service's evidence. */
const UNCHANGED = "No amount and no end in this result was changed by this note.";

/** "95 seconds later", "12 minutes later"; chains' clocks differ by some seconds. */
function later(seconds: number): string {
  if (seconds < 1) return "at about the same time";
  if (seconds === 1) return "1 second later";
  if (seconds < 120) return `${formatInt(seconds)} seconds later`;
  return `${formatInt(Math.round(seconds / 60))} minutes later`;
}

/** The trace that starts at the payment out, with the traced part of the payment in as the same
 * part of it. */
export function followRoute(m: PayoutMatchView): Route | null {
  const o = m.found;
  if (o.status !== "named") return null;
  const part = BigInt(m.traced) < BigInt(m.amount) ? o.traced : undefined;
  if (part !== undefined && BigInt(part) <= 0n) return null;
  if (o.chain === "bitcoin") {
    const share = part === undefined ? undefined : Number(part);
    if (share !== undefined && !Number.isSafeInteger(share)) return null;
    return { page: "trace", params: { txid: o.tx, to: o.recipient, direction: "forward", share, matched: true, run: true } };
  }
  const chain = o.chain;
  return {
    page: "atrace",
    chain,
    params: { chain, hash: o.tx, to: o.recipient, token: o.asset.contract ?? undefined, direction: "forward", share: part, matched: true, run: true },
  };
}

export function payoutMatchNotes(t: Trace): PayoutMatchNote[] {
  if (t.direction !== "forward") return [];
  return (t.source.view.payout_matches ?? []).flatMap((found): PayoutMatchNote[] => {
    const leads = found.leads.filter((i) => i < t.leads.length);
    if (leads.length === 0) return [];
    const s = found.service;
    const o = found.found;
    const paidIn = `${formatUnitsShort(found.amount, found.asset.decimals)} ${found.asset.symbol}`;
    // Where only the contract's code says the address is the service's, that is likely too (ADR-0127).
    const byCode = leads.some((i) => {
      const c = t.leads[i]!.claim;
      return c.kind === "inference" && c.heuristic === "account.deposit_code";
    });
    const into = `${paidIn} ${byCode ? "likely " : ""}went into ${s}, which swaps one coin for another`;
    const ask = `Only ${s}'s records say where it paid out. Give it the payment into it: ${found.deposit_tx}.`;
    const note = (short: string, cell: string, means: string[]): PayoutMatchNote => ({
      found,
      named: o.status === "named" ? o : null,
      short,
      cell,
      means,
      follow: followRoute(found),
      leads,
    });
    if (o.status === "too_soon") {
      return [
        note(
          `${into}. It may not have paid out yet: trace again after ${formatUtc(o.from)} to look for the payment out.`,
          `${s}: too soon to look for its payment out`,
          [ask, UNCHANGED],
        ),
      ];
    }
    if (o.status === "not_read") {
      return [
        note(
          `${into}. Which of its payments out was made for this one could not be told: ${o.reason}`,
          `${s}: its payments out could not all be read`,
          [ask, UNCHANGED],
        ),
      ];
    }
    if (o.status === "nothing") {
      return [
        note(
          `${into}. None of its payments out stands out as the one made for it.`,
          `${s}: no payment out stands out`,
          [
            `What was compared: where the payment in was large enough, ${s}'s payments out on Bitcoin, Ethereum and Tron around that time, by their worth and by how soon they followed. Several fit about as well, or none does. It may also have paid on another chain or in another coin.`,
            ask,
            UNCHANGED,
          ],
        ),
      ];
    }
    const where = CHAIN_NAMES[o.chain];
    const paid = `${formatUnitsShort(o.amount, o.asset.decimals)} ${o.asset.symbol}`;
    const reading = `possibly paid out as ${paid} on ${where}, ${later(o.after)}`;
    const claim = o.claim;
    const evidence = claim.kind === "inference" ? claim.evidence : [];
    return [
      note(
        `${into}. It was ${reading}, to ${shortId(o.recipient)} (inferred, ${o.percent}% likely): the amount, the time and ${s}'s fee fit.`,
        `${reading}, to ${shortId(o.recipient)} (inferred, ${o.percent}% likely)`,
        [
          `What the ledgers show: ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} went in on ${formatUtc(found.time)}, and ${s} paid ${formatUnits(o.amount, o.asset.decimals)} ${o.asset.symbol} on ${where} on ${formatUtc(o.time)}. That the second was paid for the first is worked out, not recorded.`,
          ...evidence.map((e) => `${e.charAt(0).toUpperCase()}${e.slice(1)}.`),
          `The ${o.percent}% is the chance that this is the right payment, by how well it fits against how many payments of that size ${s} makes anyway. It can be another customer's.`,
          `${ask} The payment out to ask about is ${o.tx}.`,
          ...(BigInt(found.traced) < BigInt(found.amount)
            ? [`This trace followed ${formatUnits(found.traced, found.asset.decimals)} of the ${formatUnits(found.amount, found.asset.decimals)} ${found.asset.symbol} paid in; "Follow it" follows the same part of the payment out.`]
            : []),
          `What was read for this note is not among the facts "Verify facts" checks. A trace that follows the payment out has its own check.`,
        ],
      ),
    ];
  });
}

/** The note at a lead's address, if any. */
export function payoutMatchAt(notes: PayoutMatchNote[], leadIndex: number): PayoutMatchNote | null {
  return notes.find((n) => n.leads.includes(leadIndex)) ?? null;
}
