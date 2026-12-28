// Possibly an address at a named exchange (ADR-0100): one line under the end's row, marked as inferred; what
// was read, both readings, what to do and the rule on click (ADR-0055, ADR-0167). The report prints the same
// words. The end keeps its own name: this is said beside it.

import type { PaysIntoNote } from "../lib/paysInto";
import type { Chain } from "../api/types";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { cellLine } from "../lib/shortAnswer";
import { UnderRow } from "./story/UnderRow";
import { Why } from "./Why";

export function PaysIntoNotice({ note, chain }: { note: PaysIntoNote; chain: Chain }) {
  const { claim, address, entity } = note.found;
  return (
    <UnderRow className="pays-into" label={`Possibly an address at ${entity}`} line={cellLine(note.cell)} claim={claim}>
      <p>
        {note.short}{" "}
        <a href={chain === "bitcoin" ? href({ page: "address", address }) : href({ page: "aaddress", chain, address })} title={`Open ${address}`}>
          Open this address
        </a>
      </p>
      {note.means.map((p) => (
        <p key={p}>{p}</p>
      ))}
      <Why reasons={reasons(claimRule(claim))} />
    </UnderRow>
  );
}
