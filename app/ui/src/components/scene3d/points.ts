// The points of the scene and the rings they stand on (ADR-0054): a shape and a colour per kind
// of point, a glow, a ring around each end of the trace and two around the start; and a ring for
// each step from the start. Built once; every frame each point is put where it stands, lit or
// dimmed with the chosen route, and its glow flares where a bit has just arrived.

import * as THREE from "three";
import { type Eye, drawnSimpler } from "../../lib/firstPerson";
import { type SceneShape, orbitAt } from "../../lib/scene3d";
import type { Setup } from "./setup";
import type { Shared } from "./shared";

function geometry(shape: SceneShape): THREE.BufferGeometry {
  switch (shape) {
    case "gem":
      return new THREE.IcosahedronGeometry(1, 1);
    case "diamond":
      return new THREE.OctahedronGeometry(1.25, 0);
    case "cube":
      return new THREE.BoxGeometry(1.5, 1.5, 1.5);
    case "pyramid":
      return new THREE.TetrahedronGeometry(1.4, 0);
    case "ring":
      return new THREE.TorusGeometry(1, 0.38, 8, 20);
    case "hollow":
      return new THREE.IcosahedronGeometry(1.1, 1);
    case "ball":
      return new THREE.SphereGeometry(1, 20, 14);
  }
}

/** By day a point off the chosen route is drawn this strong: quieter, and still 3:1 on the page. */
const DAY_DIM = 0.75;

export interface Points {
  /** How much each point's glow flares now: a bit arriving makes its receiver glow for a moment. */
  pulse: Float32Array;
  /** The steps whose ring carries a name: the first, and every so many on a deep trace. */
  namedSteps: number[];
  /** Puts every point where it stands this frame (into `Shared.pos`) and draws it lit or dimmed,
   * chosen, pointed at or marked. `fp`: flying or riding, the eye at `eye`; `amber`: the colour
   * of the lit route this frame. */
  draw(dt: number, moving: boolean, fp: boolean, eye: Eye, amber: THREE.Color): void;
  /** Takes the points' and the rings' colours from the palette in force. */
  recolour(): void;
}

