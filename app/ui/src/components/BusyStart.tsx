// The start of the trace is itself a busy wallet (ADR-0066): the answer a victim needs first,
// in one sentence marked as inferred; what it means for the amounts and what to report, the
// evidence and the rule on click (ADR-0055; ADR-0089: one sentence on screen before the
// answer). The report prints the same words.

import type { ReactNode } from "react";
import type { AccountChain } from "../api/types";
import type { BusyStartNote } from "../lib/busyStart";
import { shortId } from "../lib/format";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { Basis, Meter } from "./bits";
import { Why } from "./Why";

/** The busy wallet at the start, above the answer. `action`: the button that copies what to report. */
export function BusyStartNotice({ chain, note, action }: { chain: AccountChain; note: BusyStartNote; action?: ReactNode }) {
  const c = note.found.claim;
  const confidence = c.kind === "fact" ? "certain" : c.confidence;
  return (
    <section className="callout busy-start" aria-label="The address paid is a busy wallet">
      <h3>
        The address paid is a busy wallet
        <span className="busy-start-basis">
          <Basis claim={c} term /> <Meter confidence={confidence} term />
        </span>
      </h3>
      <p className="busy-start-reading">
        {note.short}{" "}
        <a className="mono" href={href({ page: "aaddress", chain, address: note.found.address })} title={`Open ${note.found.address}`}>
          {shortId(note.found.address)}
        </a>
      </p>
      {action && <div className="actions">{action}</div>}
      <Why reasons={reasons(claimRule(c))} />
    </section>
  );
}
