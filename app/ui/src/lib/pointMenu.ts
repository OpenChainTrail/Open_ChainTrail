// The menu on a point of the Graph or the 3D view (ADR-0073): one list of actions, in the same
// words in both views, worked out from what the point is and what the workspace holds.

import { MARK_COLOURS, MARK_WORDS, type MarkColour, type Workspace } from "./workspace";

export type PointAction =
  | "lit"
  | "unlit"
  | "only"
  | "everything"
  | "cut"
  | "uncut"
  | "pin"
  | "unpin"
  | "open-group"
  | "close-group"
  | "open-noted"
  | "mark"
  | "unmark"
  | "note"
  | "finding"
  | "trace"
  | "busy"
  | "follow"
  | "show-follow"
  | "address"
  | "copy"
  | "fly";

export interface MenuItem {
  action: PointAction;
  label: string;
  /** For "mark": the colour. */
  colour?: MarkColour;
  /** A radio item that is the current one (the point's mark). */
  checked?: boolean;
  /** A link: the item opens this page. */
  href?: string;
  title?: string;
}

/** Items in groups; a line is drawn between groups. */
export type Menu = MenuItem[][];

export interface MenuContext {
  view: "graph" | "space";
  /** The point (a report point, or in the Graph a group or run of them). */
  id: string;
  /** A group or a run of addresses drawn as one. */
  group: boolean;
  /** The Graph: the opened group or run this point is drawn out of, to close it again. */
  openedGroup: string | null;
  /** The Graph: how many points leave it in amounts too small to be drawn beside the main route
   * ("+5 smaller" on it, ADR-0116). */
  smaller?: number;
  /** The Graph: the point is pinned where it stands. */
  pinned: boolean;
  /** Funds went on from it to another point of the trace. */
  hasOnward: boolean;
  /** The start of the trace. */
  start: boolean;
  ws: Workspace;
  address: string | null;
  txid: string | null;
  /** A case is open, so the point can be added to one of its findings or given a note. */
  caseOpen: boolean;
  /** The open case has the person's note on this address or transaction. */
  noted?: boolean;
  /** A trace from this point, where one can be started (the details' own button). */
  next: { label: string; href: string; title?: string } | null;
  /** Why no trace on from it is offered where one would stop at once (its history is past the
   * trace's limit), and the trace form filled in, to raise that limit. */
  busy?: { why: string; href: string | null } | null;
  /** The page of the address. */
  addressHref: string | null;
  /** "Follow from here" (ADR-0074): at an end or a stopped point whose next trace can be drawn
   * on this board; `followed` is the number of the trace already followed from it. */
  follow?: { followed: number | null; full: boolean } | null;
}

