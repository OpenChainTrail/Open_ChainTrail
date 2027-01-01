// "What you can do now" at an end of the trace (words from lib/nextSteps.ts), shown in the
// Story and in the lead details; the "Look one step past the sweep" button; what that short
// trace found; what a trace past a service is (ADR-0077); and the backward summary of main
// sources and pass-throughs.

import { copyable } from "../lib/demo";
import { feePayerAt, feePayerNotes } from "../lib/feePayer";
import { paysIntoAt, paysIntoNotes } from "../lib/paysInto";
import { swapAt, swapNotes } from "../lib/swaps";
import { payoutMatchAt, payoutMatchNotes } from "../lib/payoutMatch";
import { FollowPayout } from "./PayoutMatch";
import { freezeAtHand } from "../lib/freezeRead";
import { freezeLines } from "../lib/freezeRoute";
import { useId, useState } from "react";
import { isBusyOnly } from "../lib/leadNames";
import { opensPublicForm } from "../lib/demo";
import type { MLead, MNode, Trace } from "../lib/model";
import { useLookShown } from "./AutoLook";
import { type BackwardSummary, type Lookup, type NextSteps, type PastService, BEHIND_SERVICE_TEXT, LOOK_STEP, PAST_CHAIN_TEXT, PAST_CHAIN_TITLE, pastByTrail, THROUGH_SERVICE_TEXT, lookPastResult, nextSteps, pastServiceOf, recordsFrom, requestLetter } from "../lib/nextSteps";
import { sessionAbout } from "../lib/reportAbout";
import { shortSteps } from "../lib/shortAnswer";
import { traceKey } from "../lib/snips";
import { type Route, href, parseRoute, markTrail } from "../lib/route";
import { nextTrace } from "./DetailsPanel";

/** The short trace one step past a sweep: from the payment into the deposit address, one hop
 * (the sweep, and the wallet it went into), marked so its story says what it found. One hop
 * only (ADR-0077): past the wallet the deposit was swept into, a payment is the service's own. */
export const LOOK_PAST_HOPS = 1;

export function lookPastRoute(t: Trace, node: MNode | undefined, lead: MLead): Route | null {
  if (!node || pastService(t) !== null || !nextSteps(t, lead).lookPast) return null;
  const next = nextTrace(t, node, lead);
  if (!next) return null;
  const r = next.route;
  if (r.page === "trace" && r.params) return { ...r, params: { ...r.params, maxHops: LOOK_PAST_HOPS, look: true, from: markTrail(r.params.from, "sweep") } };
  if (r.page === "atrace" && r.params) return { ...r, params: { ...r.params, maxHops: LOOK_PAST_HOPS, look: true, from: markTrail(r.params.from, "sweep") } };
  return null;
}

/** What the button does: the tooltip, and the short line under the button in the Story. */
export const LOOK_PAST_HINT =
  "A short new trace from the payment into this deposit address: its sweep, and the wallet the sweep went into. That wallet may be labelled as an exchange; a lead, never proof.";
export const LOOK_PAST_SHORT = "A short check of the wallet this deposit address was swept into. It may be labelled as an exchange.";

