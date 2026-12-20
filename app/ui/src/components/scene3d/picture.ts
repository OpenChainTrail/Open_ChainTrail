// The scene as a picture: drawn now and copied onto a new canvas, with its names (page text over
// the scene) written where they stand. A report's picture (ADR-0058) is the whole scene from a
// little nearer than the board's home view; a snip (ADR-0075) is the scene from where the camera
// is, without the investigator's marks, with the points in view.

import type { Camera } from "./camera";
import { NAME_H, type Names } from "./names";
import type { Setup } from "./setup";
import type { Shared } from "./shared";

/** What a picture is drawn with: the stage's parts, and its own way to size and draw a frame. */
export interface PictureParts {
  s: Shared;
  setup: Setup;
  cam: Camera;
  names: Names;
  placeOf(k: number): { x: number; y: number } | null;
  /** Reads the picture's size from the page again. */
  resize(): void;
  /** Draws one frame now. */
  draw(now: number): void;
}

/** The scene drawn now and copied with its names onto a canvas; `asIs` keeps the camera where
 * it is (a snip), otherwise nearer than the board's home view (a report's picture). */
function pictureNow(p: PictureParts, asIs: boolean): HTMLCanvasElement | null {
  const { s, setup, cam, names } = p;
  const { canvas } = s;
  const { view } = cam;
  p.resize();
  if (s.width === 0 || s.height === 0) return null;
  // Nearer than the board's home view: a picture has no panels around it to leave room for.
  const far = view.distance;
  if (!asIs) {
    view.distance = cam.homeView().distance * 0.78;
    cam.applyView();
  }
  // Drawn and copied in one go: the drawing buffer is kept only until the browser shows it.
  p.draw(performance.now());
  view.distance = far;
  const out = document.createElement("canvas");
  out.width = canvas.width;
  out.height = canvas.height;
  const x = out.getContext("2d");
  if (!x) return null;
  x.drawImage(canvas, 0, 0);
  const { ground, pal } = setup;
  // The names are page text over the scene: written onto the picture where they stand.
  const k = canvas.width / s.width;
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
  for (const gn of names.guides) write(gn.el, 0, 10, pal.muted);
  for (const el of names.els.values()) write(el, Number(el.dataset.w ?? 0) / 2, NAME_H / 2, pal.ink);
  return out;
}

/** The scene as it stands, with its names, from nearer than the board's home view (a report's). */
export function reportPicture(p: PictureParts): HTMLCanvasElement | null {
  return pictureNow(p, false);
}

/** A snip: the scene from where the camera is now, with its names, without the investigator's
 * marks; and the points in view. */
export function snipPicture(p: PictureParts): { canvas: HTMLCanvasElement; points: number[] } | null {
  const { s, placeOf } = p;
  const { state, canvas, g } = s;
  const flags = state.flags;
  state.flags = null;
  try {
    const out = pictureNow(p, true);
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
}
