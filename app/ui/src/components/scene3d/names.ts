// The names over the picture: page text in `.scene-names`, not drawn in the scene. Named without
// being pointed at: the start, the points that carried the most, and every exchange, sanctioned,
// crime or mixer point; besides them whatever is lit, marked, chosen or pointed at. Every frame
// each name is placed above its point, or under it where above would cover another point,
// another name or a box over the picture; the most important first. Each named step's ring has
// its name too, on the side nearest the viewer.

import * as THREE from "three";
import { formatAmount } from "../../lib/format";
import { traceMark } from "../../lib/join";
import { namedByWeak } from "../../lib/model";
import { drawnName } from "../../lib/names";
import type { SceneGraph } from "../../lib/scene3d";
import { MARK_WORDS } from "../../lib/workspace";
import type { Shared } from "./shared";

/** Names shown without being pointed at: the start, and the points that carried the most. */
const NAMED = 9;
/** Half the width of a ring's name (`.scene-guide`), px. */
const GUIDE_HALF = 37;
/** Of them the largest ends, whose names take their places first. */
const ENDS_FIRST = 3;
/** Where a ring's name is tried, in radians round the ring from its nearest side. */
const GUIDE_TURNS = [0, 0.3, -0.3, 0.6, -0.6, 0.9, -0.9];
/** A name's height over the picture (`.scene-name`: a 17 px line, padding and border). */
export const NAME_H = 21;

function pointName(g: SceneGraph, k: number): string {
  const n = g.points[k]!.node;
  if (n.seed) return "Start";
  const own = drawnName(g.names.get(n.id) ?? n.label, namedByWeak(g.weak, n));
  // A point of a trace the person followed on (ADR-0074) carries that trace's number.
  return n.followed !== undefined ? `${traceMark(n.followed)} ${own}` : own;
}

export interface Names {
  /** The rings' names, by step. */
  guides: { el: HTMLElement; step: number }[];
  /** The points' names, made the first time each is wanted. */
  els: Map<number, HTMLElement>;
  /** Places every name over the picture as the camera sees it now; `around`: which way round
   * the middle the camera stands. */
  place(around: number): void;
  /** Takes the names off the page. */
  dispose(): void;
}

