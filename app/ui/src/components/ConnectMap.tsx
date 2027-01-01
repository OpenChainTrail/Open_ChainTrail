// The drawing of a comparison (ADR-0115, ADR-0202): the wallets in a column, those with a link under each
// other, and the addresses several of them used beside it. What a line looks like says what happened: a
// double line where both wallets signed, an arrow where money went, violet where it joins the two and grey
// where it joins nobody. All of it is also in the list under the picture, so for a screen reader it is one
// picture with a name.

import { useMemo } from "react";
import type { ConnectView } from "../api/types";
import { BAND_TOP, CARD_H, type MapArc, SIGN_NAMES, connectMap, headline, ownerText } from "../lib/connect";
import { formatInt, shortId } from "../lib/format";
import { CONFIDENCE_NAMES } from "../lib/meaning";

const BOX = 316;
const LANE = 30;
/** Room at the left of the cards for the arcs and their names. */
const SIDE = 128;
const BETWEEN = 110;
const HUB = 300;
const HALF = CARD_H / 2;

type Look = "both" | "joins" | "money";
/** Signed by both, money (or control) that joins the two, or money that joins nobody. */
const lookOf = (l: Pick<MapArc, "kind" | "strong">): Look => (l.kind === "spent_together" || l.kind === "one_key" ? "both" : l.strong ? "joins" : "money");
const LOOKS: [Look, string][] = [
  ["both", "Signed together"],
  ["joins", "Money sent, connects them"],
  ["money", "Money sent, connects nobody"],
];

function Line({ d, look, heads, title }: { d: string; look: Look; heads: MapArc["heads"]; title?: string }) {
  return (
    <g className={`cm-line ${look}`}>
      <path d={d} markerStart={heads.includes("a") ? `url(#cm-head-${look})` : undefined} markerEnd={heads.includes("b") ? `url(#cm-head-${look})` : undefined}>
        {title && <title>{title}</title>}
      </path>
      {look === "both" && <path className="cm-core" d={d} />}
    </g>
  );
}

function Mark({ x, y, mark }: { x: number; y: number; mark: string }) {
  return (
    <>
      <circle className="cm-badge" cx={x} cy={y} r={14} />
      <text x={x} y={y + 5} className="cm-mark">
        {mark}
      </text>
    </>
  );
}

