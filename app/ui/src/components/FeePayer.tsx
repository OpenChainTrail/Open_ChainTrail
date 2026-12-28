// Possibly a deposit address, by who pays its fees (ADR-0150): one line under the end's row, marked as
// inferred; the loan, what the lender was seen doing, what to do and the rule on click (ADR-0055, ADR-0167).
// The report prints the same words. The end keeps its own name: this is said beside it.

import type { FeePayerNote } from "../lib/feePayer";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { Id } from "./bits";
import { UnderRow } from "./story/UnderRow";
import { Why } from "./Why";

export function FeePayerNotice({ note }: { note: FeePayerNote }) {
  const { claim, address, lender, loan_tx } = note.found;
  return (
    <UnderRow className="fee-payer" label={note.title} line={note.title} claim={claim}>
      <p>
        {note.short}{" "}
        <a href={href({ page: "aaddress", chain: "tron", address })} title={`Open ${address}`}>
          Open this address
        </a>
      </p>
      {note.means.map((p) => (
        <p key={p}>{p}</p>
      ))}
      <p>
        The lender: <Id value={lender} />
      </p>
      <p>
        The loan: <Id value={loan_tx} />
      </p>
      <Why reasons={reasons(claimRule(claim))} />
    </UnderRow>
  );
}
