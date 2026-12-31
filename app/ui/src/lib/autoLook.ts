// The look one step past a sweep, made without being asked (ADR-0077 addendum): where a forward
// trace's answer is an unnamed deposit address a service sweeps, the one-step trace the button
// "Look one step past the sweep" starts is started when the trace finishes. It is the very same
// request, run through `lib/tasks.ts` as its own listed task (it can be stopped there), and its
// result is a lead said in one line under the headline; the trace's own amounts, ends and report
// stay as they are.

import { useSyncExternalStore } from "react";
import { type FollowRoute, type FollowView, recallFollow, startFollow } from "./follow";
import { type MLead, type Trace, toTrace } from "./model";
import { lookPastResult, offersLookPast } from "./nextSteps";
import { labelName } from "./names";
import { partialNotes } from "./export";
import { formatShare, shortId } from "./format";

/** The answer's lead the look is made for: the first lead of the answer's first bar, and only
 * where the button itself is offered there (a sweep of deposits, never a busy wallet). */
export function autoLookLead(t: Trace, first: number | null | undefined): number | null {
  if (first === null || first === undefined) return null;
  const l: MLead | undefined = t.leads[first];
  return l && offersLookPast(t, l) ? first : null;
}

/** A deposit address of the answer that no label names, and how much of the traced amount it took. */
export interface LookPlace {
  /** The lead the look is made for: the largest payment into the address. */
  lead: number;
  address: string;
  share: string;
}

/** The smallest part of the traced amount, in percent, a look is made for by itself, and the most looks: as many
 * as there can be with that part (ADR-0178). */
export const LOOK_MIN_PCT = 5n;
export const LOOKS_MAX = 20;

/** Every deposit address the look is made at: the answer's first lead (`first`), then every other one with a real
 * part of the money, largest first. Before: only the first, so a wallet that took 40% of a trace stayed
 * unnamed behind a sum of scraps, one click away from its name. */
export function autoLookPlaces(t: Trace, first: number | null | undefined): LookPlace[] {
  const by = new Map<string, { lead: number; equiv: bigint }>();
  t.leads.forEach((l, i) => {
    if (!l.address || !offersLookPast(t, l)) return;
    const p = by.get(l.address);
    if (!p) by.set(l.address, { lead: i, equiv: l.equiv });
    else by.set(l.address, { lead: l.equiv > t.leads[p.lead]!.equiv ? i : p.lead, equiv: p.equiv + l.equiv });
  });
  const led = autoLookLead(t, first);
  const at = led === null ? null : t.leads[led]!.address;
  if (led !== null && at) by.set(at, { ...by.get(at)!, lead: led });
  return [...by]
    .filter(([address, p]) => address === at || p.equiv * 100n >= t.shareBase * LOOK_MIN_PCT)
    .sort(([a, x], [b, y]) => (a === at ? -1 : b === at ? 1 : y.equiv > x.equiv ? 1 : y.equiv < x.equiv ? -1 : 0))
    .slice(0, LOOKS_MAX)
    .map(([address, p]) => ({ lead: p.lead, address, share: formatShare(p.equiv, t.shareBase) }));
}

/** A line about one of several places says which: the look's own words speak of "it". */
export function atPlace(place: Pick<LookPlace, "address" | "share"> | null, line: string): string {
  return place ? `The ${place.share} at ${shortId(place.address, 6, 4)}: ${line.charAt(0).toLowerCase()}${line.slice(1)}` : line;
}

/** What the look found, in one line for under the headline. A label is said as a label. */
export function autoLookLine(result: Trace): { reached: boolean; line: string; text: string } {
  const r = lookPastResult(result);
  if (r.reached) {
    const names = [...new Set(r.leads.map((i) => labelName(result.leads[i]!.title)))];
    return {
      reached: true,
      // Who that points to, first: the headline above says no label names the address itself.
      line:
        names.length === 1
          ? `Looked one step further: ${names[0]} likely runs it. It was swept into a wallet labelled ${names[0]} (a label, not proof).`
          : `Looked one step further: it was swept into a wallet labelled ${names.join(", ")} (a label, not proof).`,
      text: r.text,
    };
  }
  if (r.split)
    return { reached: false, line: "Looked one step further: it was paid on to several places, which does not show who runs it, so it stays unnamed.", text: r.text };
  if (r.tooBusy) return { reached: false, line: "Looked one step further: the wallet is too busy for a short look, so it stays unnamed.", text: r.text };
  return { reached: false, line: "Looked one step further: the wallet it was swept into is not labelled either.", text: r.text };
}

/** What a finished look found, as kept with a saved trace and printed in a report made from it. */
export interface KeptLook {
  reached: boolean;
  line: string;
  text: string;
  /** The wallet the deposit was swept into, where the sweep went to one place. */
  address: string | null;
  /** The deposit address looked at and its share, where the trace has more than one. */
  at?: { address: string; share: string };
  /** The looks at the trace's other deposit addresses. */
  others?: KeptLook[];
}

export type Look =
  | { state: "running"; stop: () => void }
  | { state: "done"; view: FollowView }
  /** Made before the trace was saved: what it found, kept with the saved trace. */
  | { state: "kept"; found: KeptLook }
  | { state: "stopped" }
  | { state: "failed" };