export function ConnectMap({ view }: { view: ConnectView }) {
  const map = useMemo(() => connectMap(view), [view]);
  if (map.arcs.length + map.hubs.length === 0) return null;
  const at = new Map(map.rows.map((r) => [r.address, r.y]));
  const label = new Map(view.addresses.map((a) => [a.address, a.labels[0]]));
  const joined = view.groups.length > 0;
  const left = map.lanes > 0 ? SIDE + LANE * map.lanes : 14;
  const hubX = left + BOX + BETWEEN;
  const width = map.hubs.length > 0 ? hubX + HUB + 2 : left + BOX + 14;
  const height = map.height + 4;
  const looks = new Set<Look>([...map.arcs.map(lookOf), ...map.hubs.map((h) => lookOf(h))]);
  const noteOf = (address: string, asked: boolean, group: number | null) => {
    const l = label.get(address);
    return l ? `${l.entity} · ${CONFIDENCE_NAMES[l.confidence]}` : !asked ? "Found between them" : joined && group === null ? "Not connected" : "";
  };
  return (
    <figure className="connect-figure">
      <div className="connect-map-scroll">
        <svg className="connect-map" viewBox={`0 0 ${width} ${height}`} width={width} height={height} role="img" aria-label={`Drawing of the links. ${headline(view)}`}>
          <defs>
            {LOOKS.map(([look]) => (
              <marker key={look} id={`cm-head-${look}`} className={`cm-head ${look}`} viewBox="0 0 10 10" refX={9} refY={5} markerWidth={11} markerHeight={11} markerUnits="userSpaceOnUse" orient="auto-start-reverse">
                <path d="M0 0L10 5L0 10z" />
              </marker>
            ))}
          </defs>
          {view.groups.map((g, i) => {
            const of = map.rows.filter((r) => r.group === i);
            if (of.length === 0) return null;
            const top = of[0]!.y - HALF - BAND_TOP;
            return (
              <g key={g.members[0]}>
                <rect className="cm-band" x={left - 12} y={top + 1} width={BOX + 24} height={of[of.length - 1]!.y + HALF + 13 - top} rx={12} />
                <text className="cm-band-name" x={left + 2} y={top + 23}>
                  {view.groups.length > 1 ? `Group ${i + 1}: ${ownerText(view, g).toLowerCase()}` : ownerText(view, g)}
                </text>
              </g>
            );
          })}
          {map.hubs.map((h) =>
            h.from.map((a, i) => {
              const [x1, x2, y] = [left + BOX, hubX - 3, at.get(a)!];
              const mid = (x1 + x2) / 2;
              const end = h.y + (i - (h.from.length - 1) / 2) * Math.min(12, 30 / h.from.length);
              return <Line key={`${h.kind}-${h.address}-${a}`} look={lookOf(h)} heads={h.kind === "one_key" ? [] : ["b"]} title={SIGN_NAMES[h.kind]} d={`M${x1} ${y}C${mid} ${y} ${mid} ${end} ${x2} ${end}`} />;
            }),
          )}
          {map.arcs.map((l) => {
            const [y1, y2] = [at.get(l.a)!, at.get(l.b)!];
            const look = lookOf(l);
            if (l.lane === 0) {
              const x = left + 30;
              return (
                <g key={`${l.a}-${l.b}`}>
                  <Line look={look} heads={l.heads} d={`M${x} ${y1 + HALF + 2}V${y2 - HALF - 2}`} />
                  <text x={x + 16} y={(y1 + y2) / 2 + 5} className={`cm-name ${look}`}>
                    {l.text}
                  </text>
                </g>
              );
            }
            const x = left - LANE * l.lane;
            const [from, to] = [y1 + 8, y2 - 8];
            const [what, day] = l.text.split(" · ");
            return (
              <g key={`${l.a}-${l.b}`}>
                <Line look={look} heads={l.heads} d={`M${left - 3} ${from}H${x + 12}Q${x} ${from} ${x} ${from + 12}V${to - 12}Q${x} ${to} ${x + 12} ${to}H${left - 3}`} />
                <text x={x - 10} y={(from + to) / 2 + (l.lane - 1) * 34} textAnchor="end" className={`cm-name ${look}`}>
                  {what}
                  <tspan x={x - 10} dy="1.25em">
                    {day}
                  </tspan>
                </text>
              </g>
            );
          })}
          {map.rows.map((r) => {
            const note = noteOf(r.address, r.asked, r.group);
            return (
              <g key={r.address} className={r.asked ? "cm-wallet" : "cm-wallet between"}>
                <rect x={left} y={r.y - HALF} width={BOX} height={CARD_H} rx={10} />
                <Mark x={left + 30} y={r.y} mark={r.mark} />
                <text x={left + 56} y={r.y + (note ? -3 : 5)} className="cm-id">
                  {shortId(r.address, 9, 7)}
                </text>
                {note && (
                  <text x={left + 56} y={r.y + 15} className="cm-note">
                    {note}
                  </text>
                )}
              </g>
            );
          })}
          {map.hubs.map((h) => (
            <g key={`${h.kind}-${h.address}`} className={h.strong ? "cm-hub strong" : "cm-hub"}>
              <rect x={hubX} y={h.y - HALF} width={HUB} height={CARD_H} rx={HALF} />
              {h.mark && <Mark x={hubX + 28} y={h.y} mark={h.mark} />}
              <text x={hubX + (h.mark ? 52 : 26)} y={h.y - 3} className="cm-id">
                {shortId(h.address, 9, 7)}
              </text>
              <text x={hubX + (h.mark ? 52 : 26)} y={h.y + 15} className="cm-note">
                {h.kind === "one_key" ? "The key that signed for them" : h.kind === "emptied_together" ? "Emptied into this wallet" : "Paid this wallet"}
                {h.others > 0 ? `, with ${formatInt(h.others)} more` : ""}
              </text>
            </g>
          ))}
        </svg>
      </div>
      <figcaption className="cm-legend" aria-hidden="true">
        {LOOKS.filter(([look]) => looks.has(look)).map(([look, words]) => (
          <span key={look}>
            <svg width={40} height={14} viewBox="0 0 40 14">
              <Line look={look} heads={look === "both" ? [] : ["b"]} d="M2 7H38" />
            </svg>
            {words}
          </span>
        ))}
      </figcaption>
    </figure>
  );
}
