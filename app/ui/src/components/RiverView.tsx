// The money river (ADR-0041, "The money river"; drawn as the Stream since ADR-0056): the trace as
// bands as wide as the share of the traced amount they carry, on a night panel, with bits riding
// each band the way the money moved. The layout is lib/river.ts; this file draws it. A point
// where a lead ends is a button that chooses the lead; the chosen lead's way is drawn in the route's colour.
// On a narrow pane the river runs from top to bottom.

import { useEffect, useMemo, useRef, useState } from "react";
import { formatShare, formatUnits } from "../lib/format";
import { drawnGlyph } from "../lib/glyphs";
import { leadPath } from "../lib/graph";
import { type Trace, isAllocated, leadKind, seedAmountAt, severalStarts } from "../lib/model";
import { endSpoken } from "../lib/spoken";
import {
  type Box,
  FRAME_OUT,
  type LabelWant,
  RIVER_MAX_ENDS,
  RIVER_VERTICAL_BELOW,
  type RiverNode,
  type Spot,
  bandBoxes,
  bandCentre,
  bandPath,
  placeLabels,
  mainRouteNodes,
  opensOnMainRoutes,
  riverBitCount,
  riverEnds,
  riverLayout,
} from "../lib/river";
import { useMotion } from "../lib/motion";
import { type BitTrack, FlowBits } from "./FlowBits";

/** Room for the names beside the points: left of the first column, right of the last. */
const LEFT_ROOM = 220;
const RIGHT_ROOM = 220;
/** Top to bottom: room above the first row and under the last, and at the sides. */
const ROW_ROOM = 58;
const SIDE = 12;
const NODE_WIDTH = 8;
/** Room above the first point and under the last, so a name placed there is never cut off. */
const PAD_Y = 34;
/** A name's line, and the space between the share and the name. */
const LINE = 20;
const NAME_GAP = 6;
/** The ends named in the strip above the river. */
const STRIP_ENDS = 3;

