// A look-alike address (ADR-0059): the reading in one short line, marked as inferred and worded
// "possibly", the two addresses with what they share set apart from what differs, and the
// movements and the rule behind it on click (ADR-0055). The report prints the long form.

import type { AccountChain, LookalikeView } from "../api/types";
import { shortId } from "../lib/format";
import { LOOKALIKE_LIMITS_SHORT, alikeParts, lookalikeReading, lookalikeRows, sharedShort } from "../lib/lookalike";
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

export function LookalikeNotice({ chain, found }: { chain: AccountChain; found: LookalikeView }) {
  const confidence = found.claim.kind === "fact" ? "certain" : found.claim.confidence;
  return (
    <section className="callout lookalike" aria-label="Look-alike address">
      <h3>
        <Term id="lookalike">Look-alike address</Term>
        <span className="lookalike-basis">
          <Basis claim={found.claim} term /> <Meter confidence={confidence} term />
        </span>
      </h3>
      <p className="lookalike-reading">{lookalikeReading(found)}</p>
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
      <p className="small alike-shared">{sharedShort(found)}.</p>
      <details className="fold">
        <summary>Details</summary>
        <dl className="alike-rows">
          {lookalikeRows(found).map((r) => (
            <div key={r.label}>
              <dt>{r.label}</dt>
              <dd>
                {r.text}
                {r.tx && (
                  <>
                    {" · "}
                    <a className="mono" href={href({ page: "atx", chain, hash: r.tx })} title={`Open transaction ${r.tx}`}>
                      {shortId(r.tx)}
                    </a>
                  </>
                )}
              </dd>
            </div>
          ))}
        </dl>
        <p className="small">{LOOKALIKE_LIMITS_SHORT}</p>
        <Why reasons={reasons(claimRule(found.claim))} />
      </details>
    </section>
  );
}
