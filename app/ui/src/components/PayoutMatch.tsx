// A payment into FixedFloat or SideShift and the payment out possibly made for it (ADR-0134): one
// sentence marked as inferred, "Follow it", the rest on click (ADR-0055). The report prints the
// same words. The trace's own end keeps its name: this is said beside it, and nothing is followed
// before the person presses the button.

import { type PayoutMatchNote, MATCHED_START_TEXT, MATCHED_START_TITLE } from "../lib/payoutMatch";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { Basis, Meter } from "./bits";
import { Why } from "./Why";

export function FollowPayout({ note }: { note: PayoutMatchNote }) {
  if (!note.follow || !note.named) return null;
  return (
    <a className="btn follow-payout" href={href(note.follow)} title={`A new trace from ${note.named.tx} to ${note.named.recipient}`}>
      Follow it
    </a>
  );
}

export function PayoutMatchNotice({ note }: { note: PayoutMatchNote }) {
  const c = note.named?.claim;
  return (
    <section className="callout busy-start swap-note payout-match" aria-label={`Swapped through ${note.found.service}`}>
      <h3>
        {note.named ? `Possibly paid out by ${note.found.service}` : `Swapped through ${note.found.service}`}
        {c && (
          <span className="busy-start-basis">
            <Basis claim={c} term /> <Meter confidence={c.kind === "fact" ? "certain" : c.confidence} term />
          </span>
        )}
      </h3>
      <p className="busy-start-reading">{note.short}</p>
      {note.follow && (
        <p className="swap-next">
          <FollowPayout note={note} />
        </p>
      )}
      <details className="fold">
        <summary>{note.named ? "What fits, and what it does not show" : "What to ask"}</summary>
        {note.means.map((p) => (
          <p key={p}>{p}</p>
        ))}
        {c && <Why reasons={reasons(claimRule(c))} />}
      </details>
    </section>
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
