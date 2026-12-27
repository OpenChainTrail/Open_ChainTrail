// The board's sizes and bars (ADR-0036 stage 6), as lib/layout.ts remembers them: the styles'
// sizes (`boardStyle`), the bar between the canvas and the results panel that hides or shows it
// and sets its width (`SideToggle`, `BoardRail`), the bar under the details that sets their share
// of the panel (`DetailsSplitter`), and at the Advanced level the route table or the timeline
// under the graph with the bar above it (`UnderPane`).

import { type CSSProperties, type RefObject, Suspense, lazy } from "react";
import { formatInt } from "../../lib/format";
import {
  DETAILS_DEFAULT,
  DETAILS_MAX,
  DETAILS_MIN,
  DETAILS_STEP,
  type Layout,
  SIDE_MAX,
  SIDE_MIN,
  SIDE_STEP,
  UNDER_DEFAULT,
  UNDER_MAX,
  UNDER_MIN,
  UNDER_STEP,
  type UnderView,
  clampDetails,
  clampSide,
  clampUnder,
  defaultSide,
} from "../../lib/layout";
import type { Trace } from "../../lib/model";
import { RouteView } from "../RouteView";
import { Splitter } from "../Splitter";


/** Loads when it is first put under the graph. */
const TimelineView = lazy(() => import("../TimelineView").then((m) => ({ default: m.TimelineView })));

type SetLayout = (patch: Partial<Layout>) => void;

/** The board's sizes as the styles read them (ADR-0036 stage 6). */
export function boardStyle(layout: Layout): CSSProperties {
  return { ...(layout.side !== null ? { "--side": `${layout.side}px` } : {}), "--details": `${layout.details}%`, "--under": `${layout.underSize}%` } as CSSProperties;
}

/** Hides or shows the results panel, from the bar between it and the graph. `held`: the
 * panel says something that has to be read, and stays open until that is gone. */
export function SideToggle({ hidden, controls, onToggle, what, held }: { hidden: boolean; controls: string; onToggle: () => void; what?: string; held?: boolean }) {
  return (
    <button
      type="button"
      className="rail-toggle"
      aria-expanded={!hidden}
      aria-controls={controls}
      aria-disabled={held || undefined}
      title={
        held
          ? "The results panel stays open while it says something to read first (an error, or facts found wrong)"
          : hidden
            ? "Show the results panel again"
            : "Hide the results panel: the graph takes the whole width"
      }
      onClick={held ? undefined : onToggle}
    >
      <span aria-hidden="true">{hidden ? "‹" : "›"}</span>
      {hidden ? <span className="rail-text">Show results{what ? ` (${what})` : ""}</span> : <span className="sr-only">Hide the results panel</span>}
    </button>
  );
}

/** The bar between the canvas and the results panel: hide or show it, and drag or arrow it to
 * its width. Hidden, the bar says what is waiting in the panel (`waiting`). */
export function BoardRail({
  hidden,
  held,
  waiting,
  sideId,
  layout,
  setLayout,
  boardRef,
  sideRef,
}: {
  hidden: boolean;
  held: boolean;
  waiting: string;
  sideId: string;
  layout: Layout;
  setLayout: SetLayout;
  boardRef: RefObject<HTMLDivElement | null>;
  sideRef: RefObject<HTMLElement | null>;
}) {
  const sideNow = layout.side ?? defaultSide(window.innerWidth);
  return (
    <div className="board-rail">
      <SideToggle hidden={hidden} controls={sideId} what={waiting} held={held} onToggle={() => setLayout({ sideHidden: !hidden })} />
      {!hidden && (
        <Splitter
          orientation="vertical"
          label="Width of the results panel"
          valueText={`${formatInt(sideNow)} pixels${layout.side === null ? " (the default)" : ""}`}
          value={sideNow}
          min={SIDE_MIN}
          max={SIDE_MAX}
          step={SIDE_STEP}
          grow="ArrowLeft"
          shrink="ArrowRight"
          controls={sideId}
          current={() => Math.round(sideRef.current?.getBoundingClientRect().width ?? sideNow)}
          fromDrag={(start, dx) => clampSide(start - dx, boardRef.current?.clientWidth)}
          onLive={(v) => boardRef.current?.style.setProperty("--side", `${v}px`)}
          onChange={(v) => setLayout({ side: clampSide(v, boardRef.current?.clientWidth) })}
          // Enter or a double click: back to the default width.
          onEnter={() => setLayout({ side: null })}
        />
      )}
    </div>
  );
}

