// A look-alike address (ADR-0059): the two addresses with what they share set apart from what
// differs, the fact in one sentence, the reading marked as inferred and worded "possibly", and
// the movements and the rule behind it on click (ADR-0055).

import type { AccountChain, LookalikeView } from "../api/types";
import { LOOKALIKE_LIMITS, alikeParts, lookalikeFact, lookalikeMoves, lookalikeReading } from "../lib/lookalike";
import { href } from "../lib/route";
import { claimRule, reasons } from "../lib/rules";
import { Basis, Meter } from "./bits";
import { Term } from "./Term";
import { Why } from "./Why";

/** An address in full, the shared start and end strong and the differing middle plain. */
export function AlikeAddress({ chain, address, start, end }: { chain: AccountChain; address: string; start: number; end: number }) {
  const p = alikeParts(address, start, end);
  return (
    <a className="mono alike" href={href({ page: "aaddress", chain, address })} title={`Open ${address}`}>
      <span className="alike-lead">{p.lead}</span>
      <strong>{p.start}</strong>
      <span className="alike-middle">{p.middle}</span>
      <strong>{p.end}</strong>
    </a>
  );
}

export function LookalikeNotice({ chain, found, subject }: { chain: AccountChain; found: LookalikeView; subject?: string }) {
  const confidence = found.claim.kind === "fact" ? "certain" : found.claim.confidence;
  return (
    <section className="callout lookalike" aria-label="Look-alike address">
      <h3>
        <Term id="lookalike">Look-alike address</Term>
      </h3>
      <p>{lookalikeFact(found, subject)}</p>
      <dl className="alike-pair">
        <div>
          <dt>{found.like_is_wallet ? "The wallet" : "Earlier"}</dt>
          <dd>
            <AlikeAddress chain={chain} address={found.like} start={found.shared_start} end={found.shared_end} />
          </dd>
        </div>
        <div>
          <dt>Later</dt>
          <dd>
            <AlikeAddress chain={chain} address={found.address} start={found.shared_start} end={found.shared_end} />
          </dd>
        </div>
      </dl>
      <p className="lookalike-reading">
        <Basis claim={found.claim} term /> <Meter confidence={confidence} term /> {lookalikeReading(found)}
      </p>
      <details className="fold">
        <summary>The movements behind this, and what it does not show</summary>
        <ul className="evidence">
          {lookalikeMoves(found).map((m) => (
            <li key={m} style={{ overflowWrap: "anywhere" }}>
              {m}
            </li>
          ))}
        </ul>
        <p className="small">{LOOKALIKE_LIMITS}</p>
        <Why reasons={reasons(claimRule(found.claim))} />
      </details>
    </section>
  );
}
