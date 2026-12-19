// "What you can do now" at an end of the trace (words from lib/nextSteps.ts), shown in the
// Story and in the lead details; the "Look one step past the sweep" button; what that short
// trace found; and the backward summary of main sources and pass-throughs.

import { useState } from "react";
import type { MLead, MNode, Trace } from "../lib/model";
import { type BackwardSummary, lookPastResult, nextSteps } from "../lib/nextSteps";
import { type Route, href, parseRoute } from "../lib/route";
import { nextTrace } from "./DetailsPanel";

/** The short trace one step past a sweep: from the deposit into the service, two hops (the
 * sweep, then where the swept funds went), marked so its story says what it found. */
const LOOK_PAST_HOPS = 2;

export function lookPastRoute(t: Trace, node: MNode | undefined, lead: MLead): Route | null {
  if (!node || !nextSteps(t, lead).lookPast) return null;
  const next = nextTrace(t, node, lead);
  if (!next) return null;
  const r = next.route;
  if (r.page === "trace" && r.params) return { ...r, params: { ...r.params, maxHops: LOOK_PAST_HOPS, look: true } };
  if (r.page === "atrace" && r.params) return { ...r, params: { ...r.params, maxHops: LOOK_PAST_HOPS, look: true } };
  return null;
}

/** What the button does: the tooltip, and the short line under the button in the Story. */
export const LOOK_PAST_HINT =
  "A short new trace from the deposit: the service's sweep and one step after it. It may reach an address labelled as an exchange; a lead, never proof.";
export const LOOK_PAST_SHORT = "A short check of where this service sent the funds next. It may reach a labelled exchange.";

/** `lookShown`: the page already shows the "Look one step past the sweep" button beside this block. */
export function NextStepsBlock({
  trace,
  lead,
  node,
  lookShown,
}: {
  trace: Trace;
  lead: MLead;
  node: MNode | undefined;
  lookShown?: boolean;
}) {
  const n = nextSteps(trace, lead);
  const look = lookShown ? null : lookPastRoute(trace, node, lead);
  const [copied, setCopied] = useState(false);
  const copy = () => {
    const text = [...n.steps, "", ...n.give.map((d) => `${d.label}: ${d.value}`)].join("\n");
    navigator.clipboard?.writeText(text).then(
      () => setCopied(true),
      () => setCopied(false),
    );
  };
  return (
    <section className="next-steps" aria-label="What you can do now">
      <h3>What you can do now</h3>
      {n.busyNote && <p className="small">{n.busyNote}</p>}
      <ol>
        {n.steps.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ol>
      {n.give.length > 0 && (
        <>
          <p className="small muted">What to give them:</p>
          <dl className="request-list">
            {n.give.map((d) => (
              <div key={d.label} style={{ display: "contents" }}>
                <dt>{d.label}</dt>
                <dd className={d.label === "Address" || d.label === "Transaction" ? "mono" : undefined}>{d.value}</dd>
              </div>
            ))}
          </dl>
        </>
      )}
      <div className="request-actions">
        {n.give.length > 0 && (
          <button type="button" className="btn subtle" onClick={copy}>
            {copied ? "Copied" : "Copy these details"}
          </button>
        )}
        {look && (
          <a
            className="btn"
            href={href(look)}
            title={LOOK_PAST_HINT}
          >
            Look one step past the sweep
          </a>
        )}
      </div>
    </section>
  );
}

/** True when the page shows a trace one step past a sweep. */
export function lookingPast(): boolean {
  const r = parseRoute(window.location.hash);
  return (r.page === "trace" || r.page === "atrace") && !!r.params?.look;
}

export function LookPastBox({ trace }: { trace: Trace }) {
  const r = lookPastResult(trace);
  return (
    <p className={`callout look-past${r.reached ? " reached" : ""}`} role="note">
      <strong>One step past the sweep.</strong> {r.text}
    </p>
  );
}

export function BackwardSummaryBox({ summary }: { summary: BackwardSummary }) {
  return (
    <div className="backward-summary">
      {summary.sources.length > 0 && (
        <p>
          <strong>Largest sources:</strong>{" "}
          {summary.sources.map((c, i) => (
            <span key={c.address}>
              {i > 0 ? "; " : ""}
              <span title={c.address}>{c.name}</span> <span className="muted">{c.share}</span>
            </span>
          ))}
        </p>
      )}
      {summary.through.length > 0 && (
        <p>
          <strong>Passed through:</strong>{" "}
          {summary.through.map((c, i) => (
            <span key={c.address}>
              {i > 0 ? "; " : ""}
              <span title={c.address}>{c.name}</span> <span className="muted">{c.share}</span>
            </span>
          ))}
        </p>
      )}
    </div>
  );
}
