// An address named by a key in its script (ADR-0132), on its own page: one line marked as inferred
// with its level; what it rests on and the rule open in place.

import type { KeyNameView } from "../api/types";
import { keyNameWords } from "../lib/keyName";
import { reasons, ruleById } from "../lib/rules";
import { CategoryTag, Meter } from "./bits";
import { Why } from "./Why";

export function KeyNameNote({ found }: { found: KeyNameView }) {
  const w = keyNameWords(found);
  return (
    <section className="key-name" aria-label={w.title} style={{ display: "grid", gap: 4, padding: "8px 0" }}>
      <div className="lead-meta" style={{ color: "var(--ink)", fontSize: "var(--text-m)" }}>
        <strong>{w.title}</strong>
        <CategoryTag category={found.category} />
        <Meter confidence={found.confidence} />
        <span className="basis inference">Inferred</span>
      </div>
      <p className="small">{w.short}</p>
      <details className="fold">
        <summary>What this rests on, and what it means</summary>
        {w.more.map((p) => (
          <p key={p} className="small" style={{ overflowWrap: "anywhere" }}>
            {p}
          </p>
        ))}
        <Why reasons={reasons(ruleById(found.rule))} />
      </details>
    </section>
  );
}
