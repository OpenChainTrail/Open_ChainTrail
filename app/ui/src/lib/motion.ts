// Whether the River, the Route map and the 3D view move (review 5, m3): the choice made with their
// "Stop motion" / "Start motion" buttons is kept in this window's local storage, so the next trace
// and the other views start the way the investigator left them. With the system's "reduce motion"
// setting on, every view starts still whatever was chosen; a press of "Start motion" still starts
// it there and then. The motion is decoration in all three (ADR-0056, ADR-0054): it states nothing.

import { useEffect, useState } from "react";

export type MotionChoice = "still" | "moving";

const KEY = "chaintrail-motion";
const EVENT = "chaintrail-motion-changed";

export function parseMotion(v: unknown): MotionChoice | null {
  return v === "still" || v === "moving" ? v : null;
}

export function loadMotion(): MotionChoice | null {
  try {
    return parseMotion(localStorage.getItem(KEY));
  } catch {
    return null;
  }
}

export function storeMotion(choice: MotionChoice): void {
  try {
    localStorage.setItem(KEY, choice);
  } catch {
    /* storage unavailable: the choice lasts until the page is closed */
  }
  if (typeof window !== "undefined") window.dispatchEvent(new CustomEvent<MotionChoice>(EVENT, { detail: choice }));
}

const reduced = () => (typeof window !== "undefined" && window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) ?? false;

/** Whether a view starts still: "reduce motion" on, or the investigator stopped the motion last.
 * `quiet`: a view whose table or text is the main content (the Route tab) starts still until
 * motion was asked for. */
export function startsStill(choice: MotionChoice | null, reducedMotion: boolean, quiet = false): boolean {
  if (reducedMotion) return true;
  return choice === null ? quiet : choice === "still";
}

/** Still or moving, and a setter that keeps the choice for every view and the next trace. */
export function useMotion(quiet = false): [boolean, (still: boolean) => void] {
  const [still, setStill] = useState(() => startsStill(loadMotion(), reduced(), quiet));
  useEffect(() => {
    // A press in one view reaches the others on the page at once, as pressed.
    const changed = (e: Event) => setStill((e as CustomEvent<MotionChoice>).detail === "still");
    window.addEventListener(EVENT, changed);
    return () => window.removeEventListener(EVENT, changed);
  }, []);
  const set = (s: boolean) => {
    setStill(s);
    storeMotion(s ? "still" : "moving");
  };
  return [still, set];
}
