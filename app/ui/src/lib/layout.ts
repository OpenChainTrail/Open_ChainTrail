// How the trace board is laid out (ADR-0036 stage 6): the width of the results panel, whether
// it is shown, and how much of it the details of a selection may take. A preference of this
// window, kept in local storage; it changes only where things are drawn, never a trace.

import { useEffect, useState, useSyncExternalStore } from "react";

export interface Layout {
  /** Width of the results panel in pixels; null: the default for the window's width. */
  side: number | null;
  /** The results panel is hidden (the graph or route table takes the whole board); null: the
   * person has not chosen, and the window's width decides (`sideIsHidden`). */
  sideHidden: boolean | null;
  /** The most of the panel's height the details of a selection take, in percent. */
  details: number;
  /** The details of a selection take the whole panel (the list of leads is folded away); on unless turned off. */
  detailsFull: boolean;
  /** Advanced level, investigator board (ADR-0041 point 9): a second view under the graph, so the
   * graph and the route table or the timeline are seen at once; null: the graph alone. */
  under: UnderView | null;
  /** The height of the view under the graph, in percent of the board's left part. */
  underSize: number;
  /** The graph's overview in its corner (shown while part of the graph is out of view). */
  minimap: boolean;
}

export type UnderView = "route" | "timeline";

export const SIDE_MIN = 300;
export const SIDE_MAX = 760;
export const SIDE_STEP = 24;
/** The width before any choice, as the styles have it: narrower in a narrower window. */
/** Wide enough for a 42-character address on one line beside the graph. */
export const SIDE_DEFAULT = 460;
export const SIDE_DEFAULT_NARROW = 340;
export const NARROW_WINDOW = 1180;
export function defaultSide(windowWidth: number): number {
  return windowWidth <= NARROW_WINDOW ? SIDE_DEFAULT_NARROW : SIDE_DEFAULT;
}
/** Below this width the results panel starts folded to its bar, so the graph has the room
 * (ADR-0082, addendum of 2026-12-21). At `STACKED_WINDOW` and below the two are stacked and
 * nothing is folded. */
export const FOLDED_WINDOW = 1100;
export const STACKED_WINDOW = 900;
/** The same on the Route tab, whose table needs the width: beside the panel each of its cells took
 * two or three lines at 1280 px. */
export const FOLDED_ROUTE_WINDOW = 1440;
/** At this height and below the page scrolls and the board has a window's height of its own (the styles agree). */
export const SHORT_WINDOW = 560;
/** Whether the results panel is folded to its bar: as the person chose, else by the window's width
 * and by whether the Route tab is in view (`route`). */
export function sideIsHidden(layout: Pick<Layout, "sideHidden">, windowWidth: number, route = false): boolean {
  return layout.sideHidden ?? (windowWidth < (route ? FOLDED_ROUTE_WINDOW : FOLDED_WINDOW) && windowWidth > STACKED_WINDOW);
}
/** What the graph keeps whatever the panel's width (the styles hold the panel to this too). */
export const CANVAS_MIN = 320;
/** The bar between the graph and the panel. */
export const RAIL = 14;
export const DETAILS_MIN = 20;
export const DETAILS_MAX = 85;
export const DETAILS_STEP = 5;
/** The details may take two thirds of the panel before they scroll (before: they were cut short). */
export const DETAILS_DEFAULT = 66;

export const UNDER_MIN = 25;
export const UNDER_MAX = 70;
export const UNDER_STEP = 5;
export const UNDER_DEFAULT = 40;

export const DEFAULT_LAYOUT: Layout = { side: null, sideHidden: null, details: DETAILS_DEFAULT, detailsFull: true, under: null, underSize: UNDER_DEFAULT, minimap: true };

const clamp = (v: number, min: number, max: number) => Math.min(Math.max(v, min), max);

/** A width the panel can have: whole pixels within its limits, and never so wide that the
 * graph beside it has less than `CANVAS_MIN` (when the board's width is known). */
export function clampSide(px: number, board?: number): number {
  const most = board && board > 0 ? Math.max(SIDE_MIN, Math.min(SIDE_MAX, board - CANVAS_MIN - RAIL)) : SIDE_MAX;
  return Math.round(clamp(px, SIDE_MIN, most));
}

export function clampDetails(percent: number): number {
  return Math.round(clamp(percent, DETAILS_MIN, DETAILS_MAX));
}

export function clampUnder(percent: number): number {
  return Math.round(clamp(percent, UNDER_MIN, UNDER_MAX));
}

/** A stored layout, with anything unreadable or out of range replaced by the default. */
export function parseLayout(text: string | null): Layout {
  if (!text) return DEFAULT_LAYOUT;
  try {
    const v = JSON.parse(text) as Partial<Record<keyof Layout, unknown>> | null;
    if (!v || typeof v !== "object") return DEFAULT_LAYOUT;
    const number = (x: unknown): x is number => typeof x === "number" && Number.isFinite(x);
    return {
      side: number(v.side) ? clampSide(v.side) : null,
      sideHidden: typeof v.sideHidden === "boolean" ? v.sideHidden : null,
      details: number(v.details) ? clampDetails(v.details) : DETAILS_DEFAULT,
      detailsFull: v.detailsFull !== false,
      under: v.under === "route" || v.under === "timeline" ? v.under : null,
      underSize: number(v.underSize) ? clampUnder(v.underSize) : UNDER_DEFAULT,
      minimap: v.minimap !== false,
    };
  } catch {
    return DEFAULT_LAYOUT;
  }
}

/** The value a key gives a splitter: arrows move it a step, Home and End go to its limits.
 * Null for any other key. `grow`: the arrow that makes the value larger. */
export function splitterKey(key: string, value: number, limits: { min: number; max: number; step: number }, grow: string, shrink: string): number | null {
  if (key === grow) return clamp(value + limits.step, limits.min, limits.max);
  if (key === shrink) return clamp(value - limits.step, limits.min, limits.max);
  if (key === "Home") return limits.min;
  if (key === "End") return limits.max;
  return null;
}

const KEY = "chaintrail-layout";
const EVENT = "chaintrail-layout-changed";

/** The layout last set in this page when storage could not keep it. */
let held: Layout | null = null;

export function loadLayout(): Layout {
  if (held) return held;
  try {
    return parseLayout(localStorage.getItem(KEY));
  } catch {
    return DEFAULT_LAYOUT;
  }
}

function storeLayout(layout: Layout): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(layout));
    held = null;
  } catch {
    /* storage unavailable: the layout lasts until the page is closed */
    held = layout;
  }
  window.dispatchEvent(new CustomEvent<Layout>(EVENT, { detail: layout }));
}

/** Changes part of the layout, keeping the rest as last set. */
export function patchLayout(patch: Partial<Layout>): void {
  storeLayout({ ...loadLayout(), ...patch });
}

/** The layout, and how to change it (kept for the next trace and the next visit). */
export function useLayout(): [Layout, (patch: Partial<Layout>) => void] {
  const [layout, setLayout] = useState(loadLayout);
  useEffect(() => {
    const changed = (e: Event) => setLayout((e as CustomEvent<Layout>).detail);
    window.addEventListener(EVENT, changed);
    return () => window.removeEventListener(EVENT, changed);
  }, []);
  return [layout, patchLayout];
}

function onResize(changed: () => void): () => void {
  window.addEventListener("resize", changed);
  return () => window.removeEventListener("resize", changed);
}

/** `sideIsHidden` for this window, kept right while it is resized. */
export function useSideHidden(layout: Layout, route = false): boolean {
  return useSyncExternalStore(onResize, () => sideIsHidden(layout, window.innerWidth, route));
}
