// Look-alike addresses (address poisoning), ADR-0059 and TRACING.md §4.6: the words for what
// the service found. The shared characters and the movements are facts; "possibly address
// poisoning" is the engine's inference (address.lookalike, always low) and every sentence that
// states it says "possibly". Nothing here may say the user was tricked, or that no look-alike
// exists when none is shown.

import type { AccountChain, LookalikeSeenView, LookalikeView } from "../api/types";
import { formatUnits, formatUtc } from "./format";

/** An address cut where the comparison cuts it: what every address starts with, the shared
 * start, the part that differs and the shared end. */
export interface AlikeParts {
  lead: string;
  start: string;
  middle: string;
  end: string;
}

/** The part every address of the chain starts with, which is not compared. */
export function addressLead(address: string): string {
  return /^0x/i.test(address) ? address.slice(0, 2) : address.startsWith("T") ? "T" : "";
}

export function alikeParts(address: string, sharedStart: number, sharedEnd: number): AlikeParts {
  const lead = addressLead(address);
  const body = address.slice(lead.length);
  const s = Math.max(0, Math.min(sharedStart, body.length));
  const e = Math.max(0, Math.min(sharedEnd, body.length - s));
  return { lead, start: body.slice(0, s), middle: body.slice(s, body.length - e), end: body.slice(body.length - e) };
}

/** "the same first 4 and last 6 characters"; "the same last 4 characters" when no start is shared. */
export function sharedText(l: Pick<LookalikeView, "shared_start" | "shared_end">): string {
  if (l.shared_start === 0) return `the same last ${l.shared_end} characters`;
  return `the same first ${l.shared_start === 1 ? "character" : l.shared_start} and last ${l.shared_end} characters`;
}

/** The fact, in one sentence. `subject` names the later address ("The address this trace starts at"). */
export function lookalikeFact(l: LookalikeView, subject = "This address"): string {
  const lead = addressLead(l.address);
  const after = lead ? ` (after “${lead}”)` : "";
  return l.like_is_wallet
    ? `${subject} has ${sharedText(l)}${after} as the wallet it appears with.`
    : `${subject} has ${sharedText(l)}${after} as another address the same wallet dealt with earlier.`;
}

/** The inference, always worded "possibly". */
export function lookalikeReading(l: LookalikeView): string {
  return l.like_is_wallet
    ? "Possibly address poisoning: it may be a copy of the wallet’s own address, made to be picked by mistake."
    : "Possibly address poisoning: it may be a copy made to be mistaken for the earlier address, so a payment to it may have been meant for the earlier one.";
}

function seenText(s: LookalikeSeenView, wallet: string, other: string): string {
  const amount = `${formatUnits(s.amount, s.asset.decimals)} ${s.asset.symbol}`;
  return s.incoming
    ? `${formatUtc(s.time)}: ${other} sent ${wallet} ${amount} (transaction ${s.tx_hash})`
    : `${formatUtc(s.time)}: a transfer of ${amount} from ${wallet} to ${other} (transaction ${s.tx_hash})`;
}

/** The movements behind it, as read from the chain: one line each. */
export function lookalikeMoves(l: LookalikeView): string[] {
  const out: string[] = [];
  if (l.like_first_seen) out.push(`First movement with the earlier address. ${seenText(l.like_first_seen, l.wallet, l.like)}`);
  out.push(`First movement with the later address. ${seenText(l.first_seen, l.wallet, l.address)}`);
  if (l.paid > 0 && l.first_paid) {
    out.push(
      `${l.paid === 1 ? "One transfer" : `${l.paid} transfers`} from the wallet to the later address among the movements read${
        l.first_paid.tx_hash === l.first_seen.tx_hash ? "" : `, the first: ${seenText(l.first_paid, l.wallet, l.address)}`
      }`,
    );
  } else out.push("No transfer from the wallet to the later address among the movements read.");
  return out;
}

/** What it does not establish, said wherever the reading is. */
export const LOOKALIKE_LIMITS =
  "Not established: which of the two is the copy, who made it, or that any payment was a mistake. One owner can hold two similar addresses, and “earlier” is the order among the movements that were read, not in the wallet’s whole history.";

/** The lines a report prints for a trace's look-alike (its start), facts first. */
export function lookalikeReportLines(l: LookalikeView): { fact: string; addresses: { label: string; value: string }[]; reading: string; moves: string[]; limits: string } {
  return {
    fact: lookalikeFact(l, "The address this trace starts at"),
    addresses: [
      { label: "Starts at (the later address)", value: l.address },
      { label: l.like_is_wallet ? "Looks like (the paying wallet itself)" : "Looks like (the earlier address)", value: l.like },
      { label: "Wallet whose movements were compared", value: l.wallet },
    ],
    reading: `Inferred, low confidence. ${lookalikeReading(l)}`,
    moves: lookalikeMoves(l),
    limits: LOOKALIKE_LIMITS,
  };
}

/** Counterparties of an address page that are part of a pair: the address and what to say on its row. */
export function lookalikeMarks(found: LookalikeView[] | null | undefined): Map<string, string> {
  const marks = new Map<string, string>();
  for (const l of found ?? []) {
    marks.set(l.address, l.like_is_wallet ? "Looks like this address itself" : `Looks like ${l.like}`);
    if (!l.like_is_wallet && !marks.has(l.like)) marks.set(l.like, `Looks like ${l.address}`);
  }
  return marks;
}

export type { AccountChain };
