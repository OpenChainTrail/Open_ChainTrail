// The 3D view of a trace (ADR-0054): Deep Orbit, drawn with three.js from lib/scene3d.ts. The
// start is a glowing core, each step from it a ring, and bits travel every line the way the money
// moved. It shares the board's selection (a click chooses the point, and the lead that ends
// there), lights the chosen lead's route, tells the chosen lead's story as a flight ("Follow the
// money", the Story view's own sentences) and plays the trace in the order it happened. Loaded
// only when the 3D tab is opened (its own chunk).
//
// Orbit, Fly and Ride (ADR-0076): the same scene seen from outside (turned around its middle),
// flown through like a game (lib/firstPerson.ts: the speed capped, the horizon level), or ridden
// along the chosen lead's route from the start to its end, a card at each stop saying what the
// Route tab says of that point.
//
// Display only: neither a position nor the motion states anything the 2D views do not state.
// Solid lines are transfers, dashed lines are change (our inference) or cross-chain links, as
// `SceneLine.dashed` says. The scene is a night sky in the dark theme and ink on the page in the
// light one (`Palette.night`, set by `.scene` in styles.css); its night colours are the dark
// palette's, set on `.scene` in styles.css.

import { traceMark } from "../lib/join";
import { type MutableRefObject, type PointerEvent as ReactPointerEvent, useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { formatAmount, formatUtc, formatUtcDate, shortId } from "../lib/format";
import { NODE_STYLES, type NodeStyleKey } from "../lib/meaning";
import type { Trace } from "../lib/model";
import { type SceneGraph, type SceneShape, bitCount, mainRoutes, orbitAt, orbitLayout, playMoment, sceneGraph, timeAt, tourEnds } from "../lib/scene3d";
import { basisText, storyRoute } from "../lib/story";
import { onThemeChange, useTheme } from "../lib/theme";
import { useMotion } from "../lib/motion";
import { opensOnMainRoutes } from "../lib/river";
import { MARK_COLOURS, MARK_WORDS, type MarkColour } from "../lib/workspace";
import {
  type Eye,
  type FlyInput,
  LOOK_PER_PX,
  PITCH_LIMIT,
  RIDE_MS,
  SCENE_MODES,
  type SceneMode,
  compassAngle,
  compassWords,
  drawnSimpler,
  eyeBetween,
  eyeLooking,
  flyStep,
  lookVector,
  mapPlace,
  rideCard,
  rideEye,
  rideStops,
  wrap,
} from "../lib/firstPerson";

const reducedMotion = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
/** How long "Play over time" takes, start to end. */
const PLAY_MS = 14_000;
/** Names shown without being pointed at: the start, and the points that carried the most. */
const NAMED = 9;
/** A name's height over the picture (`.scene-name`: a 17 px line, padding and border). */
const NAME_H = 21;
/** Pieces a curved line is drawn in, and the points of a bit's tail. */
const PIECES = 12;
const TAIL = 3;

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
  lit: Lit | null;
  selected: number;
  cut: number | null;
  /** "Main routes only": the points kept; null shows every point. */
  main: Set<number> | null;
  paused: boolean;
  /** Points the workspace leaves out (ADR-0073); null leaves none out. */
  gone: Set<number> | null;
  /** The investigator's marks (ADR-0073). */
  flags: Map<number, MarkColour> | null;
}

interface Stage {
  set(next: Partial<StageState>): void;
  /** Reads the colours again: the theme changed. */
  recolour(): void;
  home(): void;
  flyTo(point: number): void;
  /** Where a point is in the window, or null where it is not on screen. */
  placeOf(point: number): { x: number; y: number } | null;
  /** The scene as it stands, with its names, drawn on a new canvas (for a report). */
  picture(): HTMLCanvasElement | null;
  /** A snip (ADR-0075): the scene from where the camera is now, with its names, without the
   * investigator's marks; and the points in view. */
  snap(): { canvas: HTMLCanvasElement; points: number[] } | null;
  /** How the camera moves (ADR-0076): around the middle, flying, or riding a route. */
  setMode(mode: SceneMode): void;
  /** A ride's stops, as points of the scene (-1: a point the scene leaves out). */
  setRide(points: number[]): void;
  /** Ride on (or back) to this stop. */
  rideTo(stop: number): void;
  /** A touch stick moved (Fly on a touch screen): each from −1 to 1, 0 when let go. */
  stick(which: "move" | "look", x: number, y: number): void;
  dispose(): void;
}

/** The first-person views' parts over the picture, and what their keys ask of the board. */
interface FirstPersonHud {
  compass: HTMLElement | null;
  map: HTMLCanvasElement | null;
  /** Esc while flying or riding: back to Orbit. */
  leave(): void;
  /** Space (on) or Shift+Space and Backspace (back) on a ride. */
  step(by: 1 | -1): void;
}
const NO_HUD: FirstPersonHud = { compass: null, map: null, leave: () => {}, step: () => {} };

