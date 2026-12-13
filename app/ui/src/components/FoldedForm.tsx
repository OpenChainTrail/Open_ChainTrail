// The trace form folded to one editable line after a run (lib/formFold.ts says the words).

import { type FoldFacts, foldSummary } from "../lib/formFold";

export function FoldedForm({ facts, onEdit }: { facts: FoldFacts; onEdit: () => void }) {
  const text = foldSummary(facts);
  return (
    <div className="trace-form trace-form-folded" role="group" aria-label="Trace settings">
      <button type="button" className="fold-line" onClick={onEdit} title="Change what is traced, the direction or the limits">
        <span className="fold-text">{text}</span>
        <span className="fold-edit">Edit</span>
      </button>
    </div>
  );
}
