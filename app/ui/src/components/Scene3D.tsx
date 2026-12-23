// The 3D view of a trace (ADR-0054): Deep Orbit, drawn with three.js from lib/scene3d.ts. The
// start is a glowing core, each step from it a ring, and bits travel every line the way the money
// moved. It shares the board's selection (a click chooses the point, and the lead that ends
// there), lights the chosen lead's route, tells the chosen lead's story as a flight ("Follow the
// money", the Story view's own sentences) and plays the trace in the order it happened. Loaded
// only when the 3D tab is opened (its own chunk).
//
// Orbit, Fly and Ride (ADR-0076): the same scene seen from outside (turned around its middle),
// flown through like a game (lib/firstPerson.ts: the speed capped, the horizon level), or ridden
// along the chosen lead's route from the start to its end, a card at each stop saying what the
// Route tab says of that point.
//
// This file is the tab: its tools, legend, notes, the tour and the ride's card. The scene itself
// is drawn by the stage in scene3d/ (`createStage` in scene3d/stage.ts wires its parts).
//
// Display only: neither a position nor the motion states anything the 2D views do not state.
// Solid lines are transfers, dashed lines are change (our inference) or cross-chain links, as
// `SceneLine.dashed` says. The scene is a night sky in the dark theme and ink on the page in the
// light one (`Palette.night` in scene3d/setup.ts, set by `.scene` in styles.css); its night colours are the dark
// palette's, set on `.scene` in styles.css.

import { type MutableRefObject, type PointerEvent as ReactPointerEvent, useEffect, useMemo, useRef, useState } from "react";
import { formatUtc, formatUtcDate } from "../lib/format";
import { drawnName } from "../lib/meaning";
import type { Trace } from "../lib/model";
import { type SceneShape, mainRoutes, playMoment, sceneGraph, timeAt, tourEnds } from "../lib/scene3d";
import { basisText, storyRoute } from "../lib/story";
import { onThemeChange, useTheme } from "../lib/theme";
import { useMotion } from "../lib/motion";
import { opensOnMainRoutes } from "../lib/river";
import type { MarkColour } from "../lib/workspace";
import { SCENE_MODES, type SceneMode, rideCard, rideStops } from "../lib/firstPerson";
import { type Stage, createStage } from "./scene3d/stage";

/** How long "Play over time" takes, start to end. */
const PLAY_MS = 14_000;

/** A picture of the trace's scene for a report (ADR-0058): the whole scene from its home view,
 * still, drawn off the page and thrown away. Null where the scene cannot be drawn (no WebGL). */
export async function scenePng(trace: Trace, width = 1200, height = 660): Promise<{ png: Uint8Array; width: number; height: number } | null> {
  const g = sceneGraph(trace);
  if (g.points.length < 2) return null;
  const host = document.createElement("div");
  // A report's picture is the night scene whatever theme the app is in: the same file every time.
  host.className = "scene scene-night";
  host.setAttribute("aria-hidden", "true");
  host.style.cssText = `position:fixed;inset:auto;left:-20000px;top:0;width:${width}px;height:${height}px;pointer-events:none`;
  const canvas = document.createElement("canvas");
  canvas.className = "scene-canvas";
  const names = document.createElement("div");
  names.className = "scene-names";
  host.append(canvas, names);
  document.body.appendChild(host);
  let stage: Stage | null = null;
  try {
    stage = createStage(canvas, names, g, () => {}, { lit: null, selected: -1, cut: null, main: null, paused: true, gone: null, flags: null });
    const out = stage.picture();
    if (!out) return null;
    const blob = await new Promise<Blob | null>((done) => out.toBlob(done, "image/png"));
    if (!blob) return null;
    return { png: new Uint8Array(await blob.arrayBuffer()), width: out.width, height: out.height };
  } catch {
    // No WebGL here: the report goes without the picture (the graph is drawn either way).
    return null;
  } finally {
    stage?.dispose();
    host.remove();
  }
}

const KEY_OPEN = "chaintrail-scene-legend";
function keyOpen(): boolean {
  try {
    return window.localStorage.getItem(KEY_OPEN) === "1";
  } catch {
    return false;
  }
}
function rememberKey(open: boolean) {
  try {
    window.localStorage.setItem(KEY_OPEN, open ? "1" : "0");
  } catch {
    // Storage blocked: the legend opens closed next time.
  }
}

