// Possibly a service's payout chain on the way (ADR-0098): what was seen, both readings and the rule, behind
// its one line under "Good to know" (ADR-0055, ADR-0167). The report prints the same words.

import type { PayoutChainNote } from "../lib/payoutChain";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { confidenceOf } from "../lib/shortAnswer";
import { Basis, Meter } from "./bits";
import { Why } from "./Why";

export function PayoutChainWords({ note }: { note: PayoutChainNote }) {
  const { claim, address } = note.found;
  return (
    <>
      <p>
        <Basis claim={claim} term /> <Meter confidence={confidenceOf(claim)} term />
      </p>
      <p>
        {note.short}{" "}
        <a href={href({ page: "address", address })} title={`Open ${address}`}>
          Open this address
        </a>
      </p>
      {note.means.map((p) => (
        <p key={p}>{p}</p>
      ))}
      <Why reasons={reasons(claimRule(claim))} />
    </>
  );
}
