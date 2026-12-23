// What can be done with a point, on the point itself: the bar beside the one that is chosen or under
// the pointer (the main actions of its menu, `pointBar` in lib/pointMenu.ts, and "More" for all of
// them), and a small + on every point whose trace can be followed further. Both only call what the
// menu calls (components/board/menu.ts). They move with the graph and stand clear of the names
// (`placeBar` in lib/graphFit.ts). The bar is one stop of the Tab key after the graph, its buttons
// by the arrow keys; Escape goes back to the graph. A + is for the pointer only: the bar of its
// point has the same action.

import type { Core } from "cytoscape";
import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type BarSide, type Box, placeBar } from "../lib/graphFit";
import { type Menu, type MenuItem, type PointAction, menuItems, pointBar } from "../lib/pointMenu";

/** A point's menu as it is now, and the name it is said with. */
export interface PointActions {
  name: string;
  menu: Menu;
}

/** Points drawn smaller than this on screen carry no +. */
const MARK_FROM_PX = 12;
/** Points further than this from the bar's own, in px, cannot be covered by it. */
const NEAR = 700;
/** The + is a target of 24 px. */
const MARK = 24;
/** And drawn at 18. */
const MARK_DRAWN = 18;

const boxOf = (b: { x1: number; y1: number; x2: number; y2: number }): Box => ({ x1: b.x1, y1: b.y1, x2: b.x2, y2: b.y2 });

/** Runs `f` now and once a frame while the graph moves, and once more after it has settled. */
function useOnMove(cy: Core, f: () => void) {
  const now = useRef(f);
  useLayoutEffect(() => {
    now.current = f;
  });
  useEffect(() => {
    let frame = 0;
    let last: ReturnType<typeof setTimeout> | undefined;
    const go = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => now.current());
      clearTimeout(last);
      // The names over a small graph are placed a frame later.
      last = setTimeout(() => now.current(), 90);
    };
    go();
    cy.on("viewport position add remove data style resize", go);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(last);
      cy.off("viewport position add remove data style resize", go);
    };
  }, [cy]);
}

/** The centre of a point's +: over its edge, up and towards where the money goes on (`out`). */
function markAt(cy: Core, id: string, out: 1 | -1): { x: number; y: number } | null {
  const n = cy.getElementById(id);
  if (n.empty() || !n.isNode() || !n.visible() || Number(n.data("size") ?? 0) * cy.zoom() < MARK_FROM_PX) return null;
  const p = n.renderedPosition();
  const r = n.renderedWidth() / 2;
  const at = { x: p.x + out * (r * 0.72 + 4), y: p.y - r * 0.72 - 4 };
  return at.x < 0 || at.y < 0 || at.x > cy.width() || at.y > cy.height() ? null : at;
}

/** The points whose + is drawn, and where. Two of them one over the other could not be told apart:
 * the first is drawn. */
function marksAt(cy: Core, ids: readonly string[], out: 1 | -1): { id: string; x: number; y: number }[] {
  const next: { id: string; x: number; y: number }[] = [];
  for (const id of ids) {
    const p = markAt(cy, id, out);
    if (p && !next.some((q) => Math.abs(q.x - p.x) < MARK && Math.abs(q.y - p.y) < MARK)) next.push({ id, ...p });
  }
  return next;
}

/** Where they are, as drawn: no name or amount goes under one. */
export function markBoxes(cy: Core, open: readonly string[], busy: ReadonlyMap<string, string>, out: 1 | -1): Box[] {
  return marksAt(cy, [...open, ...busy.keys()], out).map((m) => ({ x1: m.x - MARK_DRAWN / 2, y1: m.y - MARK_DRAWN / 2, x2: m.x + MARK_DRAWN / 2, y2: m.y + MARK_DRAWN / 2 }));
}

