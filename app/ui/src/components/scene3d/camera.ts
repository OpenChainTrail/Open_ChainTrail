// How the camera moves (ADR-0076). Orbit: it turns freely in every direction around a place it
// looks at, flies to a point (and stays with it as it drifts) and back to the view of the whole
// scene. Fly and Ride: an eye moves through the scene (lib/firstPerson.ts: the speed capped, the
// horizon level) and glides from place to place; on a ride it stops behind each point of the
// chosen lead's route, looking along it. Each frame `step` moves it on and puts the three.js
// camera there.

import * as THREE from "three";
import { type Eye, type FlyInput, NO_INPUT, PITCH_LIMIT, RIDE_MS, type SceneMode, eyeBetween, eyeLooking, flyStep, lookVector, rideEye } from "../../lib/firstPerson";
import { orbitAt } from "../../lib/scene3d";
import type { Shared } from "./shared";

const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);

/** The eye looks no further up or down than the first-person views allow. */
export const clampPitch = (p: number) => Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, p));

/** Where the orbit camera is: the place it looks at, how far round and over it, how far back. */
export interface View {
  target: THREE.Vector3;
  around: number;
  tilt: number;
  distance: number;
}

export interface Camera {
  /** Orbit, Fly or Ride. */
  mode: SceneMode;
  /** The orbit camera's view (the place drawn from, mid-flight too). */
  view: View;
  /** The orbit camera on its way to another view. */
  flight: { from: View; to: View; start: number; ms: number } | null;
  /** The point the camera stays with as it drifts; -1 when it looks at a fixed place. */
  follow: number;
  /** Flying or riding: where the eye is and which way it looks. */
  eye: Eye;
  /** The eye going from one place to another: on a ride, to a point, or back to the start. */
  glide: { from: Eye; to: Eye; start: number; ms: number } | null;
  /** The keys held down for Fly, by where they are on the keyboard. */
  pressed: Set<string>;
  /** The orbit view that shows the whole scene. */
  homeView(): View;
  /** As far back as the orbit camera may go. */
  far(): number;
  /** Puts the three.js camera where the orbit view is. */
  applyView(): void;
  /** Flying: the eye moves this far along the way it looks (back where negative), kept near the scene. */
  ahead(by: number): void;
  /** To a point: the orbit camera turns around it; flying, the eye goes near it. */
  toPoint(k: number): void;
  /** Back: Orbit to the whole scene, Fly to where the flight began, Ride to the view of this stop. */
  home(): void;
  /** A ride's stops, as points of the scene (-1: a point the scene leaves out). */
  setRide(points: number[]): void;
  /** Ride on (or back) to this stop. */
  rideTo(stop: number): void;
  /** A touch stick moved (Fly on a touch screen): each from −1 to 1, 0 when let go. */
  stick(which: "move" | "look", x: number, y: number): void;
  /** Lets go of every key and stick held. */
  letGo(): void;
  setMode(next: SceneMode): void;
  /** Which way round the middle the camera stands, for the rings' names. */
  around(): number;
  /** Moves the camera on to where it is at `now`, `dt` seconds after the last frame. */
  step(now: number, dt: number): void;
}

