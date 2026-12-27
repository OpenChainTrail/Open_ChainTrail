// Who got the other coin of the swaps a trace ends at (`lib/swapPayees.ts`): one line for each address,
// with the trace that goes on from there. A fact of the ledger; whose address it is, is not said.

import { SWAP_PAYEES_HEADING, SWAP_PAYEES_MEANS, type SwapPayeeNote } from "../lib/swapPayees";
import { href } from "../lib/route";
import { Id } from "./bits";

export function SwapPayeesNotice({ notes }: { notes: SwapPayeeNote[] }) {
  if (notes.length === 0) return null;
  return (
    <section className="callout busy-start swap-payees" aria-label={SWAP_PAYEES_HEADING}>
      <h3>{SWAP_PAYEES_HEADING}</h3>
      {notes.map((n) => (
        <p className="busy-start-reading" key={`${n.found.contract}:${n.found.address}:${n.found.asset.contract ?? ""}`}>
          {n.text}{" "}
          <a href={href(n.next)} title={`Trace what ${n.found.address} was paid`}>
            Follow it
          </a>
        </p>
      ))}
      <details className="fold">
        <summary>What was read, and the addresses</summary>
        <p>{SWAP_PAYEES_MEANS}</p>
        {notes.map((n) => (
          <p key={n.found.address}>
            <Id value={n.found.address} />
          </p>
        ))}
      </details>
    </section>
  );
}
