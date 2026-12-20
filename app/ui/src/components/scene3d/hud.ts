// Flying or riding (ADR-0076): the compass to the start and the map of the whole trace seen from
// above, over the picture. The board draws their boxes (`FirstPersonHud`); the stage turns the
// compass's needle and draws the map on its canvas: the rings' outline, the chosen lead's route,
// every point shown, and the eye as a triangle pointing the way it looks.

import * as THREE from "three";
import { compassAngle, compassWords, mapPlace } from "../../lib/firstPerson";
import type { Camera } from "./camera";
import type { Setup } from "./setup";
import type { Shared } from "./shared";

/** The first-person views' parts over the picture, and what their keys ask of the board. */
export interface FirstPersonHud {
  compass: HTMLElement | null;
  map: HTMLCanvasElement | null;
  /** Esc while flying or riding: back to Orbit. */
  leave(): void;
  /** Space (on) or Shift+Space and Backspace (back) on a ride. */
  step(by: 1 | -1): void;
}
export const NO_HUD: FirstPersonHud = { compass: null, map: null, leave: () => {}, step: () => {} };

/** Draws the compass and the map for this frame, flying or riding. */
export function createHud(hud: FirstPersonHud, s: Shared, setup: Setup): (cam: Camera) => void {
  const { g, n, pos, reach, state } = s;
  const seedPoint = g.points.findIndex((p) => p.node.seed);
  const v = new THREE.Vector3();

  // ---- the map of the whole trace, seen from above (flying or riding) ----
  let mapFrame = 0;
  const drawMap = (m: HTMLCanvasElement, cam: Camera) => {
    const pal = setup.pal;
    const eye = cam.eye;
    const size = m.clientWidth;
    if (!size) return;
    const ratio = Math.min(2, window.devicePixelRatio || 1);
    if (m.width !== Math.round(size * ratio)) m.width = m.height = Math.round(size * ratio);
    const x = m.getContext("2d");
    if (!x) return;
    x.setTransform(ratio, 0, 0, ratio, 0, 0);
    x.clearRect(0, 0, size, size);
    const spot = (k: number) => mapPlace(pos[k * 3]!, pos[k * 3 + 2]!, reach, size);
    x.globalAlpha = 0.4;
    x.strokeStyle = pal.trail;
    x.lineWidth = 1;
    x.beginPath();
    x.arc(size / 2, size / 2, size / 2.3, 0, Math.PI * 2);
    x.stroke();
    x.globalAlpha = 1;
    const lit = state.lit;
    if (lit) {
      x.strokeStyle = pal.amber;
      x.lineWidth = 1.5;
      x.beginPath();
      for (const i of lit.lines) {
        if (!s.lineShown(i)) continue;
        const l = g.lines[i]!;
        const p = spot(l.source);
        const q = spot(l.target);
        x.moveTo(p.x, p.y);
        x.lineTo(q.x, q.y);
      }
      x.stroke();
    }
    for (let k = 0; k < n; k++) {
      if (!s.shown(k)) continue;
      const p = spot(k);
      const r = g.points[k]!.node.seed ? 2.6 : lit?.points.has(k) ? 1.8 : 1.2;
      x.fillStyle = lit?.points.has(k) ? pal.amber : pal.nodes[g.points[k]!.style];
      x.fillRect(p.x - r, p.y - r, 2 * r, 2 * r);
    }
    // The eye: a triangle pointing the way it looks, kept on the map's edge when outside it.
    const e = mapPlace(eye.x, eye.z, reach, size);
    const ex = Math.max(6, Math.min(size - 6, e.x));
    const ey = Math.max(6, Math.min(size - 6, e.y));
    const dx = -Math.sin(eye.yaw);
    const dz = -Math.cos(eye.yaw);
    x.beginPath();
    x.moveTo(ex + dx * 7, ey + dz * 7);
    x.lineTo(ex - dx * 4 - dz * 4.5, ey - dz * 4 + dx * 4.5);
    x.lineTo(ex - dx * 4 + dz * 4.5, ey - dz * 4 - dx * 4.5);
    x.closePath();
    x.fillStyle = pal.ink;
    x.strokeStyle = pal.surface;
    x.lineWidth = 1.5;
    x.stroke();
    x.fill();
  };

  return (cam) => {
    if (hud.compass && seedPoint >= 0) {
      const turn = compassAngle(cam.eye, s.pointAt(seedPoint, v));
      hud.compass.style.setProperty("--turn", `${turn.toFixed(3)}rad`);
      const words = compassWords(turn);
      if (hud.compass.dataset.words !== words) {
        hud.compass.dataset.words = words;
        hud.compass.setAttribute("aria-label", `Compass: the start is ${words}`);
      }
    }
    // The map is drawn every third frame, and every frame while the eye glides.
    if (hud.map && (mapFrame++ % 3 === 0 || cam.glide)) drawMap(hud.map, cam);
  };
}
