// The colours of a report (ADR-0058): the app's light theme (`styles.css`), written out, so the
// PDF and the HTML file use the same ones and a report looks like the app it came from. A
// report is always light: it is made to be printed and filed.
//
// Colour never carries a meaning alone: every coloured mark has its words beside it (a bar its
// outcome, a point its kind in the key, a chip its text).

import type { NodeStyleKey } from "./meaning";
import type { OutcomeGroup } from "./story";

export const INK = "#14283a";
export const MUTED = "#5c6b78";
export const TRAIL = "#2d6e8e";
/** Caution, and nothing else (ADR-0082). */
export const AMBER = "#b5700f";
export const AMBER_TEXT = "#8f5a0b";
export const AMBER_WASH = "#f7e7cc";
export const DANGER = "#b4372f";
export const DANGER_WASH = "#fbeceb";
export const OK = "#1f7a5c";
export const OK_WASH = "#e6f3ee";
export const INFO_WASH = "#e8f1f5";
export const PAPER = "#ffffff";
export const SURFACE = "#f4f7f9";
export const SURFACE_2 = "#e4eaee";
export const RULE = "#cfd8de";

/** An end the trace stopped at, at an address a label names: its bar and its point. */
export const LABELLED = "#a8447a";
/** The end of the main route in a drawn route. */
export const ROUTE = "#4338ca";
export const ROUTE_WASH = "#eceafa";

/** A point's colour by its kind, as on the app's graph. */
export const NODE_COLOURS: Record<NodeStyleKey, string> = {
  seed: "#14283a",
  sanctioned: "#b4372f",
  crime: "#c2562b",
  mixer: "#6b4fa0",
  exchange: "#1f7a5c",
  mining: "#8a6a2a",
  defi: "#2e62b5",
  contract: "#5f5c00",
  service: "#4d6b7f",
  unidentified: "#3f4a63",
  busy: "#523018",
  at_rest: "#2d6e8e",
  unexplored: "#73818d",
  transaction: "#6b4fa0",
  swap: "#2e62b5",
  origin: "#8a6a2a",
  remote: "#9d2f7c",
  address: "#71899b",
};

/** What a share bar's colour stands for: an outcome of the trace, or what was not followed. */
export type BarTone = OutcomeGroup | "rest" | "label";

export const BAR_COLOURS: Record<BarTone, string> = {
  exchange: NODE_COLOURS.exchange,
  service: NODE_COLOURS.service,
  busy: NODE_COLOURS.busy,
  batches: NODE_COLOURS.busy,
  contract: NODE_COLOURS.contract,
  mixer: NODE_COLOURS.mixer,
  flagged: NODE_COLOURS.sanctioned,
  held: NODE_COLOURS.at_rest,
  swapped: NODE_COLOURS.service,
  open: NODE_COLOURS.unexplored,
  past_chain: NODE_COLOURS.unexplored,
  origin: NODE_COLOURS.mining,
  rest: "#c3ccd3",
  label: LABELLED,
};

/** How a panel or a figure reads: plain, good news, a caution, a warning, or information. */
export type Tone = "neutral" | "good" | "caution" | "bad" | "info";

export const TONES: Record<Tone, { bar: string; wash: string; text: string }> = {
  neutral: { bar: MUTED, wash: SURFACE, text: INK },
  good: { bar: OK, wash: OK_WASH, text: "#145a44" },
  caution: { bar: AMBER, wash: AMBER_WASH, text: AMBER_TEXT },
  bad: { bar: DANGER, wash: DANGER_WASH, text: "#8f2a23" },
  info: { bar: TRAIL, wash: INFO_WASH, text: "#1f5470" },
};

/** "#rrggbb" as three numbers from 0 to 1. */
export function rgbOf(hex: string): [number, number, number] {
  const n = Number.parseInt(hex.slice(1), 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}
