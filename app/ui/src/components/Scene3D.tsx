// The 3D view of a trace (ADR-0043): the Skyline and Orbits scenes, drawn with three.js from
// lib/scene3d.ts. It shares the board's selection (a click chooses the point, and the lead that
// ends there), lights the chosen lead's route, folds down to the flat board, tells the chosen
// lead's story as a flight ("Follow the money", the Story view's own sentences) and plays the
// trace in the order it happened. Loaded only when the 3D tab is opened (its own chunk).
//
// Display only: a position states nothing the 2D views do not state. Solid lines are transfers,
// dashed lines are change (our inference) or cross-chain links, as `SceneLine.dashed` says.

import { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { formatAmount, formatUtc, formatUtcDate, shortId } from "../lib/format";
import { nodeAmount } from "../lib/graph";
import { NODE_STYLES, type NodeStyleKey } from "../lib/meaning";
import type { Trace } from "../lib/model";
import {
  type SceneGraph,
  type SceneKind,
  type SceneShape,
  boardLayout,
  loadSceneKind,
  orbitsLayout,
  sceneGraph,
  storeSceneKind,
  timeAt,
} from "../lib/scene3d";
import { basisText, storyRoute } from "../lib/story";
import { readPalette } from "./GraphCanvas";

const reducedMotion = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
/** How long "Play over time" takes, start to end. */
const PLAY_MS = 14_000;
/** Names shown without being pointed at: the start, and the points that carried the most. */
const NAMED = 9;

interface View {
  target: THREE.Vector3;
  around: number;
  tilt: number;
  distance: number;
}

interface Lit {
  points: Set<number>;
  lines: Set<number>;
}

/** What the board asks of the scene, kept current without rebuilding it. */
interface StageState {
  kind: SceneKind;
  flat: boolean;
  lit: Lit | null;
  selected: number;
  cut: number | null;
}

interface Stage {
  set(next: Partial<StageState>, instant?: boolean): void;
  home(): void;
  flyTo(point: number): void;
  dispose(): void;
}

function geometry(shape: SceneShape): THREE.BufferGeometry {
  switch (shape) {
    case "gem":
      return new THREE.IcosahedronGeometry(1, 0);
    case "diamond":
      return new THREE.OctahedronGeometry(1.25, 0);
    case "cube":
      return new THREE.BoxGeometry(1.5, 1.5, 1.5);
    case "pyramid":
      return new THREE.TetrahedronGeometry(1.4, 0);
    case "ring":
      return new THREE.TorusGeometry(1, 0.38, 8, 20);
    case "hollow":
    case "ball":
      return new THREE.SphereGeometry(1, 20, 14);
  }
}

function pointName(g: SceneGraph, k: number): string {
  const n = g.points[k]!.node;
  if (n.seed) return "Start";
  const name = n.entity ?? n.lead?.title ?? n.label;
  return name.split(":")[0] || (n.address ? shortId(n.address) : n.label);
}

function createStage(
  canvas: HTMLCanvasElement,
  names: HTMLElement,
  trace: Trace,
  g: SceneGraph,
  onPick: (point: number | null) => void,
  first: StageState,
): Stage {
  const still = reducedMotion();
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(45, 1, 0.5, 4000);
  const sun = new THREE.DirectionalLight(0xffffff, 1.8);
  sun.position.set(60, 120, 80);
  scene.add(new THREE.AmbientLight(0xffffff, 1.5), sun);
  const world = new THREE.Group();
  scene.add(world);
  let guides = new THREE.Group();
  scene.add(guides);
  let guideNames: { el: HTMLElement; at: THREE.Vector3 }[] = [];
  const owned: { dispose(): void }[] = [];
  const own = <T extends { dispose(): void }>(x: T): T => {
    owned.push(x);
    return x;
  };

  const state: StageState = { ...first };
  const board = boardLayout(g);
  const orbits = orbitsLayout(g);
  const n = g.points.length;
  const pos = new Float32Array(n * 3);
  const from = new Float32Array(n * 3);
  const to = new Float32Array(n * 3);
  let morph = 1;
  let morphStart = 0;
  let towers = 0;
  let pal = readPalette();

  const shapes = new Map<SceneShape, THREE.BufferGeometry>();
  const shapeOf = (s: SceneShape) => shapes.get(s) ?? shapes.set(s, own(geometry(s))).get(s)!;
  const towerShape = own(new THREE.CylinderGeometry(0.5, 0.56, 1, 20));
  const pipe = own(new THREE.CylinderGeometry(1, 1, 1, 6, 1, true));
  const head = own(new THREE.ConeGeometry(1, 2.6, 8));
  const ringShape = own(new THREE.TorusGeometry(1.7, 0.12, 8, 40));

  const marks: THREE.Mesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>[] = [];
  const towerMeshes: THREE.Mesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>[] = [];
  const seedRings: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>[] = [];
  g.points.forEach((p, k) => {
    const mat = own(new THREE.MeshLambertMaterial({ transparent: true, wireframe: p.shape === "hollow", flatShading: p.shape !== "ball" && p.shape !== "hollow" }));
    const m = new THREE.Mesh(shapeOf(p.shape), mat);
    m.userData.point = k;
    world.add(m);
    marks.push(m);
    if (p.node.seed) {
      const r = new THREE.Mesh(ringShape, own(new THREE.MeshBasicMaterial()));
      m.add(r);
      seedRings.push(r);
    }
    const tower = new THREE.Mesh(towerShape, own(new THREE.MeshLambertMaterial({ transparent: true })));
    tower.userData.point = k;
    tower.visible = false;
    world.add(tower);
    towerMeshes.push(tower);
  });

  interface Drawn {
    solid: THREE.Mesh<THREE.BufferGeometry, THREE.MeshLambertMaterial> | null;
    dashed: THREE.Line<THREE.BufferGeometry, THREE.LineDashedMaterial> | null;
    arrow: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
    width: number;
  }
  const drawn: Drawn[] = g.lines.map((l) => {
    const width = 0.13 + 0.95 * Math.sqrt(l.share);
    let solid: Drawn["solid"] = null;
    let dashed: Drawn["dashed"] = null;
    if (l.dashed) {
      const geo = own(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(), new THREE.Vector3(1, 0, 0)]));
      dashed = new THREE.Line(geo, own(new THREE.LineDashedMaterial({ dashSize: 1.2, gapSize: 0.9, transparent: true })));
      world.add(dashed);
    } else {
      solid = new THREE.Mesh(pipe, own(new THREE.MeshLambertMaterial({ transparent: true })));
      world.add(solid);
    }
    const arrow = new THREE.Mesh(head, own(new THREE.MeshBasicMaterial({ transparent: true })));
    arrow.scale.setScalar(Math.max(0.28, width * 1.5));
    world.add(arrow);
    return { solid, dashed, arrow, width };
  });

  // Dots moving along the larger flows, the way the money went.
  const flowing = g.lines
    .map((_, i) => i)
    .filter((i) => g.lines[i]!.share > 0.004)
    .sort((a, b) => g.lines[b]!.share - g.lines[a]!.share)
    .slice(0, 160);
  const dotsGeo = own(new THREE.BufferGeometry());
  dotsGeo.setAttribute("position", new THREE.BufferAttribute(new Float32Array(flowing.length * 3), 3));
  const dots = new THREE.Points(dotsGeo, own(new THREE.PointsMaterial({ size: 1.5, sizeAttenuation: true, transparent: true, opacity: 0.95 })));
  dots.visible = !still && flowing.length > 0;
  dots.frustumCulled = false;
  world.add(dots);

  // Names: the start, the largest points, and whatever is pointed at or chosen.
  const bySize = g.points.map((_, k) => k).sort((a, b) => Number(g.points[b]!.node.seed) - Number(g.points[a]!.node.seed) || g.points[b]!.share - g.points[a]!.share);
  const rank = new Map(bySize.map((k, i) => [k, i]));
  const named = new Set(bySize.slice(0, NAMED));
  g.points.forEach((p, k) => {
    if (p.style === "exchange" || p.style === "sanctioned" || p.style === "crime" || p.style === "mixer") named.add(k);
  });
  const nameEls = new Map<number, HTMLElement>();
  const nameText = (k: number) => {
    const p = g.points[k]!;
    const amount = nodeAmount(p.node);
    const sky = state.kind === "skyline" && !state.flat;
    return sky && amount > 0n && p.node.asset ? `${pointName(g, k)} · ${formatAmount(amount, p.node.asset)}` : pointName(g, k);
  };
  const nameEl = (k: number) => {
    let el = nameEls.get(k);
    if (!el) {
      el = document.createElement("div");
      el.className = "scene-name";
      el.textContent = nameText(k);
      names.appendChild(el);
      nameEls.set(k, el);
    }
    return el;
  };
  const renames = () => {
    for (const [k, el] of nameEls) {
      el.textContent = nameText(k);
      delete el.dataset.w;
    }
  };

  // ---- camera: turns freely in every direction, around a point it looks at ----
  const view: View = { target: new THREE.Vector3(), around: 0, tilt: 1, distance: 200 };
  let flight: { from: View; to: View; start: number; ms: number } | null = null;
  let idle = false;
  const applyView = () => {
    const s = Math.sin(view.tilt);
    camera.position.set(view.target.x + view.distance * s * Math.sin(view.around), view.target.y + view.distance * Math.cos(view.tilt), view.target.z + view.distance * s * Math.cos(view.around));
    camera.lookAt(view.target);
  };
  const fly = (goal: Partial<View>, ms = 900) => {
    flight = {
      from: { ...view, target: view.target.clone() },
      to: { target: goal.target ?? view.target.clone(), around: goal.around ?? view.around, tilt: goal.tilt ?? view.tilt, distance: goal.distance ?? view.distance },
      start: performance.now(),
      ms: still ? 0 : ms,
    };
  };
  const layoutNow = () => (state.flat || state.kind === "skyline" ? board.at : orbits.at);
  const homeView = (): View => {
    const at = layoutNow();
    const box = new THREE.Box3();
    const v = new THREE.Vector3();
    for (let i = 0; i < at.length; i += 3) box.expandByPoint(v.set(at[i]!, at[i + 1]!, at[i + 2]!));
    if (n === 0) box.expandByPoint(v.set(0, 0, 0));
    const target = box.getCenter(new THREE.Vector3());
    const radius = Math.max(40, box.getSize(new THREE.Vector3()).length() / 2);
    const fit = (radius / Math.tan((camera.fov * Math.PI) / 360)) * (camera.aspect < 1 ? 1.25 / camera.aspect : 1.12);
    if (state.flat) return { target, around: 0, tilt: 0.03, distance: fit * 0.95 };
    if (state.kind === "skyline") return { target, around: -0.38, tilt: 0.9, distance: fit * 1.12 };
    return { target, around: 0, tilt: 0.86, distance: fit * 0.95 };
  };

  // ---- the ground and the rings ----
  const disposeGuides = () => {
    guides.traverse((o) => {
      const m = o as THREE.Mesh;
      m.geometry?.dispose();
      (m.material as THREE.Material | undefined)?.dispose();
    });
    scene.remove(guides);
    for (const gn of guideNames) gn.el.remove();
    guideNames = [];
  };
  const guideName = (text: string, x: number, y: number, z: number) => {
    const el = document.createElement("div");
    el.className = "scene-name scene-guide";
    el.textContent = text;
    names.appendChild(el);
    guideNames.push({ el, at: new THREE.Vector3(x, y, z) });
  };
  const buildGuides = () => {
    disposeGuides();
    guides = new THREE.Group();
    scene.add(guides);
    if (state.flat || n === 0) return;
    const rule = new THREE.Color(pal.muted);
    const every = g.steps > 16 ? 5 : 1;
    const stepName = (h: number) => (h === 0 ? "Start" : `Step ${h}`);
    if (state.kind === "skyline") {
      const back = trace.direction === "backward";
      board.stripX.forEach((x, h) => {
        const strip = new THREE.Mesh(
          new THREE.PlaneGeometry(board.stripWidth * 0.92, board.depth),
          new THREE.MeshBasicMaterial({ color: rule, transparent: true, opacity: h % 2 ? 0.16 : 0.09, side: THREE.DoubleSide, depthWrite: false }),
        );
        strip.rotation.x = -Math.PI / 2;
        strip.position.set(x, -0.7, 0);
        guides.add(strip);
        if (h % every === 0) guideName(stepName(h), x, 0, board.depth / 2 + 5);
      });
      guideName(back ? "← where it came from" : "further from the start →", 0, 0, board.depth / 2 + 14);
      guideName("taller = more of the traced amount", (board.stripX[0] ?? 0) - board.stripWidth * 0.5 - 6, 14, -board.depth / 2);
    } else {
      for (let h = 1; h <= g.steps; h++) {
        const pts: THREE.Vector3[] = [];
        for (let i = 0; i <= 120; i++) {
          const a = (i / 120) * Math.PI * 2;
          pts.push(new THREE.Vector3(Math.cos(a) * orbits.ring[h]!, -h * orbits.drop, Math.sin(a) * orbits.ring[h]!));
        }
        guides.add(new THREE.Line(new THREE.BufferGeometry().setFromPoints(pts), new THREE.LineBasicMaterial({ color: rule, transparent: true, opacity: 0.45 })));
        if (h % every === 0) guideName(stepName(h), 0, -h * orbits.drop, orbits.ring[h]! + 3);
      }
    }
  };

  const colours = () => {
    pal = readPalette();
    scene.background = new THREE.Color(pal.surface);
    scene.fog = new THREE.FogExp2(pal.surface, 0.0016);
    g.points.forEach((p, k) => {
      marks[k]!.material.color.set(pal.nodes[p.style]);
      towerMeshes[k]!.material.color.set(pal.nodes[p.style]);
    });
    for (const r of seedRings) r.material.color.set(pal.amber);
    for (const d of drawn) d.arrow.material.color.set(pal.ink);
    dots.material.color.set(pal.amber);
    buildGuides();
  };

  const retarget = (instant: boolean) => {
    from.set(pos);
    to.set(layoutNow());
    morph = instant || still ? 1 : 0;
    morphStart = performance.now();
    if (morph === 1) pos.set(to);
    if (instant || still) towers = state.kind === "skyline" && !state.flat ? 1 : 0;
    buildGuides();
    renames();
    const h = homeView();
    if (instant) {
      flight = null;
      view.target.copy(h.target);
      view.around = h.around;
      view.tilt = h.tilt;
      view.distance = h.distance;
    } else fly(h, 1100);
    idle = !still && state.kind === "orbits" && !state.flat;
  };

  // ---- frame ----
  const a = new THREE.Vector3();
  const b = new THREE.Vector3();
  const d = new THREE.Vector3();
  const u = new THREE.Vector3();
  const up = new THREE.Vector3(0, 1, 0);
  const amber = new THREE.Color();
  const trail = new THREE.Color();
  const black = new THREE.Color(0, 0, 0);
  let hovered = -1;
  /** Where a line meets a point: on the ground under a tower, else the point itself. */
  const foot = (k: number, out: THREE.Vector3) => out.set(pos[k * 3]!, pos[k * 3 + 1]! + 0.15 * towers, pos[k * 3 + 2]!);
  const shown = (k: number) => state.cut === null || (g.points[k]!.time ?? -Infinity) <= state.cut;
  const lineShown = (i: number) => state.cut === null || (g.lines[i]!.time ?? -Infinity) <= state.cut;
  let raf = 0;
  let width = 0;
  let height = 0;
  const frame = (now: number) => {
    raf = requestAnimationFrame(frame);
    if (width === 0 || height === 0) return;
    if (morph < 1) {
      morph = Math.min(1, (now - morphStart) / 1000);
      const k = ease(morph);
      for (let i = 0; i < pos.length; i++) pos[i] = from[i]! + (to[i]! - from[i]!) * k;
    }
    const towerGoal = state.kind === "skyline" && !state.flat ? 1 : 0;
    towers += (towerGoal - towers) * (still ? 1 : 0.09);
    if (Math.abs(towerGoal - towers) < 0.002) towers = towerGoal;
    if (idle && !flight) view.around += 0.0016;
    if (flight) {
      const x = flight.ms ? Math.min(1, (now - flight.start) / flight.ms) : 1;
      const k = ease(x);
      view.target.lerpVectors(flight.from.target, flight.to.target, k);
      view.around = flight.from.around + (flight.to.around - flight.from.around) * k;
      view.tilt = flight.from.tilt + (flight.to.tilt - flight.from.tilt) * k;
      view.distance = flight.from.distance + (flight.to.distance - flight.from.distance) * k;
      if (x >= 1) flight = null;
    }
    applyView();
    amber.set(pal.amber);
    trail.set(pal.trail);
    const lit = state.lit;
    for (let k = 0; k < n; k++) {
      const p = g.points[k]!;
      const m = marks[k]!;
      m.position.set(pos[k * 3]!, pos[k * 3 + 1]! + p.tower * towers, pos[k * 3 + 2]!);
      const on = shown(k);
      const bright = !lit || lit.points.has(k);
      const hot = k === state.selected || k === hovered;
      m.material.opacity = on ? (bright ? 1 : 0.16) : 0.03;
      m.scale.setScalar(p.radius * (hot ? 1.35 : 1));
      m.material.emissive.copy(hot || (lit && bright) ? amber : black);
      m.material.emissiveIntensity = hot ? 0.55 : 0.3;
      if (!still && p.node.seed) m.rotation.y = now * 0.0004;
      const tower = towerMeshes[k]!;
      if (towers > 0.01) {
        const h = Math.max(0.01, p.tower * towers);
        const w = Math.max(2.4, p.radius * 1.5);
        tower.visible = true;
        tower.scale.set(w, h, w);
        tower.position.set(pos[k * 3]!, h / 2 - 0.5, pos[k * 3 + 2]!);
        tower.material.opacity = on ? (bright ? 0.96 : 0.14) : 0.02;
        tower.material.emissive.copy(hot ? amber : black);
        tower.material.emissiveIntensity = 0.35;
      } else tower.visible = false;
    }
    const dotAt = dotsGeo.getAttribute("position") as THREE.BufferAttribute;
    drawn.forEach((line, i) => {
      const l = g.lines[i]!;
      foot(l.source, a);
      foot(l.target, b);
      d.subVectors(b, a);
      const len = d.length() || 0.001;
      u.copy(d).divideScalar(len);
      const on = lineShown(i);
      const bright = !lit || lit.lines.has(i);
      const opacity = on ? (bright ? (lit ? 1 : 0.8) : 0.07) : 0.015;
      const colour = lit && bright ? amber : trail;
      if (line.dashed) {
        const at = line.dashed.geometry.getAttribute("position") as THREE.BufferAttribute;
        at.setXYZ(0, a.x, a.y, a.z);
        at.setXYZ(1, b.x, b.y, b.z);
        at.needsUpdate = true;
        line.dashed.geometry.computeBoundingSphere();
        line.dashed.computeLineDistances();
        line.dashed.material.opacity = opacity;
        line.dashed.material.color.copy(colour);
      } else if (line.solid) {
        const w = line.width * (lit && bright ? 1.5 : 1);
        line.solid.position.copy(a).addScaledVector(d, 0.5);
        line.solid.quaternion.setFromUnitVectors(up, u);
        line.solid.scale.set(w, len, w);
        line.solid.material.opacity = opacity;
        line.solid.material.color.copy(colour);
      }
      line.arrow.position.copy(a).addScaledVector(d, 0.6);
      line.arrow.quaternion.setFromUnitVectors(up, u);
      line.arrow.material.opacity = on ? (bright ? 0.95 : 0.06) : 0;
      line.arrow.visible = len > 3;
    });
    if (dots.visible) {
      flowing.forEach((i, k) => {
        const l = g.lines[i]!;
        const on = lineShown(i) && (!lit || lit.lines.has(i));
        if (!on) {
          dotAt.setXYZ(k, 0, -99999, 0);
          return;
        }
        foot(l.source, a);
        foot(l.target, b);
        const f = (now * 0.00028 + i * 0.37) % 1;
        dotAt.setXYZ(k, a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, a.z + (b.z - a.z) * f);
      });
      dotAt.needsUpdate = true;
    }
    renderer.render(scene, camera);

    // Names over the picture: the most important first, none over another.
    const want = new Set(named);
    if (state.selected >= 0) want.add(state.selected);
    if (hovered >= 0) want.add(hovered);
    for (const [k, el] of nameEls) if (!want.has(k)) el.style.display = "none";
    const order = (k: number) => (k === hovered ? -3 : k === state.selected ? -2 : g.points[k]!.node.seed ? -1 : (rank.get(k) ?? 0));
    const placed: [number, number, number][] = [];
    // The boxes drawn over the picture (scene choice and legend, hints, the tour, tools): no name goes under them.
    const box = names.getBoundingClientRect();
    const covers = [...(names.parentElement?.querySelectorAll(".scene-top, .scene-hint, .scene-note, .scene-tour, .scene-bar") ?? [])].map((e) => {
      const r = e.getBoundingClientRect();
      return { l: r.left - box.left - 4, r: r.right - box.left + 4, t: r.top - box.top - 4, b: r.bottom - box.top + 4 };
    });
    // A name is drawn above its point (`.scene-name`: translate(-50%, -150%), about 20 px high).
    const underCover = (x: number, y: number, w: number, above: boolean) => {
      const top = above ? y - 30 : y - 10;
      return covers.some((c) => x + w / 2 > c.l && x - w / 2 < c.r && top + 20 > c.t && top < c.b);
    };
    for (const k of [...want].sort((x, y) => order(x) - order(y))) {
      const el = nameEl(k);
      a.copy(marks[k]!.position).project(camera);
      let show = a.z < 1 && shown(k) && (!lit || lit.points.has(k) || k === hovered) && Math.abs(a.x) < 1.02 && Math.abs(a.y) < 1.02;
      const x = ((a.x + 1) / 2) * width;
      const y = ((1 - a.y) / 2) * height - 6;
      const w = Number(el.dataset.w ?? (el.dataset.w = String(Math.min(260, 14 + (el.textContent ?? "").length * 6.6))));
      if (show) for (const q of placed) if (Math.abs(q[0] - x) < (q[2] + w) / 2 + 4 && Math.abs(q[1] - y) < 24) show = false;
      if (show && underCover(x, y, w, true)) show = false;
      el.style.display = show ? "block" : "none";
      if (show) {
        placed.push([x, y, w]);
        el.style.left = `${x}px`;
        el.style.top = `${y}px`;
        el.classList.toggle("hot", k === state.selected || k === hovered);
      }
    }
    for (const gn of guideNames) {
      a.copy(gn.at).project(camera);
      const gx = ((a.x + 1) / 2) * width;
      const gy = ((1 - a.y) / 2) * height;
      const gw = Math.min(260, 14 + (gn.el.textContent ?? "").length * 6.6);
      const show = a.z < 1 && Math.abs(a.x) < 1 && Math.abs(a.y) < 1 && !underCover(gx, gy, gw, false);
      gn.el.style.display = show ? "block" : "none";
      if (show) {
        gn.el.style.left = `${gx}px`;
        gn.el.style.top = `${gy}px`;
      }
    }
  };

  // ---- input ----
  const ray = new THREE.Raycaster();
  const mouse = new THREE.Vector2();
  const pick = (e: { clientX: number; clientY: number }): number => {
    const r = canvas.getBoundingClientRect();
    mouse.set(((e.clientX - r.left) / r.width) * 2 - 1, -((e.clientY - r.top) / r.height) * 2 + 1);
    ray.setFromCamera(mouse, camera);
    const targets: THREE.Object3D[] = marks.filter((_, k) => shown(k));
    if (towers > 0.5) towerMeshes.forEach((m, k) => shown(k) && targets.push(m));
    const hit = ray.intersectObjects(targets, false)[0];
    return hit ? (hit.object.userData.point as number) : -1;
  };
  const pointers = new Map<number, PointerEvent>();
  let drag: { x: number; y: number; moved: number; pan: boolean } | null = null;
  let pinch = 0;
  const touched = () => {
    idle = false;
    flight = null;
  };
  const onDown = (e: PointerEvent) => {
    canvas.setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, e);
    drag = { x: e.clientX, y: e.clientY, moved: 0, pan: e.button === 2 || e.shiftKey || state.flat };
    touched();
    if (pointers.size === 2) {
      const [p, q] = [...pointers.values()];
      pinch = Math.hypot(p!.clientX - q!.clientX, p!.clientY - q!.clientY);
    }
  };
  const onMove = (e: PointerEvent) => {
    if (pointers.has(e.pointerId) && drag) {
      pointers.set(e.pointerId, e);
      if (pointers.size === 2) {
        const [p, q] = [...pointers.values()];
        const gap = Math.hypot(p!.clientX - q!.clientX, p!.clientY - q!.clientY);
        if (pinch && gap) view.distance = Math.max(12, Math.min(1500, (view.distance * pinch) / gap));
        pinch = gap;
        return;
      }
      const dx = e.clientX - drag.x;
      const dy = e.clientY - drag.y;
      drag.x = e.clientX;
      drag.y = e.clientY;
      drag.moved += Math.abs(dx) + Math.abs(dy);
      if (drag.pan) {
        const k = view.distance * 0.0016;
        camera.updateMatrix();
        a.setFromMatrixColumn(camera.matrix, 0).multiplyScalar(-dx * k);
        b.setFromMatrixColumn(camera.matrix, 1).multiplyScalar(dy * k);
        view.target.add(a).add(b);
      } else {
        view.around -= dx * 0.006;
        view.tilt = Math.max(0.03, Math.min(Math.PI - 0.03, view.tilt - dy * 0.006));
      }
    } else {
      const h = pick(e);
      if (h !== hovered) {
        hovered = h;
        canvas.classList.toggle("pick", h >= 0);
      }
    }
  };
  const onUp = (e: PointerEvent) => {
    if (pointers.has(e.pointerId) && drag && drag.moved < 5 && pointers.size === 1) {
      const h = pick(e);
      onPick(h >= 0 ? h : null);
    }
    pointers.delete(e.pointerId);
    pinch = 0;
  };
  const onLeave = () => {
    hovered = -1;
    canvas.classList.remove("pick");
  };
  const onMenu = (e: Event) => e.preventDefault();
  const pointView = (k: number): Partial<View> => ({
    target: new THREE.Vector3(pos[k * 3]!, pos[k * 3 + 1]! + g.points[k]!.tower * towers, pos[k * 3 + 2]!),
    distance: state.flat ? view.distance : Math.min(view.distance, 78),
  });
  const onDouble = (e: MouseEvent) => {
    const h = pick(e);
    if (h >= 0) fly(pointView(h));
  };
  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    touched();
    view.distance = Math.max(12, Math.min(1500, view.distance * Math.exp(e.deltaY * (e.deltaMode ? 30 : 1) * 0.0012)));
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const k = e.key;
    if (k === "ArrowLeft") view.around -= 0.12;
    else if (k === "ArrowRight") view.around += 0.12;
    else if (k === "ArrowUp") view.tilt = Math.max(0.03, view.tilt - 0.1);
    else if (k === "ArrowDown") view.tilt = Math.min(Math.PI - 0.03, view.tilt + 0.1);
    else if (k === "+" || k === "=") view.distance = Math.max(12, view.distance * 0.85);
    else if (k === "-") view.distance = Math.min(1500, view.distance * 1.18);
    else if (k === "r" || k === "R") {
      idle = false;
      fly(homeView());
      e.preventDefault();
      return;
    } else if ((k === "f" || k === "F") && state.selected >= 0) {
      idle = false;
      fly(pointView(state.selected));
      e.preventDefault();
      return;
    } else if (k === "Escape") onPick(null);
    else return;
    touched();
    e.preventDefault();
  };
  canvas.addEventListener("pointerdown", onDown);
  canvas.addEventListener("pointermove", onMove);
  canvas.addEventListener("pointerup", onUp);
  canvas.addEventListener("pointercancel", onUp);
  canvas.addEventListener("pointerleave", onLeave);
  canvas.addEventListener("contextmenu", onMenu);
  canvas.addEventListener("dblclick", onDouble);
  canvas.addEventListener("wheel", onWheel, { passive: false });
  canvas.addEventListener("keydown", onKey);

  const resize = () => {
    width = canvas.clientWidth;
    height = canvas.clientHeight;
    if (width === 0 || height === 0) return;
    const firstSize = camera.aspect === 1 && !sized;
    renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
    if (firstSize) {
      sized = true;
      retarget(true);
    }
  };
  let sized = false;
  const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(resize);
  ro?.observe(canvas);
  const scheme = window.matchMedia?.("(prefers-color-scheme: dark)");
  scheme?.addEventListener("change", colours);

  colours();
  resize();
  if (!sized) retarget(true);
  raf = requestAnimationFrame(frame);

  return {
    set(next, instant = false) {
      const moved = (next.kind !== undefined && next.kind !== state.kind) || (next.flat !== undefined && next.flat !== state.flat);
      Object.assign(state, next);
      if (moved) retarget(instant);
    },
    home() {
      idle = false;
      fly(homeView());
    },
    flyTo(point) {
      idle = false;
      fly(pointView(point), 1000);
    },
    dispose() {
      cancelAnimationFrame(raf);
      ro?.disconnect();
      scheme?.removeEventListener("change", colours);
      canvas.removeEventListener("pointerdown", onDown);
      canvas.removeEventListener("pointermove", onMove);
      canvas.removeEventListener("pointerup", onUp);
      canvas.removeEventListener("pointercancel", onUp);
      canvas.removeEventListener("pointerleave", onLeave);
      canvas.removeEventListener("contextmenu", onMenu);
      canvas.removeEventListener("dblclick", onDouble);
      canvas.removeEventListener("wheel", onWheel);
      canvas.removeEventListener("keydown", onKey);
      disposeGuides();
      for (const el of nameEls.values()) el.remove();
      for (const x of owned) x.dispose();
      renderer.dispose();
    },
  };
}