/** Copies what to do at an end and the details to give, as plain text. */
/** `first`: lines put before the steps (the payment the trace is about). */
/** A button that copies text to paste into a message, and says when it has. */
export function CopyText({ text, className, label, title }: { text: () => string; className: string; label: string; title: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () => {
    navigator.clipboard?.writeText(copyable(text())).then(
      () => setCopied(true),
      () => setCopied(false),
    );
  };
  return (
    <button type="button" className={className} onClick={copy} title={title}>
      {copied ? "Copied" : label}
    </button>
  );
}

export function CopyDetails({ trace, lead, next: n, className, label, first = [] }: { trace: Trace; lead: MLead; next: NextSteps; className: string; label: string; first?: readonly string[] }) {
  const asked = recordsFrom(lead, pastService(trace));
  // Read when the button is pressed: what the address paid holds may have come in since.
  const freeze = () => (pastService(trace) === null ? freezeLines(trace, freezeAtHand(trace)) : []);
  if (asked) return <CopyText text={() => requestLetter(trace, lead, asked, first, sessionAbout(traceKey(trace))?.what_happened, freeze())} className={className} label={label} title={isBusyOnly(lead) && !lead.restLabel ? "Copies what to say in your report about this end, with the details below" : `Copies a message to the ${asked} with the details below, to paste and send`} />;
  const text = () => [...(first.length > 0 ? [...first, ""] : []), ...n.steps, "", ...n.give.map((d) => `${d.label}: ${d.value}`), ...freeze().flatMap((x) => ["", x])].join("\n");
  return <CopyText text={text} className={className} label={label} title="Copies the steps and the details below, to paste into a message" />;
}

/** What was found about an end beside its name: a possible owner, or where a swap went on. */
function foundAt(trace: Trace, lead: MLead) {
  const at = trace.leads.indexOf(lead);
  const own = pastService(trace) === null;
  return {
    paysInto: own ? paysIntoAt(paysIntoNotes(trace), at) : null,
    feePayer: own ? feePayerAt(feePayerNotes(trace), at) : null,
    swap: swapAt(swapNotes(trace), at),
    payout: payoutMatchAt(payoutMatchNotes(trace), at),
  };
}

/** Whether the short form of the block below has anything to show. */
export function hasBriefSteps(trace: Trace, lead: MLead): boolean {
  return Object.values(foundAt(trace, lead)).some(Boolean);
}

/** `brief`: only what was found, without the steps again (the Story at Standard says them above, ADR-0186). `copyShown`: the page already shows the button that copies these details. `lookShown`: the page already shows the "Look one step past the sweep" button beside this block. */
export function NextStepsBlock({
  trace,
  lead,
  node,
  lookShown,
  copyShown,
  brief = false,
}: {
  trace: Trace;
  lead: MLead;
  node: MNode | undefined;
  lookShown?: boolean;
  copyShown?: boolean;
  brief?: boolean;
}) {
  const n = nextSteps(trace, lead, pastService(trace));
  const { paysInto, feePayer, swap, payout } = foundAt(trace, lead);
  const lookMade = useLookShown(trace, lead.address);
  const look = lookShown || lookMade ? null : lookPastRoute(trace, node, lead);
  if (brief && !hasBriefSteps(trace, lead)) return null;
  return (
    <section className="next-steps" aria-label={copyShown === undefined ? "What you can do now, at the chosen end" : "What you can do now"}>
      {!brief && <h3>What you can do now</h3>}
      {/* ADR-0100: this busy wallet is possibly an address at a named exchange (inferred, Low). */}
      {paysInto && <p className="small pays-into-line">{paysInto.short}</p>}
      {/* ADR-0150: possibly a company's deposit address, by who pays its fees (inferred). */}
      {feePayer && <p className="small pays-into-line">{feePayer.short}</p>}
      {/* ADR-0104, ADR-0125: where the swap service's record says this payment went on. */}
      {swap && (
        <p className="small swap-line">
          {swap.short}
        </p>
      )}
      {/* ADR-0134: the service's payment out possibly made for this money, followed only when asked. */}
      {payout && (
        <p className="small swap-line">
          {payout.short} <FollowPayout note={payout} />
        </p>
      )}
      {!brief && <ol>
        {/* Where the swap network's record says where it went, the trail does not stop here unread. */}
        {shortSteps(trace, lead, n, pastService(trace))
          .filter((s) => s !== LOOK_STEP || !lookMade)
          .filter((s) => !(swap?.outs.some((o) => o.state === "shown") && s.startsWith("The funds went into a bridge to another chain.")))
          .map((s) => (
            <li key={s}>{s}</li>
          ))}
      </ol>}
      {!brief && n.lookups.length > 0 && <Lookups lookups={n.lookups} named={n.kind === "exchange_likely"} />}
      {!brief && n.suggest && <SuggestName form={n.suggest} />}
      {!brief && n.give.length > 0 && (
        <details className="fold" open={!copyShown}>
          <summary>What to give them</summary>
          <dl className="request-list">
            {n.give.map((d) => (
              <div key={d.label} style={{ display: "contents" }}>
                <dt>{d.label}</dt>
                <dd className={d.label === "Address" || d.label === "Transaction" ? "mono" : undefined}>{d.value}</dd>
              </div>
            ))}
          </dl>
        </details>
      )}
      {!brief && <div className="request-actions">
        {n.give.length > 0 && !copyShown && <CopyDetails trace={trace} lead={lead} next={n} className="btn subtle" label="Copy what to report" />}
        {look && (
          <a
            className="btn"
            href={href(look)}
            title={LOOK_PAST_HINT}
          >
            Look one step past the sweep
          </a>
        )}
      </div>}
    </section>
  );
}

/** Where the built-in labels run out (ADR-0086): an explorer's page for the address, which the person
 * opens (the app never reads it), and a label from their own withdrawal. The short line says what each
 * is; why, and what it does not prove, open in a fold (ADR-0055). */
function Lookups({ lookups, named }: { lookups: Lookup[]; named: boolean }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="lookups">
      <p className="small">{named ? "To check the name yourself:" : "To find the name yourself:"}</p>
      <ul className="small">
        {lookups.map((k) =>
          k.kind === "explorer" ? (
            <li key="explorer">
              <a href={k.link.url} target="_blank" rel="noreferrer noopener">
                Look it up on {k.link.name}
              </a>{" "}
              <span className="muted">(a lead, not proof)</span>{" "}
              <button
                type="button"
                className="linklike"
                onClick={() =>
                  navigator.clipboard?.writeText(k.link.url).then(
                    () => setCopied(true),
                    () => setCopied(false),
                  )
                }
              >
                {copied ? "Link copied" : "Copy the link"}
              </button>
              <details className="fold">
                <summary>About this</summary>
                <p>{k.text}</p>
              </details>
            </li>
          ) : (
            <li key="withdrawal">
              <a href={href({ page: "labels", withdrawal: k.chain })}>Label an exchange from your own withdrawal</a>
              <details className="fold">
                <summary>How this helps</summary>
                <p>{k.text}</p>
              </details>
            </li>
          ),
        )}
      </ul>
    </div>
  );
}

