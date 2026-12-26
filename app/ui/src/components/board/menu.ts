// The menu of a point (ADR-0073), opened in the Graph or the 3D view: what it offers for that
// point, worked out once when it opens (lib/pointMenu.ts), and what each choice does on the
// board (highlight, only its routes, hide what follows, pin, open or close a group, mark, a
// finding or a note, copy, fly to it, follow from here).

import { type Dispatch, type RefObject, type SetStateAction, useState } from "react";
import { isFollowRoute } from "../../lib/follow";
import { formatInt } from "../../lib/format";
import { type Display, isGroupId, nodeForLead } from "../../lib/graph";
import { annotationOf } from "../../lib/cases";
import { addressHref, type MNode, type Trace } from "../../lib/model";
import { type MenuItem, type PointAction, markMenu, pointMenu } from "../../lib/pointMenu";
import { href } from "../../lib/route";
import { MARK_WORDS, type Workspace, type WorkspaceChange, onwardOf, routesThrough } from "../../lib/workspace";
import type { CaseCtx } from "../CaseNotes";
import { type Next, busyForm, nextTrace, tooBusyToFollow } from "../DetailsPanel";
import type { Follows } from "../Follows";
import type { GraphControls, Selection } from "../GraphCanvas";

/** Where a point's menu was asked for: the point, the place in the window, and the view; `on`
 * "mark": only its marks. */
export type MenuAt = { id: string; at: { x: number; y: number }; in: "graph" | "space"; on?: PointAction };

