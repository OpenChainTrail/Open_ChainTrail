// Possibly a service's payout chain on the way (ADR-0098): one sentence under the Story's
// answer, marked as inferred; what was seen, both readings and the rule on click (ADR-0055).
// The report prints the same words.

import type { PayoutChainNote } from "../lib/payoutChain";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { Basis, Meter } from "./bits";
import { Why } from "./Why";

export function PayoutChainNotice({ note }: { note: PayoutChainNote }) {
  const c = note.found.claim;
  const confidence = c.kind === "fact" ? "certain" : c.confidence;
  return (
    <section className="callout busy-start payout-chain" aria-label="Possibly a service's payout chain">
      <h3>
        Possibly a service on the way
        <span className="busy-start-basis">
          <Basis claim={c} term /> <Meter confidence={confidence} term />
        </span>
      </h3>
      <p className="busy-start-reading">
        {note.short}{" "}
        <a href={href({ page: "address", address: note.found.address })} title={`Open ${note.found.address}`}>
          Open this address
        </a>
      </p>
      <details className="fold">
        <summary>What was seen, and what it means for the ends</summary>
        {note.means.map((p) => (
          <p key={p}>{p}</p>
        ))}
        <Why reasons={reasons(claimRule(c))} />
      </details>
    </section>
  );
}
