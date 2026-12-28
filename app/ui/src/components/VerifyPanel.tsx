import { type ReactNode, useState } from "react";
import type { Verification } from "../api/types";
import { SEVERITY_NAMES, VERIFICATION_GUIDE, findingGroups, keysAskedFor, notRemadeText, tallies, verdict, whenAndWhere } from "../lib/verification";
import { Term } from "./Term";
import { KeySetup } from "./KeySetup";

/** Findings shown before "Show all". */
const SHOW = 12;

/** The outcome of "Verify facts" on a trace: the verdict first, then what was checked, the
 * gaps and every finding. `name`: the name the answer rests on, which no check of facts covers. */
export function VerifyPanel({ v, folded = false, name = null }: { v: Verification; folded?: boolean; name?: string | null }) {
  const [all, setAll] = useState(false);
  const d = verdict(v);
  // A wrong fact is always shown by itself; the rest is said by reason first.
  const wrong = v.findings.filter((f) => f.severity === "mismatch");
  const others = v.findings.filter((f) => f.severity !== "mismatch");
  const groups = findingGroups(v);
  const shown = all ? others : others.slice(0, SHOW);
  const keys = keysAskedFor(v);
  const tucked = folded && d.kind !== "wrong" && d.kind !== "differs";
  return (
    <section className={`verify-panel verify-${d.kind}`} aria-label="Verification of the facts">
      <h3>{d.title}</h3>
      {/* As a bar under the Story the verdict is its title and one line to open: its sentence
          too is behind that line, or the bar covers the answer's bars.
          A wrong or differing fact is never folded. */}
      {!tucked && <p className="small">{d.text}</p>}
      {name && ["passed", "answer", "payment"].includes(d.kind) && <p className="small verify-name">{name}</p>}
      <Rest folded={tucked}>
      {tucked && <p className="small">{d.text}</p>}
      <dl className="verify-tallies small">
        {tallies(v).map((t) => (
          <div key={t.label}>
            <dt>{t.label}</dt>
            <dd>{t.text}</dd>
          </div>
        ))}
      </dl>
      {notRemadeText(v) && <p className="small">{notRemadeText(v)}</p>}
      {(v.notes ?? []).map((n) => (
        <p key={n} className="small error-text" role="status">
          {n}
        </p>
      ))}
      {v.gaps.length > 0 && (
        <div className="small">
          <strong>Not checked yet:</strong>
          <ul className="evidence">
            {v.gaps.map((g) => (
              <li key={g}>{g}</li>
            ))}
          </ul>
          {keys.map((k) => (
            // The key set up in place (ADR-0042); then Verify facts again.
            <details key={k} className="key-setup-offer">
              <summary>Add your free {k} key now, to check what the list above says needs it</summary>
              <KeySetup which={k === "Infura" ? "infura" : "alchemy"} title={`Set up the ${k} key`} forCheck />
            </details>
          ))}
        </div>
      )}
      {wrong.length > 0 && (
        <div className="small">
          <strong>Wrong ({wrong.length}):</strong>
          <ul className="verify-findings">
            {wrong.map((f, i) => (
              <li key={`${f.subject}-${i}`} className={`finding-${f.severity}`}>
                <span className="finding-kind">{SEVERITY_NAMES[f.severity]}</span> <span className="mono">{f.subject}</span>: {f.detail}
              </li>
            ))}
          </ul>
        </div>
      )}
      {others.length > 0 && (
        <div className="small">
          {/* What was not verified, by reason: one line for many findings that say the same. */}
          <strong>
            {others.length === 1 ? "One finding" : `${others.length} findings`} that {others.length === 1 ? "is" : "are"} not a wrong fact, by reason:
          </strong>
          <ul className="verify-findings verify-groups">
            {groups.map((g) => (
              <li key={`${g.severity} ${g.reason}`} className={`finding-${g.severity}`}>
                <span className="finding-kind">{SEVERITY_NAMES[g.severity]}</span> {g.count > 1 ? `${g.count} times: ` : ""}
                {g.reason}
              </li>
            ))}
          </ul>
          <details className="fold" onToggle={(e) => !e.currentTarget.open && setAll(false)}>
            <summary>Each one, with its transaction or address ({others.length})</summary>
            <ul className="verify-findings">
              {shown.map((f, i) => (
                <li key={`${f.subject}-${i}`} className={`finding-${f.severity}`}>
                  <span className="finding-kind">{SEVERITY_NAMES[f.severity]}</span> <span className="mono">{f.subject}</span>: {f.detail}
                </li>
              ))}
            </ul>
            {others.length > SHOW && (
              <button type="button" className="btn small" onClick={() => setAll(!all)}>
                {all ? "Show fewer" : `Show all ${others.length}`}
              </button>
            )}
          </details>
        </div>
      )}
      <p className="muted small">{whenAndWhere(v)}</p>
      <details className="small">
        <summary>What the words mean</summary>
        <p>{VERIFICATION_GUIDE}</p>
        <p>
          <Term id="verification">Verification</Term> covers the on-chain facts the trace read. It does not raise the{" "}
          <Term id="confidence">confidence</Term> of anything inferred or taken from a label.
        </p>
      </details>
      </Rest>
    </section>
  );
}

/** What was checked, the gaps and the findings: in the bar under the Story they open on a press,
 * so the verdict does not take the Story's room; facts found wrong are never folded. */
function Rest({ folded, children }: { folded: boolean; children: ReactNode }) {
  if (!folded) return <>{children}</>;
  return (
    <details className="fold verify-rest">
      <summary>What was checked, and what was not</summary>
      {children}
    </details>
  );
}
