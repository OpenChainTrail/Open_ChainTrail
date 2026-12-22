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

/** The inference, always worded "possibly": the short form a screen shows. */
export function lookalikeReading(l: LookalikeView): string {
  return l.like_is_wallet
    ? "Possibly a copy of the wallet’s own address (address poisoning)."
    : "Possibly a copy of an address this wallet used earlier (address poisoning).";
}

/** What the two addresses share, as a few words: "First 4 and last 7 characters match". */
export function sharedShort(l: Pick<LookalikeView, "shared_start" | "shared_end">): string {
  if (l.shared_start === 0) return `Last ${l.shared_end} characters match`;
  return `First ${l.shared_start === 1 ? "character" : l.shared_start} and last ${l.shared_end} characters match`;
}

/** One movement as a table row: when, how much, and the transaction. */
export interface AlikeRow {
  label: string;
  /** "2024-11-30 19:53 UTC · 1,500.00 USDT", or what there is to say when there is no movement. */
  text: string;
  tx: string | null;
}

/** The movements behind it as rows (the screen's form of [`lookalikeMoves`]). */
export function lookalikeRows(l: LookalikeView): AlikeRow[] {
  const row = (label: string, s: LookalikeSeenView): AlikeRow => ({
    label,
    text: `${formatUtc(s.time)} · ${formatUnits(s.amount, s.asset.decimals)} ${s.asset.symbol} ${s.incoming ? "received" : "sent"}`,
    tx: s.tx_hash,
  });
  const out: AlikeRow[] = [];
  if (l.like_first_seen) out.push(row("Earlier address, first seen", l.like_first_seen));
  out.push(row("Later address, first seen", l.first_seen));
  if (l.paid > 0 && l.first_paid) {
    const paid = `${l.paid === 1 ? "1 transfer" : `${l.paid} transfers`}`;
    out.push(
      l.first_paid.tx_hash === l.first_seen.tx_hash
        ? { label: "Paid to the later address", text: paid, tx: null }
        : { ...row("Paid to the later address", l.first_paid), text: `${paid}, first ${formatUtc(l.first_paid.time)}` },
    );
  } else out.push({ label: "Paid to the later address", text: "Nothing, among the movements read", tx: null });
  return out;
}

/** What it does not establish, in a line (the report prints [`LOOKALIKE_LIMITS`] in full). */
export const LOOKALIKE_LIMITS_SHORT = "Not shown: which one is the copy, who made it, or that a payment was a mistake.";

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
      { label: "Starts at (the later one)", value: l.address },
      { label: l.like_is_wallet ? "Looks like (the paying wallet itself)" : "Looks like (the earlier)", value: l.like },
      { label: "Wallet compared", value: l.wallet },
    ],
    reading: `Inferred, low confidence. ${lookalikeReading(l)}`,
    moves: lookalikeMoves(l),
    limits: LOOKALIKE_LIMITS,
  };
}

/** Counterparties of an address page that are part of a pair: the tag of the later address, which
 * looks like the earlier one, and of that earlier one, which nothing says is false. */
export function lookalikeMarks(found: LookalikeView[] | null | undefined): Map<string, { tag: string; title: string }> {
  const marks = new Map<string, { tag: string; title: string }>();
  for (const l of found ?? []) {
    marks.set(l.address, { tag: "look-alike", title: l.like_is_wallet ? "Looks like this address itself" : `Looks like ${l.like}` });
    if (!l.like_is_wallet && !marks.has(l.like)) marks.set(l.like, { tag: "came first", title: `The earlier address; ${l.address} looks like it` });
  }
  return marks;
}

export type { AccountChain };