/** The 2D outline of a point's 3D shape, for the legend. */
function ShapeMark({ shape, colour }: { shape: SceneShape; colour: string }) {
  const common = { fill: colour };
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      {shape === "gem" && (
        <>
          <circle cx="8" cy="8" r="4.5" {...common} />
          <ellipse cx="8" cy="8" rx="7.3" ry="3" fill="none" stroke="var(--trail)" strokeWidth="1.2" />
        </>
      )}
      {shape === "diamond" && <path d="M8 1 15 8 8 15 1 8Z" {...common} />}
      {shape === "cube" && <rect x="2.5" y="2.5" width="11" height="11" {...common} />}
      {shape === "pyramid" && <path d="M8 2 15 14H1Z" {...common} />}
      {shape === "ring" && <circle cx="8" cy="8" r="5" fill="none" stroke={colour} strokeWidth="3.5" />}
      {shape === "ball" && <circle cx="8" cy="8" r="6" {...common} />}
      {shape === "hollow" && <circle cx="8" cy="8" r="6" fill="none" stroke={colour} strokeWidth="1.5" strokeDasharray="2 2" />}
    </svg>
  );
}

/** The end of a route in a line: its kind, unless its title already starts with it ("Not
 * followed: hop limit reached"). */
function endTitle(end: { kind: string; title: string }): string {
  return end.title.startsWith(end.kind) ? end.title : `${end.kind}: ${end.title}`;
}

/** A thumb stick for flying on a touch screen: the knob follows the thumb within the pad, and
 * lets go when the thumb does. The keys do the same (the sticks are for touch only). */
function Stick({ which, onMove }: { which: "move" | "look"; onMove: (which: "move" | "look", x: number, y: number) => void }) {
  const [at, setAt] = useState({ x: 0, y: 0 });
  const finger = useRef<number | null>(null);
  const move = (e: ReactPointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const half = r.width / 2 || 1;
    let x = (e.clientX - r.left - half) / half;
    let y = (e.clientY - r.top - half) / half;
    const len = Math.hypot(x, y);
    if (len > 1) {
      x /= len;
      y /= len;
    }
    setAt({ x, y });
    onMove(which, x, y);
  };
  const end = () => {
    finger.current = null;
    setAt({ x: 0, y: 0 });
    onMove(which, 0, 0);
  };
  return (
    <div
      className={`fp-stick fp-stick-${which}`}
      aria-hidden="true"
      onPointerDown={(e) => {
        try {
          e.currentTarget.setPointerCapture(e.pointerId);
        } catch {
          // A pointer the browser no longer counts as down: the stick still follows its moves.
        }
        finger.current = e.pointerId;
        move(e);
      }}
      onPointerMove={(e) => {
        if (finger.current === e.pointerId) move(e);
      }}
      onPointerUp={end}
      onPointerCancel={end}
    >
      <span className="fp-knob" style={{ transform: `translate(${at.x * 60}%, ${at.y * 60}%)` }} />
      <span className="fp-stick-word">{which === "move" ? "Move" : "Look"}</span>
    </div>
  );
}

export interface Scene3DProps {
  trace: Trace;
  /** The chosen lead and its route (ids of the graph), lit in the scene. */
  lead: number | null;
  path: { nodes: Set<string>; edges: Set<string> } | null;
  /** The graph node selected on the board. */
  selected: string | null;
  onSelect: (node: string | null) => void;
  onChooseLead: (lead: number) => void;
  /** Points the workspace leaves out (ADR-0073), by the graph's ids. */
  hidden?: ReadonlySet<string>;
  /** The investigator's marks, by the graph's ids. */
  marks?: Readonly<Record<string, MarkColour>>;
  /** Open a point's menu (ADR-0073) at a place in the window. */
  onMenu?: (node: string, at: { x: number; y: number }) => void;
  /** Fly to this point (a new object each time it is asked). */
  flyTo?: { id: string } | null;
  /** Set to the way to take a snip of the scene as it is now (ADR-0075). */
  snapRef?: MutableRefObject<SceneSnap | null>;
}

