// The state behind "Find and filter" and behind choosing several points on the graph (ADR-0146):
// what is searched and ticked (`useEndsBoard`), and which drawn points are chosen and what is done
// with them (`useSeveral`). Neither is kept with the trace: what they do to the picture is
// (`Workspace.these`, `gone`, `gather`, `marks`), each one step to undo.

import { useCallback, useMemo, useState } from "react";
import type { EndOrder } from "../../lib/ends";
import type { Display } from "../../lib/graph";
import type { Trace } from "../../lib/model";
import { MARK_WORDS, type MarkColour, type Workspace, type WorkspaceChange, changed } from "../../lib/workspace";
import { formatInt, plural } from "../../lib/format";

/** A group of the graph whose places are listed: as it was when it was chosen, since a ticked place
 * leaves it on the graph. */
export interface Within {
  id: string;
  ids: ReadonlySet<string>;
  /** "120 addresses". */
  name: string;
  equiv: bigint;
  /** What the button that opens it on the graph says. */
  opens: string;
}

const NONE: ReadonlySet<string> = new Set();

export function useEndsBoard(onFirstTick: () => void) {
  const [tab, setTab] = useState<"results" | "find">("results");
  const [text, setText] = useState("");
  const [kinds, setKinds] = useState(NONE);
  const [order, setOrder] = useState<EndOrder>("largest");
  const [within, setWithin] = useState<Within | null>(null);
  const [ticked, setTicked] = useState(NONE);
  const untick = useCallback((ids: Iterable<string>) => {
    const off = new Set(ids);
    setTicked((cur) => ([...cur].some((x) => off.has(x)) ? new Set([...cur].filter((x) => !off.has(x))) : cur));
  }, []);
  const clear = useCallback(() => setTicked(NONE), []);
  return {
    tab,
    show: setTab,
    text,
    setText,
    kinds,
    toggleKind: (key: string) => setKinds((cur) => new Set(cur.has(key) ? [...cur].filter((k) => k !== key) : [...cur, key])),
    order,
    setOrder,
    within,
    everywhere: () => setWithin(null),
    /** Lists what is in a group of the graph. */
    openGroup: (w: Within) => {
      setWithin(w);
      setText("");
      setKinds(NONE);
      setTab("find");
    },
    /** Lists every place that matches. */
    search: (words: string) => {
      setWithin(null);
      setText(words);
      setKinds(NONE);
      setTab("find");
    },
    ticked,
    untick,
    tick: (ids: readonly string[], on: boolean) => {
      if (!on) return untick(ids);
      if (ticked.size === 0) onFirstTick();
      setTicked((cur) => new Set([...cur, ...ids]));
    },
    clear,
  };
}

export type EndsBoard = ReturnType<typeof useEndsBoard>;

export function useSeveral({
  bt,
  display,
  ws,
  change,
  said,
  letGo,
}: {
  bt: Trace;
  display: Display;
  ws: Workspace;
  change: (c: WorkspaceChange) => void;
  said: (text: string) => void;
  /** What would keep a point drawn whatever the workspace says (the chosen lead's route, ticks,
   * points found) is let go: `off`, where it goes through one of these points; `keep`, all but
   * these; else the ticks and the points found. `show`: what must be in view afterwards. */
  letGo: (how: { off?: readonly string[]; keep?: readonly string[]; from?: "list" | "graph"; show?: readonly string[] }) => void;
}) {
  const [picked, setPicked] = useState<readonly string[]>([]);
  const [choosing, setChoosing] = useState(false);
  const drawn = useMemo(() => new Set(display.nodeOf.values()), [display]);
  const chosen = useMemo(() => picked.filter((id) => drawn.has(id)), [picked, drawn]);
  // The points they stand for: a group is all of its own. The start is never hidden or gathered.
  const ids = useMemo(() => {
    const seeds = new Set(bt.graph.nodes.filter((n) => n.seed).map((n) => n.id));
    return [...new Set(chosen.flatMap((id) => display.groups.get(id)?.members ?? [id]))].filter((id) => !seeds.has(id));
  }, [bt, chosen, display]);
  const done = () => {
    setPicked([]);
    setChoosing(false);
  };
  /** One change, or why it was not made. */
  const make = (c: WorkspaceChange, words: string, after?: () => void) => {
    if (changed(ws, c) === ws) return said("Nothing changed: that is more points than can be kept, or they are so already.");
    after?.();
    change(c);
    said(words);
    done();
  };
  return {
    chosen,
    ids,
    choosing,
    choose: (on: boolean) => (on ? setChoosing(true) : done()),
    /** Points boxed (`add`), or one pressed: chosen, or no longer. */
    pick: (these: readonly string[], add: boolean) => setPicked((cur) => (add ? [...new Set([...cur, ...these])] : [...cur.filter((x) => !these.includes(x)), ...these.filter((x) => !cur.includes(x))])),
    done,
    only: (points: readonly string[], from: "list" | "graph") =>
      make({ kind: "these", ids: points }, `Only the routes through ${plural(points.length, "point")} are shown. Show everything brings the rest back.`, () => letGo({ keep: points, from })),
    hide: (points: readonly string[]) =>
      make({ kind: "gone", ids: points }, `${plural(points.length, "point")} hidden; the amount is written where it left. Undo or Show everything brings them back.`, () => letGo({ off: points })),
    gather: (points: readonly string[]) => make({ kind: "gather", ids: points }, `${formatInt(points.length)} points are drawn as one. Click it to open it.`, () => letGo({ show: points })),
    mark: (points: readonly string[], colour: MarkColour | null) =>
      make({ kind: "marks", ids: points, colour }, colour ? `${plural(points.length, "point")} marked ${MARK_WORDS[colour].toLowerCase()}; one inside a group shows it once the group is open.` : "Their marks are removed."),
  };
}

export type Several = ReturnType<typeof useSeveral>;