export function createPoints(setup: Setup, s: Shared): Points {
  const { world, own, glows, glow } = setup;
  const { g, orbit, n, reach, big, state, pos } = s;
  const pulse = new Float32Array(n);

  // ---- points: a shape and a colour per kind, a glow, a ring around an end of the trace ----
  const shapes = new Map<SceneShape, THREE.BufferGeometry>();
  const shapeOf = (sh: SceneShape) => shapes.get(sh) ?? shapes.set(sh, own(geometry(sh))).get(sh)!;
  const endRing = own(new THREE.TorusGeometry(1.8, 0.05, 6, 48));
  const coreRing = own(new THREE.TorusGeometry(1.9, 0.05, 6, 64));
  const marks: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>[] = [];
  const halos: THREE.Sprite[] = [];
  const spinning: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>[] = [];
  const coreRings: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>[] = [];
  g.points.forEach((p) => {
    const m = new THREE.Mesh(shapeOf(p.shape), own(new THREE.MeshBasicMaterial({ transparent: true, wireframe: p.shape === "hollow" })));
    world.add(m);
    marks.push(m);
    const halo = new THREE.Sprite(glows(new THREE.SpriteMaterial({ map: glow, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending })));
    world.add(halo);
    halos.push(halo);
    if (p.node.seed) {
      for (const lean of [0.3, 1.2]) {
        const r = new THREE.Mesh(coreRing, own(new THREE.MeshBasicMaterial({ transparent: true })));
        r.rotation.x = lean;
        m.add(r);
        spinning.push(r);
        coreRings.push(r);
      }
    } else if (p.node.lead) {
      const r = new THREE.Mesh(endRing, own(new THREE.MeshBasicMaterial({ transparent: true })));
      m.add(r);
      spinning.push(r);
    }
  });

  // ---- rings, one per step ----
  const ringLines: THREE.Line<THREE.BufferGeometry, THREE.LineBasicMaterial>[] = [];
  const everyRing = g.steps > 24 ? 10 : g.steps > 10 ? 5 : 1;
  const namedSteps: number[] = [];
  for (let h = 1; h <= g.steps; h++) {
    const pts: THREE.Vector3[] = [];
    for (let i = 0; i <= 160; i++) {
      const a = (i / 160) * Math.PI * 2;
      pts.push(new THREE.Vector3(Math.cos(a) * orbit.ring[h]!, -h * orbit.drop, Math.sin(a) * orbit.ring[h]!));
    }
    const named = h === 1 || h % everyRing === 0;
    const line = new THREE.Line(
      own(new THREE.BufferGeometry().setFromPoints(pts)),
      glows(new THREE.LineBasicMaterial({ transparent: true, opacity: named ? 0.22 : 0.1, depthWrite: false, blending: THREE.AdditiveBlending })),
    );
    line.userData.named = named;
    world.add(line);
    ringLines.push(line);
    if (named) namedSteps.push(h);
  }

  const at = { x: 0, y: 0, z: 0 };
  return {
    pulse,
    namedSteps,
    draw(dt, moving, fp, eye, amber) {
      const pal = setup.pal;
      const lit = state.lit;
      for (let k = 0; k < n; k++) {
        const p = g.points[k]!;
        orbitAt(orbit, g, k, s.place, at);
        pos[k * 3] = at.x;
        pos[k * 3 + 1] = at.y;
        pos[k * 3 + 2] = at.z;
        const m = marks[k]!;
        const halo = halos[k]!;
        const on = s.shown(k);
        m.visible = halo.visible = on;
        if (!on) continue;
        // Flying through a large trace, far points are drawn simpler (no ring, no glow): the
        // picture keeps up.
        const simple = fp && drawnSimpler(Math.hypot(at.x - eye.x, at.y - eye.y, at.z - eye.z), reach, n);
        halo.visible = !simple;
        for (const child of m.children) child.visible = !simple;
        const bright = !lit || lit.points.has(k);
        const hot = k === state.selected || k === s.hovered;
        const size = p.radius * big;
        m.position.set(at.x, at.y, at.z);
        m.scale.setScalar(size * (hot ? 1.3 : 1));
        if (p.shape !== "ball") m.rotation.y = s.clock * 0.5 + k;
        m.material.opacity = bright ? 1 : pal.night ? 0.2 : DAY_DIM;
        for (const child of m.children) (child as (typeof spinning)[number]).material.opacity = bright ? (pal.night ? 0.85 : 1) : pal.night ? 0.1 : 0.4;
        pulse[k] = moving ? pulse[k]! * Math.pow(0.02, dt) : 0;
        halo.position.set(at.x, at.y, at.z);
        halo.scale.setScalar(size * (p.node.seed ? 9 : 5.2) * (1 + 0.5 * pulse[k]! + (hot ? 0.35 : 0) + (p.node.seed && moving ? 0.08 * Math.sin(s.clock * 2.2) : 0)));
        // A point the investigator marked glows in the mark's colour (its word is on its name).
        const flag = state.flags?.get(k);
        if (flag) halo.material.color.set(pal.marks[flag]);
        else halo.material.color.copy(hot || (lit && bright && !p.node.seed) ? amber : m.material.color);
        halo.material.opacity = (p.node.seed ? 0.95 : flag ? 0.85 : 0.6) * (bright ? 1 : 0.15) * (pal.night ? 1 : flag ? 0.7 : 0.4);
      }
      if (moving) {
        spinning.forEach((r, k) => {
          r.rotation.x += dt * (0.5 + (k % 3) * 0.2);
          r.rotation.z += dt * 0.3;
        });
      }
    },
    recolour() {
      const pal = setup.pal;
      g.points.forEach((p, k) => {
        marks[k]!.material.color.set(pal.nodes[p.style]);
        for (const child of marks[k]!.children) (child as (typeof spinning)[number]).material.color.set(pal.nodes[p.style]);
      });
      for (const r of coreRings) r.material.color.set(pal.trail);
      ringLines.forEach((r) => {
        r.material.color.set(pal.trail);
        // Thin lines on a light ground need more ink than light on black needs light.
        r.material.opacity = (r.userData.named ? 0.22 : 0.1) * (pal.night ? 1 : 2.4);
      });
    },
  };
}