export function createNames(names: HTMLElement, s: Shared, camera: THREE.PerspectiveCamera, namedSteps: number[]): Names {
  const { g, orbit, big, state } = s;
  const guideNames: { el: HTMLElement; step: number }[] = [];
  for (const h of namedSteps) {
    const el = document.createElement("div");
    el.className = "scene-name scene-guide";
    el.textContent = `Step ${h}`;
    names.appendChild(el);
    guideNames.push({ el, step: h });
  }

  // Names: the start, the largest ends, the largest points, and whatever is pointed at or chosen. An end
  // is what the reader looks for: its name takes its place before that of a wallet on the way.
  const byShare = (a: number, b: number) => g.points[b]!.share - g.points[a]!.share;
  const ends = new Set(g.points.flatMap((p, k) => (p.node.lead ? [k] : [])).sort(byShare).slice(0, ENDS_FIRST));
  const place = (k: number) => (g.points[k]!.node.seed ? 0 : ends.has(k) ? 1 : 2);
  const bySize = g.points.map((_, k) => k).sort((a, b) => place(a) - place(b) || byShare(a, b));
  const rank = new Map(bySize.map((k, i) => [k, i]));
  const named = new Set(bySize.slice(0, NAMED));
  g.points.forEach((p, k) => {
    if (p.style === "exchange" || p.style === "sanctioned" || p.style === "crime" || p.style === "mixer") named.add(k);
  });
  const nameEls = new Map<number, HTMLElement>();
  // A name and its amount: a long name is cut short, the amount never is.
  const nameEl = (k: number) => {
    let el = nameEls.get(k);
    if (!el) {
      el = document.createElement("div");
      el.className = "scene-name";
      const who = document.createElement("span");
      who.className = "scene-name-who";
      who.textContent = pointName(g, k);
      el.appendChild(who);
      const p = g.points[k]!;
      // The start's is the traced amount (ADR-0068), as on the graph.
      const amount = p.amount;
      if (amount > 0n && p.node.asset) {
        const sum = document.createElement("span");
        sum.className = "scene-name-amount";
        sum.textContent = ` · ${formatAmount(amount, p.node.asset)}`;
        el.appendChild(sum);
      }
      names.appendChild(el);
      nameEls.set(k, el);
    }
    return el;
  };
  /** A name's drawn width, measured once. */
  const nameWidth = (el: HTMLElement) => {
    if (!el.dataset.w) {
      el.style.display = "block";
      el.dataset.w = String(el.offsetWidth || 14 + (el.textContent ?? "").length * 7.6);
    }
    return Number(el.dataset.w);
  };

  const v = new THREE.Vector3();
  return {
    guides: guideNames,
    els: nameEls,
    place(around) {
      const { width, height, hovered } = s;
      const lit = state.lit;
      // Names over the picture: the most important first, none over another.
      const want = new Set(named);
      if (lit) for (const k of lit.points) want.add(k);
      if (state.flags) for (const k of state.flags.keys()) want.add(k);
      if (state.selected >= 0) want.add(state.selected);
      if (hovered >= 0) want.add(hovered);
      for (const [k, el] of nameEls) {
        if (want.has(k)) continue;
        el.style.display = "none";
        el.classList.remove("hot");
      }
      const order = (k: number) => (k === hovered ? -3 : k === state.selected ? -2 : g.points[k]!.node.seed ? -1 : (rank.get(k) ?? 0));
      /** Boxes already taken by a name: left, top, right, bottom. */
      const placed: [number, number, number, number][] = [];
      // The points whose names may be drawn, where they are on screen, and how far their glow reaches:
      // a name is not drawn over one of them (the start's glow is the largest).
      const pxPerUnit = height / (2 * Math.tan((camera.fov * Math.PI) / 360));
      /** How far a point's body reaches on screen, in px (its shape is about 1.2 of its size across). */
      const bodyPx = (k: number) => {
        s.pointAt(k, v);
        const d = Math.max(v.distanceTo(camera.position), 1e-3);
        return Math.max(g.points[k]!.node.seed ? 14 : 8, (1.2 * g.points[k]!.radius * big * pxPerUnit) / d);
      };
      const dots: [number, number, number, number][] = [];
      for (const k of want) {
        const reach = bodyPx(k);
        s.pointAt(k, v).project(camera);
        if (v.z < 1 && s.shown(k)) dots.push([k, ((v.x + 1) / 2) * width, ((1 - v.y) / 2) * height, reach]);
      }
      const overDot = (k: number, l: number, t: number, r: number, b: number) => dots.some(([j, x, y, reach]) => j !== k && x + reach > l && x - reach < r && y + reach > t && y - reach < b);
      // The boxes drawn over the picture (legend, hints, the tour, tools): no name goes under them.
      const box = names.getBoundingClientRect();
      const covers = [...(names.parentElement?.querySelectorAll(".scene-top, .scene-note, .scene-tour, .scene-bar, .fp-hud, .fp-stick") ?? [])]
        .map((e) => e.getBoundingClientRect())
        .filter((r) => r.width > 0 && r.height > 0)
        .map((r) => ({ l: r.left - box.left - 4, r: r.right - box.left + 4, t: r.top - box.top - 4, b: r.bottom - box.top + 4 }));
      // A name is drawn above its point (`NAME_H` high), or under it (`.below`) where above would
      // cover another point, another name or a box.
      const underCover = (l: number, t: number, r: number, b: number) => covers.some((q) => r > q.l && l < q.r && b > q.t && t < q.b);
      const free = (k: number, l: number, t: number, r: number, b: number) =>
        !placed.some((q) => l < q[2] + 4 && r > q[0] - 4 && t < q[3] + 2 && b > q[1] - 2) && !overDot(k, l, t, r, b);
      for (const k of [...want].sort((x, y) => order(x) - order(y))) {
        const el = nameEl(k);
        s.pointAt(k, v).project(camera);
        const visible = v.z < 1 && s.shown(k) && (!lit || lit.points.has(k) || k === hovered || k === state.selected) && Math.abs(v.x) < 1.02 && Math.abs(v.y) < 1.02;
        const x = ((v.x + 1) / 2) * width;
        const py = ((1 - v.y) / 2) * height;
        const w = nameWidth(el);
        const l = x - w / 2;
        const r = x + w / 2;
        // Above: the box ends a little over the point's body; below: it starts a little under it.
        const body = visible ? bodyPx(k) : 0;
        const aboveTop = py - body - 6 - NAME_H;
        const belowTop = py + body + 6;
        let at: number | null = null;
        const aboveFree = visible && !underCover(l, aboveTop, r, aboveTop + NAME_H);
        if (aboveFree && free(k, l, aboveTop, r, aboveTop + NAME_H)) at = aboveTop;
        else if (visible && !underCover(l, belowTop, r, belowTop + NAME_H) && free(k, l, belowTop, r, belowTop + NAME_H)) at = belowTop;
        // The chosen or pointed-at point is always named, above it, whatever point it covers.
        else if (aboveFree && (k === state.selected || k === hovered)) at = aboveTop;
        const show = at !== null;
        el.style.display = show ? "block" : "none";
        el.classList.toggle("hot", show && (k === state.selected || k === hovered));
        el.classList.toggle("below", at === belowTop);
        const flag = state.flags?.get(k);
        if ((el.dataset.mark ?? "") !== (flag ?? "")) {
          if (flag) {
            el.dataset.mark = flag;
            el.title = `Marked ${MARK_WORDS[flag].toLowerCase()} by you`;
          } else {
            delete el.dataset.mark;
            el.removeAttribute("title");
          }
        }
        if (at !== null) {
          placed.push([l, at, r, at + NAME_H]);
          el.style.left = `${l}px`;
          el.style.top = `${at}px`;
        }
      }
      // A ring's name stands on the side of the ring nearest the viewer, or a little way round it
      // where a point (named or not), a name or a box is there: never over any of them.
      for (let k = 0; k < g.points.length && guideNames.length > 0; k++) {
        if (want.has(k) || !s.shown(k)) continue;
        const reach = bodyPx(k);
        s.pointAt(k, v).project(camera);
        if (v.z < 1) dots.push([k, ((v.x + 1) / 2) * width, ((1 - v.y) / 2) * height, reach]);
      }
      const pad = 6; // the ring drawn round a point a lead ends at
      for (const gn of guideNames) {
        let show = false;
        for (const turn of GUIDE_TURNS) {
          const a = around + turn;
          v.set(Math.sin(a) * orbit.ring[gn.step]!, -gn.step * orbit.drop, Math.cos(a) * orbit.ring[gn.step]!).project(camera);
          const gx = ((v.x + 1) / 2) * width;
          const gy = ((1 - v.y) / 2) * height + 10;
          show =
            v.z < 1 && Math.abs(v.x) < 1 && Math.abs(v.y) < 1 && !underCover(gx - GUIDE_HALF, gy - 10, gx + GUIDE_HALF, gy + 10) && free(-1, gx - 30 - pad, gy - 9 - pad, gx + 30 + pad, gy + 9 + pad);
          if (!show) continue;
          gn.el.style.left = `${gx}px`;
          gn.el.style.top = `${gy}px`;
          break;
        }
        gn.el.style.display = show ? "block" : "none";
      }
    },
    dispose() {
      for (const gn of guideNames) gn.el.remove();
      for (const el of nameEls.values()) el.remove();
    },
  };
}