/** The width of the element `ref` is put on, followed as it changes. */
export function useWidth(fallback: number) {
  const ref = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(fallback);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(([entry]) => {
      if (entry) setWidth(Math.round(entry.contentRect.width));
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, width] as const;
}

/** The width of a name drawn as the share (the mono face, --text-m, bold) then the name (--text-s),
 * measured in the faces the page uses once they are loaded. */
function useMeasure(): (share: string, name: string) => number {
  const [fonts, setFonts] = useState(0);
  useEffect(() => {
    let live = true;
    void document.fonts?.ready.then(() => live && setFonts((f) => f + 1));
    return () => {
      live = false;
    };
  }, []);
  return useMemo(() => {
    const cx = typeof document === "undefined" ? null : document.createElement("canvas").getContext("2d");
    const css = typeof document === "undefined" ? null : getComputedStyle(document.documentElement);
    const root = parseFloat(css?.fontSize ?? "") || 16;
    const mono = css?.getPropertyValue("--mono").trim() || "monospace";
    const sans = css?.getPropertyValue("--font").trim() || "sans-serif";
    const width = (font: string, size: number, text: string) => {
      if (!cx) return text.length * size * 0.62;
      cx.font = font;
      return cx.measureText(text).width;
    };
    const shareSize = 0.9375 * root;
    const nameSize = 0.875 * root;
    return (share: string, name: string) =>
      Math.ceil(width(`600 ${shareSize}px ${mono}`, shareSize, share) + (name ? NAME_GAP + width(`${nameSize}px ${sans}`, nameSize, name) : 0)) + 2;
    // Measured again once the page's faces are loaded.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fonts]);
}

export function RiverView({ trace, lead, onChooseLead }: { trace: Trace; lead: number | null; onChooseLead: (i: number) => void }) {
  const [box, width] = useWidth(900);
  // The dots on the bands state nothing the bands do not: still until motion is asked for.
  const [still, setStill] = useMotion(true);
  // A large trace opens on its main routes; the button shows every point.
  const [mainOnly, setMainOnly] = useState(() => opensOnMainRoutes(trace));
  const only = useMemo(() => (mainOnly ? mainRouteNodes(trace) : null), [trace, mainOnly]);
  const vertical = width < RIVER_VERTICAL_BELOW;
  const perColumn = countPerColumn(trace, only);
  // Along the money's way and across it: left to right in a wide pane, top to bottom in a narrow one.
  const main = vertical ? Math.max(320, 130 * Math.max(perColumn.length - 1, 1)) : Math.max(width - LEFT_ROOM - RIGHT_ROOM, 240);
  const cross = vertical ? Math.max(width - 2 * SIDE, 200) : Math.max(340, Math.min(640, 70 * Math.max(...perColumn)));
  const river = useMemo(() => riverLayout(trace, { width: main, height: cross, nodeWidth: NODE_WIDTH, only }), [trace, main, cross, only]);
  const path = useMemo(() => (lead === null ? null : leadPath(trace, lead)), [trace, lead]);
  const ends = useMemo(() => riverEnds(trace, river), [trace, river]);
  const total = trace.shareBase;
  const asset = trace.seedAsset;
  const amount = (v: bigint) => `${formatUnits(v, asset.decimals)} ${asset.symbol}`;
  const onPath = (edges: string[]) => !!path && edges.some((e) => path.edges.has(e));
  const nodeOnPath = (n: RiverNode) => !!path && n.members.some((m) => path.nodes.has(m));
  const merged = river.nodes.filter((n) => n.style === "other").reduce((s, n) => s + n.members.length, 0);
  const allocated = trace.leads.some((l) => isAllocated(trace, l));
  const last = river.columns - 1;
  const svgWidth = width;
  const svgHeight = vertical ? main + 2 * ROW_ROOM : river.height + 2 * PAD_Y;
  // From the river's own measure (along, across) to the picture.
  const at = (x: number, y: number): [number, number] => (vertical ? [SIDE + y, ROW_ROOM + x] : [LEFT_ROOM + x, PAD_Y + y]);
  const turn = vertical ? `matrix(0 1 1 0 ${SIDE} ${ROW_ROOM})` : `translate(${LEFT_ROOM} ${PAD_Y})`;
  const color = (style: RiverNode["style"]) => (style === "other" ? "var(--muted)" : `var(--n-${style})`);
  const styleOf = new Map(river.nodes.map((n) => [n.id, n.style]));
  const measure = useMeasure();
  // What ended at a point, which is less than what passed where the way goes on.
  const endedAt = useMemo(() => new Map(ends.filter((e) => e.node).map((e) => [e.node, e.equiv])), [ends]);
  // A start says what it starts with: the traced amount, or its own part of it in a trace from several.
  const startOf = (n: RiverNode) =>
    n.members.reduce((s, m) => {
      const g = trace.graph.nodes.find((x) => x.id === m);
      return g?.seed ? s + seedAmountAt(trace, g) : s;
    }, 0n);
  const shareOf = (n: RiverNode) => (n.style === "seed" ? amount(severalStarts(trace) ? startOf(n) : trace.seedAmount) : formatShare(n.lead !== null && endedAt.has(n.id) ? endedAt.get(n.id)! : n.value, total));

  // The names: beside each end and the start, placed so they never cover each other, a bar or the
  // picture's edge, and off the bands where they can be (ADR-0085). The start first, then the
  // largest ends.
  const labels = useMemo(() => {
    const box = (x: number, y: number, w: number, h: number): Box => (vertical ? { x: SIDE + y, y: ROW_ROOM + x, w: h, h: w } : { x: LEFT_ROOM + x, y: PAD_Y + y, w, h });
    const bars = river.nodes.map((n) => box(n.x, n.y, NODE_WIDTH, Math.max(n.h, 2)));
    const bandsAt = river.bands.flatMap((b) => bandBoxes(b).map((k) => box(k.x, k.y, k.w, k.h)));
    const wants: (LabelWant & { weight: bigint })[] = [];
    river.nodes.forEach((n, i) => {
      const first = n.column === 0 && last > 0;
      const end = n.lead !== null || /other ending/.test(n.name);
      if (!end && n.style !== "seed" && !first) return;
      const spots: Spot[] = vertical
        ? n.column === 0 && last > 0
          ? ["above-centre", "right", "left"]
          : n.column === last
            ? ["below-centre", "right", "left"]
            : ["right", "left", "below-centre", "above-centre"]
        : first
          ? ["left", "above", "below"]
          : n.column === last
            ? ["right", "right-above", "right-below", "above", "below"]
            : ["right", "above", "below", "right-above", "right-below", "left"];
      wants.push({
        node: n.id,
        share: shareOf(n),
        name: n.style === "seed" ? "" : n.name,
        bar: bars[i]!,
        spots,
        weight: n.style === "seed" ? total + 1n : (n.lead !== null ? endedAt.get(n.id) : undefined) ?? n.value,
      });
    });
    wants.sort((a, b) => (b.weight > a.weight ? 1 : b.weight < a.weight ? -1 : 0));
    return new Map(placeLabels(wants, { width: svgWidth, height: svgHeight, bars, bands: bandsAt, measure, line: LINE }).map((l) => [l.node, l]));
    // `shareOf` follows from the values listed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [river, vertical, svgWidth, svgHeight, measure, endedAt, last]);

  const tracks = useMemo<BitTrack[]>(
    () =>
      river.bands.map((b) => {
        const lit = !!path && b.edges.some((e) => path.edges.has(e));
        const style = styleOf.get(b.target) ?? "other";
        return {
          points: bandCentre(b).map(([x, y]) => at(x, y)),
          count: riverBitCount(b.value, total),
          spread: b.h * 0.4,
          color: lit ? "--route" : style === "other" ? "--muted" : `--n-${style}`,
          size: Math.max(1.1, Math.min(2.4, b.h * 0.14)),
          dim: !!path && !lit,
        };
      }),
    // `at` and `styleOf` follow from the values listed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [river, path, total, vertical],
  );

  const describe = (n: RiverNode) => {
    const share = formatShare(n.value, total);
    if (n.style === "other") return `${n.name === "Smaller flows" ? `Smaller flows: ${n.members.length} points` : n.name}, ${share} of the traced amount together`;
    const l = n.lead !== null ? trace.leads[n.lead] : undefined;
    const kind = l ? `, ${leadKind(trace, l).toLowerCase()}` : "";
    return `${n.name}${kind}: ${share} of the traced amount (${amount(n.value)})`;
  };
  // The name a screen reader gives a point that chooses a lead: the lead's marks too (the
  // tooltip above stays as it is).
  // It starts with the share drawn beside the point.
  const spoken = (n: RiverNode, share: string, value: bigint) => endSpoken(trace, share, n.name, n.lead, false, amount(value));

  // The strip: where the traced amount ended, largest first, then fees and small branches.
  const inEnds = ends.reduce((s, e) => s + e.equiv, 0n);
  const rest = total > inEnds ? total - inEnds : 0n;
  const flex = (v: bigint) => (total > 0n ? Math.max(Number((v * 1000n) / total), 4) : 1);

  return (
    <div className="river night">
      <div className="river-top">
        <div className="river-answer" role="group" aria-label={trace.direction === "backward" ? "Where the traced amount came from" : "Where the traced amount ended"}>
          <div className="river-strip" aria-hidden="true">
            {ends.map((e) => (
              <span key={e.node || e.leads[0]} style={{ flexGrow: flex(e.equiv), background: color(e.style) }} />
            ))}
            {rest > 0n && <span style={{ flexGrow: flex(rest), background: "var(--rule)" }} />}
          </div>
          <ul className="river-ends">
            {ends.slice(0, STRIP_ENDS).map((e) => (
              <li key={e.node || e.leads[0]}>
                <button
                  type="button"
                  className="river-end"
                  aria-pressed={lead !== null && e.leads.includes(lead)}
                  title={`${e.name}: ${amount(e.equiv)}`}
                  aria-label={endSpoken(trace, formatShare(e.equiv, total), e.name, e.leads[0] ?? null, false, amount(e.equiv))}
                  onClick={() => onChooseLead(e.leads[0]!)}
                >
                  <Mark style={e.style} />
                  <strong>{formatShare(e.equiv, total)}</strong> <span>{e.name}</span>
                </button>
              </li>
            ))}
            {ends.length > STRIP_ENDS && <li className="muted">+{ends.length - STRIP_ENDS} more</li>}
          </ul>
        </div>
        <div className="river-tools">
          <button
            type="button"
            className={mainOnly ? "quiet pressed" : "quiet"}
            aria-pressed={mainOnly}
            onClick={() => setMainOnly(!mainOnly)}
            title="Only the largest ends of the trace, each with its main way from the start"
          >
            Main routes only
          </button>
          <button type="button" className={still ? "quiet pressed" : "quiet"} onClick={() => setStill(!still)}>
            {still ? "Start motion" : "Stop motion"}
          </button>
        </div>
        {only && (
          <p className="river-main-note" role="status">
            Showing the main routes: {only.size} of {trace.graph.nodes.length} points. Every lead is listed with the results.
          </p>
        )}
        <details className="fold river-help">
          <summary>How to read this</summary>
          <ul>
            <li>
              The money moves the way the lights move, {vertical ? "from top to bottom" : "from left to right"}
              {trace.direction === "backward" ? ": from where it came from to the start of the trace" : ", from the start of the trace"}.
            </li>
            <li>A band is as wide as the share of the traced {asset.symbol} it carries. Choose an end to follow it.</li>
            <li>The lights and their speed are decoration: they state nothing.</li>
            {merged > 0 && (
              <li>
                {merged} smaller {merged === 1 ? "point is" : "points are"} drawn together (as "Smaller flows", or as the other
                endings beyond the largest {RIVER_MAX_ENDS}); the Graph and Route views show each one.
              </li>
            )}
            {river.skipped > 0 && (
              <li>
                {river.skipped} {river.skipped === 1 ? "transfer goes" : "transfers go"} back to an earlier step and{" "}
                {river.skipped === 1 ? "is" : "are"} not drawn here; the Graph shows {river.skipped === 1 ? "it" : "them"}.
              </li>
            )}
            {allocated && (
              <li>
                Some widths come after mixing or a swap: they are the share the allocation rule gives, not coins known to be the
                same.
              </li>
            )}
          </ul>
        </details>
      </div>
      <div className="river-box" ref={box}>
        <svg className="river-svg" width={svgWidth} height={svgHeight} viewBox={`0 0 ${svgWidth} ${svgHeight}`} role="group" aria-label="Money river">
          <defs>
            {river.bands.map((b, i) => (
              <linearGradient key={b.id} id={`river-g${i}`} gradientUnits="userSpaceOnUse" x1={b.x0} y1={0} x2={b.x1} y2={0}>
                <stop offset="0" stopColor={color(styleOf.get(b.source) ?? "other")} />
                <stop offset="1" stopColor={color(styleOf.get(b.target) ?? "other")} />
              </linearGradient>
            ))}
          </defs>
          <g transform={turn}>
            <g className="river-bands">
              {river.bands.map((b, i) => (
                <path key={b.id} d={bandPath(b)} className={onPath(b.edges) ? "river-band on" : "river-band"} style={{ fill: `url(#river-g${i})` }}>
                  <title>{`${formatShare(b.value, total)} of the traced amount (${amount(b.value)})`}</title>
                </path>
              ))}
            </g>
            {river.nodes.map((n) => (
              <rect
                key={n.id}
                className={nodeOnPath(n) ? "river-bar on" : "river-bar"}
                x={n.x}
                y={n.y}
                width={NODE_WIDTH}
                height={Math.max(n.h, 2)}
                rx={2}
                style={{ fill: color(n.style), color: color(n.style) }}
              />
            ))}
          </g>
          {/* The points first, then the names: a chosen point's frame is never drawn over a name. */}
          {(["points", "names"] as const).map((pass) => river.nodes.map((n) => {
            const chosen = n.lead !== null && n.lead === lead;
            const cls = ["river-node", n.style === "other" ? "other" : "", nodeOnPath(n) ? "on" : "", chosen ? "chosen" : ""].join(" ").trim();
            const [x, y] = at(n.x, n.y);
            const w = vertical ? Math.max(n.h, 2) : NODE_WIDTH;
            const h = vertical ? NODE_WIDTH : Math.max(n.h, 2);
            const ended = endedAt.get(n.id);
            const share = shareOf(n);
            const placed = labels.get(n.id);
            const label = placed ? (
              <text x={placed.end ? placed.box.x + placed.box.w : placed.box.x} y={placed.box.y + placed.box.h / 2} dy="0.35em" textAnchor={placed.end ? "end" : "start"} className="river-label">
                <tspan className="river-share">{placed.share}</tspan>
                {placed.name && (
                  <tspan className="river-name" dx={NAME_GAP}>
                    {placed.name}
                  </tspan>
                )}
              </text>
            ) : null;
            if (n.lead === null)
              return pass === "names" ? null : (
                <g key={n.id} className={cls}>
                  <title>{describe(n)}</title>
                  <rect className="river-hit" x={x - 4} y={y - 4} width={w + 8} height={h + 8} />
                  {label}
                </g>
              );
            const i = n.lead;
            const words = spoken(n, share, ended !== undefined ? ended : n.value);
            if (pass === "points")
              return (
                <g
                  key={n.id}
                  className={`${cls} river-choose`}
                  role="button"
                  tabIndex={0}
                  aria-pressed={chosen}
                  aria-label={words}
                  onClick={() => onChooseLead(i)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      onChooseLead(i);
                    }
                  }}
                >
                  <title>{words}</title>
                  <rect className="river-hit" x={x - FRAME_OUT} y={y - FRAME_OUT} width={w + 2 * FRAME_OUT} height={h + 2 * FRAME_OUT} />
                </g>
              );
            // The drawn words may be cut to fit; the button's name starts with the share and gives the whole
            // name, so the drawn text stands beside it and is not read a second time (WCAG 2.5.3).
            return (
              <g key={n.id} className={`${cls} river-tag`} aria-hidden="true" onClick={() => onChooseLead(i)}>
                {label}
              </g>
            );
          }))}
        </svg>
        {/* At rest, no lights: they are decoration, and a still picture is calmer without them (ADR-0085). */}
        {!still && <FlowBits tracks={tracks} width={svgWidth} height={svgHeight} still={false} />}
      </div>
    </div>
  );
}

/** A kind's small picture (lib/glyphs.ts), or a dot where the kind has none: the kind is never
 * told by colour alone. The button around it says the kind in its name (`endSpoken`). */
function Mark({ style }: { style: RiverNode["style"] }) {
  const d = style === "other" ? undefined : drawnGlyph(style);
  const c = style === "other" ? "var(--muted)" : `var(--n-${style})`;
  return (
    <svg className="river-mark" viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
      {d ? (
        <path d={d} fill="none" stroke={c} strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
      ) : style === "unexplored" ? (
        <circle cx="12" cy="12" r="7" fill="none" stroke={c} strokeWidth="2.2" strokeDasharray="3 3" />
      ) : style === "at_rest" ? (
        <rect x="6" y="6" width="12" height="12" fill={c} />
      ) : (
        <circle cx="12" cy="12" r="5" fill={c} />
      )}
    </svg>
  );
}

/** How many points each step has (at most nine counted), one entry per step; `only` the points drawn. */
function countPerColumn(t: Trace, only: ReadonlySet<string> | null): number[] {
  const c = new Map<number, number>();
  for (const n of t.graph.nodes) if (!only || n.seed || only.has(n.id)) c.set(n.hop, (c.get(n.hop) ?? 0) + 1);
  return [...c.values()].map((v) => Math.min(v, 9));
}
