// The colours' roles (ADR-0082): amber is a caution and nothing else; the main route, what is
// chosen and an end at a labelled address have colours of their own, seen on every paper of both
// themes and told apart with a colour-blind eye too.

import { describe, expect, it } from "vitest";
import source from "./stylesSource";
import { DIM_LINE_OPACITY, DIM_TEXT_OPACITY, type Palette, graphStyle } from "./graph";
import { NODE_STYLES } from "./meaning";
import { BAR_COLOURS, LABELLED, ROUTE } from "./reportStyle";

function tokens(selector: string): Record<string, string> {
  const start = source.indexOf(`${selector} {\n`);
  expect(start, selector).toBeGreaterThanOrEqual(0);
  const body = source.slice(start, source.indexOf("\n}", start));
  return Object.fromEntries([...body.matchAll(/--([\w-]+):\s*(#[0-9a-f]{6})\s*;/g)].map((m) => [m[1]!, m[2]!]));
}
const THEMES = { light: tokens(":root"), dark: tokens(':root[data-theme="dark"]') };

const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
const linear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const luminance = (c: number[]) => 0.2126 * linear(c[0]!) + 0.7152 * linear(c[1]!) + 0.0722 * linear(c[2]!);
const contrast = (a: number[], b: number[]) => {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
};
const over = (top: number[], under: number[], alpha: number) => top.map((v, i) => v * alpha + under[i]! * (1 - alpha));

/** As a person without red (protan) or green (deutan) cones sees it (Machado et al. 2009). */
const EYES = {
  usual: [1, 0, 0, 0, 1, 0, 0, 0, 1],
  deutan: [0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.01182, 0.04294, 0.968881],
  protan: [0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116, 1.051998],
};
function oklab(hex: string, eye: number[]): number[] {
  const l = rgb(hex).map(linear);
  const [r, g, b] = [0, 3, 6].map((k) => Math.max(0, eye[k]! * l[0]! + eye[k + 1]! * l[1]! + eye[k + 2]! * l[2]!)) as [number, number, number];
  const a1 = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const a2 = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const a3 = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [0.2104542553 * a1 + 0.793617785 * a2 - 0.0040720468 * a3, 1.9779984951 * a1 - 2.428592205 * a2 + 0.4505937099 * a3, 0.0259040371 * a1 + 0.7827717662 * a2 - 0.808675766 * a3];
}
const apart = (a: string, b: string, eye: number[]) => {
  const [x, y] = [oklab(a, eye), oklab(b, eye)];
  return 100 * Math.hypot(...x.map((v, i) => v - y[i]!));
};

describe.each(Object.entries(THEMES))("the colours' roles, %s", (_, t) => {
  it("shows the route, a choice and a labelled end at 3:1 or more, and text in the route's colour at 4.5:1", () => {
    for (const paper of [t.paper!, t.surface!]) {
      for (const mark of ["route", "select", "n-labelled"]) expect(contrast(rgb(t[mark]!), rgb(paper)), `${mark} on ${paper}`).toBeGreaterThanOrEqual(3);
      expect(contrast(rgb(t["route-text"]!), rgb(paper))).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("keeps the route apart from amber, from the other lines and from a labelled end, for a colour-blind eye too", () => {
    for (const [name, eye] of Object.entries(EYES))
      for (const other of ["amber", "n-labelled", "trail"]) expect(apart(t.route!, t[other]!, eye), `route and ${other}, ${name}`).toBeGreaterThanOrEqual(8);
  });

  it("tells a busy wallet from a likely service, an end not followed and a labelled end, for a colour-blind eye too", () => {
    for (const paper of [t.paper!, t.surface!]) expect(contrast(rgb(t["n-busy"]!), rgb(paper))).toBeGreaterThanOrEqual(3);
    for (const [name, eye] of Object.entries(EYES))
      for (const other of ["n-unidentified", "n-unexplored", "n-labelled", "n-exchange", "n-crime"]) expect(apart(t["n-busy"]!, t[other]!, eye), `busy and ${other}, ${name}`).toBeGreaterThanOrEqual(6);
  });

  it("keeps the lines and outlines off the chosen route, and a small view's thin lines, at 3:1 or more", () => {
    for (const paper of [t.paper!, t.surface!])
      for (const line of [t.muted!, t.trail!]) expect(contrast(over(rgb(line), rgb(paper), DIM_LINE_OPACITY), rgb(paper))).toBeGreaterThanOrEqual(3);
  });

  it("writes a dimmed point's name and amount at 7:1 or more, thin strokes on a small letter included", () => {
    for (const paper of [t.paper!, t.surface!]) expect(contrast(over(rgb(t.ink!), rgb(paper), DIM_TEXT_OPACITY), rgb(paper))).toBeGreaterThanOrEqual(7);
  });
});

describe("the colours in use", () => {
  it("gives amber to cautions only", () => {
    // Every rule that uses amber, by its selector: a new one here has to be a caution.
    const css = source.replace(/\/\*[\s\S]*?\*\//g, "");
    const uses = [...css.matchAll(/([^{}]+)\{([^{}]*var\(--amber(?:-wash|-text)?\)[^{}]*)\}/g)].map((m) => m[1]!.trim().split("\n").pop()!.trim());
    expect(uses.length).toBeGreaterThan(5);
    const caution = /caution|callout|mock-banner|partial|imported|route-note|attention|verify-panel|needs|unknown|example-note|update-newer|about-odd|alike|bar-wrong|warning/;
    expect(uses.filter((u) => !caution.test(u))).toEqual([]);
  });

  it("draws what is off the route in the muted ink at that strength", () => {
    const p = { muted: "#000002", nodes: {} } as unknown as Palette;
    const of = (selector: string) => (graphStyle(p).find((b) => b.selector === selector) as unknown as { style: Record<string, unknown> }).style;
    expect(of("edge.dim")).toMatchObject({ "line-color": p.muted, "line-opacity": DIM_LINE_OPACITY });
    expect(of("node.dim")).toMatchObject({ "border-color": p.muted, "border-opacity": DIM_LINE_OPACITY });
  });

  it("draws the route, a choice and a labelled end by more than a colour", () => {
    const p = { ink: "#000001", muted: "#000002", surface: "#ffffff", trail: "#000003", route: "#000004", select: "#000005", labelled: "#000006", nodes: Object.fromEntries(Object.keys(NODE_STYLES).map((k) => [k, "#777777"])) } as unknown as Palette;
    const of = (selector: string) => (graphStyle(p).find((b) => b.selector === selector) as unknown as { style: Record<string, unknown> }).style;
    expect(of("edge.path")).toMatchObject({ "line-color": p.route, "underlay-color": p.route });
    expect(Number(of("edge.path")["underlay-padding"])).toBeGreaterThan(3);
    expect(of("node:selected")).toMatchObject({ "outline-color": p.select, "outline-width": 4 });
    expect(of("node.stop-labelled")).toMatchObject({ "background-color": p.labelled });
    expect(String(of("node.stop-labelled")["background-image"])).toContain("svg");
  });

  it("prints the same colours in the reports", () => {
    expect(LABELLED).toBe(THEMES.light["n-labelled"]);
    expect(BAR_COLOURS.label).toBe(LABELLED);
    expect(ROUTE).toBe(THEMES.light.route);
  });
});
