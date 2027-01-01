// Light, Dark or as the system says (before: the theme followed the system only). The
// choice is kept in this window's local storage and written on <html> as `data-theme`, always
// the theme in force ("light" or "dark"), so styles.css needs one selector for the dark
// colours and one for the night look of the parked River, Route map and 3D (ADR-0184), which is the dark theme's
// version of those pictures. Display only: no trace, verdict or saved file depends on it.

import { useEffect, useState } from "react";

export type ThemeChoice = "system" | "light" | "dark";
export type Theme = "light" | "dark";

const KEY = "chaintrail-theme";
const EVENT = "chaintrail-theme-changed";
const DARK = "(prefers-color-scheme: dark)";

export const THEME_CHOICES: { value: ThemeChoice; name: string }[] = [
  { value: "system", name: "As the system" },
  { value: "light", name: "Light" },
  { value: "dark", name: "Dark" },
];

export function parseThemeChoice(v: unknown): ThemeChoice {
  return v === "light" || v === "dark" ? v : "system";
}

export function loadThemeChoice(): ThemeChoice {
  try {
    return parseThemeChoice(localStorage.getItem(KEY));
  } catch {
    return "system";
  }
}

/** The theme a choice gives, the system's when the choice leaves it to the system. */
export function resolveTheme(choice: ThemeChoice, systemDark: boolean): Theme {
  return choice === "system" ? (systemDark ? "dark" : "light") : choice;
}

const systemDark = () => (typeof window !== "undefined" && window.matchMedia?.(DARK).matches) ?? false;

/** The theme in force now. */
export function currentTheme(): Theme {
  return resolveTheme(loadThemeChoice(), systemDark());
}

function apply(): void {
  const theme = currentTheme();
  const root = document.documentElement;
  if (root.dataset.theme === theme) return;
  root.dataset.theme = theme;
  window.dispatchEvent(new CustomEvent<Theme>(EVENT, { detail: theme }));
}

export function storeThemeChoice(choice: ThemeChoice): void {
  try {
    if (choice === "system") localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, choice);
  } catch {
    /* storage unavailable: the choice lasts until the page is closed */
  }
  apply();
  window.dispatchEvent(new CustomEvent(`${EVENT}-choice`));
}

/** Called once at start: sets the theme and keeps it in step with the system and other windows. */
export function startTheme(): void {
  apply();
  window.matchMedia?.(DARK).addEventListener("change", apply);
  window.addEventListener("storage", (e) => {
    if (e.key === KEY || e.key === null) {
      apply();
      window.dispatchEvent(new CustomEvent(`${EVENT}-choice`));
    }
  });
}

/**
 * Runs `changed` whenever the theme in force changes (the choice, or the system's theme under
 * "As the system"). For what is drawn on a canvas and reads its colours once: the graph, its
 * overview, the 3D scene. Returns how to stop.
 */
export function onThemeChange(changed: (theme: Theme) => void): () => void {
  const on = (e: Event) => changed((e as CustomEvent<Theme>).detail);
  window.addEventListener(EVENT, on);
  return () => window.removeEventListener(EVENT, on);
}

export function useTheme(): Theme {
  const [theme, setTheme] = useState<Theme>(currentTheme);
  useEffect(() => onThemeChange(setTheme), []);
  return theme;
}

export function useThemeChoice(): [ThemeChoice, (c: ThemeChoice) => void] {
  const [choice, setChoice] = useState(loadThemeChoice);
  useEffect(() => {
    const on = () => setChoice(loadThemeChoice());
    window.addEventListener(`${EVENT}-choice`, on);
    return () => window.removeEventListener(`${EVENT}-choice`, on);
  }, []);
  return [choice, storeThemeChoice];
}