/** The keys Fly holds while pressed, by where they are on the keyboard (W A S D on any layout). */
const FLY_KEYS = new Set(["KeyW", "KeyA", "KeyS", "KeyD", "KeyQ", "KeyE", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown", "Home", "End"]);

interface Palette {
  ink: string;
  muted: string;
  surface: string;
  trail: string;
  amber: string;
  nodes: Record<NodeStyleKey, string>;
  marks: Record<MarkColour, string>;
  /** The night sky (the dark theme, and every report picture): light on black, glowing.
   * Otherwise the light theme's scene: the same shapes and lines as ink on the page's surface. */
  night: boolean;
}

/** The scene's own colours, read where `.scene` sets them. */
function scenePalette(el: Element): Palette {
  const css = getComputedStyle(el);
  const v = (name: string) => css.getPropertyValue(name).trim() || "#888";
  return {
    ink: v("--ink"),
    muted: v("--muted"),
    surface: v("--surface"),
    trail: v("--trail"),
    amber: v("--amber"),
    night: css.getPropertyValue("--night").trim() === "1",
    marks: Object.fromEntries(MARK_COLOURS.map((c) => [c, v(`--mark-${c}`)])) as Record<MarkColour, string>,
    nodes: Object.fromEntries((Object.keys(NODE_STYLES) as NodeStyleKey[]).map((k) => [k, v(`--n-${k}`)])) as Record<NodeStyleKey, string>,
  };
}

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

function pointName(g: SceneGraph, k: number): string {
  const n = g.points[k]!.node;
  if (n.seed) return "Start";
  const name = n.entity ?? n.lead?.title ?? n.label;
  const own = name.split(":")[0] || (n.address ? shortId(n.address) : n.label);
  // A point of a trace the person followed on (ADR-0074) carries that trace's number.
  return n.followed !== undefined ? `${traceMark(n.followed)} ${own}` : own;
}

/** A soft round glow, white in the middle: tinted per point. */
function glowTexture(): THREE.CanvasTexture {
  const c = document.createElement("canvas");
  c.width = c.height = 128;
  const x = c.getContext("2d");
  if (x) {
    const gr = x.createRadialGradient(64, 64, 0, 64, 64, 64);
    gr.addColorStop(0, "rgba(255,255,255,1)");
    gr.addColorStop(0.18, "rgba(255,255,255,.55)");
    gr.addColorStop(0.45, "rgba(255,255,255,.14)");
    gr.addColorStop(1, "rgba(255,255,255,0)");
    x.fillStyle = gr;
    x.fillRect(0, 0, 128, 128);
  }
  return new THREE.CanvasTexture(c);
}

const BITS_VERTEX = `attribute float aSize; attribute vec3 aColor; varying vec3 vC; uniform float uPx;
void main() { vC = aColor; vec4 mv = modelViewMatrix * vec4(position, 1.); gl_PointSize = aSize <= 0. ? 0. : clamp(aSize * uPx / max(1., -mv.z), 3.5, 64.); gl_Position = projectionMatrix * mv; }`;
// At night a bit adds its light to what is behind it; by day it is a soft dot of its colour.
const BITS_FRAGMENT = `varying vec3 vC; uniform float uNight;
void main() { float d = length(gl_PointCoord - .5) * 2.; float a = max(0., 1. - d); float f = a * a * 1.8 + a * .4; gl_FragColor = uNight > .5 ? vec4(vC * f, 1.) : vec4(vC, min(1., f)); }`;

function createStage(
  canvas: HTMLCanvasElement,
  names: HTMLElement,
  g: SceneGraph,
  onPick: (point: number | null) => void,
  first: StageState,
  openMenu: (point: number, at: { x: number; y: number }) => void = () => {},
  hud: FirstPersonHud = NO_HUD,
): Stage {
  const still = reducedMotion();
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(46, 1, 0.5, 6000);
  const world = new THREE.Group();
  scene.add(world);
  const owned: { dispose(): void }[] = [];
  const own = <T extends { dispose(): void }>(x: T): T => {
    owned.push(x);
    return x;
  };

  const state: StageState = { ...first };
  const orbit = orbitLayout(g);
  const n = g.points.length;
  const reach = Math.max(20, orbit.ring[g.steps] ?? 0);
  /** Wide scenes are seen from further away: their points and bits are drawn larger to match. */
  const big = Math.max(1, reach / 80);
  const pos = new Float32Array(n * 3);
  const pulse = new Float32Array(n);
  let clock = 0;
  /** Where the rings' slow turning stands: it stands still while flying or riding, so the
   * points stay where the eye left them. */
  let place = 0;
  let pal = scenePalette(canvas);
  const glow = own(glowTexture());
  /** What glows at night (added light); by day the same things are drawn as plain colour. */
  const glowing: THREE.Material[] = [];
  const glows = <T extends THREE.Material>(m: T): T => {
    glowing.push(m);
    return own(m);
  };
  /** Stars and clouds: the night's decoration only. */
  const sky = new THREE.Group();
  scene.add(sky);
  const ground = new THREE.Color();

  // ---- the sky: stars and three faint clouds, decoration only ----
  {
    const count = 1400;
    const at = new Float32Array(count * 3);
    const tint = new Float32Array(count * 3);
    let seed = 7;
    const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    for (let i = 0; i < count; i++) {
      const u = rnd() * 2 - 1;
      const a = rnd() * Math.PI * 2;
      const r = 1400 + rnd() * 900;
      const q = Math.sqrt(1 - u * u);
      at.set([r * q * Math.cos(a), r * u, r * q * Math.sin(a)], i * 3);
      const b = 0.35 + rnd() * 0.65;
      const t = rnd();
      tint.set([b * (0.7 + 0.3 * t), b * (0.85 + 0.1 * t), b], i * 3);
    }
    const geo = own(new THREE.BufferGeometry());
    geo.setAttribute("position", new THREE.BufferAttribute(at, 3));
    geo.setAttribute("color", new THREE.BufferAttribute(tint, 3));
    sky.add(new THREE.Points(geo, own(new THREE.PointsMaterial({ size: 2.2, sizeAttenuation: false, vertexColors: true, transparent: true, opacity: 0.9, depthWrite: false }))));
    for (const [x, y, z, size, colour, opacity] of [
      [-900, 300, -1500, 2600, 0x1c3f8f, 0.34],
      [1100, -500, -1300, 2200, 0x5a2a8c, 0.22],
      [200, 700, 1500, 2400, 0x0e5a6e, 0.2],
    ] as const) {
      const cloud = new THREE.Sprite(own(new THREE.SpriteMaterial({ map: glow, color: colour, transparent: true, opacity, depthWrite: false, blending: THREE.AdditiveBlending })));
      cloud.position.set(x, y, z);
      cloud.scale.setScalar(size);
      sky.add(cloud);
    }
  }

  // ---- points: a shape and a colour per kind, a glow, a ring around an end of the trace ----
  const shapes = new Map<SceneShape, THREE.BufferGeometry>();
  const shapeOf = (s: SceneShape) => shapes.get(s) ?? shapes.set(s, own(geometry(s))).get(s)!;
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
  const guideNames: { el: HTMLElement; step: number }[] = [];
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
    if (named) {
      const el = document.createElement("div");
      el.className = "scene-name scene-guide";
      el.textContent = `Step ${h}`;
      names.appendChild(el);
      guideNames.push({ el, step: h });
    }
  }

  // ---- lines: curved, redrawn every frame as the points drift ----
  const linePos = new Float32Array(g.lines.length * PIECES * 6);
  const lineCol = new Float32Array(g.lines.length * PIECES * 6);
  const lineGeo = own(new THREE.BufferGeometry());
  lineGeo.setAttribute("position", new THREE.BufferAttribute(linePos, 3));
  lineGeo.setAttribute("color", new THREE.BufferAttribute(lineCol, 3));
  const links = new THREE.LineSegments(lineGeo, glows(new THREE.LineBasicMaterial({ vertexColors: true, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending })));
  links.frustumCulled = false;
  world.add(links);
  /** The middle each line bends over, kept from drawing the line to placing its bits. */
  const bend = new Float32Array(g.lines.length * 3);

  // ---- bits: they travel each line from its sender to its receiver ----
  interface Bit {
    line: number;
    offset: number;
    last: number;
  }
  const bits: Bit[] = [];
  g.lines.forEach((l, i) => {
    const count = bitCount(l.share);
    for (let q = 0; q < count; q++) bits.push({ line: i, offset: (q / count + i * 0.618) % 1, last: 0 });
  });
  const bitPos = new Float32Array(bits.length * TAIL * 3);
  const bitSize = new Float32Array(bits.length * TAIL);
  const bitCol = new Float32Array(bits.length * TAIL * 3);
  const bitGeo = own(new THREE.BufferGeometry());
  bitGeo.setAttribute("position", new THREE.BufferAttribute(bitPos, 3));
  bitGeo.setAttribute("aSize", new THREE.BufferAttribute(bitSize, 1));
  bitGeo.setAttribute("aColor", new THREE.BufferAttribute(bitCol, 3));
  const bitMat = glows(
    new THREE.ShaderMaterial({ transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, uniforms: { uPx: { value: 600 }, uNight: { value: 1 } }, vertexShader: BITS_VERTEX, fragmentShader: BITS_FRAGMENT }),
  );
  const bitCloud = new THREE.Points(bitGeo, bitMat);
  bitCloud.frustumCulled = false;
  world.add(bitCloud);

  // Names: the start, the largest points, and whatever is pointed at or chosen.
  const bySize = g.points.map((_, k) => k).sort((a, b) => Number(g.points[b]!.node.seed) - Number(g.points[a]!.node.seed) || g.points[b]!.share - g.points[a]!.share);
  const rank = new Map(bySize.map((k, i) => [k, i]));
  const named = new Set(bySize.slice(0, NAMED));
  g.points.forEach((p, k) => {
    if (p.style === "exchange" || p.style === "sanctioned" || p.style === "crime" || p.style === "mixer") named.add(k);
  });
  const nameEls = new Map<number, HTMLElement>();
  // A name and its amount: a long name is cut short, the amount never is (review 5, m1).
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

  // ---- camera: turns freely in every direction, around a point it looks at ----
  const view: View = { target: new THREE.Vector3(), around: 0.5, tilt: 0.95, distance: 200 };
  let flight: { from: View; to: View; start: number; ms: number } | null = null;
  /** The point the camera stays with as it drifts; -1 when it looks at a fixed place. */
  let follow = -1;
  const applyView = () => {
    const s = Math.sin(view.tilt);
    camera.position.set(view.target.x + view.distance * s * Math.sin(view.around), view.target.y + view.distance * Math.cos(view.tilt), view.target.z + view.distance * s * Math.cos(view.around));
    camera.up.set(0, s >= 0 ? 1 : -1, 0);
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
  const homeView = (): View => {
    const narrow = camera.aspect < 0.8;
    const distance = ((reach + 12) * 1.12) / Math.tan((camera.fov * Math.PI) / 360) / Math.min(1, camera.aspect * 0.95);
    // A narrow picture is seen from higher up, so the rings fill it.
    return { target: new THREE.Vector3(0, (-g.steps * orbit.drop) / 2, 0), around: 0.5, tilt: narrow ? 0.57 : 0.95, distance };
  };
  const pointAt = (k: number, out: THREE.Vector3) => out.set(pos[k * 3]!, pos[k * 3 + 1]!, pos[k * 3 + 2]!);
  /** Near enough to see the point and the one it was reached from. */
  const pointDistance = (k: number) => {
    const parent = g.points[k]!.parent;
    let d = Math.max(54, orbit.gap * 5);
    if (parent >= 0) d = Math.max(d, 3 * Math.hypot(pos[k * 3]! - pos[parent * 3]!, pos[k * 3 + 1]! - pos[parent * 3 + 1]!, pos[k * 3 + 2]! - pos[parent * 3 + 2]!));
    return Math.min(homeView().distance, d / Math.min(1, camera.aspect));
  };

  // ---- first person (ADR-0076): Fly and Ride ----
  let mode: SceneMode = "orbit";
  let eye: Eye = { x: 0, y: 0, z: 0, yaw: 0, pitch: 0 };
  /** The eye going from one place to another: on a ride, to a point, or back to the start. */
  let glide: { from: Eye; to: Eye; start: number; ms: number } | null = null;
  const pressed = new Set<string>();
  const sticks = { move: { x: 0, y: 0 }, look: { x: 0, y: 0 } };
  let ridePoints: number[] = [];
  let rideStop = -1;
  const seedPoint = g.points.findIndex((p) => p.node.seed);
  const clampPitch = (p: number) => Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, p));
  /** The eye where an orbit view puts the camera. */
  const eyeOfView = (w: View): Eye => {
    const s = Math.sin(w.tilt);
    return eyeLooking({ x: w.target.x + w.distance * s * Math.sin(w.around), y: w.target.y + w.distance * Math.cos(w.tilt), z: w.target.z + w.distance * s * Math.cos(w.around) }, w.target);
  };
  /** Where a point stands now, worked out (the frame's copy is made only when it is drawn). */
  const standing = (k: number) => {
    const at = { x: 0, y: 0, z: 0 };
    orbitAt(orbit, g, k, place, at);
    return at;
  };
  const applyEye = () => {
    const d = lookVector(eye);
    camera.position.set(eye.x, eye.y, eye.z);
    camera.up.set(0, 1, 0);
    camera.lookAt(eye.x + d.x, eye.y + d.y, eye.z + d.z);
  };
  const glideTo = (to: Eye, ms: number) => {
    glide = { from: { ...eye }, to, start: performance.now(), ms: still ? 0 : ms };
  };
  /** How far back from a point the eye stops: near enough to see it and its lines. */
  const stopGap = () => Math.max(16 * big, orbit.gap * 1.8);
  /** Near a point, looking at it from the side the eye comes from. */
  const eyeNear = (k: number): Eye => {
    const p = standing(k);
    const at = new THREE.Vector3(p.x, p.y, p.z);
    const back = new THREE.Vector3(eye.x, eye.y, eye.z).sub(at);
    back.multiplyScalar(stopGap() / (back.length() || 1)).add(at);
    back.y += stopGap() * 0.25;
    return eyeLooking(back, at);
  };
  /** Where the eye stops on the ride at stop `s`: behind the point, looking along the route. */
  const rideEyeAt = (s: number): Eye | null => {
    const k = ridePoints[s] ?? -1;
    if (k < 0) return null;
    const next = ridePoints.slice(s + 1).find((j) => j >= 0);
    const before = ridePoints.slice(0, s).reverse().find((j) => j >= 0);
    // Far enough back that the point's own body and rings do not fill the picture.
    const body = g.points[k]!.radius * big * (g.points[k]!.node.seed ? 11 : 7);
    return rideEye(standing(k), next !== undefined ? standing(next) : null, before !== undefined ? standing(before) : null, Math.max(stopGap(), body));
  };
  const flyInput = (): FlyInput => {
    const on = (...codes: string[]) => (codes.some((x) => pressed.has(x)) ? 1 : 0);
    return {
      forward: on("KeyW", "ArrowUp") - on("KeyS", "ArrowDown") - sticks.move.y,
      side: on("KeyD") - on("KeyA") + sticks.move.x,
      up: on("KeyE", "PageUp") - on("KeyQ", "PageDown"),
      turn: on("ArrowRight") - on("ArrowLeft") + sticks.look.x,
      look: on("Home") - on("End") - sticks.look.y,
      fast: pressed.has("ShiftLeft") || pressed.has("ShiftRight"),
    };
  };
  const letGo = () => {
    pressed.clear();
    sticks.move = { x: 0, y: 0 };
    sticks.look = { x: 0, y: 0 };
  };
  const setMode = (next: SceneMode) => {
    if (next === mode) return;
    // From where the orbit camera is (the view is where it is drawn from, mid-flight too).
    if (mode === "orbit") eye = eyeOfView(view);
    flight = null;
    glide = null;
    letGo();
    if (next === "orbit") {
      // Turn again around a place just ahead of the eye: the picture does not jump.
      const d = lookVector(eye);
      const ahead = Math.max(30, homeView().distance * 0.5);
      view.target.set(eye.x + d.x * ahead, eye.y + d.y * ahead, eye.z + d.z * ahead);
      view.distance = ahead;
      view.tilt = Math.acos(Math.max(-1, Math.min(1, -d.y)));
      view.around = Math.atan2(-d.x, -d.z);
      follow = -1;
    }
    mode = next;
  };

  const colours = () => {
    pal = scenePalette(canvas);
    ground.set(pal.surface);
    scene.background = ground.clone();
    sky.visible = pal.night;
    for (const m of glowing) {
      m.blending = pal.night ? THREE.AdditiveBlending : THREE.NormalBlending;
      m.needsUpdate = true;
    }
    bitMat.uniforms.uNight!.value = pal.night ? 1 : 0;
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
  };

  // ---- frame ----
  const a = new THREE.Vector3();
  const b = new THREE.Vector3();
  const c = new THREE.Vector3();
  const v = new THREE.Vector3();
  const at = { x: 0, y: 0, z: 0 };
  const amber = new THREE.Color();
  const trail = new THREE.Color();
  const white = new THREE.Color(1, 1, 1);
  const black = new THREE.Color(0, 0, 0);
  const tint = new THREE.Color();
  let hovered = -1;
  const inTime = (k: number) => state.cut === null || (g.points[k]!.time ?? -Infinity) <= state.cut;
  const kept = (k: number) =>
    !(state.gone?.has(k) ?? false) && (!state.main || state.main.has(k) || k === state.selected || (state.lit?.points.has(k) ?? false));
  const shown = (k: number) => inTime(k) && kept(k);
  const lineShown = (i: number) => {
    const l = g.lines[i]!;
    return (state.cut === null || (l.time ?? -Infinity) <= state.cut) && kept(l.source) && kept(l.target);
  };
  const curve = (u: number, out: THREE.Vector3) => {
    const w = 1 - u;
    return out.set(w * w * a.x + 2 * w * u * c.x + u * u * b.x, w * w * a.y + 2 * w * u * c.y + u * u * b.y, w * w * a.z + 2 * w * u * c.z + u * u * b.z);
  };
  let raf = 0;
  let width = 0;
  let height = 0;
  let before = performance.now();
  const frame = (now: number) => {
    raf = requestAnimationFrame(frame);
    draw(now);
  };
  const draw = (now: number) => {
    const dt = Math.min(0.05, (now - before) / 1000);
    before = now;
    if (width === 0 || height === 0) return;
    const moving = !still && !state.paused;
    if (moving) clock += dt;
    if (moving && mode === "orbit") place += dt;
    const fp = mode !== "orbit";
    amber.set(pal.amber);
    trail.set(pal.trail);
    const lit = state.lit;

    for (let k = 0; k < n; k++) {
      const p = g.points[k]!;
      orbitAt(orbit, g, k, place, at);
      pos[k * 3] = at.x;
      pos[k * 3 + 1] = at.y;
      pos[k * 3 + 2] = at.z;
      const m = marks[k]!;
      const halo = halos[k]!;
      const on = shown(k);
      m.visible = halo.visible = on;
      if (!on) continue;
      // Flying through a large trace, far points are drawn simpler (no ring, no glow): the
      // picture keeps up.
      const simple = fp && drawnSimpler(Math.hypot(at.x - eye.x, at.y - eye.y, at.z - eye.z), reach, n);
      halo.visible = !simple;
      for (const child of m.children) child.visible = !simple;
      const bright = !lit || lit.points.has(k);
      const hot = k === state.selected || k === hovered;
      const size = p.radius * big;
      m.position.set(at.x, at.y, at.z);
      m.scale.setScalar(size * (hot ? 1.3 : 1));
      if (p.shape !== "ball") m.rotation.y = clock * 0.5 + k;
      m.material.opacity = bright ? 1 : 0.2;
      for (const child of m.children) (child as (typeof spinning)[number]).material.opacity = bright ? 0.85 : 0.1;
      pulse[k] = moving ? pulse[k]! * Math.pow(0.02, dt) : 0;
      halo.position.set(at.x, at.y, at.z);
      halo.scale.setScalar(size * (p.node.seed ? 9 : 5.2) * (1 + 0.5 * pulse[k]! + (hot ? 0.35 : 0) + (p.node.seed && moving ? 0.08 * Math.sin(clock * 2.2) : 0)));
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

    g.lines.forEach((l, i) => {
      pointAt(l.source, a);
      pointAt(l.target, b);
      c.addVectors(a, b).multiplyScalar(0.5);
      c.y += a.distanceTo(b) * 0.2 + 1.2;
      bend[i * 3] = c.x;
      bend[i * 3 + 1] = c.y;
      bend[i * 3 + 2] = c.z;
      const on = lineShown(i);
      const bright = lit ? lit.lines.has(i) : false;
      const strength = !on ? 0 : bright ? 1 : lit ? 0.07 : 0.16 + 0.5 * Math.sqrt(l.share);
      // At night a weaker line is a darker one (it adds less light); by day it is nearer the
      // page's colour, and a little stronger so thin lines still read on a light ground.
      if (pal.night) tint.copy(bright ? amber : trail).multiplyScalar(strength);
      else tint.copy(ground).lerp(bright ? amber : trail, !on ? 0 : Math.min(1, strength * 1.5 + 0.12));
      const gapTint = pal.night ? black : ground;
      let px = a.x;
      let py = a.y;
      let pz = a.z;
      for (let s = 1; s <= PIECES; s++) {
        curve(s / PIECES, v);
        const o = (i * PIECES + s - 1) * 6;
        linePos[o] = px;
        linePos[o + 1] = py;
        linePos[o + 2] = pz;
        linePos[o + 3] = px = v.x;
        linePos[o + 4] = py = v.y;
        linePos[o + 5] = pz = v.z;
        // A dashed line: every other piece is left out.
        const gapPiece = l.dashed && s % 2 === 0;
        for (let q = 0; q < 2; q++) {
          lineCol[o + q * 3] = gapPiece ? gapTint.r : tint.r;
          lineCol[o + q * 3 + 1] = gapPiece ? gapTint.g : tint.g;
          lineCol[o + q * 3 + 2] = gapPiece ? gapTint.b : tint.b;
        }
      }
    });
    lineGeo.getAttribute("position").needsUpdate = true;
    lineGeo.getAttribute("color").needsUpdate = true;

    bits.forEach((bit, k) => {
      const i = bit.line;
      const l = g.lines[i]!;
      const on = lineShown(i);
      const bright = lit ? lit.lines.has(i) : false;
      pointAt(l.source, a);
      pointAt(l.target, b);
      c.set(bend[i * 3]!, bend[i * 3 + 1]!, bend[i * 3 + 2]!);
      const u = (clock * (bright ? 0.42 : 0.26) + bit.offset) % 1;
      // A bit arriving makes its receiver glow for a moment.
      if (u < bit.last && on && shown(l.target)) pulse[l.target] = Math.min(1, pulse[l.target]! + (bright ? 0.9 : 0.35));
      bit.last = u;
      const size = (!on ? 0 : bright ? 3.4 : lit ? 0.7 : 1.5 + 1.6 * Math.sqrt(l.share)) * big;
      if (pal.night) tint.copy(bright ? amber : white).lerp(bright ? white : trail, bright ? 0.25 : 0.45).multiplyScalar(lit && !bright ? 0.35 : 1);
      else tint.copy(ground).lerp(bright ? amber : trail, lit && !bright ? 0.35 : 1);
      for (let q = 0; q < TAIL; q++) {
        curve(Math.max(0, u - q * 0.028), v);
        const o = k * TAIL + q;
        const fade = 1 - q * 0.3;
        bitPos[o * 3] = v.x;
        bitPos[o * 3 + 1] = v.y;
        bitPos[o * 3 + 2] = v.z;
        bitSize[o] = size * fade;
        // The tail fades to nothing: to black where light is added, to the ground by day.
        const back = pal.night ? black : ground;
        bitCol[o * 3] = back.r + (tint.r - back.r) * fade;
        bitCol[o * 3 + 1] = back.g + (tint.g - back.g) * fade;
        bitCol[o * 3 + 2] = back.b + (tint.b - back.b) * fade;
      }
    });
    bitGeo.getAttribute("position").needsUpdate = true;
    bitGeo.getAttribute("aSize").needsUpdate = true;
    bitGeo.getAttribute("aColor").needsUpdate = true;
    bitMat.uniforms.uPx!.value = (height * renderer.getPixelRatio()) / (2 * Math.tan((camera.fov * Math.PI) / 360));

    if (fp) {
      if (glide) {
        const x = glide.ms ? Math.min(1, (now - glide.start) / glide.ms) : 1;
        eye = eyeBetween(glide.from, glide.to, ease(x));
        if (x >= 1) glide = null;
      } else if (mode === "fly") eye = flyStep(eye, flyInput(), dt, reach);
      applyEye();
    } else if (flight) {
      if (follow >= 0) pointAt(follow, flight.to.target);
      const x = flight.ms ? Math.min(1, (now - flight.start) / flight.ms) : 1;
      const k = ease(x);
      view.target.lerpVectors(flight.from.target, flight.to.target, k);
      view.around = flight.from.around + (flight.to.around - flight.from.around) * k;
      view.tilt = flight.from.tilt + (flight.to.tilt - flight.from.tilt) * k;
      view.distance = flight.from.distance + (flight.to.distance - flight.from.distance) * k;
      if (x >= 1) flight = null;
    } else if (follow >= 0) pointAt(follow, view.target);
    if (!fp) applyView();
    camera.updateMatrixWorld();
    renderer.render(scene, camera);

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
      pointAt(k, v);
      const d = Math.max(v.distanceTo(camera.position), 1e-3);
      return Math.max(g.points[k]!.node.seed ? 14 : 8, (1.2 * g.points[k]!.radius * big * pxPerUnit) / d);
    };
    const dots: [number, number, number, number][] = [];
    for (const k of want) {
      const reach = bodyPx(k);
      pointAt(k, v).project(camera);
      if (v.z < 1 && shown(k)) dots.push([k, ((v.x + 1) / 2) * width, ((1 - v.y) / 2) * height, reach]);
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
      pointAt(k, v).project(camera);
      const visible = v.z < 1 && shown(k) && (!lit || lit.points.has(k) || k === hovered || k === state.selected) && Math.abs(v.x) < 1.02 && Math.abs(v.y) < 1.02;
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
    // A ring's name stands on the side of the ring nearest the viewer, never over a point's name.
    const around = fp ? Math.atan2(camera.position.x, camera.position.z) : view.around;
    for (const gn of guideNames) {
      v.set(Math.sin(around) * orbit.ring[gn.step]!, -gn.step * orbit.drop, Math.cos(around) * orbit.ring[gn.step]!).project(camera);
      const gx = ((v.x + 1) / 2) * width;
      const gy = ((1 - v.y) / 2) * height + 10;
      const show = v.z < 1 && Math.abs(v.x) < 1 && Math.abs(v.y) < 1 && !underCover(gx - 30, gy - 10, gx + 30, gy + 10) && free(-1, gx - 30, gy - 9, gx + 30, gy + 9);
      gn.el.style.display = show ? "block" : "none";
      if (show) {
        gn.el.style.left = `${gx}px`;
        gn.el.style.top = `${gy}px`;
      }
    }

    // Flying or riding: the compass to the start and the map of the whole trace.
    if (fp) {
      if (hud.compass && seedPoint >= 0) {
        const turn = compassAngle(eye, pointAt(seedPoint, v));
        hud.compass.style.setProperty("--turn", `${turn.toFixed(3)}rad`);
        const words = compassWords(turn);
        if (hud.compass.dataset.words !== words) {
          hud.compass.dataset.words = words;
          hud.compass.setAttribute("aria-label", `Compass: the start is ${words}`);
        }
      }
      if (hud.map && (mapFrame++ % 3 === 0 || glide)) drawMap(hud.map);
    }
  };

  // ---- the map of the whole trace, seen from above (flying or riding) ----
  let mapFrame = 0;
  const drawMap = (m: HTMLCanvasElement) => {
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
        if (!lineShown(i)) continue;
        const l = g.lines[i]!;
        const p = spot(l.source);
        const q = spot(l.target);
        x.moveTo(p.x, p.y);
        x.lineTo(q.x, q.y);
      }
      x.stroke();
    }
    for (let k = 0; k < n; k++) {
      if (!shown(k)) continue;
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

  // ---- input ----
  /** The point nearest the pointer, within reach of a mouse or of a finger. */
  const pick = (e: { clientX: number; clientY: number }, reachPx: number): number => {
    const r = canvas.getBoundingClientRect();
    const x = e.clientX - r.left;
    const y = e.clientY - r.top;
    let best = -1;
    let bestD = Infinity;
    for (let k = 0; k < n; k++) {
      if (!shown(k)) continue;
      pointAt(k, v).project(camera);
      if (v.z > 1) continue;
      const d = Math.hypot(((v.x + 1) / 2) * r.width - x, ((1 - v.y) / 2) * r.height - y);
      if (d < reachPx && d < bestD) {
        bestD = d;
        best = k;
      }
    }
    return best;
  };
  const reachOf = (e: PointerEvent | MouseEvent) => ("pointerType" in e && e.pointerType !== "mouse" ? 30 : 16);
  const pointers = new Map<number, PointerEvent>();
  let drag: { x: number; y: number; moved: number; pan: boolean } | null = null;
  let pinch = 0;
  // A long press on a touch screen opens a point's menu (ADR-0073); the lift that ends it does
  // not choose the point.
  let hold: ReturnType<typeof setTimeout> | undefined;
  let held = false;
  const far = () => homeView().distance * 3;
  const onDown = (e: PointerEvent) => {
    canvas.setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, e);
    drag = { x: e.clientX, y: e.clientY, moved: 0, pan: mode === "orbit" && (e.button === 2 || e.shiftKey) };
    flight = null;
    if (mode === "fly") glide = null;
    held = false;
    clearTimeout(hold);
    if (e.pointerType === "touch" && pointers.size === 1) {
      const at = { x: e.clientX, y: e.clientY };
      hold = setTimeout(() => {
        if (!drag || drag.moved >= 8 || pointers.size !== 1) return;
        const h = pick(e, reachOf(e));
        if (h < 0) return;
        held = true;
        openMenu(h, at);
      }, 550);
    }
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
        if (pinch && gap) {
          if (mode === "orbit") view.distance = Math.max(12, Math.min(far(), (view.distance * pinch) / gap));
          // Flying, fingers apart move the eye ahead.
          else if (mode === "fly") ahead((gap - pinch) * 0.004 * reach);
        }
        pinch = gap;
        drag.moved += 10;
        return;
      }
      const dx = e.clientX - drag.x;
      const dy = e.clientY - drag.y;
      drag.x = e.clientX;
      drag.y = e.clientY;
      drag.moved += Math.abs(dx) + Math.abs(dy);
      if (mode !== "orbit") {
        // Drag the scene to look around: the horizon stays level.
        eye = { ...eye, yaw: wrap(eye.yaw + dx * LOOK_PER_PX), pitch: clampPitch(eye.pitch + dy * LOOK_PER_PX) };
        if (glide) glide = { ...glide, to: { ...glide.to, yaw: wrap(glide.to.yaw + dx * LOOK_PER_PX), pitch: clampPitch(glide.to.pitch + dy * LOOK_PER_PX) } };
      } else if (drag.pan) {
        follow = -1;
        const k = view.distance * 0.0016;
        camera.updateMatrix();
        a.setFromMatrixColumn(camera.matrix, 0).multiplyScalar(-dx * k);
        b.setFromMatrixColumn(camera.matrix, 1).multiplyScalar(dy * k);
        view.target.add(a).add(b);
      } else {
        // Free in every direction: over the top and underneath as well.
        view.around -= dx * 0.006;
        view.tilt -= dy * 0.006;
      }
    } else {
      const h = pick(e, reachOf(e));
      if (h !== hovered) {
        hovered = h;
        canvas.classList.toggle("pick", h >= 0);
      }
    }
  };
  const onUp = (e: PointerEvent) => {
    clearTimeout(hold);
    if (held) {
      held = false;
      pointers.delete(e.pointerId);
      pinch = 0;
      return;
    }
    if (e.type === "pointerup" && pointers.has(e.pointerId) && drag && drag.moved < 8 && pointers.size === 1) {
      const h = pick(e, reachOf(e));
      // A right-click on a point (not a drag to move the view): its menu (ADR-0073), without
      // choosing it, as on the Graph.
      if (e.button === 2) {
        if (h >= 0) openMenu(h, { x: e.clientX, y: e.clientY });
      } else onPick(h >= 0 ? h : null);
    }
    pointers.delete(e.pointerId);
    pinch = 0;
  };
  const onLeave = () => {
    hovered = -1;
    canvas.classList.remove("pick");
  };
  /** Flying: the eye moves this far along the way it looks (back where negative), kept near the scene. */
  const ahead = (by: number) => {
    const d = lookVector(eye);
    eye = flyStep({ ...eye, x: eye.x + d.x * by, y: eye.y + d.y * by, z: eye.z + d.z * by }, { forward: 0, side: 0, up: 0, turn: 0, look: 0, fast: false }, 0, reach);
  };
  const onMenu = (e: Event) => e.preventDefault();
  const flyToPoint = (k: number, ms = 1000) => {
    follow = k;
    fly({ target: pointAt(k, new THREE.Vector3()), distance: pointDistance(k) }, ms);
  };
  const goHome = () => {
    follow = -1;
    fly(homeView());
  };
  /** To a point: the orbit camera turns around it; flying, the eye goes near it. */
  const toPoint = (k: number) => {
    if (mode === "orbit") flyToPoint(k);
    else glideTo(eyeNear(k), RIDE_MS * 0.6);
  };
  const onDouble = (e: MouseEvent) => {
    const h = pick(e, 16);
    if (h >= 0 && mode !== "ride") toPoint(h);
  };
  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    flight = null;
    if (mode === "fly") {
      glide = null;
      const by = Math.max(-1, Math.min(1, e.deltaY * (e.deltaMode ? 30 : 1) * 0.01));
      ahead(-by * 0.06 * reach);
      return;
    }
    if (mode === "ride") return;
    view.distance = Math.max(12, Math.min(far(), view.distance * Math.exp(e.deltaY * (e.deltaMode ? 30 : 1) * 0.0012)));
  };
  /** Flying and riding: the keys of the first-person views; true where the key was theirs. */
  const firstPersonKey = (e: KeyboardEvent): boolean => {
    const k = e.key;
    if (k === "Escape") {
      hud.leave();
      return true;
    }
    if ((k === "ContextMenu" || (k === "F10" && e.shiftKey)) && state.selected >= 0) {
      const at = placeOf(state.selected);
      if (at) openMenu(state.selected, at);
      return true;
    }
    if (mode === "ride") {
      if (k === " " || k === "Spacebar") hud.step(e.shiftKey ? -1 : 1);
      else if (k === "Backspace") hud.step(-1);
      else if (k === "r" || k === "R") {
        const back = rideEyeAt(rideStop);
        if (back) glideTo(back, RIDE_MS / 2);
      } else return false;
      return true;
    }
    if (k === "r" || k === "R") glideTo(eyeOfView(homeView()), RIDE_MS);
    else if ((k === "f" || k === "F") && state.selected >= 0) toPoint(state.selected);
    else if (FLY_KEYS.has(e.code)) {
      pressed.add(e.code);
      glide = null;
    } else if (e.code === "ShiftLeft" || e.code === "ShiftRight") {
      pressed.add(e.code);
      return false;
    } else return false;
    return true;
  };
  const onKeyUp = (e: KeyboardEvent) => {
    pressed.delete(e.code);
    // A Shift let go elsewhere (another window) is let go here too.
    if (!e.shiftKey) {
      pressed.delete("ShiftLeft");
      pressed.delete("ShiftRight");
    }
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (mode !== "orbit") {
      if (firstPersonKey(e)) e.preventDefault();
      return;
    }
    const k = e.key;
    if (k === "ArrowLeft") view.around -= 0.12;
    else if (k === "ArrowRight") view.around += 0.12;
    else if (k === "ArrowUp") view.tilt -= 0.1;
    else if (k === "ArrowDown") view.tilt += 0.1;
    else if (k === "+" || k === "=") view.distance = Math.max(12, view.distance * 0.85);
    else if (k === "-") view.distance = Math.min(far(), view.distance * 1.18);
    else if (k === "r" || k === "R") {
      goHome();
      e.preventDefault();
      return;
    } else if ((k === "f" || k === "F") && state.selected >= 0) {
      flyToPoint(state.selected);
      e.preventDefault();
      return;
    } else if ((k === "ContextMenu" || (k === "F10" && e.shiftKey)) && state.selected >= 0) {
      const at = placeOf(state.selected);
      if (at) openMenu(state.selected, at);
      e.preventDefault();
      return;
    } else if (k === "Escape") onPick(null);
    else return;
    flight = null;
    e.preventDefault();
  };
  const placeOf = (k: number): { x: number; y: number } | null => {
    pointAt(k, v).project(camera);
    if (v.z > 1) return null;
    const r = canvas.getBoundingClientRect();
    return { x: r.left + ((v.x + 1) / 2) * r.width, y: r.top + ((1 - v.y) / 2) * r.height };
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
  canvas.addEventListener("keyup", onKeyUp);
  canvas.addEventListener("blur", letGo);

  let sized = false;
  const resize = () => {
    width = canvas.clientWidth;
    height = canvas.clientHeight;
    if (width === 0 || height === 0) return;
    renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    camera.updateProjectionMatrix();
    if (!sized) {
      sized = true;
      const h = homeView();
      view.target.copy(h.target);
      view.around = h.around;
      view.tilt = h.tilt;
      view.distance = h.distance;
    }
  };
  const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(resize);
  ro?.observe(canvas);

  colours();
  resize();
  raf = requestAnimationFrame(frame);

  /** The scene drawn now and copied with its names onto a canvas; `asIs` keeps the camera where
   * it is (a snip), otherwise nearer than the board's home view (a report's picture). */
  const pictureNow = (asIs: boolean): HTMLCanvasElement | null => {
    resize();
    if (width === 0 || height === 0) return null;
    // Nearer than the board's home view: a picture has no panels around it to leave room for.
    const far = view.distance;
    if (!asIs) {
      view.distance = homeView().distance * 0.78;
      applyView();
    }
    // Drawn and copied in one go: the drawing buffer is kept only until the browser shows it.
    draw(performance.now());
    view.distance = far;
    const out = document.createElement("canvas");
    out.width = canvas.width;
    out.height = canvas.height;
    const x = out.getContext("2d");
    if (!x) return null;
    x.drawImage(canvas, 0, 0);
    // The names are page text over the scene: written onto the picture where they stand.
    const k = canvas.width / width;
    x.font = `${11.5 * k}px ui-monospace, Menlo, Consolas, monospace`;
    x.textAlign = "center";
    x.textBaseline = "middle";
    /** `dx`, `dy`: from the element's left and top to the middle of its text. */
    const write = (el: HTMLElement, dx: number, dy: number, colour: string) => {
      if (el.style.display === "none") return;
      const text = el.textContent ?? "";
      const cx = (Number.parseFloat(el.style.left) + dx) * k;
      const cy = (Number.parseFloat(el.style.top) + dy) * k;
      const w = x.measureText(text).width + 12 * k;
      x.fillStyle = `rgba(${Math.round(ground.r * 255)}, ${Math.round(ground.g * 255)}, ${Math.round(ground.b * 255)}, 0.72)`;
      x.fillRect(cx - w / 2, cy - 9 * k, w, 18 * k);
      x.fillStyle = colour;
      x.fillText(text, cx, cy);
    };
    for (const gn of guideNames) write(gn.el, 0, 10, pal.muted);
    for (const el of nameEls.values()) write(el, Number(el.dataset.w ?? 0) / 2, NAME_H / 2, pal.ink);
    return out;
  };

  return {
    set(next) {
      Object.assign(state, next);
    },
    recolour: () => colours(),
    home() {
      if (mode === "orbit") goHome();
      else if (mode === "fly") glideTo(eyeOfView(homeView()), RIDE_MS);
      else {
        const back = rideEyeAt(rideStop);
        if (back) glideTo(back, RIDE_MS / 2);
      }
    },
    flyTo(point) {
      toPoint(point);
    },
    setMode,
    setRide(points) {
      ridePoints = points;
      rideStop = -1;
    },
    rideTo(stop) {
      rideStop = stop;
      const to = rideEyeAt(stop);
      if (to) glideTo(to, RIDE_MS);
    },
    stick(which, x, y) {
      sticks[which] = { x, y };
      if (x || y) glide = null;
    },
    placeOf: (point) => placeOf(point),
    picture() {
      return pictureNow(false);
    },
    snap() {
      const flags = state.flags;
      state.flags = null;
      try {
        const out = pictureNow(true);
        if (!out) return null;
        const points: number[] = [];
        const r = canvas.getBoundingClientRect();
        g.points.forEach((_, k) => {
          if (state.gone?.has(k)) return;
          const at = placeOf(k);
          if (at && at.x >= r.left && at.x <= r.right && at.y >= r.top && at.y <= r.bottom) points.push(k);
        });
        return { canvas: out, points };
      } finally {
        state.flags = flags;
      }
    },
    dispose() {
      cancelAnimationFrame(raf);
      clearTimeout(hold);
      ro?.disconnect();
      canvas.removeEventListener("pointerdown", onDown);
      canvas.removeEventListener("pointermove", onMove);
      canvas.removeEventListener("pointerup", onUp);
      canvas.removeEventListener("pointercancel", onUp);
      canvas.removeEventListener("pointerleave", onLeave);
      canvas.removeEventListener("contextmenu", onMenu);
      canvas.removeEventListener("dblclick", onDouble);
      canvas.removeEventListener("wheel", onWheel);
      canvas.removeEventListener("keydown", onKey);
      canvas.removeEventListener("keyup", onKeyUp);
      canvas.removeEventListener("blur", letGo);
      for (const gn of guideNames) gn.el.remove();
      for (const el of nameEls.values()) el.remove();
      for (const x of owned) x.dispose();
      // Give the WebGL context back now: dispose() alone leaves it to the collector, and the
      // browser keeps only a few at once.
      renderer.forceContextLoss();
      renderer.dispose();
    },
  };
}

