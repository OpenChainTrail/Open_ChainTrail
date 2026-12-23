// The transit map on the Route tab (ADR-0056): one line for each of the largest leads, from the
// start of the trace to where the lead ends, on the night panel, with bits travelling each line
// the way the money moved. The layout is lib/transit.ts; this file draws it. The end of a line is
// a button that chooses its lead; the chosen lead's line is lit and the others are dimmed. The
// table under the map has every transfer of the chosen route.

import { Fragment, useMemo } from "react";
import { formatShare, formatUnits } from "../lib/format";
import { drawnGlyph } from "../lib/glyphs";
import { drawnName } from "../lib/meaning";
import { type Trace, seedAmountAt } from "../lib/model";
import { lineName } from "../lib/names";
import { endSpoken } from "../lib/spoken";
import { TRANSIT_VERTICAL_BELOW, transitGeometry, transitLayout } from "../lib/transit";
import { type BitTrack, FlowBits } from "./FlowBits";
import { useMotion } from "../lib/motion";
import { useWidth } from "./RiverView";

/** Room before the first station and after the last, for the names. */
const START_ROOM = 190;
const END_ROOM = 210;
const ROW_ROOM = 64;
const EDGE = 28;
const CHAR = 7;
/** Room an end's words take beside the outermost stations, at the type scale's sizes
 * (before: with 15 px text the names of the last column ran past the map's edge): the glyph before the
 * words, a character of the share (mono, --text-m) and of the name (--text-s), and a margin. */
const LABEL_LEAD = 40;
const SHARE_CHAR = 9.6;
const NAME_CHAR = 8;
/** Characters of a name where there is room for them, and where the words stand on two lines at the least. */
const NAME_MAX = 28;
const NAME_LEAST = 11;
/** The stretch the lines keep across the map before the ends' words go on two lines, and before the
 * names are shortened. */
const GOOD_MAIN = 320;
const MIN_MAIN = 200;