export function createCamera(camera: THREE.PerspectiveCamera, s: Shared): Camera {
  const { g, orbit, pos, reach, big, still } = s;

  // ---- Orbit: turns freely in every direction, around a point it looks at ----
  const view: View = { target: new THREE.Vector3(), around: 0.5, tilt: 0.95, distance: 200 };
  const applyView = () => {
    const sin = Math.sin(view.tilt);
    camera.position.set(view.target.x + view.distance * sin * Math.sin(view.around), view.target.y + view.distance * Math.cos(view.tilt), view.target.z + view.distance * sin * Math.cos(view.around));
    camera.up.set(0, sin >= 0 ? 1 : -1, 0);
    camera.lookAt(view.target);
  };
  const fly = (goal: Partial<View>, ms = 900) => {
    cam.flight = {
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
  /** Near enough to see the point and the one it was reached from. */
  const pointDistance = (k: number) => {
    const parent = g.points[k]!.parent;
    let d = Math.max(54, orbit.gap * 5);
    if (parent >= 0) d = Math.max(d, 3 * Math.hypot(pos[k * 3]! - pos[parent * 3]!, pos[k * 3 + 1]! - pos[parent * 3 + 1]!, pos[k * 3 + 2]! - pos[parent * 3 + 2]!));
    return Math.min(homeView().distance, d / Math.min(1, camera.aspect));
  };
  const flyToPoint = (k: number, ms = 1000) => {
    cam.follow = k;
    fly({ target: s.pointAt(k, new THREE.Vector3()), distance: pointDistance(k) }, ms);
  };
  const goHome = () => {
    cam.follow = -1;
    fly(homeView());
  };

  // ---- first person (ADR-0076): Fly and Ride ----
  const pressed = new Set<string>();
  const sticks = { move: { x: 0, y: 0 }, look: { x: 0, y: 0 } };
  let ridePoints: number[] = [];
  let rideStop = -1;
  /** The eye where an orbit view puts the camera. */
  const eyeOfView = (w: View): Eye => {
    const sin = Math.sin(w.tilt);
    return eyeLooking({ x: w.target.x + w.distance * sin * Math.sin(w.around), y: w.target.y + w.distance * Math.cos(w.tilt), z: w.target.z + w.distance * sin * Math.cos(w.around) }, w.target);
  };
  /** Where a point stands now, worked out (the frame's copy is made only when it is drawn). */
  const standing = (k: number) => {
    const at = { x: 0, y: 0, z: 0 };
    orbitAt(orbit, g, k, s.place, at);
    return at;
  };
  const applyEye = () => {
    const eye = cam.eye;
    const d = lookVector(eye);
    camera.position.set(eye.x, eye.y, eye.z);
    camera.up.set(0, 1, 0);
    camera.lookAt(eye.x + d.x, eye.y + d.y, eye.z + d.z);
  };
  const glideTo = (to: Eye, ms: number) => {
    cam.glide = { from: { ...cam.eye }, to, start: performance.now(), ms: still ? 0 : ms };
  };
  /** How far back from a point the eye stops: near enough to see it and its lines. */
  const stopGap = () => Math.max(16 * big, orbit.gap * 1.8);
  /** Near a point, looking at it from the side the eye comes from. */
  const eyeNear = (k: number): Eye => {
    const p = standing(k);
    const at = new THREE.Vector3(p.x, p.y, p.z);
    const back = new THREE.Vector3(cam.eye.x, cam.eye.y, cam.eye.z).sub(at);
    back.multiplyScalar(stopGap() / (back.length() || 1)).add(at);
    back.y += stopGap() * 0.25;
    return eyeLooking(back, at);
  };
  /** Where the eye stops on the ride at stop `stop`: behind the point, looking along the route. */
  const rideEyeAt = (stop: number): Eye | null => {
    const k = ridePoints[stop] ?? -1;
    if (k < 0) return null;
    const next = ridePoints.slice(stop + 1).find((j) => j >= 0);
    const before = ridePoints.slice(0, stop).reverse().find((j) => j >= 0);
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

  const cam: Camera = {
    mode: "orbit",
    view,
    flight: null,
    follow: -1,
    eye: { x: 0, y: 0, z: 0, yaw: 0, pitch: 0 },
    glide: null,
    pressed,
    homeView,
    far: () => homeView().distance * 3,
    applyView,
    ahead(by) {
      const eye = cam.eye;
      const d = lookVector(eye);
      cam.eye = flyStep({ ...eye, x: eye.x + d.x * by, y: eye.y + d.y * by, z: eye.z + d.z * by }, NO_INPUT, 0, reach);
    },
    toPoint(k) {
      if (cam.mode === "orbit") flyToPoint(k);
      else glideTo(eyeNear(k), RIDE_MS * 0.6);
    },
    home() {
      if (cam.mode === "orbit") goHome();
      else if (cam.mode === "fly") glideTo(eyeOfView(homeView()), RIDE_MS);
      else {
        const back = rideEyeAt(rideStop);
        if (back) glideTo(back, RIDE_MS / 2);
      }
    },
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
      if (x || y) cam.glide = null;
    },
    letGo,
    setMode(next) {
      if (next === cam.mode) return;
      // From where the orbit camera is (the view is where it is drawn from, mid-flight too).
      if (cam.mode === "orbit") cam.eye = eyeOfView(view);
      cam.flight = null;
      cam.glide = null;
      letGo();
      if (next === "orbit") {
        // Turn again around a place just ahead of the eye: the picture does not jump.
        const eye = cam.eye;
        const d = lookVector(eye);
        const ahead = Math.max(30, homeView().distance * 0.5);
        view.target.set(eye.x + d.x * ahead, eye.y + d.y * ahead, eye.z + d.z * ahead);
        view.distance = ahead;
        view.tilt = Math.acos(Math.max(-1, Math.min(1, -d.y)));
        view.around = Math.atan2(-d.x, -d.z);
        cam.follow = -1;
      }
      cam.mode = next;
    },
    around: () => (cam.mode !== "orbit" ? Math.atan2(camera.position.x, camera.position.z) : view.around),
    step(now, dt) {
      const fp = cam.mode !== "orbit";
      const flight = cam.flight;
      if (fp) {
        const glide = cam.glide;
        if (glide) {
          const x = glide.ms ? Math.min(1, (now - glide.start) / glide.ms) : 1;
          cam.eye = eyeBetween(glide.from, glide.to, ease(x));
          if (x >= 1) cam.glide = null;
        } else if (cam.mode === "fly") cam.eye = flyStep(cam.eye, flyInput(), dt, reach);
        applyEye();
      } else if (flight) {
        if (cam.follow >= 0) s.pointAt(cam.follow, flight.to.target);
        const x = flight.ms ? Math.min(1, (now - flight.start) / flight.ms) : 1;
        const k = ease(x);
        view.target.lerpVectors(flight.from.target, flight.to.target, k);
        view.around = flight.from.around + (flight.to.around - flight.from.around) * k;
        view.tilt = flight.from.tilt + (flight.to.tilt - flight.from.tilt) * k;
        view.distance = flight.from.distance + (flight.to.distance - flight.from.distance) * k;
        if (x >= 1) cam.flight = null;
      } else if (cam.follow >= 0) s.pointAt(cam.follow, view.target);
      if (!fp) applyView();
    },
  };
  return cam;
}
