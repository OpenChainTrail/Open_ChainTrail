// "Follow from here" (ADR-0074): the traces the person followed on from points of a board, as the
// board holds them, and each one's section in the results panel. A followed trace is a trace of
// its own: its leads, amounts, accounting and facts check are its own, never the first trace's.

import { useEffect, useMemo, useRef, useState } from "react";
import { isMock } from "../api/client";
import type { TraceProgress, Verification } from "../api/types";
import { listedFirst } from "../lib/labelNotes";
import { limitNotes, partialNotes } from "../lib/export";
import { useFactCheck } from "../lib/factCheck";
import { useAdvanced } from "../lib/level";
import { BeforeCheck, CheckProgress } from "./CheckProgress";
import { type FollowRoute, type FollowView, followWork, isFollowRoute, recallFollow, startFollow } from "../lib/follow";
import { formatInt } from "../lib/format";
import { type Board, type Followed, MAX_FOLLOWS, joinTraces, originOf } from "../lib/join";
import { type Trace, toTrace } from "../lib/model";
import type { FollowedPart } from "../lib/report";
import { traceTaskText } from "../lib/progress";
import { href, parseRoute } from "../lib/route";
import { storyAnswer } from "../lib/story";
import { type Task, tasks } from "../lib/tasks";
import { RETRACE_ASK } from "../lib/formFold";
import { ErrorBox } from "./bits";
import { SavedTraceContext } from "./CaseMemory";
import { LeadsPanel } from "./LeadsPanel";
import { SaveToCase } from "./SaveToCase";
import { VerifyPanel } from "./VerifyPanel";
import { nameOutsideCheck } from "../lib/nameOutsideCheck";

/** What a board keeps of a trace followed from it, in its view state (ADR-0074 point 7). */
export interface FollowKept {
  /** Its number on the board (2 for the first followed). */
  n: number;
  /** The board's point it was followed from (an id of the joined graph). */
  at: string;
  /** That point's name, for the section's heading. */
  from: string;
  /** The trace's own page: the request it ran. */
  href: string;
  /** The lead there: its share of the first trace's amount and its own amount, in base units. */
  equiv: string;
  amount: string;
}

export type FollowState =
  | { kind: "looking" }
  | { kind: "running"; progress: TraceProgress | null; stop: () => void }
  | { kind: "done"; view: FollowView; trace: Trace }
  | { kind: "failed"; error: unknown }
  /** Not held any more (ChainTrail restarted since): traced again only when asked. */
  | { kind: "asks" };

export interface FollowEntry extends FollowKept {
  route: FollowRoute;
  state: FollowState;
}

const DIGITS = /^\d{1,78}$/;

/** The followed traces a view state lists, checked: a history entry or a case's saved view is
 * whatever was left in it. */
export function parseFollows(x: unknown): FollowKept[] {
  if (!Array.isArray(x)) return [];
  const out: FollowKept[] = [];
  for (const f of x.slice(0, MAX_FOLLOWS)) {
    if (!f || typeof f !== "object") continue;
    const { n, at, from, href: h, equiv, amount } = f as Record<string, unknown>;
    if (typeof n !== "number" || !Number.isInteger(n) || n < 2 || n > 99 || out.some((o) => o.n === n)) continue;
    if (typeof at !== "string" || at.length === 0 || at.length > 400 || typeof from !== "string" || from.length > 200) continue;
    if (typeof h !== "string" || !h.startsWith("#/") || h.length > 4000 || !isFollowRoute(parseRoute(h))) continue;
    if (typeof equiv !== "string" || !DIGITS.test(equiv) || typeof amount !== "string" || !DIGITS.test(amount)) continue;
    out.push({ n, at, from, href: h, equiv, amount });
  }
  return out;
}

/** What a followed trace traced, as a share of the first trace's amount: the lead's share where
 * it followed the whole lead, that part of it where it followed less (one deposit of several). */
export function followedEquiv(k: Pick<FollowKept, "equiv" | "amount">, t: Trace): bigint {
  const equiv = BigInt(k.equiv);
  const amount = BigInt(k.amount);
  if (amount <= 0n || t.seedAmount >= amount) return equiv;
  return (equiv * t.seedAmount) / amount;
}

/** The traces followed and closed again on a board: the one closed and every one followed from it. */
export function closing(list: readonly Pick<FollowKept, "n" | "at">[], n: number): Set<number> {
  const gone = new Set([n]);
  for (let grew = true; grew; ) {
    grew = false;
    for (const f of list)
      if (!gone.has(f.n) && gone.has(originOf(f.at).n)) {
        gone.add(f.n);
        grew = true;
      }
  }
  return gone;
}