/** The 2D outline of a point's 3D shape, for the legend. */
function ShapeMark({ shape, colour }: { shape: SceneShape; colour: string }) {
  const common = { fill: colour };
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      {shape === "gem" && <path d="M8 1 14 4.5V11.5L8 15 2 11.5V4.5Z" {...common} stroke="var(--amber)" strokeWidth="1.5" />}
      {shape === "diamond" && <path d="M8 1 15 8 8 15 1 8Z" {...common} />}
      {shape === "cube" && <rect x="2.5" y="2.5" width="11" height="11" {...common} />}
      {shape === "pyramid" && <path d="M8 2 15 14H1Z" {...common} />}
      {shape === "ring" && <circle cx="8" cy="8" r="5" fill="none" stroke={colour} strokeWidth="3.5" />}
      {shape === "ball" && <circle cx="8" cy="8" r="6" {...common} />}
      {shape === "hollow" && <circle cx="8" cy="8" r="6" fill="none" stroke={colour} strokeWidth="1.5" strokeDasharray="2 2" />}
    </svg>
  );
}

export interface Scene3DProps {
  trace: Trace;
  /** The chosen lead and its route (ids of the graph), lit in the scene. */
  lead: number | null;
  path: { nodes: Set<string>; edges: Set<string> } | null;
  /** The graph node selected on the board. */
  selected: string | null;
  onSelect: (node: string | null) => void;
  onChooseLead: (lead: number) => void;
}