/** A picture of the trace's scene for a report (ADR-0058): the whole scene from its home view,
 * still, drawn off the page and thrown away. Null where the scene cannot be drawn (no WebGL). */
export async function scenePng(trace: Trace, width = 1200, height = 660): Promise<{ png: Uint8Array; width: number; height: number } | null> {
  const g = sceneGraph(trace);
  if (g.points.length < 2) return null;
  const host = document.createElement("div");
  // A report's picture is the night scene whatever theme the app is in: the same file every time.
  host.className = "scene scene-night";
  host.setAttribute("aria-hidden", "true");
  host.style.cssText = `position:fixed;inset:auto;left:-20000px;top:0;width:${width}px;height:${height}px;pointer-events:none`;
  const canvas = document.createElement("canvas");
  canvas.className = "scene-canvas";
  const names = document.createElement("div");
  names.className = "scene-names";
  host.append(canvas, names);
  document.body.appendChild(host);
  let stage: Stage | null = null;
  try {
    stage = createStage(canvas, names, g, () => {}, { lit: null, selected: -1, cut: null, main: null, paused: true, gone: null, flags: null });
    const out = stage.picture();
    if (!out) return null;
    const blob = await new Promise<Blob | null>((done) => out.toBlob(done, "image/png"));
    if (!blob) return null;
    return { png: new Uint8Array(await blob.arrayBuffer()), width: out.width, height: out.height };
  } catch {
    // No WebGL here: the report goes without the picture (the graph is drawn either way).
    return null;
  } finally {
    stage?.dispose();
    host.remove();
  }
}