export function FollowMarks({ cy, ids: open, busy, out, actions, onAct, onPoint }: { cy: Core; ids: readonly string[]; /** Ends too busy to follow, and why: a hollow mark with a stroke through it. */ busy: ReadonlyMap<string, string>; out: 1 | -1; actions: (id: string) => PointActions; onAct: (id: string, item: MenuItem) => void; onPoint: (id: string | null) => void }) {
  const ids = [...open, ...busy.keys()];
  const [at, setAt] = useState<{ id: string; x: number; y: number }[]>([]);
  const place = () => {
    const next = marksAt(cy, ids, out);
    setAt((cur) => (cur.length === next.length && cur.every((c, i) => c.id === next[i]!.id && c.x === next[i]!.x && c.y === next[i]!.y) ? cur : next));
  };
  useOnMove(cy, place);
  const key = ids.join("|");
  const placeRef = useRef(place);
  useLayoutEffect(() => {
    placeRef.current = place;
  });
  useEffect(() => placeRef.current(), [key]);
  return (
    <div className="follow-marks">
      {at
        .filter((m) => ids.includes(m.id))
        .map((m) => (
          <button
            key={m.id}
            type="button"
            className={busy.has(m.id) ? "follow-mark busy" : "follow-mark"}
            data-id={m.id}
            tabIndex={-1}
            aria-hidden="true"
            title={busy.get(m.id) ?? "Follow from here, on this board"}
            style={{ left: m.x - MARK / 2, top: m.y - MARK / 2 }}
            onPointerEnter={(e) => e.pointerType === "mouse" && onPoint(m.id)}
            onPointerLeave={(e) => e.pointerType === "mouse" && onPoint(null)}
            onClick={() => {
              const item = menuItems(actions(m.id).menu).find((i) => i.action === "follow" || i.action === "busy");
              if (item) onAct(m.id, item);
            }}
          >
            <span>{busy.has(m.id) ? "" : "+"}</span>
          </button>
        ))}
    </div>
  );
}

