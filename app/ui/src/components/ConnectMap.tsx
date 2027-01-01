// The drawing of a comparison (ADR-0115): the wallets in a column, group by group, the addresses
// several of them used beside it, and direct links as arcs at the side. A strong link is a full
// line, a weak one a thin dashed line. Everything drawn is also said in words under it, so for a
// screen reader it is one picture with a name.

import { useMemo } from "react";
import type { ConnectView } from "../api/types";
import { ROW_H, SIGN_NAMES, arcName, connectMap, headline } from "../lib/connect";
import { formatInt, shortId } from "../lib/format";

const W = 760;
const LEFT = 116;
const BOX = 290;
const HUB = 500;

export function ConnectMap({ view }: { view: ConnectView }) {
  const map = useMemo(() => connectMap(view), [view]);
  const at = new Map(map.rows.map((r) => [r.address, r.y]));
  const joined = view.groups.length > 0;
  const bands = view.groups.map((_, i) => map.rows.filter((r) => r.group === i)).filter((g) => g.length > 0);
  if (map.arcs.length + map.hubs.length === 0) return null;
  return (
    <div className="connect-map-scroll">
      <svg className="connect-map" viewBox={`0 0 ${W} ${map.height + 6}`} width={W} height={map.height + 6} role="img" aria-label={`Drawing of the links. ${headline(view)}`}>
        {bands.map((g, i) => (
          <rect
            key={i}
            className="cm-band"
            x={LEFT - 10}
            y={g[0]!.y - ROW_H / 2}
            width={BOX + 20}
            height={g[g.length - 1]!.y - g[0]!.y + ROW_H}
            rx={10}
          />
        ))}
        {map.arcs.map((l) => {
          const [y1, y2] = [at.get(l.a)!, at.get(l.b)!];
          const x = LEFT - 4 - 15 * l.lane;
          return (
            <path key={`${l.kind}-${l.a}-${l.b}`} className={l.strong ? "cm-link strong" : "cm-link"} d={`M${LEFT} ${y1} C${x} ${y1} ${x} ${y2} ${LEFT} ${y2}`}>
              <title>{arcName(l.kind)}</title>
            </path>
          );
        })}
        {map.hubs.map((h) =>
          h.from.map((a) => {
            const y = at.get(a)!;
            const [x1, x2] = [LEFT + BOX, HUB];
            const mid = (x1 + x2) / 2;
            return (
              <path key={`${h.kind}-${h.address}-${a}`} className={h.strong ? "cm-link strong" : "cm-link"} d={`M${x1} ${y} C${mid} ${y} ${mid} ${h.y} ${x2} ${h.y}`}>
                <title>{SIGN_NAMES[h.kind]}</title>
              </path>
            );
          }),
        )}
        {map.rows.map((r) => (
          <g key={r.address} className={r.asked ? "cm-wallet" : "cm-wallet between"}>
            <rect x={LEFT} y={r.y - 15} width={BOX} height={30} rx={6} />
            <text x={LEFT + 14} y={r.y + 5} className="cm-mark">
              {r.mark}
            </text>
            <text x={LEFT + 38} y={r.y + 5} className="cm-id">
              {shortId(r.address, 9, 7)}
            </text>
            {(!r.asked || (joined && r.group === null)) && (
              <text x={LEFT + BOX - 12} y={r.y + 4} textAnchor="end" className="cm-note">
                {r.asked ? "Not joined" : "We found it"}
              </text>
            )}
          </g>
        ))}
        {map.hubs.map((h) => (
          <g key={`${h.kind}-${h.address}`} className={h.strong ? "cm-hub strong" : "cm-hub"}>
            <rect x={HUB} y={h.y - 20} width={W - HUB - 4} height={40} rx={20} />
            <text x={HUB + 18} y={h.y - 3} className="cm-id">
              {h.mark && <tspan className="cm-hub-mark">{h.mark} </tspan>}
              {shortId(h.address, 9, 7)}
            </text>
            <text x={HUB + 18} y={h.y + 13} className="cm-note">
              {h.kind === "one_key" ? "This key signed for them" : h.kind === "emptied_together" ? "Emptied into this" : "Paid this"}
              {h.others > 0 ? `, with ${formatInt(h.others)} more wallets` : ""}
            </text>
          </g>
        ))}
      </svg>
    </div>
  );
}