/** "Suggest a name" (ADR-0129): one quiet line after the ways to find a name, for the person who knows it.
 * It says before the press that the form is public, to a screen reader with the link itself. */
export function SuggestName({ form }: { form: string }) {
  const note = useId();
  return (
    <p className="small muted suggest-name">
      Know which company or service this is?{" "}
      {opensPublicForm() ? (
        <>
          <a href={form} target="_blank" rel="noreferrer noopener" aria-describedby={note}>
            Suggest a name
          </a>{" "}
          <span id={note}>(a public form on GitHub: anybody can read this address there)</span>
        </>
      ) : (
        "Suggest a name (not in the demo)"
      )}
    </p>
  );
}

/** Whether a trace is past a service (ADR-0077) or what is possibly one (ADR-0098): from the trail
 * it carries, saved or followed on a board too, else from the page's address (older links). */
export function pastService(t: Trace): PastService {
  const carried = pastByTrail(t);
  if (carried || typeof window === "undefined") return carried;
  const r = parseRoute(window.location.hash);
  return r.page === "trace" || r.page === "atrace" ? pastServiceOf(r.params) : null;
}

/** Whether the page shows a trace "Follow it" started at a payment out only possibly made for the
 * money traced before (ADR-0134), from its address. */
export function startsAtMatch(): boolean {
  if (typeof window === "undefined") return false;
  const r = parseRoute(window.location.hash);
  return (r.page === "trace" || r.page === "atrace") && r.params?.matched === true;
}

/** True when the page shows a trace one step past a sweep. */
export function lookingPast(t: Trace): boolean {
  return pastService(t) === "sweep";
}

export function LookPastBox({ trace }: { trace: Trace }) {
  const r = lookPastResult(trace);
  return (
    <p className={`callout look-past${r.reached ? " reached" : ""}`} role="note">
      <strong>One step past the sweep.</strong> {r.text}
    </p>
  );
}

export function ThroughServiceBox({ backward, chain }: { backward?: boolean; chain?: boolean }) {
  if (chain)
    return (
      <p className="callout look-past" role="note">
        <strong>{PAST_CHAIN_TITLE}</strong> {PAST_CHAIN_TEXT}
      </p>
    );
  return (
    <p className="callout look-past" role="note">
      {backward ? (
        <>
          <strong>Traced further back past a service.</strong> {BEHIND_SERVICE_TEXT}
        </>
      ) : (
        <>
          <strong>Traced on past a service.</strong> {THROUGH_SERVICE_TEXT}
        </>
      )}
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