const KEY_OPEN = "chaintrail-scene-legend";
function keyOpen(): boolean {
  try {
    return window.localStorage.getItem(KEY_OPEN) === "1";
  } catch {
    return false;
  }
}
function rememberKey(open: boolean) {
  try {
    window.localStorage.setItem(KEY_OPEN, open ? "1" : "0");
  } catch {
    // Storage blocked: the legend opens closed next time.
  }
}

/** The 2D outline of a point's 3D shape, for the legend. */
function ShapeMark({ shape, colour }: { shape: SceneShape; colour: string }) {
  const common = { fill: colour };
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      {shape === "gem" && (
        <>
          <circle cx="8" cy="8" r="4.5" {...common} />
          <ellipse cx="8" cy="8" rx="7.3" ry="3" fill="none" stroke="var(--trail)" strokeWidth="1.2" />
        </>
      )}
      {shape === "diamond" && <path d="M8 1 15 8 8 15 1 8Z" {...common} />}
      {shape === "cube" && <rect x="2.5" y="2.5" width="11" height="11" {...common} />}
      {shape === "pyramid" && <path d="M8 2 15 14H1Z" {...common} />}
      {shape === "ring" && <circle cx="8" cy="8" r="5" fill="none" stroke={colour} strokeWidth="3.5" />}
      {shape === "ball" && <circle cx="8" cy="8" r="6" {...common} />}
      {shape === "hollow" && <circle cx="8" cy="8" r="6" fill="none" stroke={colour} strokeWidth="1.5" strokeDasharray="2 2" />}
    </svg>
  );
}