export function TransitMap({ trace, lead, onChooseLead }: { trace: Trace; lead: number | null; onChooseLead: (i: number) => void }) {
  const [box, width] = useWidth(900);
  // The table under the map is the Route tab's main content: still until motion is asked for.
  const [still, setStill] = useMotion(true);
  const layout = useMemo(() => transitLayout(trace), [trace]);
  const vertical = width < TRANSIT_VERTICAL_BELOW;
  const backward = trace.direction === "backward";
  const lanes = layout.lanes.hi - layout.lanes.lo + 1;
  const total = trace.shareBase;
  // What a start point starts with: the traced amount, or its own part in a trace from several.
  const startOf = (id: string) => {
    const g = trace.graph.nodes.find((n) => n.id === id);
    return g ? seedAmountAt(trace, g) : trace.seedAmount;
  };
  // An end's share, and when several leads end there, how many it covers (before: the route
  // below gives the chosen lead's own share).
  const endShare = (l: (typeof layout.lines)[number]) => {
    const share = formatShare(l.equiv, total);
    const together = l.leads > 1 ? `${l.leads} ${trace.chain === "bitcoin" ? "coins" : "leads"}` : null;
    return { share, together, shown: together ? `${share}, ${together}` : share };
  };
  // Room for the words of the ends in the outermost column, so none runs past the map's edge:
  // share and name on one line; where that leaves the lines too little of the width, on two
  // (the name under the share), the name shortened only if even that does not fit.
  const outer = backward ? 0 : layout.columns - 1;
  const roomFor = (stacked: boolean, nameMax: number) =>
    Math.max(
      0,
      ...layout.lines.map((l) => {
        const st = layout.stations.get(l.stations[backward ? 0 : l.stations.length - 1]!);
        if (!st || st.column !== outer) return 0;
        const share = endShare(l).shown.length * SHARE_CHAR;
        const name = lineName(st.name, nameMax).length * NAME_CHAR;
        return Math.ceil(LABEL_LEAD + (stacked ? Math.max(share, name) : share + 2 * NAME_CHAR + name) + 8);
      }),
    );
  const fits = (room: number, least = MIN_MAIN) => width - START_ROOM - room >= least;
  const stacked = !vertical && !fits(Math.max(END_ROOM, roomFor(false, NAME_MAX)), GOOD_MAIN);
  let nameMax = NAME_MAX;
  while (stacked && nameMax > NAME_LEAST && !fits(roomFor(true, nameMax))) nameMax--;
  const endRoom = stacked ? roomFor(true, nameMax) : Math.max(END_ROOM, roomFor(false, NAME_MAX));
  // Backward the ends are where the money came from: their names stand before the first station.
  const before = vertical ? ROW_ROOM : backward ? endRoom : START_ROOM;
  const after = vertical ? ROW_ROOM : backward ? START_ROOM : endRoom;
  const main = vertical ? Math.max(300, 110 * Math.max(layout.columns - 1, 1)) : Math.max(width - before - after, 200);
  const cross = vertical ? Math.max(width - 2 * EDGE, 160) : Math.max(120, Math.min(520, lanes * 64));
  const drawn = useMemo(() => transitGeometry(layout, { main, cross }), [layout, main, cross]);
  const svgWidth = width;
  const svgHeight = vertical ? main + before + after : cross + 2 * EDGE;
  const at = (m: number, c: number): [number, number] => (vertical ? [EDGE + c, before + m] : [before + m, EDGE + c]);
  const asset = trace.seedAsset;
  const amount = (v: bigint) => `${formatUnits(v, asset.decimals)} ${asset.symbol}`;
  const chosenLine = layout.lines.findIndex((l) => l.lead === lead || (lead !== null && trace.graph.nodes.find((n) => n.id === l.stations[backward ? 0 : l.stations.length - 1])?.lead?.others.includes(lead)));
  const lit = (k: number) => chosenLine < 0 || chosenLine === k;

  const tracks = useMemo<BitTrack[]>(
    () =>
      layout.lines.map((l, k) => {
        const points = drawn.tracks[k]!.map(([m, c]) => at(m, c));
        let length = 0;
        for (let i = 1; i < points.length; i++) length += Math.hypot(points[i]![0] - points[i - 1]![0], points[i]![1] - points[i - 1]![1]);
        return { points, count: Math.max(2, Math.round(length / 46)), spread: 0, color: "--bit", size: Math.max(1.3, l.width * 0.2), dim: !lit(k) };
      }),
    // `at` and `lit` follow from the values listed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [layout, drawn, vertical, chosenLine, before],
  );

  if (layout.lines.length === 0) return null;
  const d = (pts: [number, number][]) => pts.map(([m, c], i) => `${i ? "L" : "M"}${at(m, c).map((v) => Math.round(v * 10) / 10).join(" ")}`).join(" ");
  // Lines are drawn smallest first, so the largest lies on top.
  const order = layout.lines.map((_, k) => k).reverse();
  const endOf = new Map(layout.lines.map((l, k) => [l.stations[backward ? 0 : l.stations.length - 1]!, k]));
  const side = backward ? -1 : 1;

  return (
    <div className="transit night">
      <div className="transit-top">
        <p className="transit-title">
          {layout.lines.length === 1 ? "The route" : `The routes ${backward ? "from" : "to"} the ${layout.lines.length} largest ends`}
          {layout.more.count > 0 && (
            <span className="muted">
              {" "}
              · {layout.more.count} more {layout.more.count === 1 ? "end" : "ends"} ({formatShare(layout.more.equiv, total)}) in the list of leads
            </span>
          )}
        </p>
        <button type="button" className={still ? "quiet pressed" : "quiet"} onClick={() => setStill(!still)}>
          {still ? "Start motion" : "Stop motion"}
        </button>
        <details className="fold transit-help">
          <summary>How to read this</summary>
          <ul>
            <li>
              Each line is one route {backward ? "from where money came from to the start of the trace" : "from the start of the trace to where money ended"}; a thicker line
              carried more. Choose the end of a line to see its transfers in the table.
            </li>
            <li>A line takes the largest transfer where its way splits: the table and the Graph show every transfer.</li>
            <li>The lights and their speed are decoration: they state nothing.</li>
          </ul>
        </details>
      </div>
      <div className="transit-box" ref={box}>
        <svg className="transit-svg" width={svgWidth} height={svgHeight} viewBox={`0 0 ${svgWidth} ${svgHeight}`} role="group" aria-label="Map of the largest routes">
          {order.map((k) => {
            const l = layout.lines[k]!;
            if (drawn.tracks[k]!.length < 2) return null;
            return (
              <g key={l.lead} className={`transit-line${lit(k) ? "" : " dim"}${chosenLine === k ? " on" : ""}`} style={{ color: `var(--n-${l.style})` }}>
                <path d={d(drawn.tracks[k]!)} strokeWidth={l.width} />
                <path className="transit-core" d={d(drawn.tracks[k]!)} strokeWidth={Math.max(1, l.width * 0.22)} />
              </g>
            );
          })}
          {[...drawn.stations].map(([id, s]) => {
            const st = layout.stations.get(id)!;
            const k = endOf.get(id);
            const [x, y] = at(s.m - 7, s.lo - 5);
            const w = vertical ? s.hi - s.lo + 10 : 14;
            const h = vertical ? 14 : s.hi - s.lo + 10;
            const pill = <rect className={`transit-station${st.seed ? " seed" : ""}`} x={x} y={y} width={w} height={h} rx={7} />;
            const [cx, cy] = at(s.m, (s.lo + s.hi) / 2);
            if (st.seed) {
              const [lx, ly] = at(s.m - side * 16, (s.lo + s.hi) / 2);
              return (
                <g key={id}>
                  <title>{`Start of the trace: ${st.name}, ${amount(startOf(id))}`}</title>
                  {pill}
                  <text className="transit-label" x={vertical ? cx : lx} y={vertical ? ly - side * 10 : ly} dy="0.35em" textAnchor={vertical ? "middle" : backward ? "start" : "end"}>
                    <tspan className="transit-share">{amount(startOf(id))}</tspan>
                  </text>
                </g>
              );
            }
            if (k === undefined)
              return (
                <g key={id}>
                  <title>{`${st.name} (${drawnName(st.style)})`}</title>
                  {pill}
                </g>
              );
            const l = layout.lines[k]!;
            const chosen = chosenLine === k;
            const { share, together, shown } = endShare(l);
            // Said with the lead's marks (basis, kind, category), the same in the tooltip. The drawn words may
            // be cut to fit: they stand beside the button, whose name begins with them (WCAG 2.5.3).
            const spoken = endSpoken(trace, share, st.name, l.lead, false, amount(l.equiv) + (together ? `, ${together} together` : ""), shown);
            const [gx, gy] = at(s.m + side * 22, (s.lo + s.hi) / 2);
            const glyph = drawnGlyph(st.style);
            const names = !vertical || drawn.gap > 62;
            // An end another line passes: named beside the station, clear of the line that goes on.
            if (layout.lines.some((o, j) => j !== k && o.stations.includes(id))) {
              const [tx, ty] = vertical ? at(s.m, s.lo - 12) : at(s.m, s.lo - 14);
              return (
                <Fragment key={id}>
                <g
                  className={`transit-end${lit(k) ? "" : " dim"}`}
                  role="button"
                  tabIndex={0}
                  aria-pressed={chosen}
                  aria-label={spoken}
                  onClick={() => onChooseLead(l.lead)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      onChooseLead(l.lead);
                    }
                  }}
                >
                  <title>{spoken}</title>
                  <rect className="transit-hit" x={x - 6} y={y - 6} width={w + 12} height={h + 12} />
                  {pill}
                </g>
                <g className="transit-tag" aria-hidden="true">
                  <text className="transit-label" x={tx} y={ty} dy={vertical ? "0.35em" : 0} textAnchor={vertical ? "end" : "middle"}>
                    <tspan className="transit-share">{shown}</tspan>
                  </text>
                </g>
                </Fragment>
              );
            }
            return (
              <Fragment key={id}>
              <g
                className={`transit-end${lit(k) ? "" : " dim"}`}
                role="button"
                tabIndex={0}
                aria-pressed={chosen}
                aria-label={spoken}
                onClick={() => onChooseLead(l.lead)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    onChooseLead(l.lead);
                  }
                }}
              >
                <title>{spoken}</title>
                <rect className="transit-hit" x={Math.min(x, gx - 12) - 3} y={Math.min(y, gy - 12) - 4} width={Math.max(x + w, gx + 12) - Math.min(x, gx - 12) + 6} height={Math.max(h, Math.abs(gy - cy) + 24) + 8} />
                {pill}
                <g transform={`translate(${gx - 9} ${gy - 9}) scale(0.75)`} style={{ color: `var(--n-${st.style})` }} className="transit-glyph">
                  {glyph ? <path d={glyph} /> : st.style === "unexplored" ? <circle cx="12" cy="12" r="7" strokeDasharray="3 3" /> : <circle cx="12" cy="12" r="5" className="solid" />}
                </g>
              </g>
              <g className="transit-tag" aria-hidden="true">
                {vertical ? (
                  <text className="transit-label" x={gx} y={gy + side * 24} textAnchor="middle" dy="0.35em">
                    <tspan className="transit-share">{shown}</tspan>
                    {names && (
                      <tspan x={gx} dy={side * 16} className="transit-name">
                        {lineName(st.name, Math.floor((drawn.gap - 6) / CHAR))}
                      </tspan>
                    )}
                  </text>
                ) : (
                  <text className="transit-label" x={gx + side * 21} y={gy} dy={stacked ? "-0.3em" : "0.35em"} textAnchor={backward ? "end" : "start"}>
                    <tspan className="transit-share">{shown}</tspan>
                    {stacked ? (
                      <tspan x={gx + side * 21} dy="1.25em" className="transit-name">
                        {lineName(st.name, nameMax)}
                      </tspan>
                    ) : (
                      <tspan className="transit-name">{`  ${lineName(st.name, NAME_MAX)}`}</tspan>
                    )}
                  </text>
                )}
              </g>
              </Fragment>
            );
          })}
        </svg>
        {/* At rest, no lights (ADR-0085). */}
        {!still && <FlowBits tracks={tracks} width={svgWidth} height={svgHeight} still={false} />}
      </div>
    </div>
  );
}