/** The bar between the details of the selection and the list: how much of the panel the details may take. */
export function DetailsSplitter({
  sideId,
  layout,
  setLayout,
  boardRef,
  sideRef,
  detailsRef,
}: {
  sideId: string;
  layout: Layout;
  setLayout: SetLayout;
  boardRef: RefObject<HTMLDivElement | null>;
  sideRef: RefObject<HTMLElement | null>;
  detailsRef: RefObject<HTMLDivElement | null>;
}) {
  return (
    <Splitter
      orientation="horizontal"
      label="How much of the results panel the details take"
      valueText={`At most ${layout.details} percent of the panel`}
      value={layout.details}
      min={DETAILS_MIN}
      max={DETAILS_MAX}
      step={DETAILS_STEP}
      grow="ArrowDown"
      shrink="ArrowUp"
      controls={`${sideId}-details`}
      // From the share the details take now: they are often shorter than the most they may take.
      current={() => {
        const all = sideRef.current?.getBoundingClientRect().height ?? 0;
        const taken = detailsRef.current?.getBoundingClientRect().height ?? 0;
        return all > 0 && taken > 0 ? clampDetails((taken / all) * 100) : layout.details;
      }}
      fromDrag={(start, _dx, dy) => clampDetails(start + (dy / Math.max(1, sideRef.current?.getBoundingClientRect().height ?? 1)) * 100)}
      onLive={(v) => boardRef.current?.style.setProperty("--details", `${v}%`)}
      onChange={(v) => setLayout({ details: clampDetails(v) })}
      onEnter={() => setLayout({ details: DETAILS_DEFAULT })}
    />
  );
}

/** Advanced level, investigator board (ADR-0041 point 9): the route table or the timeline under
 * the graph, with the bar above it that sets its height. */
export function UnderPane({
  under,
  underId,
  layout,
  setLayout,
  boardRef,
  wrapRef,
  trace,
  lead,
  selected,
  onSelect,
}: {
  under: UnderView;
  underId: string;
  layout: Layout;
  setLayout: SetLayout;
  boardRef: RefObject<HTMLDivElement | null>;
  /** The canvas and everything over and under it. */
  wrapRef: RefObject<HTMLDivElement | null>;
  trace: Trace;
  lead: number | null;
  selected: Set<string>;
  onSelect: (edge: string) => void;
}) {
  return (
    <>
      <Splitter
        orientation="horizontal"
        label="Height of the view under the graph"
        valueText={`${layout.underSize} percent of the board`}
        value={layout.underSize}
        min={UNDER_MIN}
        max={UNDER_MAX}
        step={UNDER_STEP}
        grow="ArrowUp"
        shrink="ArrowDown"
        controls={underId}
        fromDrag={(start, _dx, dy) => clampUnder(start - (dy / Math.max(1, wrapRef.current?.getBoundingClientRect().height ?? 1)) * 100)}
        onLive={(v) => boardRef.current?.style.setProperty("--under", `${v}%`)}
        onChange={(v) => setLayout({ underSize: clampUnder(v) })}
        onEnter={() => setLayout({ underSize: UNDER_DEFAULT })}
      />
      <section id={underId} className="under-pane" aria-labelledby={`${underId}-h`}>
        <h2 className="sr-only" id={`${underId}-h`}>
          {under === "route" ? "Route table under the graph" : "Timeline under the graph"}
        </h2>
        {under === "route" ? (
          <RouteView trace={trace} lead={lead} selected={selected} onSelect={onSelect} />
        ) : (
          <Suspense fallback={<p className="scene-loading" role="status">Opening the Timeline…</p>}>
            <TimelineView trace={trace} lead={lead} selected={selected} onSelect={onSelect} compact />
          </Suspense>
        )}
      </section>
    </>
  );
}