/** The end of a route in a line: its kind, unless its title already starts with it ("Not
 * followed: hop limit reached"). */
function endTitle(end: { kind: string; title: string }): string {
  return end.title.startsWith(end.kind) ? end.title : `${end.kind}: ${end.title}`;
}

/** A thumb stick for flying on a touch screen: the knob follows the thumb within the pad, and
 * lets go when the thumb does. The keys do the same (the sticks are for touch only). */
function Stick({ which, onMove }: { which: "move" | "look"; onMove: (which: "move" | "look", x: number, y: number) => void }) {
  const [at, setAt] = useState({ x: 0, y: 0 });
  const finger = useRef<number | null>(null);
  const move = (e: ReactPointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const half = r.width / 2 || 1;
    let x = (e.clientX - r.left - half) / half;
    let y = (e.clientY - r.top - half) / half;
    const len = Math.hypot(x, y);
    if (len > 1) {
      x /= len;
      y /= len;
    }
    setAt({ x, y });
    onMove(which, x, y);
  };
  const end = () => {
    finger.current = null;
    setAt({ x: 0, y: 0 });
    onMove(which, 0, 0);
  };
  return (
    <div
      className={`fp-stick fp-stick-${which}`}
      aria-hidden="true"
      onPointerDown={(e) => {
        try {
          e.currentTarget.setPointerCapture(e.pointerId);
        } catch {
          // A pointer the browser no longer counts as down: the stick still follows its moves.
        }
        finger.current = e.pointerId;
        move(e);
      }}
      onPointerMove={(e) => {
        if (finger.current === e.pointerId) move(e);
      }}
      onPointerUp={end}
      onPointerCancel={end}
    >
      <span className="fp-knob" style={{ transform: `translate(${at.x * 60}%, ${at.y * 60}%)` }} />
      <span className="fp-stick-word">{which === "move" ? "Move" : "Look"}</span>
    </div>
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
  /** Points the workspace leaves out (ADR-0073), by the graph's ids. */
  hidden?: ReadonlySet<string>;
  /** The investigator's marks, by the graph's ids. */
  marks?: Readonly<Record<string, MarkColour>>;
  /** Open a point's menu (ADR-0073) at a place in the window. */
  onMenu?: (node: string, at: { x: number; y: number }) => void;
  /** Fly to this point (a new object each time it is asked). */
  flyTo?: { id: string } | null;
  /** Set to the way to take a snip of the scene as it is now (ADR-0075). */
  snapRef?: MutableRefObject<SceneSnap | null>;
}

/** A snip of the scene: the picture and the points in view, by the graph's ids. */
export type SceneSnap = () => { canvas: HTMLCanvasElement; points: string[] } | null;

export default function Scene3D({ trace, lead, path, selected, onSelect, onChooseLead, hidden, marks, onMenu, flyTo, snapRef }: Scene3DProps) {
  const g = useMemo(() => sceneGraph(trace), [trace]);
  const canvas = useRef<HTMLCanvasElement>(null);
  const names = useRef<HTMLDivElement>(null);
  const stage = useRef<Stage | null>(null);
  const [failed, setFailed] = useState(false);
  // A large trace opens on its main routes (review 5, m2); the motion as it was left (m3).
  const [mainOnly, setMainOnly] = useState(() => opensOnMainRoutes(trace));
  const [paused, setPaused] = useMotion();
  const [playing, setPlaying] = useState(false);
  /** How far through the trace's time the scene shows, 0 to 1000; 1000 is the whole trace. */
  const [moment, setMoment] = useState(1000);
  /** Follow the money: the step shown; null when the flight is not on. */
  const [tourAt, setTourAt] = useState<number | null>(null);
  /** The slider's place when Play is pressed, read once by the play below. */
  const momentRef = useRef(moment);
  momentRef.current = moment;
  const onSelectRef = useRef(onSelect);
  onSelectRef.current = onSelect;
  const onMenuRef = useRef(onMenu);
  onMenuRef.current = onMenu;
  /** How the camera moves (ADR-0076): Orbit, Fly or Ride. */
  const [mode, setMode] = useState<SceneMode>("orbit");
  const modeRef = useRef(mode);
  modeRef.current = mode;
  /** The ride's stop shown. */
  const [rideAt, setRideAt] = useState(0);
  const compass = useRef<HTMLDivElement>(null);
  const map = useRef<HTMLCanvasElement>(null);
  const sceneBox = useRef<HTMLDivElement>(null);
  const bar = useRef<HTMLDivElement>(null);
  /** A touch screen: Fly offers two thumb sticks. */
  const [coarse] = useState(() => window.matchMedia?.("(pointer: coarse)").matches ?? false);
  /** What the first-person keys ask of the board, kept current for the scene. */
  const firstPerson = useRef<{ leave(): void; step(by: 1 | -1): void }>({ leave: () => {}, step: () => {} });
  const gone = useMemo(() => {
    if (!hidden || hidden.size === 0) return null;
    const out = new Set<number>();
    for (const id of hidden) {
      const k = g.index.get(id);
      if (k !== undefined) out.add(k);
    }
    return out;
  }, [g, hidden]);
  const flags = useMemo(() => {
    const out = new Map<number, MarkColour>();
    for (const [id, c] of Object.entries(marks ?? {})) {
      const k = g.index.get(id);
      if (k !== undefined) out.set(k, c);
    }
    return out.size ? out : null;
  }, [g, marks]);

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
  const routes = useMemo(() => mainRoutes(g), [g]);
  const main = mainOnly ? routes : null;

  useEffect(() => {
    if (!canvas.current || !names.current) return;
    try {
      stage.current = createStage(
        canvas.current,
        names.current,
        g,
        (k) => onSelectRef.current(k === null ? null : g.points[k]!.id),
        { lit, selected: selectedPoint, cut, main, paused, gone, flags },
        (k, at) => onMenuRef.current?.(g.points[k]!.id, at),
        { compass: compass.current, map: map.current, leave: () => firstPerson.current.leave(), step: (by) => firstPerson.current.step(by) },
      );
      // Built again (a trace followed on joins the board's graph): still flying or riding.
      stage.current.setMode(modeRef.current);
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
  }, [g]);
  useEffect(() => stage.current?.set({ lit, selected: selectedPoint, cut, main, paused, gone, flags }), [lit, selectedPoint, cut, main, paused, gone, flags]);
  useEffect(() => {
    if (!snapRef) return;
    snapRef.current = () => {
      const s = stage.current?.snap();
      return s ? { canvas: s.canvas, points: s.points.map((k) => g.points[k]!.id) } : null;
    };
    return () => {
      snapRef.current = null;
    };
  }, [g, snapRef]);
  // "Fly to it" from the point's menu.
  useEffect(() => {
    if (!flyTo) return;
    const k = g.index.get(flyTo.id);
    if (k !== undefined) stage.current?.flyTo(k);
  }, [g, flyTo]);
  // The scene follows the theme: the night sky in the dark theme, ink on the page in the light.
  useEffect(() => onThemeChange(() => stage.current?.recolour()), []);
  const theme = useTheme();

  // Play over time: the slider runs from the first transfer to the last, going on from where
  // it was paused (audit UI-10).
  useEffect(() => {
    if (!playing) return;
    const from = momentRef.current;
    const start = performance.now();
    let raf = requestAnimationFrame(function tick(now) {
      const m = playMoment(from, now - start, PLAY_MS);
      setMoment(m);
      if (m >= 1000) setPlaying(false);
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
    steps.push({ text: `${endTitle(route.end)}. ${route.end.meaning}`, basis: `${route.end.claimKind}: ${route.end.claimText}`, node: endNode });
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
  // The lead the flight tells.
  const tourLead = useRef<number | null>(null);
  const startTour = () => {
    if (lead === null) {
      if (defaultLead < 0) return;
      onChooseLead(defaultLead);
    }
    tourLead.current = lead ?? defaultLead;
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
    if (tourEnds(tourLead.current, lead)) setTourAt(null);
  }, [lead]);

  // Orbit, Fly and Ride (ADR-0076). A ride is the chosen lead's route, from the start of the
  // trace to the lead's end: the lead the board has chosen, else the largest end (as above).
  const stops = useMemo(() => (mode === "ride" && lead !== null ? rideStops(trace, lead) : null), [mode, trace, lead]);
  const changeMode = (next: SceneMode) => {
    if (next === "ride" && lead === null) {
      if (defaultLead < 0) return;
      onChooseLead(defaultLead);
    }
    setTourAt(null);
    setRideAt(0);
    setMode(next);
    // The keys go to the scene at once.
    canvas.current?.focus();
  };
  const goStop = (i: number) => {
    if (!stops) return;
    const at = Math.max(0, Math.min(stops.length - 1, i));
    setRideAt(at);
    stage.current?.rideTo(at);
  };
  firstPerson.current = { leave: () => changeMode("orbit"), step: (by) => goStop(rideAt + by) };
  useEffect(() => stage.current?.setMode(mode), [mode]);
  // A ride begins at the start; another lead chosen on the way begins its own.
  useEffect(() => {
    if (!stops) return;
    stage.current?.setRide(stops.map((s) => g.index.get(s.node) ?? -1));
    setRideAt(0);
    stage.current?.rideTo(0);
  }, [stops, g]);
  const card = stops ? rideCard(trace, stops, rideAt) : null;
  const lastStop = stops ? stops.length - 1 : 0;
  // The map and the compass stand above the tools, however many lines the tools take.
  useEffect(() => {
    const b = bar.current;
    const box = sceneBox.current;
    if (!b || !box || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => box.style.setProperty("--bar-h", `${b.offsetHeight + 12}px`));
    ro.observe(b);
    return () => ro.disconnect();
  }, []);

  const styles = useMemo(() => [...new Set(g.points.map((p) => p.style))], [g]);
  const dashedKinds = useMemo(() => {
    const change = g.lines.some((l) => l.edge.role.role === "change");
    const bridge = g.lines.some((l) => l.edge.role.role === "bridge");
    const followed = g.lines.some((l) => l.edge.followed !== undefined);
    return [change ? "change (inferred)" : null, bridge ? "a cross-chain link" : null, followed ? "a trace you followed on from a point" : null]
      .filter((x) => x !== null)
      .join(" or ");
  }, [g]);
  const when = cut === null ? "whole trace" : formatUtc(cut);
  const hint = "Each ring is one step further from the start. Bits travel the way the money moved. Drag to turn, scroll or pinch to zoom, click a point for its details. Fly and Ride take you into the scene.";
  const flyHint = coarse
    ? "Flying: the left thumb moves, the right one looks around. Orbit takes you back out."
    : "Flying: W A S D or the arrow keys move, Q and E go down and up, Shift is faster, drag to look around. Esc takes you back out.";
  const leftNote =
    g.left > 0
      ? `Showing the ${g.points.length} points that carried the most; ${g.left} smaller ones are left out here. Every lead is listed with the results.`
      : mainOnly
        ? `Showing the main routes: ${routes.size} of ${g.points.length} points. Every lead is listed with the results.`
        : null;
  const canvasLabel =
    mode === "fly"
      ? `3D view of the trace, flying through it: ${g.points.length} points. W A S D or the arrow keys move, Q and E go down and up, Shift is faster, Home and End look up and down, R goes back to where the flight began, F flies to the selected point, Escape goes back to turning the scene. Every lead is also listed with the results.`
      : mode === "ride"
        ? "3D view of the trace, riding the chosen lead's route from the start to its end. Space goes to the next stop, Shift and Space or Backspace to the one before, R back to the stop, Escape leaves the ride. The card beside the view says what each stop is."
        : `3D view of the trace, the start in the middle and each step a ring around it: ${g.points.length} points. Drag or use the arrow keys to turn it, plus and minus to zoom, R to reset the view. Every lead is also listed with the results.`;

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
    <div className={coarse ? "scene coarse" : "scene"} data-scene="orbit" data-mode={mode} ref={sceneBox}>
      <canvas
        ref={canvas}
        className="scene-canvas"
        tabIndex={0}
        // It takes the arrow keys and letters itself, as the graph does (audit A11Y-15).
        role="application"
        aria-roledescription="3D view of the trace"
        aria-label={canvasLabel}
      />
      <div className="scene-names" ref={names} aria-hidden="true" />
      <div className="scene-top">
        {/* Closed until opened, as the Graph's legend (review 5, m1): the scene has the room. */}
        <details className="scene-key" open={keyOpen()} onToggle={(e) => rememberKey((e.currentTarget as HTMLDetailsElement).open)}>
        <summary>Legend</summary>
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
            Transfer; {theme === "dark" ? "brighter" : "stronger"} = more
          </li>
          <li>
            <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
              <path d="M1 8H15" stroke="var(--trail)" strokeWidth="1" />
              <circle cx="5" cy="8" r="2" fill="var(--ink)" />
              <circle cx="11" cy="8" r="2" fill="var(--ink)" />
            </svg>
            Bits: the way the money moved; more bits = more
          </li>
          {g.points.some((p) => p.node.lead && !p.node.seed) && (
            <li>
              <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
                <ellipse cx="8" cy="8" rx="7" ry="3.2" fill="none" stroke="var(--ink)" strokeWidth="1.2" />
                <circle cx="8" cy="8" r="2.5" fill="var(--ink)" />
              </svg>
              Ringed: an end of the trace
            </li>
          )}
          {dashedKinds && (
            <li>
              <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
                <path d="M1 8H15" stroke="var(--trail)" strokeWidth="1.5" strokeDasharray="3 2" />
              </svg>
              Dashed: {dashedKinds}
            </li>
          )}
          <li className="scene-legend-note">The turning and the glow are only motion: they say nothing about time or risk.</li>
        </ul>
        <p className="scene-hint">{hint}</p>
        </details>
      </div>
      {mode === "fly" ? (
        <div className="scene-note fp-note" role="status">
          <p>{flyHint}</p>
          {leftNote && <p>{leftNote}</p>}
        </div>
      ) : (
        mode === "orbit" &&
        leftNote &&
        tourAt === null && (
          <p className="scene-note" role="status">
            {leftNote}
          </p>
        )
      )}
      {mode === "ride" && (
        <div className="scene-tour fp-card" role="status" aria-live="polite" data-act="ride-card">
          {card ? (
            <>
              <p className="fp-where">
                <strong>{card.where}</strong>
                {card.hop && <span className="muted"> · {card.hop}</span>}
              </p>
              <p className="fp-name">
                {card.name}
                {card.shortAddress && <span className="muted"> · {card.shortAddress}</span>}
              </p>
              {card.label && <p className="fp-label">{card.label}</p>}
              <p className="fp-amount">
                {rideAt === 0 ? "Traced from here: " : "Still followed: "}
                <strong>{card.amount}</strong>
                {card.share && <span className="muted"> · {card.share}</span>}
              </p>
              {card.basis && (
                <p className="scene-basis">
                  <span className={card.allocated ? "tag-allocated" : "route-fact"}>{card.basis}</span>
                  {card.atLeast && ` · at least ${card.atLeast} whatever the rule`}
                </p>
              )}
              {rideAt === lastStop && route && (
                <p className="scene-basis">
                  {endTitle(route.end)}. {route.end.meaning}
                </p>
              )}
            </>
          ) : (
            <p>{lead === null ? "Choose a lead in the list to ride its route." : "This lead has no route to ride: it ends where the trace starts."}</p>
          )}
          <div className="scene-tour-row">
            <button type="button" disabled={!card || rideAt === 0} onClick={() => goStop(rideAt - 1)}>
              Back
            </button>
            <button type="button" disabled={!card || rideAt >= lastStop} onClick={() => goStop(rideAt + 1)}>
              Next stop
            </button>
            <span className="scene-gap" />
            <button type="button" onClick={() => changeMode("orbit")}>
              Leave the ride
            </button>
          </div>
        </div>
      )}
      <div className="fp-hud" hidden={mode === "orbit"}>
        <canvas ref={map} className="fp-map" role="img" aria-label="Map of the whole trace seen from above: the triangle is you, the lit lines are the chosen lead's route." />
        <div className="fp-compass-box">
          <div ref={compass} className="fp-compass" role="img" aria-label="Compass to the start">
            <span className="fp-needle" aria-hidden="true" />
          </div>
          <span className="fp-compass-word" aria-hidden="true">
            To the start
          </span>
        </div>
      </div>
      {coarse && mode === "fly" && (
        <>
          <Stick which="move" onMove={(w, x, y) => stage.current?.stick(w, x, y)} />
          <Stick which="look" onMove={(w, x, y) => stage.current?.stick(w, x, y)} />
        </>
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
      <div className="scene-bar" role="toolbar" aria-label="3D view tools" ref={bar}>
        <div className="scene-modes" role="group" aria-label="How to move through the scene">
          {SCENE_MODES.map((m) => (
            <button key={m.mode} type="button" aria-pressed={mode === m.mode} title={m.title} disabled={m.mode === "ride" && trace.leads.length === 0} onClick={() => changeMode(m.mode)}>
              {m.name}
            </button>
          ))}
        </div>
        {mode === "orbit" && (
          <button type="button" className="scene-go" aria-pressed={tourAt !== null} disabled={trace.leads.length === 0} onClick={() => (tourAt !== null ? setTourAt(null) : startTour())}>
            Follow the money
          </button>
        )}
        <button type="button" aria-pressed={mainOnly} onClick={() => setMainOnly(!mainOnly)} title="Only the largest ends of the trace, each with its way back to the start">
          Main routes only
        </button>
        <button type="button" className={playing ? "pressed" : undefined} disabled={g.from === null || g.from === g.to} onClick={() => setPlaying(!playing)}>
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
        <button type="button" className={paused ? "pressed" : undefined} onClick={() => setPaused(!paused)}>
          {paused ? "Resume motion" : "Stop motion"}
        </button>
        <button type="button" onClick={() => stage.current?.home()} title={mode === "ride" ? "Back to the view of this stop" : mode === "fly" ? "Back to where the flight began" : undefined}>
          Reset view
        </button>
      </div>
    </div>
  );
}
