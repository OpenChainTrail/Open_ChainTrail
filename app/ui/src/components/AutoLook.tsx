// The look one step past a sweep, made when the trace finishes (ADR-0077 addendum): started by
// the trace pages, shown in one line under the Story's headline. Words and rules in
// `lib/autoLook.ts`.

import { type Look, autoLookLead, beginLook, lookLine, useLook } from "../lib/autoLook";
import { isFollowRoute } from "../lib/follow";
import { nodeForLead } from "../lib/graph";
import type { Trace } from "../lib/model";
import { type Route, href } from "../lib/route";
import { storyAnswer } from "../lib/story";
import { lookPastRoute } from "./NextSteps";

/** The short trace the look is: the button's own link for the answer's first lead, or null
 * where no look is offered there (and on a trace that is itself past a service). */
export function autoLookRoute(t: Trace): Route | null {
  const first = autoLookLead(t, storyAnswer(t).outcomes[0]?.leads[0]);
  if (first === null) return null;
  return lookPastRoute(t, nodeForLead(t, first), t.leads[first]!);
}

/** Called by a trace page when its trace is shown. `fresh`: it has just finished here, whole;
 * otherwise (shown again from memory) only a look already held is shown, nothing is read. */
export function startAutoLook(t: Trace, fresh: boolean): void {
  const r = autoLookRoute(t);
  if (r && isFollowRoute(r)) beginLook(t.source.view, r, fresh);
}

/** The line under the headline. `route`: the look's own page. */
export function AutoLookLine({ trace }: { trace: Trace }) {
  const look: Look | null = useLook(trace.source.view);
  if (!look || look.state === "failed") return null;
  if (look.state === "running")
    return (
      <p className="story-note auto-look" role="status">
        Looking one step past the deposit address, at the wallet it was swept into…{" "}
        <button type="button" className="linklike" onClick={look.stop}>
          Stop
        </button>
      </p>
    );
  if (look.state === "stopped")
    return (
      <p className="story-note auto-look" role="status">
        The look one step past the deposit address was stopped before it finished.
      </p>
    );
  const said = lookLine(look);
  if (!said) return null;
  return (
    <div className="auto-look" role="status">
      <p className="story-note">
        <span className="basis inference">A lead</span> {said.line}
      </p>
    </div>
  );
}

/** Whether the look has something to say in "More about this answer". */
export function useLookRead(trace: Trace): boolean {
  const look = useLook(trace.source.view);
  return look !== null && look.state === "done" && lookLine(look) !== null;
}

/** What the look read, a part of "More about this answer". */
export function AutoLookRead({ trace }: { trace: Trace }) {
  const look = useLook(trace.source.view);
  const said = look?.state === "done" ? lookLine(look) : null;
  if (!said) return null;
  const route = autoLookRoute(trace);
  return (
    <section className="story-more-part auto-look-read">
      <h3>The look one step further</h3>
      <p>{said.text}</p>
      <p className="small muted">
        A short trace of its own, one step from the payment into the deposit address, read from the same services as the trace. It
        changes no amount and no end of this trace.{route ? " " : ""}
        {route && <a href={href(route)}>Open the short trace</a>}
      </p>
    </section>
  );
}

/** Whether the look for this trace has an answer or is running (the button is then not the main one). */
export function useLookShown(trace: Trace): boolean {
  const look = useLook(trace.source.view);
  return look !== null && (look.state === "running" || look.state === "done");
}