export interface Follows {
  list: readonly FollowEntry[];
  /** What the view state keeps (changes only when a trace is followed or closed). */
  kept: readonly FollowKept[];
  board: Board;
  /** The trace followed from a board point, if any. */
  at: (id: string) => number | null;
  full: boolean;
  /** Follows a trace from a point; its number, or null when none was started. */
  follow: (k: Omit<FollowKept, "n" | "href">, route: FollowRoute) => number | null;
  again: (n: number) => void;
  close: (n: number) => void;
  /** Puts closed traces back where they were followed from, each under its own number: from where its
   * result is still held, else it waits to be asked for. */
  reopen: (ns: readonly number[]) => void;
  /** A finished followed trace. */
  trace: (n: number) => Trace | null;
  /** Its section's facts check finished. */
  checked: (n: number, v: Verification) => void;
  /** The finished ones as a report prints them, in order, each with its own facts check. */
  parts: FollowedPart[];
}

export function useFollows(first: Trace, opened: readonly FollowKept[], said: (text: string) => void): Follows {
  const [list, setList] = useState<FollowEntry[]>(() =>
    opened.map((k) => ({ ...k, route: parseRoute(k.href) as FollowRoute, state: { kind: "looking" } })),
  );
  // The finished ones as the graph joins them: apart from `list`, whose progress changes often.
  const [joined, setJoined] = useState<ReadonlyMap<number, Followed>>(() => new Map());
  // Numbers are not given again on this board: a mark on trace 2's points stays with them.
  const highest = useRef(Math.max(1, ...opened.map((k) => k.n)));
  const [checks, setChecks] = useState<ReadonlyMap<number, Verification>>(() => new Map());
  const watching = useRef(new Map<number, () => void>());
  /** The closed ones, as they were followed: undoing the step puts them back. */
  const closed = useRef(new Map<number, { kept: FollowKept; route: FollowRoute }>());
  const live = useRef(true);
  const saidRef = useRef(said);
  saidRef.current = said;
  const set = (n: number, state: FollowState) => setList((l) => l.map((f) => (f.n === n ? { ...f, state } : f)));
  const finish = (k: FollowKept, v: FollowView) => {
    const trace = toTrace(v);
    set(k.n, { kind: "done", view: v, trace });
    setJoined((m) => new Map(m).set(k.n, { n: k.n, at: k.at, equiv: followedEquiv(k, trace), trace }));
  };
  const watch = (k: FollowKept, t: Task<FollowView>) => {
    watching.current.get(k.n)?.();
    set(k.n, { kind: "running", progress: t.progress(), stop: t.stop });
    const unwatch = t.watch((p) =>
      setList((l) => l.map((f) => (f.n === k.n && f.state.kind === "running" ? { ...f, state: { ...f.state, progress: p } } : f))),
    );
    watching.current.set(k.n, unwatch);
    const mine = () => watching.current.get(k.n) === unwatch;
    t.result.then(
      (v) => {
        if (!mine()) return;
        finish(k, v);
        saidRef.current(`Trace ${k.n}, followed from ${k.from}, is drawn on the graph with its own leads.`);
      },
      (e: unknown) => {
        if (!mine()) return;
        watching.current.delete(k.n);
        set(k.n, { kind: "failed", error: e });
        saidRef.current(`Trace ${k.n} did not finish; the reason is in its section.`);
      },
    );
  };
  const run = (k: FollowKept, route: FollowRoute) => {
    try {
      const t = startFollow(route, `Trace ${k.n}, followed from ${k.from}`);
      if (t) watch(k, t);
      else set(k.n, { kind: "failed", error: new Error("This trace cannot be started from here: open it on its own page.") });
    } catch (e) {
      // As many traces or checks as may run at once are running.
      set(k.n, { kind: "failed", error: e });
    }
  };
  /** Opened again: from where it is still held, else it waits to be asked for. */
  const open = (k: FollowKept, route: FollowRoute) => {
    const w = followWork(route);
    const running = w ? tasks.find<FollowView>(w.key) : null;
    if (running) {
      watch(k, running);
      return;
    }
    void recallFollow(route)
      .catch(() => null)
      .then((v) => {
        // Closed again meanwhile, or the board is gone.
        if (!live.current || closed.current.has(k.n)) return;
        if (v) finish(k, v);
        // The demo traces again at once, as a reopened link does there.
        else if (isMock) run(k, route);
        else set(k.n, { kind: "asks" });
      });
  };
  useEffect(() => {
    live.current = true;
    for (const f of list) open(f, f.route);
    const w = watching.current;
    return () => {
      live.current = false;
      for (const u of w.values()) u();
      w.clear();
    };
    // Once per board (it is keyed by its trace).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const ids = list.map((f) => f.n).join(",");
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const kept = useMemo(() => list.map(({ n, at, from, href: h, equiv, amount }) => ({ n, at, from, href: h, equiv, amount })), [ids]);
  const board = useMemo(() => joinTraces(first, [...joined.values()]), [first, joined]);
  const follow = (k: Omit<FollowKept, "n" | "href">, route: FollowRoute): number | null => {
    const h = href(route);
    const same = list.find((f) => f.at === k.at && f.href === h);
    if (same) {
      showFollowed(same.n);
      return null;
    }
    if (list.length >= MAX_FOLLOWS) {
      said(`At most ${MAX_FOLLOWS} traces can be followed on one graph: close one first.`);
      return null;
    }
    const entry: FollowKept = { ...k, n: ++highest.current, href: h };
    setList((l) => [...l, { ...entry, route, state: { kind: "running", progress: null, stop: () => {} } }]);
    said(`Trace ${entry.n} started, from ${k.from}. It is listed under the leads.`);
    run(entry, route);
    return entry.n;
  };
  const again = (n: number) => {
    const f = list.find((x) => x.n === n);
    if (!f) return;
    set(n, { kind: "running", progress: null, stop: () => {} });
    run(f, f.route);
  };
  const close = (n: number) => {
    const gone = closing(list, n);
    for (const { n: k, at, from, href: h, equiv, amount, route } of list) if (gone.has(k)) closed.current.set(k, { kept: { n: k, at, from, href: h, equiv, amount }, route });
    for (const g of gone) {
      watching.current.get(g)?.();
      watching.current.delete(g);
    }
    setList((l) => l.filter((f) => !gone.has(f.n)));
    setJoined((m) => new Map([...m].filter(([k]) => !gone.has(k))));
    setChecks((m) => new Map([...m].filter(([k]) => !gone.has(k))));
    said(gone.size > 1 ? `Trace ${n} and the ${formatInt(gone.size - 1)} followed from it are taken off the graph.` : `Trace ${n} is taken off the graph.`);
  };
  const reopen = (ns: readonly number[]) => {
    const here = new Set([1, ...list.map((f) => f.n)]);
    for (const n of [...ns].sort((a, b) => a - b)) {
      const c = closed.current.get(n);
      // The point it was followed from has to be on the board, and there must be room for it.
      if (!c || here.has(n) || here.size > MAX_FOLLOWS || !here.has(originOf(c.kept.at).n)) continue;
      here.add(n);
      closed.current.delete(n);
      setList((l) => [...l, { ...c.kept, route: c.route, state: { kind: "looking" } }]);
      open(c.kept, c.route);
    }
  };
  return {
    list,
    kept,
    board,
    at: (id) => list.find((f) => f.at === id)?.n ?? null,
    full: list.length >= MAX_FOLLOWS,
    follow,
    again,
    close,
    reopen,
    trace: (n) => joined.get(n)?.trace ?? null,
    checked: (n, v) => setChecks((m) => (m.get(n) === v ? m : new Map(m).set(n, v))),
    parts: [...joined.values()]
      .sort((a, b) => a.n - b.n)
      .map((f) => ({ n: f.n, from: list.find((x) => x.n === f.n)?.from ?? "a point", trace: f.trace, verification: checks.get(f.n) })),
  };
}

/** The id of a followed trace's section. */
export const followedSectionId = (n: number) => `followed-trace-${n}`;

/** Brings a followed trace's section into view, its heading focused. */
export function showFollowed(n: number): void {
  const el = document.getElementById(followedSectionId(n));
  el?.scrollIntoView?.({ block: "nearest" });
  el?.querySelector<HTMLElement>("h3")?.focus();
}

/** A followed trace in the results panel: its heading, its state, and once done its own leads,
 * facts check and "Save to case", with Close. */
export function FollowedSection({
  entry,
  offset,
  selectedLead,
  onSelectLead,
  onClearLead,
  onGoToStart,
  onClose,
  onAgain,
  onChecked,
}: {
  entry: FollowEntry;
  /** Where its leads start among the board's. */
  offset: number | undefined;
  /** The board's chosen lead. */
  selectedLead: number | null;
  onSelectLead: (boardLead: number, moving?: boolean) => void;
  onClearLead: () => void;
  /** Show the point it was followed from. */
  onGoToStart: () => void;
  onClose: () => void;
  onAgain: () => void;
  onChecked: (v: Verification) => void;
}) {
  const s = entry.state;
  const answer = useMemo(() => (s.kind === "done" ? `${listedFirst(s.trace)}${storyAnswer(s.trace).short}` : null), [s]);
  const local = offset !== undefined && selectedLead !== null && selectedLead >= offset ? selectedLead - offset : null;
  const mine = s.kind === "done" && local !== null && local < s.trace.leads.length ? local : null;
  return (
    <section className="followed" id={followedSectionId(entry.n)} aria-labelledby={`${followedSectionId(entry.n)}-h`}>
      <div className="followed-head">
        <h3 id={`${followedSectionId(entry.n)}-h`} tabIndex={-1}>
          Trace {entry.n}, followed from {entry.from}
          {answer ? `: ${answer}` : ""}
        </h3>
        <button
          type="button"
          className="btn small subtle"
          onClick={onClose}
          title="Take this trace off the graph (and any followed from it). The trace itself is not undone: it stays in the recent traces"
        >
          Close
        </button>
      </div>
      <p className="small muted">
        Followed on by you: a trace of its own, drawn dotted on the graph. Its leads and amounts are its own, apart from the first trace's.
      </p>
      {s.kind === "looking" && <p className="small muted">Looking for its result…</p>}
      {s.kind === "running" && (
        <div className="verify-progress small" role="status">
          <span>Tracing{s.progress ? `: ${traceTaskText(s.progress)}` : "…"}</span>
          <button type="button" className="btn small" onClick={s.stop}>
            Stop
          </button>
        </div>
      )}
      {s.kind === "failed" && (
        <>
          <ErrorBox error={s.error} />
          <div className="actions">
            <button type="button" className="btn" onClick={onAgain}>
              Follow again
            </button>
          </div>
        </>
      )}
      {s.kind === "asks" && (
        <>
          <p className="small">{RETRACE_ASK}</p>
          <div className="actions">
            <button type="button" className="btn" onClick={onAgain}>
              Follow again
            </button>
            <a className="btn subtle" href={entry.href}>
              Open its page
            </a>
          </div>
        </>
      )}
      {s.kind === "done" && offset !== undefined && (
        <FollowedResult
          entry={entry}
          view={s.view}
          trace={s.trace}
          selected={mine}
          onSelectLead={(i, moving) => onSelectLead(offset + i, moving)}
          onClearLead={onClearLead}
          onGoToStart={onGoToStart}
          onChecked={onChecked}
        />
      )}
    </section>
  );
}

function FollowedResult({
  entry,
  view,
  trace,
  selected,
  onSelectLead,
  onClearLead,
  onGoToStart,
  onChecked,
}: {
  entry: FollowEntry;
  view: FollowView;
  trace: Trace;
  selected: number | null;
  onSelectLead: (i: number, moving?: boolean) => void;
  onClearLead: () => void;
  onGoToStart: () => void;
  onChecked: (v: Verification) => void;
}) {
  const check = useFactCheck(trace, null);
  // The board's reports print it with the trace (ADR-0074 point 8), however it came here.
  const done = check.verification;
  const told = useRef(onChecked);
  told.current = onChecked;
  useEffect(() => {
    if (done) told.current(done);
  }, [done]);
  const advanced = useAdvanced();
  const work = followWork(entry.route);
  const partial = partialNotes(trace);
  return (
    // Its leads are its own: a lead dragged onto a finding is not the saved first trace's.
    <SavedTraceContext.Provider value={null}>
      <div className="actions">
        {work && <SaveToCase save={{ kind: work.chain, request: work.req, view, viewState: null }} />}
        {advanced && <button
          type="button"
          className="btn"
          onClick={check.verifying ? undefined : check.start}
          disabled={!check.target}
          aria-disabled={check.verifying ? true : undefined}
          title="Ask a second source about every fact this followed trace read, apart from the first trace's"
        >
          {check.verification ? "Check secondary source again" : "Check secondary source"}
        </button>}
        <a className="btn subtle" href={entry.href} title="Its own page: its Story, Graph and reports">
          Open its page
        </a>
      </div>
      {advanced && <BeforeCheck check={check} chain={trace.chain} />}
      <CheckProgress check={check} chain={trace.chain} />
      {partial.map((t) => (
        <p key={t} className="small partial-banner" role="note">
          {t}
        </p>
      ))}
      {limitNotes(trace).map((t) => (
        <p key={t} className="small muted" role="note">
          {t}
        </p>
      ))}
      <LeadsPanel trace={trace} selectedLead={selected} onSelectLead={onSelectLead} onClearLead={onClearLead} onGoToStart={onGoToStart} />
      <ErrorBox error={check.error} />
      {check.verification && !check.verifying && <VerifyPanel v={check.verification} name={nameOutsideCheck(trace)} />}
    </SavedTraceContext.Provider>
  );
}
