// A contract made with the code of a service's deposit contracts (ADR-0127), on its address page:
// one line marked as inferred with its level; what was counted and the rule open in place.

import type { AccountChain, DepositCodeView } from "../api/types";
import { depositCodeWords } from "../lib/depositCode";
import { shortCaution } from "../lib/labelBasis";
import { href } from "../lib/route";
import { CategoryTag, Id, Meter } from "./bits";

export function DepositCodeNote({ chain, found }: { chain: AccountChain; found: DepositCodeView }) {
  const w = depositCodeWords(found);
  return (
    <section className="deposit-code" aria-label={w.title} style={{ display: "grid", gap: 4, padding: "8px 0" }}>
      <div className="lead-meta" style={{ color: "var(--ink)", fontSize: "var(--text-m)" }}>
        <strong>{w.title}</strong>
        {found.label && <CategoryTag category={found.label.category} />}
        <Meter confidence={found.confidence} />
        <span className="basis inference">Inferred</span>
      </div>
      <p className="small">{w.short}</p>
      <details className="fold">
        <summary>What was counted, and what it means</summary>
        {w.more.map((p) => (
          <p key={p} className="small">
            {p}
          </p>
        ))}
        <p className="small">
          The wallet they pay: <Id value={found.pays} href={href({ page: "aaddress", chain, address: found.pays })} copy />
          {found.label && `, labelled ${found.label.entity}`}
        </p>
        {found.label?.caution && (
          <p className="caution-line" role="note">
            {shortCaution(found.label.caution)}
          </p>
        )}
      </details>
    </section>
  );
}
