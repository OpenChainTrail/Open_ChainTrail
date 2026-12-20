// The pointer, the wheel and the keys on the scene's canvas. A click chooses the point nearest the
// pointer (a double click goes to it); a drag turns the scene, or moves it with Shift or the
// right button, or looks around while flying or riding; two fingers or the wheel zoom (flying,
// they move the eye ahead). The keys turn and zoom in Orbit and move the eye in Fly; Space and
// Backspace go from stop to stop on a ride (ADR-0076). A point's menu (ADR-0073) opens by a
// right-click, a long press on a touch screen, or the menu key on the selected point.

import * as THREE from "three";
import { LOOK_PER_PX, wrap } from "../../lib/firstPerson";
import { type Camera, clampPitch } from "./camera";
import type { FirstPersonHud } from "./hud";
import type { Shared } from "./shared";

/** The keys Fly holds while pressed, by where they are on the keyboard (W A S D on any layout). */
const FLY_KEYS = new Set(["KeyW", "KeyA", "KeyS", "KeyD", "KeyQ", "KeyE", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown", "Home", "End"]);

export interface Input {
  /** Where a point is in the window, or null where it is not on screen. */
  placeOf(k: number): { x: number; y: number } | null;
  /** Takes the listeners off the canvas. */
  dispose(): void;
}

export function attachInput(
  s: Shared,
  camera: THREE.PerspectiveCamera,
  cam: Camera,
  onPick: (point: number | null) => void,
  openMenu: (point: number, at: { x: number; y: number }) => void,
  hud: FirstPersonHud,
): Input {
  const { canvas, n, reach, state } = s;
  const { view, letGo } = cam;
  const a = new THREE.Vector3();
  const b = new THREE.Vector3();
  const v = new THREE.Vector3();

  /** The point nearest the pointer, within reach of a mouse or of a finger. */
  const pick = (e: { clientX: number; clientY: number }, reachPx: number): number => {
    const r = canvas.getBoundingClientRect();
    const x = e.clientX - r.left;
    const y = e.clientY - r.top;
    let best = -1;
    let bestD = Infinity;
    for (let k = 0; k < n; k++) {
      if (!s.shown(k)) continue;
      s.pointAt(k, v).project(camera);
      if (v.z > 1) continue;
      const d = Math.hypot(((v.x + 1) / 2) * r.width - x, ((1 - v.y) / 2) * r.height - y);
      if (d < reachPx && d < bestD) {
        bestD = d;
        best = k;
      }
    }
    return best;
  };
  const placeOf = (k: number): { x: number; y: number } | null => {
    s.pointAt(k, v).project(camera);
    if (v.z > 1) return null;
    const r = canvas.getBoundingClientRect();
    return { x: r.left + ((v.x + 1) / 2) * r.width, y: r.top + ((1 - v.y) / 2) * r.height };
  };
  const reachOf = (e: PointerEvent | MouseEvent) => ("pointerType" in e && e.pointerType !== "mouse" ? 30 : 16);
  const pointers = new Map<number, PointerEvent>();
  let drag: { x: number; y: number; moved: number; pan: boolean } | null = null;
  let pinch = 0;
  // A long press on a touch screen opens a point's menu (ADR-0073); the lift that ends it does
  // not choose the point.
  let hold: ReturnType<typeof setTimeout> | undefined;
  let held = false;
  const onDown = (e: PointerEvent) => {
    canvas.setPointerCapture(e.pointerId);
    pointers.set(e.pointerId, e);
    drag = { x: e.clientX, y: e.clientY, moved: 0, pan: cam.mode === "orbit" && (e.button === 2 || e.shiftKey) };
    cam.flight = null;
    if (cam.mode === "fly") cam.glide = null;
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
          if (cam.mode === "orbit") view.distance = Math.max(12, Math.min(cam.far(), (view.distance * pinch) / gap));
          // Flying, fingers apart move the eye ahead.
          else if (cam.mode === "fly") cam.ahead((gap - pinch) * 0.004 * reach);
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
      if (cam.mode !== "orbit") {
        // Drag the scene to look around: the horizon stays level.
        cam.eye = { ...cam.eye, yaw: wrap(cam.eye.yaw + dx * LOOK_PER_PX), pitch: clampPitch(cam.eye.pitch + dy * LOOK_PER_PX) };
        const glide = cam.glide;
        if (glide) cam.glide = { ...glide, to: { ...glide.to, yaw: wrap(glide.to.yaw + dx * LOOK_PER_PX), pitch: clampPitch(glide.to.pitch + dy * LOOK_PER_PX) } };
      } else if (drag.pan) {
        cam.follow = -1;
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
      if (h !== s.hovered) {
        s.hovered = h;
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
    s.hovered = -1;
    canvas.classList.remove("pick");
  };
  const onMenu = (e: Event) => e.preventDefault();
  const onDouble = (e: MouseEvent) => {
    const h = pick(e, 16);
    if (h >= 0 && cam.mode !== "ride") cam.toPoint(h);
  };
  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    cam.flight = null;
    if (cam.mode === "fly") {
      cam.glide = null;
      const by = Math.max(-1, Math.min(1, e.deltaY * (e.deltaMode ? 30 : 1) * 0.01));
      cam.ahead(-by * 0.06 * reach);
      return;
    }
    if (cam.mode === "ride") return;
    view.distance = Math.max(12, Math.min(cam.far(), view.distance * Math.exp(e.deltaY * (e.deltaMode ? 30 : 1) * 0.0012)));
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
    if (cam.mode === "ride") {
      if (k === " " || k === "Spacebar") hud.step(e.shiftKey ? -1 : 1);
      else if (k === "Backspace") hud.step(-1);
      // Back to the view of this stop.
      else if (k === "r" || k === "R") cam.home();
      else return false;
      return true;
    }
    // Back to where the flight began.
    if (k === "r" || k === "R") cam.home();
    else if ((k === "f" || k === "F") && state.selected >= 0) cam.toPoint(state.selected);
    else if (FLY_KEYS.has(e.code)) {
      cam.pressed.add(e.code);
      cam.glide = null;
    } else if (e.code === "ShiftLeft" || e.code === "ShiftRight") {
      cam.pressed.add(e.code);
      return false;
    } else return false;
    return true;
  };
  const onKeyUp = (e: KeyboardEvent) => {
    cam.pressed.delete(e.code);
    // A Shift let go elsewhere (another window) is let go here too.
    if (!e.shiftKey) {
      cam.pressed.delete("ShiftLeft");
      cam.pressed.delete("ShiftRight");
    }
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (cam.mode !== "orbit") {
      if (firstPersonKey(e)) e.preventDefault();
      return;
    }
    const k = e.key;
    if (k === "ArrowLeft") view.around -= 0.12;
    else if (k === "ArrowRight") view.around += 0.12;
    else if (k === "ArrowUp") view.tilt -= 0.1;
    else if (k === "ArrowDown") view.tilt += 0.1;
    else if (k === "+" || k === "=") view.distance = Math.max(12, view.distance * 0.85);
    else if (k === "-") view.distance = Math.min(cam.far(), view.distance * 1.18);
    else if (k === "r" || k === "R") {
      cam.home();
      e.preventDefault();
      return;
    } else if ((k === "f" || k === "F") && state.selected >= 0) {
      cam.toPoint(state.selected);
      e.preventDefault();
      return;
    } else if ((k === "ContextMenu" || (k === "F10" && e.shiftKey)) && state.selected >= 0) {
      const at = placeOf(state.selected);
      if (at) openMenu(state.selected, at);
      e.preventDefault();
      return;
    } else if (k === "Escape") onPick(null);
    else return;
    cam.flight = null;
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
  canvas.addEventListener("keyup", onKeyUp);
  canvas.addEventListener("blur", letGo);

  return {
    placeOf,
    dispose() {
      clearTimeout(hold);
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
    },
  };
}
