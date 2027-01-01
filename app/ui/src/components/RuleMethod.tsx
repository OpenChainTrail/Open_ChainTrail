// A rule in the glossary: its name, how it decides and what it does not establish, as the engine's own list has them.

import { useAdvanced } from "../lib/level";
import { type Rule, sectionText } from "../lib/rules";
import { Tested } from "./Tested";

/** A rule's heading: its name and where its method is written down; in Advanced view its id, as files have it. */
export function RuleHeading({ rule, as: H = "h4" }: { rule: Rule; as?: "h3" | "h4" }) {
  const advanced = useAdvanced();
  return (
    <H>
      {rule.name}{" "}
      <span className="muted small">
        · method: {sectionText(rule)}
        {advanced && (
          <>
            {" "}
            · rule id <code className="rule-id">{rule.id}</code>
          </>
        )}
      </span>
    </H>
  );
}

/** How a rule decides and what it does not establish, as the engine's list has them. */
export function RuleMethod({ rule }: { rule: Rule }) {
  return (
    <>
      <p className="why-label">How it decides</p>
      <ul className="evidence">
        {rule.thresholds.map((s, i) => (
          <li key={i}>{s}</li>
        ))}
      </ul>
      <p className="why-label">What it does not establish</p>
      <p>{rule.limits}</p>
      <Tested rule={rule} />
    </>
  );
}
