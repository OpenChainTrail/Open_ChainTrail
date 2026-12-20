// What every part of the stage shares: the scene's graph and its Deep Orbit layout
// (lib/scene3d.ts), where each point stands this frame, what the board asks of the scene
// (`StageState`, kept current without rebuilding it), the motion's clocks, the point pointed at,
// the picture's size, and which points and lines are shown.

import type * as THREE from "three";
import { type OrbitLayout, type SceneGraph, orbitLayout } from "../../lib/scene3d";
import type { MarkColour } from "../../lib/workspace";

export interface Lit {
  points: Set<number>;
  lines: Set<number>;
}

/** What the board asks of the scene, kept current without rebuilding it. */
export interface StageState {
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

export interface Shared {
  canvas: HTMLCanvasElement;
  g: SceneGraph;
  state: StageState;
  orbit: OrbitLayout;
  /** How many points the scene has. */
  n: number;
  /** How far the scene reaches from its middle: its last ring. */
  reach: number;
  /** Wide scenes are seen from further away: their points and bits are drawn larger to match. */
  big: number;
  /** Where each point stands this frame: x, y and z, one after another. */
  pos: Float32Array;
  /** Reduce motion is asked for: nothing turns, and the camera jumps instead of flying. */
  still: boolean;
  /** How long the scene has moved, in seconds: it stands still while the motion is stopped. */
  clock: number;
  /** Where the rings' slow turning stands: it stands still while flying or riding, so the
   * points stay where the eye left them. */
  place: number;
  /** The point under the pointer; -1 for none. */
  hovered: number;
  /** The picture's size on the page, in px; 0 until it is laid out. */
  width: number;
  height: number;
  /** Where point `k` stands this frame, written into `out`. */
  pointAt(k: number, out: THREE.Vector3): THREE.Vector3;
  /** Point `k` is drawn: in the time shown, and kept. */
  shown(k: number): boolean;
  /** Line `i` is drawn: in the time shown, and both its points kept. */
  lineShown(i: number): boolean;
}

const reducedMotion = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;

export function createShared(canvas: HTMLCanvasElement, g: SceneGraph, first: StageState): Shared {
  const state: StageState = { ...first };
  const orbit = orbitLayout(g);
  const n = g.points.length;
  const reach = Math.max(20, orbit.ring[g.steps] ?? 0);
  const pos = new Float32Array(n * 3);
  const inTime = (k: number) => state.cut === null || (g.points[k]!.time ?? -Infinity) <= state.cut;
  const kept = (k: number) =>
    !(state.gone?.has(k) ?? false) && (!state.main || state.main.has(k) || k === state.selected || (state.lit?.points.has(k) ?? false));
  return {
    canvas,
    g,
    state,
    orbit,
    n,
    reach,
    big: Math.max(1, reach / 80),
    pos,
    still: reducedMotion(),
    clock: 0,
    place: 0,
    hovered: -1,
    width: 0,
    height: 0,
    pointAt: (k, out) => out.set(pos[k * 3]!, pos[k * 3 + 1]!, pos[k * 3 + 2]!),
    shown: (k) => inTime(k) && kept(k),
    lineShown: (i) => {
      const l = g.lines[i]!;
      return (state.cut === null || (l.time ?? -Infinity) <= state.cut) && kept(l.source) && kept(l.target);
    },
  };
}