export function usePointMenu({
  trace,
  fl,
  display,
  openedGroupOf,
  controls,
  ws,
  caseCtx,
  own,
  change,
  said,
  untick,
  selectedLead,
  setSelectedLead,
  expand,
  setExpanded,
  setSelection,
  setPicked,
  setFlyTo,
  followAt,
  revealFollowed,
}: {
  trace: Trace;
  fl: Follows;
  display: Display;
  openedGroupOf: (id: string) => string | null;
  controls: RefObject<GraphControls | null>;
  ws: Workspace;
  caseCtx: CaseCtx | null;
  /** A point of the board as its own trace has it. */
  own: (id: string) => { n: number; t: Trace; id: string; node: MNode | undefined } | null;
  change: (c: WorkspaceChange) => void;
  said: (text: string) => void;
  /** Takes the ticks of "Find and filter" off these points. */
  untick: (ids: Iterable<string>) => void;
  selectedLead: number | null;
  setSelectedLead: Dispatch<SetStateAction<number | null>>;
  /** Opens a group or run of addresses. */
  expand: (id: string) => void;
  setExpanded: (next: (cur: ReadonlySet<string>) => ReadonlySet<string>) => void;
  setSelection: (s: Selection) => void;
  setPicked: (on: boolean) => void;
  setFlyTo: (to: { id: string }) => void;
  followAt: (at: string, next: Next, leadIndex: number | null) => void;
  revealFollowed: (n: number) => void;
}) {
  const bt = fl.board.trace;
  const [menu, setMenu] = useState<(MenuAt & ReturnType<typeof menuFor>) | null>(null);
  function menuFor(m: MenuAt) {
    const group = isGroupId(m.id);
    const node = group ? undefined : bt.graph.nodes.find((n) => n.id === m.id);
    // The next trace as the point's own trace has it (a followed trace's point, ADR-0074).
    const o = node ? own(m.id) : null;
    const lead = o?.node?.lead ? o.t.leads[o.node.lead.index] : undefined;
    const next = o?.node ? nextTrace(o.t, o.node, lead) : null;
    const why = o?.node && !next ? tooBusyToFollow(o.t, lead) : null;
    const form = why && o?.node ? busyForm(o.t, o.node, lead) : null;
    const g = group ? display.groups.get(m.id) : undefined;
    return {
      next,
      leadIndex: o?.node?.lead ? o.node.lead.index : null,
      name: node ? node.label : g ? `${formatInt(g.members.length)} ${g.kind === "chain" ? "addresses in a row" : g.kind === "bundle" ? "drawn as one" : "addresses in a group"}` : "this point",
      menu: pointMenu({
        view: m.in,
        id: m.id,
        group,
        openedGroup: !group && m.in === "graph" ? openedGroupOf(m.id) : null,
        ...(m.in === "graph" ? { smaller: display.noted.get(m.id)?.points } : {}),
        pinned: m.in === "graph" && Boolean(controls.current?.pinned(m.id)),
        hasOnward: node ? onwardOf(bt, node.id).size > 0 : false,
        start: Boolean(node?.seed),
        ws,
        address: node?.address ?? null,
        txid: node?.txid ?? null,
        caseOpen: Boolean(caseCtx),
        noted: Boolean(
          node &&
            (node.address ?? node.txid) &&
            annotationOf(caseCtx?.file, trace.chain, node.address ? "address" : "transaction", (node.address ?? node.txid)!)?.note,
        ),
        next: next ? { label: next.label, href: href(next.route), ...(next.caution ? { title: next.caution } : {}) } : null,
        busy: why ? { why, href: form ? href(form) : null } : null,
        addressHref: node?.address ? addressHref(trace, node.address) : null,
        follow: next && lead && isFollowRoute(next.route) ? { followed: fl.at(m.id), full: fl.full } : null,
      }),
    };
  }
  // Worked out once, when it opens: the menu says what was true then.
  const open = (m: MenuAt) => {
    const all = menuFor(m);
    setMenu({ ...m, ...all, menu: m.on === "mark" ? markMenu(all.menu) : all.menu });
  };
  const pick = (m: MenuAt & { next: Next | null; leadIndex: number | null }, item: MenuItem) => {
    const id = m.id;
    const node = bt.graph.nodes.find((n) => n.id === id);
    switch (item.action) {
      case "lit":
      case "unlit":
        change({ kind: "lit", id: item.action === "lit" ? id : null });
        said(item.action === "lit" ? "Its routes from the start are highlighted." : "The highlight is off.");
        break;
      case "only": {
        change({ kind: "only", id });
        // A chosen lead off its routes is let go: its route would otherwise stay drawn.
        const end = selectedLead !== null ? nodeForLead(bt, selectedLead) : undefined;
        if (end && !routesThrough(bt, id).nodes.has(end.id)) setSelectedLead(null);
        said("Only its routes are shown. Show everything brings the rest back.");
        break;
      }
      case "everything":
        change({ kind: "clear" });
        said("Everything is shown again.");
        break;
      case "cut":
      case "uncut": {
        // A chosen lead in the branch is let go: its route would otherwise stay drawn.
        const end = selectedLead !== null ? nodeForLead(bt, selectedLead) : undefined;
        if (item.action === "cut" && end && onwardOf(bt, id).has(end.id)) setSelectedLead(null);
        if (item.action === "cut") untick(onwardOf(bt, id));
        change({ kind: "cut", id, on: item.action === "cut" });
        said(item.action === "cut" ? "What follows it is hidden; the amount is written on it." : "What follows it is shown again.");
        break;
      }
      case "pin":
      case "unpin":
        controls.current?.pin(id, item.action === "pin");
        said(item.action === "pin" ? "Pinned where it stands." : "Unpinned.");
        break;
      case "open-group":
        expand(id);
        break;
      case "open-noted":
        expand(display.noted.get(id)!.id);
        break;
      case "close-group": {
        const g = openedGroupOf(id);
        if (g) {
          setExpanded((cur) => new Set([...cur].filter((x) => x !== g)));
          setSelection(null);
          said("The group is closed again.");
        }
        break;
      }
      case "mark":
      case "unmark":
        change({ kind: "mark", id, colour: item.action === "mark" ? item.colour! : null });
        said(item.action === "mark" ? `Marked ${MARK_WORDS[item.colour!].toLowerCase()}.` : "The mark is removed.");
        break;
      case "finding":
        // The details' own form, opened with the point chosen.
        setSelection({ type: "node", id });
        setPicked(true);
        setTimeout(() => document.querySelector<HTMLButtonElement>(".details [data-act=add-finding]")?.click(), 60);
        break;
      case "note":
        // The card's own note, opened with the point chosen (kept in the case, as yours).
        setSelection({ type: "node", id });
        setPicked(true);
        setTimeout(() => document.querySelector<HTMLButtonElement>(".details [data-act=item-note]")?.click(), 60);
        break;
      case "copy": {
        const text = node?.address ?? node?.txid ?? "";
        if (text)
          void navigator.clipboard?.writeText(text).then(
            () => said(node?.address ? "The address is copied." : "The transaction id is copied."),
            () => said("It could not be copied here."),
          );
        break;
      }
      case "fly":
        setFlyTo({ id });
        break;
      case "follow":
        if (m.next) followAt(id, m.next, m.leadIndex);
        break;
      case "show-follow": {
        const f = fl.at(id);
        if (f !== null) revealFollowed(f);
        break;
      }
      case "busy":
        // Its details say why, with the form to raise the limit.
        setSelection({ type: "node", id });
        setPicked(true);
        break;
      case "trace":
      case "address":
        // Links: the page opens.
        break;
    }
  };
  /** The drawn points whose trace can be followed on this board, as their menus have it; and the
   * ends of the same kind where it cannot, with the reason: too busy for the trace's limit. */
  const followable: string[] = [];
  const busy = new Map<string, string>();
  for (const n of fl.full ? [] : bt.graph.nodes) {
    if (!n.lead || display.nodeOf.get(n.id) !== n.id || fl.at(n.id) !== null) continue;
    const o = own(n.id);
    const lead = o?.node?.lead ? o.t.leads[o.node.lead.index] : undefined;
    if (!o?.node || !lead) continue;
    const next = nextTrace(o.t, o.node, lead);
    if (next && isFollowRoute(next.route)) followable.push(n.id);
    const why = next ? null : tooBusyToFollow(o.t, lead);
    if (why) busy.set(n.id, why);
  }
  return {
    menu,
    open,
    pick,
    close: () => setMenu(null),
    /** What a point of the graph offers now, for its bar and its +. */
    actions: (id: string) => menuFor({ id, at: { x: 0, y: 0 }, in: "graph" }),
    act: (id: string, item: MenuItem) => {
      const m: MenuAt = { id, at: { x: 0, y: 0 }, in: "graph" };
      pick({ ...m, ...menuFor(m) }, item);
    },
    followable,
    busy,
  };
}
