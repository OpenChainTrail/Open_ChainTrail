// Who got the other coin of the swaps a trace ends at (`lib/swapPayees.ts`), as a part of "More about
// this answer": one line for each address, with the trace that goes on from there. A fact of the
// ledger; whose address it is, is not said.

import { SWAP_PAYEES_HEADING, SWAP_PAYEES_MEANS, type SwapPayeeNote } from "../lib/swapPayees";
import { href } from "../lib/route";
import { Id } from "./bits";

export function SwapPayeesPart({ notes, id }: { notes: SwapPayeeNote[]; id: string }) {
  return (
    <section className="story-more-part swap-payees" id={id} tabIndex={-1}>
      <h3>{SWAP_PAYEES_HEADING}</h3>
      <p className="small muted">{SWAP_PAYEES_MEANS}</p>
      <ul className="small">
        {notes.map((n) => (
          <li key={`${n.found.contract}:${n.found.address}:${n.found.asset.contract ?? ""}`}>
            {n.text}{" "}
            <a href={href(n.next)} title={`Trace what ${n.found.address} was paid`}>
              Follow it
            </a>
            <br />
            <Id value={n.found.address} />
          </li>
        ))}
      </ul>
    </section>
  );
}
