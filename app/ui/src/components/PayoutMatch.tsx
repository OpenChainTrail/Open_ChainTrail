// A payment into FixedFloat or SideShift and the payment out possibly made for it (ADR-0134): one
// line under the service's row, marked as inferred, the rest on click (ADR-0055, ADR-0167). The report prints the
// same words. The trace's own end keeps its name: this is said beside it, and nothing is followed
// before the person presses the button.

import { type PayoutMatchNote, MATCHED_START_TEXT, MATCHED_START_TITLE } from "../lib/payoutMatch";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { cellLine } from "../lib/shortAnswer";
import { UnderRow } from "./story/UnderRow";
import { Why } from "./Why";

export function FollowPayout({ note, className = "btn", label = "Follow it" }: { note: PayoutMatchNote; className?: string; label?: string }) {
  if (!note.follow || !note.paid) return null;
  return (
    <a className={`${className} follow-payout`} href={href(note.follow)} title={`A new trace from ${note.paid.tx} to ${note.paid.recipient}`}>
      {label}
    </a>
  );
}

/** Under the service's row of the answer. "Follow it" is with what to do now. */
export function PayoutMatchNotice({ note }: { note: PayoutMatchNote }) {
  const c = note.claim;
  return (
    <UnderRow className="payout-match" label={`Swapped through ${note.found.service}`} line={cellLine(note.cell)} claim={c}>
      <p>{note.short}</p>
      {note.means.map((p) => (
        <p key={p}>{p}</p>
      ))}
      {c && <Why reasons={reasons(claimRule(c))} />}
    </UnderRow>
  );
}

/** Said first on a trace "Follow it" started. */
export function MatchedStartBox() {
  return (
    <p className="callout look-past" role="note">
      <strong>{MATCHED_START_TITLE}</strong> {MATCHED_START_TEXT}
    </p>
  );
}