export function pointMenu(c: MenuContext): Menu {
  const menu: Menu = [];
  if (c.group) {
    menu.push([{ action: "open-group", label: "Open the group", title: "Draw every address it stands for" }]);
    return menu;
  }
  const view: MenuItem[] = [
    c.ws.lit === c.id
      ? { action: "unlit", label: "Stop highlighting its route" }
      : { action: "lit", label: "Highlight its route", title: "Every route from the start to this point, with the rest dimmed" },
    c.ws.only === c.id
      ? { action: "everything", label: "Show everything" }
      : { action: "only", label: "Show only its routes", title: "The routes that reach it and the ways on from it; the rest is hidden until you show everything" },
  ];
  if (c.hasOnward && !c.start)
    view.push(
      c.ws.cut.includes(c.id)
        ? { action: "uncut", label: "Show what follows it" }
        : { action: "cut", label: "Hide what follows it", title: "Hide the points the funds reached after this one (the amount stays written on it)" },
    );
  if (c.view === "graph") view.push(c.pinned ? { action: "unpin", label: "Unpin it" } : { action: "pin", label: "Pin it here", title: "Keep it where it stands while points are opened or hidden; Lay out again frees it" });
  if (c.view === "graph" && c.openedGroup) view.push({ action: "close-group", label: "Close its group" });
  if (c.smaller) view.push({ action: "open-noted", label: `Show the ${c.smaller} smaller`, title: "Draw the largest route among the small amounts that leave it; the rest is a group that opens the same way" });
  if (c.view === "space") view.push({ action: "fly", label: "Fly to it" });
  menu.push(view);
  const mark = c.ws.marks[c.id] ?? null;
  menu.push([
    ...MARK_COLOURS.map((colour): MenuItem => ({ action: "mark", colour, label: `Mark ${MARK_WORDS[colour].toLowerCase()}`, checked: mark === colour })),
    ...(mark ? [{ action: "unmark" as const, label: "Remove the mark" }] : []),
    ...(c.caseOpen && (c.address || c.txid)
      ? [{ action: "note" as const, label: c.noted ? "Edit your note…" : "Add a note…", title: "Your words on it, kept in the case and shown as yours, never as a label" }]
      : []),
  ]);
  const work: MenuItem[] = [];
  if (c.next && c.follow) {
    if (c.follow.followed !== null)
      work.push({ action: "show-follow", label: `Show trace ${c.follow.followed}, followed from it`, title: "Its own leads, apart from this trace's, in the results panel" });
    else if (!c.follow.full)
      work.push({
        action: "follow",
        label: "Follow from here, on this board",
        title: `${c.next.label} and draw it on from this point, as a trace of its own with its own leads and facts check${c.next.title ? `. ${c.next.title}` : ""}`,
      });
  }
  if (c.next) work.push({ action: "trace", label: c.follow ? ownPageLabel(c.next.label) : c.next.label, href: c.next.href, ...(c.next.title ? { title: c.next.title } : {}) });
  if (c.caseOpen && (c.address || c.txid)) work.push({ action: "finding", label: "Add to a finding…" });
  if (!c.next && c.busy) work.push({ action: "busy", label: `${c.busy.why.split(":")[0]}${c.busy.href ? ": open the trace form" : ""}`, ...(c.busy.href ? { href: c.busy.href } : {}), title: c.busy.why });
  if (c.address && c.addressHref) work.push({ action: "address", label: "Open address", href: c.addressHref });
  if (c.address || c.txid) work.push({ action: "copy", label: c.address ? "Copy the address" : "Copy the transaction id" });
  if (work.length) menu.push(work);
  return menu;
}

/** A next trace's link where "Follow from here, on this board" is offered beside it: it opens a
 * page of its own. The label's own words (a lead of several transfers says so) are kept. */
export function ownPageLabel(label: string): string {
  return label.startsWith("Trace onward from here")
    ? `${label.replace("Trace onward from here", "Start a new trace from here")} (new page)`
    : `${label} (new page)`;
}

/** The marks alone: what "Mark" on the bar opens. */
export function markMenu(menu: Menu): Menu {
  return menu.map((g) => g.filter((i) => i.action === "mark" || i.action === "unmark")).filter((g) => g.length > 0);
}

/** The items in the order the arrow keys go through them. */
export const menuItems = (m: Menu): MenuItem[] => m.flat();

// ---- the bar on a point --------------------------------------------------------------------

/** One button of the bar on a chosen or pointed-at point: an item of that point's own menu, in a
 * word. Its full words are the button's name, so they hold the word. */
export interface BarItem {
  item: MenuItem;
  text: string;
  /** "Mark": the button opens the marks alone (`markMenu`), to choose the colour. */
  opens?: boolean;
}

/** What the bar can hold, in its order; of each line the first the menu offers. */
const BAR: readonly { of: readonly PointAction[]; opens?: boolean }[] = [
  { of: ["open-group"] },
  { of: ["follow", "show-follow", "trace", "busy"] },
  { of: ["cut", "uncut"] },
  { of: ["mark"], opens: true },
  { of: ["address"] },
];
const BAR_TEXT: Partial<Record<PointAction, string>> = {
  "open-group": "Open",
  follow: "Follow",
  "show-follow": "Show trace",
  trace: "Trace",
  busy: "Too busy",
  cut: "Hide",
  uncut: "Show",
  mark: "Mark",
  address: "Address",
};

/** The bar of a point: only what its menu offers (`pointMenu`), so the two never disagree. */
export function pointBar(menu: Menu): BarItem[] {
  const items = menuItems(menu);
  return BAR.flatMap(({ of, opens }) => {
    for (const a of of) {
      const item = items.find((i) => i.action === a);
      // Said on the bar, not followed: its details have the reason and the form.
      if (item?.action === "busy") return [{ item: { action: "busy", label: `Too busy to follow: open its details`, ...(item.title ? { title: item.title } : {}) }, text: BAR_TEXT.busy! }];
      if (item) return [{ item, text: BAR_TEXT[a]!, ...(opens ? { opens } : {}) }];
    }
    return [];
  });
}
