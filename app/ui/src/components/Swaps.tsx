// A payment into a service that swaps coins across chains (ADR-0104, ADR-0125, ADR-0147, ADR-0180): one line under
// the service's row of the answer, and on click what its record says and what the other chain shows (ADR-0055,
// ADR-0167). "Continue on …" is with what to do now. The report prints the same words.

import { cellLine } from "../lib/shortAnswer";
import type { SwapNote } from "../lib/swaps";
import { UnderRow } from "./story/UnderRow";

export function SwapNotice({ note }: { note: SwapNote }) {
  return (
    <UnderRow
      className="swap-note"
      label={note.label ?? `Swapped through ${note.found.service}`}
      line={cellLine(note.cell)}
      warn={note.outs.some((o) => o.state === "differs") ? "The other chain does not show that payment." : undefined}
    >
      <p>{note.short}</p>
      <p className="small muted">Read from {note.basis}.</p>
      {note.outs.map((o) => (
        <p key={`${o.out.chain_name}:${o.out.tx ?? o.out.recipient}`} className={o.state === "differs" ? "warn" : undefined}>
          {o.text}
        </p>
      ))}
      {note.means.map((p) => (
        <p key={p}>{p}</p>
      ))}
    </UnderRow>
  );
}