export default function Scene3D({ trace, lead, path, selected, onSelect, onChooseLead }: Scene3DProps) {
  const g = useMemo(() => sceneGraph(trace), [trace]);
  const canvas = useRef<HTMLCanvasElement>(null);
  const names = useRef<HTMLDivElement>(null);
  const stage = useRef<Stage | null>(null);
  const [failed, setFailed] = useState(false);
  const [kind, setKind] = useState<SceneKind>(loadSceneKind);
  const [flat, setFlat] = useState(false);
  const [playing, setPlaying] = useState(false);
  /** How far through the trace's time the scene shows, 0 to 1000; 1000 is the whole trace. */
  const [moment, setMoment] = useState(1000);
  /** Follow the money: the step shown; null when the flight is not on. */
  const [tourAt, setTourAt] = useState<number | null>(null);
  const onSelectRef = useRef(onSelect);
  onSelectRef.current = onSelect;

  const lit = useMemo(() => {
    if (!path) return null;
    const points = new Set<number>();
    const lines = new Set<number>();
    for (const id of path.nodes) {
      const k = g.index.get(id);
      if (k !== undefined) points.add(k);
    }
    g.lines.forEach((l, i) => {
      if (path.edges.has(l.id)) lines.add(i);
    });
    return { points, lines };
  }, [g, path]);
  const selectedPoint = selected !== null ? (g.index.get(selected) ?? -1) : -1;
  const cut = moment >= 1000 ? null : timeAt(g, moment / 1000);

  useEffect(() => {
    if (!canvas.current || !names.current) return;
    try {
      stage.current = createStage(canvas.current, names.current, trace, g, (k) => onSelectRef.current(k === null ? null : g.points[k]!.id), {
        kind,
        flat,
        lit,
        selected: selectedPoint,
        cut,
      });
    } catch {
      // No WebGL here (an old graphics driver, or it is switched off): say so, draw nothing.
      setFailed(true);
      return;
    }
    return () => {
      stage.current?.dispose();
      stage.current = null;
    };
    // The scene is built once per trace; what changes after is passed on below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [g, trace]);
  useEffect(() => stage.current?.set({ kind, flat }), [kind, flat]);
  useEffect(() => stage.current?.set({ lit, selected: selectedPoint, cut }), [lit, selectedPoint, cut]);

  // Play over time: the slider runs from the first transfer to the last.
  useEffect(() => {
    if (!playing) return;
    const start = performance.now();
    let raf = requestAnimationFrame(function tick(now) {
      const f = Math.min(1, (now - start) / PLAY_MS);
      setMoment(Math.round(f * 1000));
      if (f >= 1) setPlaying(false);
      else raf = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(raf);
  }, [playing]);

  // Follow the money: the chosen lead's story (lib/story.ts), one step at a time.
  const route = useMemo(() => (lead === null ? null : storyRoute(trace, lead)), [trace, lead]);
  const tourSteps = useMemo(() => {
    if (!route) return [];
    const steps: { text: string; basis: string | null; node: string | null }[] = [{ text: route.intro, basis: null, node: trace.graph.nodes.find((x) => x.seed)?.id ?? null }];
    for (const s of route.steps) {
      const last = s.rows[s.rows.length - 1];
      const far = last ? (trace.direction === "forward" ? last.to.node : last.from.node) : null;
      steps.push({ text: `${s.rest ? `${s.rest} ` : ""}${s.text}${s.time !== null ? ` (${formatUtcDate(s.time)})` : ""}`, basis: basisText(s.basis), node: far });
    }
    const endNode = trace.graph.nodes.find((x) => x.lead && (x.lead.index === route.lead || x.lead.others.includes(route.lead)))?.id ?? null;
    steps.push({ text: `${route.end.kind}: ${route.end.title}. ${route.end.meaning}`, basis: `${route.end.claimKind}: ${route.end.claimText}`, node: endNode });
    return steps;
  }, [route, trace]);
  const defaultLead = useMemo(() => {
    let best = -1;
    trace.leads.forEach((l, i) => {
      const better = (x: number) => {
        const o = trace.leads[x]!;
        const rank = (y: typeof o) => (y.kind.kind === "endpoint" ? (y.category === "exchange" ? 2 : 1) : 0);
        return rank(l) > rank(o) || (rank(l) === rank(o) && l.equiv > o.equiv);
      };
      if (best < 0 || better(best)) best = i;
    });
    return best;
  }, [trace]);
  const startTour = () => {
    if (lead === null) {
      if (defaultLead < 0) return;
      onChooseLead(defaultLead);
    }
    setTourAt(0);
  };
  const tourStep = tourAt !== null ? tourSteps[Math.min(tourAt, tourSteps.length - 1)] : undefined;
  useEffect(() => {
    if (tourAt === null || !tourStep?.node) return;
    const k = g.index.get(tourStep.node);
    if (k !== undefined) stage.current?.flyTo(k);
  }, [tourAt, tourStep?.node, g]);
  // The flight ends when the lead it tells is no longer the one chosen.
  useEffect(() => {
    if (lead === null) setTourAt(null);
  }, [lead]);

  const styles = useMemo(() => [...new Set(g.points.map((p) => p.style))], [g]);
  const dashedKinds = useMemo(() => {
    const change = g.lines.some((l) => l.edge.role.role === "change");
    const bridge = g.lines.some((l) => l.edge.role.role === "bridge");
    return [change ? "change (inferred)" : null, bridge ? "a cross-chain link" : null].filter((x) => x !== null).join(" or ");
  }, [g]);
  const choose = (k: SceneKind) => {
    setKind(k);
    storeSceneKind(k);
    setFlat(false);
  };
  const when = cut === null ? "whole trace" : formatUtc(cut);
  const hint = flat
    ? "The flat board. Drag to move around, scroll to zoom."
    : kind === "skyline"
      ? "A taller tower carried more of the traced amount. Drag to turn, scroll to zoom, click a tower for its details."
      : "Each ring is one step further from the start. Drag to turn, scroll to zoom, click a point for its details.";

  if (failed)
    return (
      <div className="scene scene-failed" role="status">
        <p>
          <strong>This computer cannot draw the 3D view.</strong> Its graphics do not offer what the view needs (WebGL). The Story and River tabs show the
          same trace, and every lead is listed with the results.
        </p>
      </div>
    );

  return (
    <div className="scene" data-scene={flat ? "board" : kind}>
      <canvas
        ref={canvas}
        className="scene-canvas"
        tabIndex={0}
        aria-label={`3D view of the trace, ${flat ? "flattened to the board" : kind === "skyline" ? "as a skyline" : "as orbits"}: ${g.points.length} points. Drag or use the arrow keys to turn it, plus and minus to zoom, R to reset the view. Every lead is also listed with the results.`}
      />
      <div className="scene-names" ref={names} aria-hidden="true" />
      <div className="scene-top">
        <div className="scene-kinds" role="group" aria-label="Scene">
          <button type="button" aria-pressed={kind === "skyline" && !flat} onClick={() => choose("skyline")} title="The board on the ground, each point a tower as tall as the amount that passed through it">
            Skyline
          </button>
          <button type="button" aria-pressed={kind === "orbits" && !flat} onClick={() => choose("orbits")} title="The start in the middle, each step a wider ring">
            Orbits
          </button>
        </div>
        <ul className="scene-legend" aria-label="What the shapes mean">
          {styles.map((s: NodeStyleKey) => (
            <li key={s}>
              <ShapeMark shape={g.points.find((p) => p.style === s)!.shape} colour={`var(--n-${s})`} />
              {NODE_STYLES[s].name}
            </li>
          ))}
          <li>
            <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
              <path d="M1 8H15" stroke="var(--trail)" strokeWidth="3" />
            </svg>
            Transfer; thicker = more
          </li>
          {dashedKinds && (
            <li>
              <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
                <path d="M1 8H15" stroke="var(--trail)" strokeWidth="1.5" strokeDasharray="3 2" />
              </svg>
              Dashed: {dashedKinds}
            </li>
          )}
        </ul>
      </div>
      {g.left > 0 && tourAt === null && (
        <p className="scene-note" role="status">
          Showing the {g.points.length} points that carried the most; {g.left} smaller ones are left out here. Every lead is listed with the results.
        </p>
      )}
      {tourStep && tourAt !== null && (
        <div className="scene-tour" role="status" aria-live="polite">
          <p>
            <strong>{tourAt === 0 ? "The start." : tourAt === tourSteps.length - 1 ? "The end." : `Step ${tourAt} of ${tourSteps.length - 2}.`}</strong> {tourStep.text}
          </p>
          {tourStep.basis && <p className="scene-basis">{tourStep.basis}</p>}
          <div className="scene-tour-row">
            <button type="button" disabled={tourAt === 0} onClick={() => setTourAt(tourAt - 1)}>
              Back
            </button>
            <button type="button" disabled={tourAt >= tourSteps.length - 1} onClick={() => setTourAt(tourAt + 1)}>
              Next step
            </button>
            <span className="scene-gap" />
            <button
              type="button"
              onClick={() => {
                setTourAt(null);
                stage.current?.home();
              }}
            >
              End
            </button>
          </div>
        </div>
      )}
      <p className="scene-hint">{hint}</p>
      <div className="scene-bar" role="toolbar" aria-label="3D view tools">
        <button type="button" aria-pressed={playing} disabled={g.from === null || g.from === g.to} onClick={() => setPlaying(!playing)}>
          {playing ? "Pause" : "Play over time"}
        </button>
        <input
          type="range"
          min={0}
          max={1000}
          value={moment}
          disabled={g.from === null || g.from === g.to}
          aria-label="Show the trace up to this moment"
          aria-valuetext={when}
          onChange={(e) => {
            setPlaying(false);
            setMoment(Number(e.target.value));
          }}
        />
        <span className="scene-when">{when}</span>
        <button type="button" aria-pressed={tourAt !== null} disabled={trace.leads.length === 0} onClick={() => (tourAt !== null ? setTourAt(null) : startTour())}>
          Follow the money
        </button>
        <button type="button" aria-pressed={flat} onClick={() => setFlat(!flat)}>
          {flat ? "Lift to 3D" : "Flatten to 2D"}
        </button>
        <button type="button" onClick={() => stage.current?.home()}>
          Reset view
        </button>
      </div>
    </div>
  );
}
