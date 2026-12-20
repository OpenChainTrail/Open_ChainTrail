// The trace form folded to one editable line after a run (lib/formFold.ts says the words).

import type { ReactNode } from "react";
import { RETRACE_ASK, type FoldFacts, foldSummary, shownAgainNote } from "../lib/formFold";

export function FoldedForm({
  facts,
  onEdit,
  again,
  children,
}: {
  facts: FoldFacts;
  onEdit: () => void;
  /** Set when the result is shown from memory: when it was traced, and how to trace it again. */
  again?: { tracedAt: number; run: () => void } | null;
  /** A warning about what was traced, on a line of its own under the summary. */
  children?: ReactNode;
}) {
  const text = foldSummary(facts);
  return (
    <div className="trace-form trace-form-folded" role="group" aria-label="Trace settings">
      <button type="button" className="fold-line" onClick={onEdit} title="Change what is traced, the direction or the limits">
        <span className="fold-text">{text}</span>
        <span className="fold-edit">Edit</span>
      </button>
      {again && (
        <p className="shown-again small" role="note">
          {shownAgainNote(again.tracedAt)}{" "}
          <button type="button" className="btn subtle" onClick={again.run}>
            Trace again
          </button>
        </p>
      )}
      {children}
    </div>
  );
}

/** A trace link opened without a click here, its result not held: asked, never read unasked.
 * The form stays open under it, filled in from the link. */
export function RetraceAsk({ onRun }: { onRun: () => void }) {
  return (
    <div className="callout retrace-ask" role="status">
      <p>{RETRACE_ASK}</p>
      <div className="actions">
        <button type="button" className="btn primary" onClick={onRun}>
          Trace
        </button>
      </div>
    </div>
  );
}
