// The drawing of "How it got there" (ADR-0201, `lib/routePicture.ts`): a list of the route's points, laid out
// in a row by the styles, one under another where the page is narrow. Other parts of the money stand under it.

import { type CSSProperties, useLayoutEffect, useRef, useState } from "react";
import type { PictureLeg, PictureStop, RoutePicture } from "../../lib/routePicture";
import { StoryText } from "./Steps";

function Stop({ stop: s, leg, column, end = false }: { stop: PictureStop; leg: PictureLeg | null; column: number; end?: boolean }) {
  return (
    <li className={`way-stop${end ? " end" : ""}`} style={{ "--col": column } as CSSProperties}>
      {leg && (
        <span className={`way-leg${leg.inferred ? " inferred" : ""}${leg.gap ? " gap" : ""}`}>
          <b>{leg.amount || leg.note}</b>
          <i aria-hidden="true" />
          <span className="way-date">
            {leg.dates}
            {leg.amount && leg.note && <span>{leg.note}</span>}
          </span>
        </span>
      )}
      <span className="way-dot" style={{ background: `var(${s.fill})` }} aria-hidden="true">
        {s.glyph && (
          <svg viewBox="0 0 24 24">
            <path d={s.glyph} />
          </svg>
        )}
      </span>
      <span className="way-words">
        {s.name && (
          <strong>
            <StoryText text={s.name} />
          </strong>
        )}
        {(s.at || s.word) && <span className="way-at">{[s.at, s.word].filter(Boolean).join(" · ")}</span>}
        {s.amount && <span className="way-amount">{s.amount}</span>}
      </span>
    </li>
  );
}

/** A step narrower than this (px) has no room for its amount and dates: the points stand one under another. */
const STEP_ROOM = 188;
const two = (legs: readonly PictureLeg[]) => (legs.some((l) => l.amount && l.note) ? " two" : "");

export function StoryPicture({ picture: p }: { picture: RoutePicture }) {
  const way = useRef<HTMLDivElement>(null);
  const [stacked, setStacked] = useState(false);
  useLayoutEffect(() => {
    const el = way.current;
    if (!el) return;
    const look = () => setStacked(el.clientWidth / p.columns < STEP_ROOM);
    look();
    const seen = new ResizeObserver(look);
    seen.observe(el);
    return () => seen.disconnect();
  }, [p.columns]);
  const columns = { "--columns": p.columns } as CSSProperties;
  return (
    <div className={stacked ? "way stacked" : "way"} ref={way} style={columns}>
      <ol className={`way-row${two(p.legs)}`} aria-label="The way it went">
        {p.stops.map((s, i) => (
          <Stop key={`${s.node}:${i}`} stop={s} leg={i > 0 ? p.legs[i - 1]! : null} column={i + 1} end={i === p.stops.length - 1} />
        ))}
        {/* Down from the route's line to each part under it. */}
        {p.parts.map((x, k) => (
          <li key={k} className={`way-drop${k === 0 ? " last" : ""}`} aria-hidden="true" style={{ "--col": x.from + 1, "--k": k } as CSSProperties} />
        ))}
      </ol>
      {p.parts.map((x, k) => (
        <ol key={k} className={`way-row way-part${two(x.legs)}`} data-share={`Another part, ${x.share}`} aria-label={`Another part of the money, ${x.share}`}>
          {x.stops.map((s, i) => (
            <Stop key={`${s.node}:${i}`} stop={s} leg={x.legs[i]!} column={x.from + 2 + i} end={i === x.stops.length - 1} />
          ))}
          {/* The second part's line passes the first. */}
          {p.parts.slice(k + 1).map((y, j) => (
            <li key={j} className={`way-drop pass${j === 0 ? " last" : ""}`} aria-hidden="true" style={{ "--col": y.from + 1, "--k": k + 1 + j } as CSSProperties} />
          ))}
        </ol>
      ))}
    </div>
  );
}
