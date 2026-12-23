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

/** `folded`: the Story said it in the answer's first sentence (`busyHeadline`); the whole note is a
 * part of its "More about this answer" fold. `action`: the button that copies what to report. */
export function BusyStartNotice({ chain, note, folded, action }: { chain: AccountChain; note: BusyStartNote; folded?: boolean; action?: ReactNode }) {
  const c = note.found.claim;
  const confidence = c.kind === "fact" ? "certain" : c.confidence;
  if (folded)
    return (
      <section className="story-more-part busy-start-fold">
        <h3>About the busy wallet</h3>
        <p>
          <Basis claim={c} term /> <Meter confidence={confidence} term />
        </p>
        <p>
          {note.short}{" "}
          <a className="mono" href={href({ page: "aaddress", chain, address: note.found.address })} title={`Open ${note.found.address}`}>
            {shortId(note.found.address)}
          </a>
        </p>
        <p>{note.means}</p>
        {c.kind === "inference" && (
          <ul className="small">
            {c.evidence.map((e) => (
              <li key={e}>{e}</li>
            ))}
          </ul>
        )}
        <p className="small">No label names this address here. That it behaves like a service is read from its activity alone and says nothing about who owns it.</p>
        <Why reasons={reasons(claimRule(c))} />
      </section>
    );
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
      <details className="fold">
        <summary>What this means, and why the app says it</summary>
        <p>{note.means}</p>
        {c.kind === "inference" && (
          <ul className="small">
            {c.evidence.map((e) => (
              <li key={e}>{e}</li>
            ))}
          </ul>
        )}
        <p className="small">No label names this address here. That it behaves like a service is read from its activity alone and says nothing about who owns it.</p>
        <Why reasons={reasons(claimRule(c))} />
      </details>
    </section>
  );
}
