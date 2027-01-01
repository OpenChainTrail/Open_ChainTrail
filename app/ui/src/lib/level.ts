// Standard or Advanced (ADR-0036 stage 4): how much technical detail the app shows. Advanced
// adds the timeline, the check by a second source, exact amounts and block numbers, and the record
// of a trace; the words are the same at both (ADR-0200). It changes only what is shown: never
// a trace, a verdict or what is saved. Kept in this window's local storage.

import { useEffect, useState } from "react";

export type Level = "standard" | "advanced";

const KEY = "chaintrail-level";
const EVENT = "chaintrail-level-changed";

export function parseLevel(v: unknown): Level {
  return v === "advanced" ? "advanced" : "standard";
}

export function loadLevel(): Level {
  try {
    return parseLevel(localStorage.getItem(KEY));
  } catch {
    return "standard";
  }
}

export function storeLevel(level: Level): void {
  try {
    if (level === "advanced") localStorage.setItem(KEY, level);
    else localStorage.removeItem(KEY);
  } catch {
    /* storage unavailable: the choice lasts until the page is closed */
  }
  window.dispatchEvent(new CustomEvent<Level>(EVENT, { detail: level }));
}

/** The level, kept up to date when it changes here or in another window. */
function useLevel(): Level {
  const [level, setLevel] = useState(loadLevel);
  useEffect(() => {
    const changed = (e: Event) => setLevel(parseLevel((e as CustomEvent<Level>).detail));
    const stored = () => setLevel(loadLevel());
    window.addEventListener(EVENT, changed);
    window.addEventListener("storage", stored);
    return () => {
      window.removeEventListener(EVENT, changed);
      window.removeEventListener("storage", stored);
    };
  }, []);
  return level;
}

export function useAdvanced(): boolean {
  return useLevel() === "advanced";
}
