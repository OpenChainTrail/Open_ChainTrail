// Possibly an address at a named exchange (ADR-0100): one sentence marked as inferred; what was
// read, both readings, what to do and the rule on click (ADR-0055). The report prints the same
// words. The end keeps its own name: this is said beside it.

import type { PaysIntoNote } from "../lib/paysInto";
import type { Chain } from "../api/types";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { Basis, Meter } from "./bits";
import { Why } from "./Why";

export function PaysIntoNotice({ note, chain }: { note: PaysIntoNote; chain: Chain }) {
  const c = note.found.claim;
  const confidence = c.kind === "fact" ? "certain" : c.confidence;
  return (
    <section className="callout busy-start pays-into" aria-label={`Possibly an address at ${note.found.entity}`}>
      <h3>
        Possibly at {note.found.entity}
        <span className="busy-start-basis">
          <Basis claim={c} term /> <Meter confidence={confidence} term />
        </span>
      </h3>
      <p className="busy-start-reading">
        {note.short}{" "}
        <a href={chain === "bitcoin" ? href({ page: "address", address: note.found.address }) : href({ page: "aaddress", chain, address: note.found.address })} title={`Open ${note.found.address}`}>
          Open this address
        </a>
      </p>
      <details className="fold">
        <summary>What was read, and the other reading</summary>
        {note.means.map((p) => (
          <p key={p}>{p}</p>
        ))}
        <Why reasons={reasons(claimRule(c))} />
      </details>
    </section>
  );
}
