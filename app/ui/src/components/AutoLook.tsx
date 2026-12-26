// The look one step past a sweep, made when the trace finishes (ADR-0077 addendum): started by
// the trace pages, shown in one line under the Story's headline. Words and rules in
// `lib/autoLook.ts`.

import { useMemo } from "react";
import { atPlace, autoLookPlaces, beginLooks, lookLine, useLooks } from "../lib/autoLook";
import { type FollowRoute, isFollowRoute } from "../lib/follow";
import { nodeForLead } from "../lib/graph";
import type { Trace } from "../lib/model";
import { href } from "../lib/route";
import { storyAnswer } from "../lib/story";
import { lookPastRoute } from "./NextSteps";

/** The short traces the looks are: the button's own link at each deposit address with a real part of the
 * money, or none where no look is offered (and on a trace that is itself past a service). The place is said
 * unless the one look is at the answer's own first lead, which the headline speaks of. */
export function autoLookRoutes(t: Trace): { route: FollowRoute; place: { address: string; share: string } | null }[] {
  const first = storyAnswer(t).outcomes[0]?.leads[0];
  const places = autoLookPlaces(t, first);
  const said = places.length > 1 || places[0]?.lead !== first;
  return places.flatMap((p) => {
    const route = lookPastRoute(t, nodeForLead(t, p.lead), t.leads[p.lead]!);
    return route && isFollowRoute(route) ? [{ route, place: said ? { address: p.address, share: p.share } : null }] : [];
  });
}

/** Called by a trace page when its trace is shown. `fresh`: it has just finished here, whole;
 * otherwise (shown again from memory) only looks already held are shown, nothing is read. */
export function startAutoLook(t: Trace, fresh: boolean): void {
  beginLooks(t.source.view, autoLookRoutes(t), fresh);
}

/** The lines under the headline, one for each look. */
export function AutoLookLine({ trace }: { trace: Trace }) {
  const looks = useLooks(trace.source.view);
  return looks.map(({ place, look }, i) => {
    const key = place?.address ?? i;
    if (look.state === "failed") return null;
    if (look.state === "running")
      return (
        <p className="story-note auto-look" role="status" key={key}>
          {atPlace(place, "Looking one step past the deposit address, at the wallet it was swept into…")}{" "}
          <button type="button" className="linklike" onClick={look.stop}>
            Stop
          </button>
        </p>
      );
    if (look.state === "stopped")
      return (
        <p className="story-note auto-look" role="status" key={key}>
          {atPlace(place, "The look one step past the deposit address was stopped before it finished.")}
        </p>
      );
    const said = lookLine(look);
    if (!said) return null;
    return (
      <div className="auto-look" role="status" key={key}>
        <p className="story-note">
          <span className="basis inference">A lead</span> {atPlace(place, said.line)}
        </p>
      </div>
    );
  });
}

/** Whether a look has something to say in "More about this answer". */
export function useLookRead(trace: Trace): boolean {
  return useLooks(trace.source.view).some((l) => lookLine(l.look) !== null);
}

/** What the looks read, a part of "More about this answer". */
export function AutoLookRead({ trace }: { trace: Trace }) {
  const read = useLooks(trace.source.view).flatMap((l) => {
    const said = lookLine(l.look);
    return said ? [{ place: l.place, said }] : [];
  });
  if (read.length === 0) return null;
  const routes = autoLookRoutes(trace);
  return (
    <section className="story-more-part auto-look-read">
      <h3>The look one step further</h3>
      {read.map(({ place, said }, i) => {
        const route = (place ? routes.find((r) => r.place?.address === place.address) : routes[0])?.route;
        return (
          <p key={place?.address ?? i}>
            {atPlace(place, said.text)} {route && <a href={href(route)}>Open the short trace</a>}
          </p>
        );
      })}
      <p className="small muted">
        A short trace of its own, one step from the payment into the deposit address, read from the same services as the trace. It
        changes no amount and no end of this trace.
      </p>
    </section>
  );
}

/** Whether the look at this address has an answer or is running (the button is then not the main one). */
export function useLookShown(trace: Trace, address: string | null | undefined): boolean {
  const led = useMemo(() => {
    const first = storyAnswer(trace).outcomes[0]?.leads[0];
    return first === undefined ? null : trace.leads[first]?.address;
  }, [trace]);
  return useLooks(trace.source.view).some((l) => (l.place?.address ?? led) === address && l.look.state !== "stopped" && l.look.state !== "failed");
}