export function PointBar({
  cy,
  id,
  out,
  actions,
  onAct,
  onMenu,
  onPoint,
}: {
  cy: Core;
  /** The drawn point it is for. */
  id: string;
  /** The side a point's + is on. */
  out: 1 | -1;
  actions: PointActions;
  onAct: (id: string, item: MenuItem) => void;
  /** Opens the point's whole menu at a place in the window, or with `on` "mark" only its marks. */
  onMenu: (id: string, at: { x: number; y: number }, on?: PointAction) => void;
  /** The pointer is on the bar (it then stays), or has left it. */
  onPoint: (id: string | null) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<{ x: number; y: number; side: BarSide } | null>(null);
  /** The button the Tab key reaches. */
  const [stop, setStop] = useState(0);
  const items = pointBar(actions.menu);
  const place = () => {
    const el = ref.current;
    const n = cy.getElementById(id);
    if (!el || n.empty() || !n.isNode() || !n.visible()) return setAt(null);
    const p = n.renderedPosition();
    // Its point out of the picture: nothing to stand beside.
    if (p.x < 0 || p.y < 0 || p.x > cy.width() || p.y > cy.height()) return setAt(null);
    const captions = Number(n.style("text-opacity")) > 0;
    const drawn = { includeLabels: captions, includeOverlays: false };
    const own = boxOf(n.renderedBoundingBox(drawn));
    const grow = (b: Box) => {
      own.x1 = Math.min(own.x1, b.x1);
      own.y1 = Math.min(own.y1, b.y1);
      own.x2 = Math.max(own.x2, b.x2);
      own.y2 = Math.max(own.y2, b.y2);
    };
    const mark = markAt(cy, id, out);
    if (mark) grow({ x1: mark.x - MARK / 2, y1: mark.y - MARK / 2, x2: mark.x + MARK / 2, y2: mark.y + MARK / 2 });
    const avoid: Box[] = [];
    cy.nodes().forEach((m) => {
      if (m.id() === id || !m.visible()) return;
      const q = m.renderedPosition();
      // Only what is near enough to be covered.
      if (Math.abs(q.x - p.x) < NEAR && Math.abs(q.y - p.y) < NEAR) avoid.push(boxOf(m.renderedBoundingBox(drawn)));
    });
    // The names over the graph, where it is too small for its own (lib/graphFit.ts), and the legend.
    const canvas = cy.container()!.getBoundingClientRect();
    for (const e of el.closest(".graph-layer")?.querySelectorAll<HTMLElement>(".graph-name, .graph-peek, .legend, .minimap") ?? []) {
      const r = e.getBoundingClientRect();
      const b = { x1: r.left - canvas.left, y1: r.top - canvas.top, x2: r.right - canvas.left, y2: r.bottom - canvas.top };
      if (e.dataset.id === id || e.dataset.peek === id) grow(b);
      else avoid.push(b);
    }
    const next = placeBar({ w: el.offsetWidth, h: el.offsetHeight }, own, { width: cy.width(), height: cy.height() }, avoid, at?.side);
    if (!at || at.x !== next.x || at.y !== next.y) setAt(next);
  };
  useOnMove(cy, place);
  const placeRef = useRef(place);
  useLayoutEffect(() => {
    placeRef.current = place;
  });
  // Another point, or other buttons: measured and placed at once.
  const what = `${id}|${items.map((i) => i.text).join("|")}`;
  useLayoutEffect(() => placeRef.current(), [what]);

  const buttons = () => [...(ref.current?.querySelectorAll<HTMLElement>("button, a") ?? [])];
  const count = items.length + 1;
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const to = (i: number) => {
      e.preventDefault();
      const k = (i + count) % count;
      setStop(k);
      buttons()[k]?.focus();
    };
    const now = buttons().indexOf(document.activeElement as HTMLElement);
    if (e.key === "ArrowRight") to(now + 1);
    else if (e.key === "ArrowLeft") to(now - 1);
    else if (e.key === "Home") to(0);
    else if (e.key === "End") to(count - 1);
    else if (e.key === "Escape") {
      e.preventDefault();
      cy.container()?.focus();
    }
  };
  const menuUnder = (el: HTMLElement, on?: PointAction) => {
    const r = el.getBoundingClientRect();
    onMenu(id, { x: r.left - 4, y: r.bottom }, on);
  };
  const tab = (i: number) => (Math.min(stop, count - 1) === i ? 0 : -1);
  return (
    <div
      ref={ref}
      className="point-bar"
      role="toolbar"
      aria-label={`What to do with ${actions.name.replace(/\n/g, ", ")}`}
      data-id={id}
      style={at ? { left: at.x, top: at.y } : { visibility: "hidden" }}
      onKeyDown={onKeyDown}
      onPointerEnter={(e) => e.pointerType === "mouse" && onPoint(id)}
      onPointerLeave={(e) => e.pointerType === "mouse" && onPoint(null)}
    >
      {items.map(({ item, text, opens }, i) => {
        const name = opens ? "Mark this point…" : item.label;
        const props = { tabIndex: tab(i), "data-action": item.action, "aria-label": name, title: opens ? "Your own mark on it, in a colour" : (item.title ?? item.label), onFocus: () => setStop(i) };
        const word = (
          <>
            {item.action === "follow" && <span aria-hidden="true">+ </span>}
            {text}
          </>
        );
        return item.href ? (
          <a key={i} href={item.href} {...props}>
            {word}
          </a>
        ) : (
          <button
            key={i}
            type="button"
            {...props}
            aria-haspopup={opens ? "menu" : undefined}
            onClick={(e) => (opens ? menuUnder(e.currentTarget, item.action) : onAct(id, item))}
          >
            {word}
          </button>
        );
      })}
      <button type="button" tabIndex={tab(count - 1)} data-action="more" aria-haspopup="menu" title="Everything that can be done with this point (also a right click)" onFocus={() => setStop(count - 1)} onClick={(e) => menuUnder(e.currentTarget)}>
        More
      </button>
    </div>
  );
}
