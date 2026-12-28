// A payment into a service that swaps coins across chains (ADR-0104, ADR-0125, ADR-0147): one sentence, each payment
// out with what the other chain shows and "Continue on …", the rest on click (ADR-0055). The
// report prints the same words. The trace's own end keeps its name: this is said beside it.

import { BRIDGERS } from "../lib/bridgers";
import type { SwapNote } from "../lib/swaps";
import { href } from "../lib/route";

export function SwapNotice({ note, first = false }: { note: SwapNote; /** Going on there is the page's main button. */ first?: boolean }) {
  const main = first ? note.outs.find((o) => o.next) : undefined;
  return (
    <section className="callout busy-start swap-note" aria-label={`Swapped through ${note.found.service}`}>
      <h3>
        Swapped through {note.found.service}
        <span className="busy-start-basis">{note.basis}</span>
      </h3>
      <p className="busy-start-reading">{note.short}</p>
      {note.outs.some((o) => o.next) && (
        <p className="swap-next">
          {note.outs.map(
            (o) =>
              o.next && (
                <a key={`${o.out.chain_name}:${o.out.tx ?? o.out.recipient}`} className={o === main ? "btn primary" : "btn"} href={href(o.next.route)} title={`A new trace from ${o.out.tx} to ${o.out.recipient}`}>
                  {o.next.label}
                </a>
              ),
          )}
        </p>
      )}
      <details className="fold">
        <summary>What the {note.found.service === BRIDGERS ? "note" : "record"} says, and what was checked</summary>
        {note.outs.map((o) => (
          <p key={`${o.out.chain_name}:${o.out.tx ?? o.out.recipient}`} className={o.state === "differs" ? "warn" : undefined}>
            {o.text}
          </p>
        ))}
        {note.means.map((p) => (
          <p key={p}>{p}</p>
        ))}
      </details>
    </section>
  );
}
