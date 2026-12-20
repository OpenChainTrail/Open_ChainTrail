// The board's tabs, one for each way the trace is shown at the level in use (`levelViews` in
// lib/boardView.ts): each tab's name and what it shows, and the arrow keys, Home and End moving
// between them. At the Standard level the pictures (River, 3D) sit after the tabs under "More
// views" (`moreViews`, ADR-0089): still tabs of the same list, one click away, set apart and
// quieter; the words "More views" are drawn for the eye, and each of those tabs says it in its
// description.

import type { KeyboardEvent } from "react";
import type { BoardView } from "../../lib/boardView";

/** Each view's tab: its name and what it shows. */
const TAB_NAMES: Record<BoardView, string> = { story: "Story", river: "River", space: "3D", graph: "Graph", route: "Route", timeline: "Timeline" };
const TAB_TITLES: Record<BoardView, string | undefined> = {
  story: "The trace in plain words: where the funds ended up, and how they got there step by step",
  river: "The money river: bands as wide as the share of the traced amount they carry",
  space: "The trace in 3D: the start in the middle, a ring for each step",
  graph: undefined,
  route: "The selected lead's route as a table: every transfer in order, with how each amount is known",
  timeline: "When the money moved on the selected lead's route: how long it sat at each point",
};

/** `tabs`: the id the tabs and their panels are named from (`${tabs}-${view}`, `${tabs}-${view}-panel`). */
export function ViewTabs({
  views,
  more = [],
  view,
  tabs,
  onShow,
}: {
  views: readonly BoardView[];
  /** The views of `views` shown under "More views" (they come last). */
  more?: readonly BoardView[];
  view: BoardView;
  tabs: string;
  onShow: (v: BoardView) => void;
}) {
  const onTabKey = (e: KeyboardEvent<HTMLButtonElement>) => {
    const at = views.indexOf(view);
    const next: BoardView | undefined =
      e.key === "ArrowRight"
        ? views[(at + 1) % views.length]
        : e.key === "ArrowLeft"
          ? views[(at + views.length - 1) % views.length]
          : e.key === "Home"
            ? views[0]
            : e.key === "End"
              ? views[views.length - 1]
              : undefined;
    if (!next) return;
    e.preventDefault();
    onShow(next);
    document.getElementById(`${tabs}-${next}`)?.focus();
  };
  const tab = (v: BoardView, extra: boolean) => (
    <button
      key={v}
      type="button"
      role="tab"
      id={`${tabs}-${v}`}
      className={extra ? "tab-more" : undefined}
      aria-selected={view === v}
      aria-controls={v === "graph" ? `${tabs}-graph-panel` : view === v ? `${tabs}-${v}-panel` : undefined}
      aria-describedby={extra ? `${tabs}-more` : undefined}
      tabIndex={view === v ? 0 : -1}
      title={TAB_TITLES[v]}
      onClick={() => onShow(v)}
      onKeyDown={onTabKey}
    >
      {TAB_NAMES[v]}
    </button>
  );
  const main = views.filter((v) => !more.includes(v));
  const extra = views.filter((v) => more.includes(v));
  return (
    <div className="view-tabs" role="tablist" aria-label="How the trace is shown">
      {/* In the order of `levelViews` (Story, Graph, Route, then River and 3D). */}
      {main.map((v) => tab(v, false))}
      {extra.length > 0 && (
        // The words are for the eye; screen readers hear them as the description of each tab
        // after them (a tab list holds only tabs).
        <span className="tabs-more-label" id={`${tabs}-more`} aria-hidden="true">
          More views
        </span>
      )}
      {extra.map((v) => tab(v, true))}
    </div>
  );
}
