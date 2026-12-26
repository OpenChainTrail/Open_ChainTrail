// Possibly a deposit address, by who pays its fees (ADR-0150): short sentences marked as inferred; the
// loan, what the lender was seen doing, what to do and the rule on click (ADR-0055). The report prints
// the same words. The end keeps its own name: this is said beside it.

import type { FeePayerNote } from "../lib/feePayer";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { Basis, Id, Meter } from "./bits";
import { Why } from "./Why";

export function FeePayerNotice({ note }: { note: FeePayerNote }) {
  const { claim: c, address, lender, loan_tx } = note.found;
  return (
    <section className="callout busy-start fee-payer" aria-label={note.title}>
      <h3>
        {note.title}
        <span className="busy-start-basis">
          <Basis claim={c} term /> <Meter confidence={c.kind === "fact" ? "certain" : c.confidence} term />
        </span>
      </h3>
      <p className="busy-start-reading">
        {note.short}{" "}
        <a href={href({ page: "aaddress", chain: "tron", address })} title={`Open ${address}`}>
          Open this address
        </a>
      </p>
      <details className="fold">
        <summary>What was read, and what it does not say</summary>
        {note.means.map((p) => (
          <p key={p}>{p}</p>
        ))}
        <p>
          The lender: <Id value={lender} />
        </p>
        <p>
          The loan: <Id value={loan_tx} />
        </p>
        <Why reasons={reasons(claimRule(c))} />
      </details>
    </section>
  );
}
