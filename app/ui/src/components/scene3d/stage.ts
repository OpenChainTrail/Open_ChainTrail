// The 3D view's stage (ADR-0054, ADR-0076): `createStage` builds the scene on the board's canvas
// from its parts, draws it one frame at a time until the view is put away, and answers what the
// board asks of it (`Stage`). The parts, each in its own file here:
// - setup.ts: the renderer, the camera, the world and the night sky, and the colours;
// - shared.ts: what every part shares (the layout, where each point stands, what is shown);
// - points.ts and links.ts: the points and the rings, the lines and the bits;
// - names.ts: the names over the picture;
// - camera.ts: Orbit, Fly and Ride;
// - hud.ts: the compass and the map while flying or riding;
// - input.ts: the pointer, the wheel, the keys and the point's menu;
// - picture.ts: the scene as a picture, for a report or a snip.
//
// Display only: neither a position nor the motion states anything the 2D views do not state.

import * as THREE from "three";
import type { SceneMode } from "../../lib/firstPerson";
import type { SceneGraph } from "../../lib/scene3d";
import { createCamera } from "./camera";
import { type FirstPersonHud, NO_HUD, createHud } from "./hud";
import { attachInput } from "./input";
import { createLinks } from "./links";
import { createNames } from "./names";
import { type PictureParts, reportPicture, snipPicture } from "./picture";
import { createPoints } from "./points";
import { createSetup } from "./setup";
import { type StageState, createShared } from "./shared";

export interface Stage {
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

export function createStage(
  canvas: HTMLCanvasElement,
  nameBox: HTMLElement,
  g: SceneGraph,
  onPick: (point: number | null) => void,
  first: StageState,
  openMenu: (point: number, at: { x: number; y: number }) => void = () => {},
  hud: FirstPersonHud = NO_HUD,
): Stage {
  const setup = createSetup(canvas);
  const { renderer, scene, camera } = setup;
  const s = createShared(canvas, g, first);
  const points = createPoints(setup, s);
  const links = createLinks(setup, s, points.pulse);
  const names = createNames(nameBox, s, camera, points.namedSteps);
  const cam = createCamera(camera, s);
  const drawHud = createHud(hud, s, setup);

  /** The colours from the page again: the theme changed. */
  const colours = () => {
    setup.recolour();
    links.recolour();
    points.recolour();
  };

  // ---- frame ----
  const route = new THREE.Color();
  const trail = new THREE.Color();
  let raf = 0;
  let before = performance.now();
  const frame = (now: number) => {
    raf = requestAnimationFrame(frame);
    draw(now);
  };
  /** One frame: the motion's clocks, the points, the lines and bits, the camera, the picture,
   * the names over it, and while flying or riding the compass and the map. */
  const draw = (now: number) => {
    const dt = Math.min(0.05, (now - before) / 1000);
    before = now;
    if (s.width === 0 || s.height === 0) return;
    const moving = !s.still && !s.state.paused;
    if (moving) s.clock += dt;
    if (moving && cam.mode === "orbit") s.place += dt;
    const fp = cam.mode !== "orbit";
    route.set(setup.pal.route);
    trail.set(setup.pal.trail);
    points.draw(dt, moving, fp, cam.eye, route);
    links.draw(route, trail);
    cam.step(now, dt);
    camera.updateMatrixWorld();
    renderer.render(scene, camera);
    names.place(cam.around());
    // Flying or riding: the compass to the start and the map of the whole trace.
    if (fp) drawHud(cam);
  };

  const input = attachInput(s, camera, cam, onPick, openMenu, hud);

  let sized = false;
  /** The picture's size from the page; the first time, the camera starts at its home view. */
  const resize = () => {
    s.width = canvas.clientWidth;
    s.height = canvas.clientHeight;
    if (s.width === 0 || s.height === 0) return;
    renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
    renderer.setSize(s.width, s.height, false);
    camera.aspect = s.width / s.height;
    camera.updateProjectionMatrix();
    if (!sized) {
      sized = true;
      const h = cam.homeView();
      cam.view.target.copy(h.target);
      cam.view.around = h.around;
      cam.view.tilt = h.tilt;
      cam.view.distance = h.distance;
    }
  };
  const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(resize);
  ro?.observe(canvas);

  colours();
  resize();
  raf = requestAnimationFrame(frame);

  const parts: PictureParts = { s, setup, cam, names, placeOf: input.placeOf, resize, draw };
  return {
    set(next) {
      Object.assign(s.state, next);
    },
    recolour: () => colours(),
    home: () => cam.home(),
    flyTo(point) {
      cam.toPoint(point);
    },
    setMode: (mode) => cam.setMode(mode),
    setRide: (stops) => cam.setRide(stops),
    rideTo: (stop) => cam.rideTo(stop),
    stick: (which, x, y) => cam.stick(which, x, y),
    placeOf: (point) => input.placeOf(point),
    picture: () => reportPicture(parts),
    snap: () => snipPicture(parts),
    dispose() {
      cancelAnimationFrame(raf);
      input.dispose();
      ro?.disconnect();
      names.dispose();
      setup.dispose();
    },
  };
}