// Kept by the trace's own result (the object the page shows), so a look belongs to one run of a
// trace and goes when its result does.
export interface LookAt {
  /** Null: the trace's only one, at the answer's own end. */
  place: Pick<LookPlace, "address" | "share"> | null;
  look: Look;
}
const NONE: readonly LookAt[] = [];
const looks = new WeakMap<object, readonly LookAt[]>();
const listeners = new Set<() => void>();
const set = (of: object, l: readonly LookAt[] | null) => {
  if (l && l.length > 0) looks.set(of, l);
  else looks.delete(of);
  for (const f of listeners) f();
};

export function looksOf(of: object): readonly LookAt[] {
  return looks.get(of) ?? NONE;
}

/** The first of them: at the answer's own end, where a look is made there. */
export function lookOf(of: object): Look | null {
  return looksOf(of)[0]?.look ?? null;
}

/** The looks of a trace's result, as they change. */
export function useLooks(of: object): readonly LookAt[] {
  return useSyncExternalStore(
    (f) => {
      listeners.add(f);
      return () => listeners.delete(f);
    },
    () => looksOf(of),
  );
}

/** Starts the looks for a trace that has just finished, once, one after another (never two at a time on
 * the same services). A result already held (the same look made before) is taken without a request.
 * `start` false: only a held result is taken (a trace shown again from memory reads nothing on its own). */
export function beginLooks(of: object, at: readonly { route: FollowRoute; place: LookAt["place"] }[], start = true): void {
  if (looks.has(of) || at.length === 0) return;
  // Held while the recall is asked, so a second call starts nothing. "Stop" ends those not started too.
  let stopped = false;
  const states: (Look | null)[] = at.map(() => null);
  const show = () => set(of, at.flatMap((x, i) => (states[i] ? [{ place: x.place, look: states[i]! }] : [])));
  const put = (i: number, l: Look | null) => {
    states[i] = l;
    show();
  };
  put(0, { state: "running", stop: () => (stopped = true) });
  void (async () => {
    for (const [i, x] of at.entries()) {
      if (stopped) {
        if (states[i]) put(i, { state: "stopped" });
        return;
      }
      put(i, await oneLook(x.route, start, (stop) =>
        put(i, {
          state: "running",
          stop: () => {
            stopped = true;
            stop();
          },
        }),
      ));
    }
  })();
}

export function beginLook(of: object, route: FollowRoute, start = true): void {
  beginLooks(of, [{ route, place: null }], start);
}

/** One look, to its end; null where nothing is held and none may be started. */
async function oneLook(route: FollowRoute, start: boolean, running: (stop: () => void) => void): Promise<Look | null> {
  const held = await recallFollow(route);
  if (held) return { state: "done", view: held };
  if (!start) return null;
  let task;
  try {
    task = startFollow(route, "One step past the sweep");
  } catch {
    // As many as may run are running: the button stays, nothing is queued unseen.
    return { state: "failed" };
  }
  if (!task) return { state: "failed" };
  running(task.stop);
  const unwatch = task.watch();
  try {
    const v = await task.result;
    return partialNotes(v).length === 0 ? { state: "done", view: v } : { state: "stopped" };
  } catch {
    return { state: "failed" };
  } finally {
    unwatch();
  }
}

/** What a trace's look found, once it is finished: for the reports, and to keep with a saved trace. */
export function lookFound(of: object): KeptLook | null {
  return joined(looksOf(of));
}

function joined(all: readonly LookAt[]): KeptLook | null {
  const found = all.flatMap(({ place, look }) => {
    const f = foundBy(look);
    return f ? [place ? { ...f, at: { address: place.address, share: place.share } } : f] : [];
  });
  const [first, ...others] = found;
  return first ? (others.length > 0 ? { ...first, others } : first) : null;
}

function foundBy(l: Look): KeptLook | null {
  if (l.state === "kept") return l.found;
  if (l.state !== "done") return null;
  const result = toTrace(l.view);
  const paid = new Set(result.flows.filter((f) => f.hop <= 1).map((f) => f.to));
  return { ...autoLookLine(result), address: paid.size === 1 ? [...paid][0]! : null };
}

/** Shows a saved trace's looks again as they were kept (before: the saved trace offered the same look
 * again, and a report made from it left out the wallet the money was swept into). Nothing is read. */
export function restoreLook(of: object, kept: unknown): void {
  if (looks.has(of)) return;
  const all = keptLooks(kept);
  // Before anything shows it, while the saved trace is first drawn: nobody to tell.
  if (all.length > 0) looks.set(of, all);
}

/** The looks kept with a saved trace, read as untrusted text; what is not one is left out. */
function keptLooks(kept: unknown): LookAt[] {
  const others = (kept as { others?: unknown } | null | undefined)?.others;
  return [kept, ...(Array.isArray(others) ? others.slice(0, LOOKS_MAX - 1) : [])].flatMap((x): LookAt[] => {
    const k = x as Partial<KeptLook> | null | undefined;
    if (typeof k?.line !== "string" || typeof k.text !== "string") return [];
    const place = typeof k.at?.address === "string" && typeof k.at.share === "string" ? { address: k.at.address, share: k.at.share } : null;
    return [{ place, look: { state: "kept", found: { reached: k.reached === true, line: k.line, text: k.text, address: typeof k.address === "string" ? k.address : null } } }];
  });
}

/** What the looks kept with a saved trace found, for a case report. */
export function savedLook(viewState: unknown): KeptLook | null {
  return joined(keptLooks((viewState as { look?: unknown } | null | undefined)?.look));
}

/** A finished look as the line under the headline. */
export function lookLine(l: Look | null): ReturnType<typeof autoLookLine> | null {
  return l?.state === "kept" ? l.found : l?.state === "done" ? autoLookLine(toTrace(l.view)) : null;
}