/** A snip of the scene: the picture and the points in view, by the graph's ids. */
export type SceneSnap = () => { canvas: HTMLCanvasElement; points: string[] } | null;

export default function Scene3D({ trace, lead, path, selected, onSelect, onChooseLead, hidden, marks, onMenu, flyTo, snapRef }: Scene3DProps) {
  const g = useMemo(() => sceneGraph(trace), [trace]);
  const canvas = useRef<HTMLCanvasElement>(null);
  const names = useRef<HTMLDivElement>(null);
  const stage = useRef<Stage | null>(null);
  const [failed, setFailed] = useState(false);
  // A large trace opens on its main routes; the motion as it was left.
  const [mainOnly, setMainOnly] = useState(() => opensOnMainRoutes(trace));
  const [paused, setPaused] = useMotion();
  const [playing, setPlaying] = useState(false);
  /** How far through the trace's time the scene shows, 0 to 1000; 1000 is the whole trace. */
  const [moment, setMoment] = useState(1000);
  /** Follow the money: the step shown; null when the flight is not on. */
  const [tourAt, setTourAt] = useState<number | null>(null);
  /** The slider's place when Play is pressed, read once by the play below. */
  const momentRef = useRef(moment);
  momentRef.current = moment;
  const onSelectRef = useRef(onSelect);
  onSelectRef.current = onSelect;
  const onMenuRef = useRef(onMenu);
  onMenuRef.current = onMenu;
  /** How the camera moves (ADR-0076): Orbit, Fly or Ride. */
  const [mode, setMode] = useState<SceneMode>("orbit");
  const modeRef = useRef(mode);
  modeRef.current = mode;
  /** The ride's stop shown. */
  const [rideAt, setRideAt] = useState(0);
  const compass = useRef<HTMLDivElement>(null);
  const map = useRef<HTMLCanvasElement>(null);
  const sceneBox = useRef<HTMLDivElement>(null);
  const bar = useRef<HTMLDivElement>(null);
  /** A touch screen: Fly offers two thumb sticks. */
  const [coarse] = useState(() => window.matchMedia?.("(pointer: coarse)").matches ?? false);
  /** What the first-person keys ask of the board, kept current for the scene. */
  const firstPerson = useRef<{ leave(): void; step(by: 1 | -1): void }>({ leave: () => {}, step: () => {} });
  const gone = useMemo(() => {
    if (!hidden || hidden.size === 0) return null;
    const out = new Set<number>();
    for (const id of hidden) {
      const k = g.index.get(id);
      if (k !== undefined) out.add(k);
    }
    return out;
  }, [g, hidden]);
  const flags = useMemo(() => {
    const out = new Map<number, MarkColour>();
    for (const [id, c] of Object.entries(marks ?? {})) {
      const k = g.index.get(id);
      if (k !== undefined) out.set(k, c);
    }
    return out.size ? out : null;
  }, [g, marks]);

  const lit = useMemo(() => {
    if (!path) return null;
    const points = new Set<number>();
    const lines = new Set<number>();
    for (const id of path.nodes) {
      const k = g.index.get(id);
      if (k !== undefined) points.add(k);
    }
    g.lines.forEach((l, i) => {
      if (path.edges.has(l.id)) lines.add(i);
    });
    return { points, lines };
  }, [g, path]);
  const selectedPoint = selected !== null ? (g.index.get(selected) ?? -1) : -1;
  const cut = moment >= 1000 ? null : timeAt(g, moment / 1000);
  const routes = useMemo(() => mainRoutes(g), [g]);
  const main = mainOnly ? routes : null;

  useEffect(() => {
    if (!canvas.current || !names.current) return;
    try {
      stage.current = createStage(
        canvas.current,
        names.current,
        g,
        (k) => onSelectRef.current(k === null ? null : g.points[k]!.id),
        { lit, selected: selectedPoint, cut, main, paused, gone, flags },
        (k, at) => onMenuRef.current?.(g.points[k]!.id, at),
        { compass: compass.current, map: map.current, leave: () => firstPerson.current.leave(), step: (by) => firstPerson.current.step(by) },
      );
      // Built again (a trace followed on joins the board's graph): still flying or riding.
      stage.current.setMode(modeRef.current);
    } catch {
      // No WebGL here (an old graphics driver, or it is switched off): say so, draw nothing.
      setFailed(true);
      return;
    }
    return () => {
      stage.current?.dispose();
      stage.current = null;
    };
    // The scene is built once per trace; what changes after is passed on below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [g]);
  useEffect(() => stage.current?.set({ lit, selected: selectedPoint, cut, main, paused, gone, flags }), [lit, selectedPoint, cut, main, paused, gone, flags]);
  useEffect(() => {
    if (!snapRef) return;
    snapRef.current = () => {
      const s = stage.current?.snap();
      return s ? { canvas: s.canvas, points: s.points.map((k) => g.points[k]!.id) } : null;
    };
    return () => {
      snapRef.current = null;
    };
  }, [g, snapRef]);
  // "Fly to it" from the point's menu.
  useEffect(() => {
    if (!flyTo) return;
    const k = g.index.get(flyTo.id);
    if (k !== undefined) stage.current?.flyTo(k);
  }, [g, flyTo]);
  // The scene follows the theme: the night sky in the dark theme, ink on the page in the light.
  useEffect(() => onThemeChange(() => stage.current?.recolour()), []);
  const theme = useTheme();

  // Play over time: the slider runs from the first transfer to the last, going on from where
  // it was paused.
  useEffect(() => {
    if (!playing) return;
    const from = momentRef.current;
    const start = performance.now();
    let raf = requestAnimationFrame(function tick(now) {
      const m = playMoment(from, now - start, PLAY_MS);
      setMoment(m);
      if (m >= 1000) setPlaying(false);
      else raf = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(raf);
  }, [playing]);

  // Follow the money: the chosen lead's story (lib/story.ts), one step at a time.
  const route = useMemo(() => (lead === null ? null : storyRoute(trace, lead)), [trace, lead]);
  const tourSteps = useMemo(() => {
    if (!route) return [];
    const steps: { text: string; basis: string | null; node: string | null }[] = [{ text: route.intro, basis: null, node: trace.graph.nodes.find((x) => x.seed)?.id ?? null }];
    for (const s of route.steps) {
      const last = s.rows[s.rows.length - 1];
      const far = last ? (trace.direction === "forward" ? last.to.node : last.from.node) : null;
      steps.push({ text: `${s.rest ? `${s.rest} ` : ""}${s.text}${s.time !== null ? ` (${formatUtcDate(s.time)})` : ""}`, basis: basisText(s.basis), node: far });
    }
    const endNode = trace.graph.nodes.find((x) => x.lead && (x.lead.index === route.lead || x.lead.others.includes(route.lead)))?.id ?? null;
    steps.push({ text: `${endTitle(route.end)}. ${route.end.meaning}`, basis: `${route.end.claimKind}: ${route.end.claimText}`, node: endNode });
    return steps;
  }, [route, trace]);
  const defaultLead = useMemo(() => {
    let best = -1;
    trace.leads.forEach((l, i) => {
      const better = (x: number) => {
        const o = trace.leads[x]!;
        const rank = (y: typeof o) => (y.kind.kind === "endpoint" ? (y.category === "exchange" ? 2 : 1) : 0);
        return rank(l) > rank(o) || (rank(l) === rank(o) && l.equiv > o.equiv);
      };
      if (best < 0 || better(best)) best = i;
    });
    return best;
  }, [trace]);
  // The lead the flight tells.
  const tourLead = useRef<number | null>(null);
  const startTour = () => {
    if (lead === null) {
      if (defaultLead < 0) return;
      onChooseLead(defaultLead);
    }
    tourLead.current = lead ?? defaultLead;
    setTourAt(0);
  };
  const tourStep = tourAt !== null ? tourSteps[Math.min(tourAt, tourSteps.length - 1)] : undefined;
  useEffect(() => {
    if (tourAt === null || !tourStep?.node) return;
    const k = g.index.get(tourStep.node);
    if (k !== undefined) stage.current?.flyTo(k);
  }, [tourAt, tourStep?.node, g]);
  // The flight ends when the lead it tells is no longer the one chosen.
  useEffect(() => {
    if (tourEnds(tourLead.current, lead)) setTourAt(null);
  }, [lead]);

  // Orbit, Fly and Ride (ADR-0076). A ride is the chosen lead's route, from the start of the
  // trace to the lead's end: the lead the board has chosen, else the largest end (as above).
  const stops = useMemo(() => (mode === "ride" && lead !== null ? rideStops(trace, lead) : null), [mode, trace, lead]);
  const changeMode = (next: SceneMode) => {
    if (next === "ride" && lead === null) {
      if (defaultLead < 0) return;
      onChooseLead(defaultLead);
    }
    setTourAt(null);
    setRideAt(0);
    setMode(next);
    // The keys go to the scene at once.
    canvas.current?.focus();
  };
  const goStop = (i: number) => {
    if (!stops) return;
    const at = Math.max(0, Math.min(stops.length - 1, i));
    setRideAt(at);
    stage.current?.rideTo(at);
  };
  firstPerson.current = { leave: () => changeMode("orbit"), step: (by) => goStop(rideAt + by) };
  useEffect(() => stage.current?.setMode(mode), [mode]);
  // A ride begins at the start; another lead chosen on the way begins its own.
  useEffect(() => {
    if (!stops) return;
    stage.current?.setRide(stops.map((s) => g.index.get(s.node) ?? -1));
    setRideAt(0);
    stage.current?.rideTo(0);
  }, [stops, g]);
  const card = stops ? rideCard(trace, stops, rideAt) : null;
  const lastStop = stops ? stops.length - 1 : 0;
  // The map and the compass stand above the tools, however many lines the tools take.
  useEffect(() => {
    const b = bar.current;
    const box = sceneBox.current;
    if (!b || !box || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => box.style.setProperty("--bar-h", `${b.offsetHeight + 12}px`));
    ro.observe(b);
    return () => ro.disconnect();
  }, []);

  const styles = useMemo(() => [...new Set(g.points.map((p) => p.style))], [g]);
  const dashedKinds = useMemo(() => {
    const change = g.lines.some((l) => l.edge.role.role === "change");
    const bridge = g.lines.some((l) => l.edge.role.role === "bridge");
    const followed = g.lines.some((l) => l.edge.followed !== undefined);
    return [change ? "change (inferred)" : null, bridge ? "a cross-chain link" : null, followed ? "a trace you followed on from a point" : null]
      .filter((x) => x !== null)
      .join(" or ");
  }, [g]);
  const when = cut === null ? "whole trace" : formatUtc(cut);
  const hint = "Each ring is one step further from the start. Bits travel the way the money moved. Drag to turn, scroll or pinch to zoom, click a point for its details. Fly and Ride take you into the scene.";
  const flyHint = coarse
    ? "Flying: the left thumb moves, the right one looks around. Orbit takes you back out."
    : "Flying: W A S D or the arrow keys move, Q and E go down and up, Shift is faster, drag to look around. Esc takes you back out.";
  const leftNote =
    g.left > 0
      ? `Showing the ${g.points.length} points that carried the most; ${g.left} smaller ones are left out here. Every lead is listed with the results.`
      : mainOnly
        ? `Showing the main routes: ${routes.size} of ${g.points.length} points. Every lead is listed with the results.`
        : null;
  const canvasLabel =
    mode === "fly"
      ? `3D view of the trace, flying through it: ${g.points.length} points. W A S D or the arrow keys move, Q and E go down and up, Shift is faster, Home and End look up and down, R goes back to where the flight began, F flies to the selected point, Escape goes back to turning the scene. Every lead is also listed with the results.`
      : mode === "ride"
        ? "3D view of the trace, riding the chosen lead's route from the start to its end. Space goes to the next stop, Shift and Space or Backspace to the one before, R back to the stop, Escape leaves the ride. The card beside the view says what each stop is."
        : `3D view of the trace, the start in the middle and each step a ring around it: ${g.points.length} points. Drag or use the arrow keys to turn it, plus and minus to zoom, R to reset the view. Every lead is also listed with the results.`;

  if (failed)
    return (
      <div className="scene scene-failed" role="status">
        <p>
          <strong>This computer cannot draw the 3D view.</strong> Its graphics do not offer what the view needs (WebGL). The Story and River tabs show the
          same trace, and every lead is listed with the results.
        </p>
      </div>
    );

  return (
    <div className={coarse ? "scene coarse" : "scene"} data-scene="orbit" data-mode={mode} ref={sceneBox}>
      <canvas
        ref={canvas}
        className="scene-canvas"
        tabIndex={0}
        // It takes the arrow keys and letters itself, as the graph does.
        role="application"
        aria-roledescription="3D view of the trace"
        aria-label={canvasLabel}
      />
      <div className="scene-names" ref={names} aria-hidden="true" />
      <div className="scene-top">
        {/* Closed until opened, as the Graph's legend: the scene has the room. */}
        <details className="scene-key" open={keyOpen()} onToggle={(e) => rememberKey((e.currentTarget as HTMLDetailsElement).open)}>
        <summary>Legend</summary>
        <ul className="scene-legend" aria-label="What the shapes mean">
          {styles.map((s) => (
            <li key={s}>
              <ShapeMark shape={g.points.find((p) => p.style === s)!.shape} colour={`var(--n-${s})`} />
              {drawnName(s)}
            </li>
          ))}
          <li>
            <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
              <path d="M1 8H15" stroke="var(--trail)" strokeWidth="3" />
            </svg>
            Transfer; {theme === "dark" ? "brighter" : "stronger"} = more
          </li>
          {path && (
            <li>
              <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
                <path d="M1 8H15" stroke="var(--route)" strokeWidth="3.5" />
              </svg>
              The route to the chosen end
            </li>
          )}
          <li>
            <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
              <path d="M1 8H15" stroke="var(--trail)" strokeWidth="1" />
              <circle cx="5" cy="8" r="2" fill="var(--ink)" />
              <circle cx="11" cy="8" r="2" fill="var(--ink)" />
            </svg>
            Bits: the way the money moved; more bits = more
          </li>
          {g.points.some((p) => p.node.lead && !p.node.seed) && (
            <li>
              <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
                <ellipse cx="8" cy="8" rx="7" ry="3.2" fill="none" stroke="var(--ink)" strokeWidth="1.2" />
                <circle cx="8" cy="8" r="2.5" fill="var(--ink)" />
              </svg>
              Ringed: an end of the trace
            </li>
          )}
          {dashedKinds && (
            <li>
              <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
                <path d="M1 8H15" stroke="var(--trail)" strokeWidth="1.5" strokeDasharray="3 2" />
              </svg>
              Dashed: {dashedKinds}
            </li>
          )}
          <li className="scene-legend-note">The turning and the glow are only motion: they say nothing about time or risk.</li>
        </ul>
        <p className="scene-hint">{hint}</p>
        </details>
      </div>
      {mode === "fly" ? (
        <div className="scene-note fp-note" role="status">
          <p>{flyHint}</p>
          {leftNote && <p>{leftNote}</p>}
        </div>
      ) : (
        mode === "orbit" &&
        leftNote &&
        tourAt === null && (
          <p className="scene-note" role="status">
            {leftNote}
          </p>
        )
      )}
      {mode === "ride" && (
        <div className="scene-tour fp-card" role="status" aria-live="polite" data-act="ride-card">
          {card ? (
            <>
              <p className="fp-where">
                <strong>{card.where}</strong>
                {card.hop && <span className="muted"> · {card.hop}</span>}
              </p>
              <p className="fp-name">
                {card.name}
                {card.shortAddress && <span className="muted"> · {card.shortAddress}</span>}
              </p>
              {card.label && <p className="fp-label">{card.label}</p>}
              <p className="fp-amount">
                {rideAt === 0 ? "Traced from here: " : "Still followed: "}
                <strong>{card.amount}</strong>
                {card.share && <span className="muted"> · {card.share}</span>}
              </p>
              {card.basis && (
                <p className="scene-basis">
                  <span className={card.allocated ? "tag-allocated" : "route-fact"}>{card.basis}</span>
                  {card.atLeast && ` · at least ${card.atLeast} whatever the rule`}
                </p>
              )}
              {rideAt === lastStop && route && (
                <p className="scene-basis">
                  {endTitle(route.end)}. {route.end.meaning}
                </p>
              )}
            </>
          ) : (
            <p>{lead === null ? "Choose a lead in the list to ride its route." : "This lead has no route to ride: it ends where the trace starts."}</p>
          )}
          <div className="scene-tour-row">
            <button type="button" disabled={!card || rideAt === 0} onClick={() => goStop(rideAt - 1)}>
              Back
            </button>
            <button type="button" disabled={!card || rideAt >= lastStop} onClick={() => goStop(rideAt + 1)}>
              Next stop
            </button>
            <span className="scene-gap" />
            <button type="button" onClick={() => changeMode("orbit")}>
              Leave the ride
            </button>
          </div>
        </div>
      )}
      <div className="fp-hud" hidden={mode === "orbit"}>
        <canvas ref={map} className="fp-map" role="img" aria-label="Map of the whole trace seen from above: the triangle is you, the lit lines are the chosen lead's route." />
        <div className="fp-compass-box">
          <div ref={compass} className="fp-compass" role="img" aria-label="Compass to the start">
            <span className="fp-needle" aria-hidden="true" />
          </div>
          <span className="fp-compass-word" aria-hidden="true">
            To the start
          </span>
        </div>
      </div>
      {coarse && mode === "fly" && (
        <>
          <Stick which="move" onMove={(w, x, y) => stage.current?.stick(w, x, y)} />
          <Stick which="look" onMove={(w, x, y) => stage.current?.stick(w, x, y)} />
        </>
      )}
      {tourStep && tourAt !== null && (
        <div className="scene-tour" role="status" aria-live="polite">
          <p>
            <strong>{tourAt === 0 ? "The start." : tourAt === tourSteps.length - 1 ? "The end." : `Step ${tourAt} of ${tourSteps.length - 2}.`}</strong> {tourStep.text}
          </p>
          {tourStep.basis && <p className="scene-basis">{tourStep.basis}</p>}
          <div className="scene-tour-row">
            <button type="button" disabled={tourAt === 0} onClick={() => setTourAt(tourAt - 1)}>
              Back
            </button>
            <button type="button" disabled={tourAt >= tourSteps.length - 1} onClick={() => setTourAt(tourAt + 1)}>
              Next step
            </button>
            <span className="scene-gap" />
            <button
              type="button"
              onClick={() => {
                setTourAt(null);
                stage.current?.home();
              }}
            >
              End
            </button>
          </div>
        </div>
      )}
      <div className="scene-bar" role="toolbar" aria-label="3D view tools" ref={bar}>
        <div className="scene-modes" role="group" aria-label="How to move through the scene">
          {SCENE_MODES.map((m) => (
            <button key={m.mode} type="button" aria-pressed={mode === m.mode} title={m.title} disabled={m.mode === "ride" && trace.leads.length === 0} onClick={() => changeMode(m.mode)}>
              {m.name}
            </button>
          ))}
        </div>
        {mode === "orbit" && (
          <button type="button" className="scene-go" aria-pressed={tourAt !== null} disabled={trace.leads.length === 0} onClick={() => (tourAt !== null ? setTourAt(null) : startTour())}>
            Follow the money
          </button>
        )}
        <button type="button" aria-pressed={mainOnly} onClick={() => setMainOnly(!mainOnly)} title="Only the largest ends of the trace, each with its way back to the start">
          Main routes only
        </button>
        <button type="button" className={playing ? "pressed" : undefined} disabled={g.from === null || g.from === g.to} onClick={() => setPlaying(!playing)}>
          {playing ? "Pause" : "Play over time"}
        </button>
        <input
          type="range"
          min={0}
          max={1000}
          value={moment}
          disabled={g.from === null || g.from === g.to}
          aria-label="Show the trace up to this moment"
          aria-valuetext={when}
          onChange={(e) => {
            setPlaying(false);
            setMoment(Number(e.target.value));
          }}
        />
        <span className="scene-when">{when}</span>
        <button type="button" className={paused ? "pressed" : undefined} onClick={() => setPaused(!paused)}>
          {paused ? "Start motion" : "Stop motion"}
        </button>
        <button type="button" onClick={() => stage.current?.home()} title={mode === "ride" ? "Back to the view of this stop" : mode === "fly" ? "Back to where the flight began" : undefined}>
          Reset view
        </button>
      </div>
    </div>
  );
}
