// "Find and filter" beside the graph (ADR-0146): the list of every place the money ended, searched,
// narrowed to a kind and ticked (a tick draws its route), opened by its tab, by a group of the
// graph (only what is in it) or by "Find in graph". What is ticked can be shown alone, hidden, drawn
// as one or marked (`SeveralActions`). Display only: no lead, amount or share changes.

import { type KeyboardEvent, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { type End, type EndOrder, type Ends, filterEnds, onTheWay } from "../../lib/ends";
import { formatInt, formatShare, formatUtcDate, plural, shortId } from "../../lib/format";
import { useAdvanced } from "../../lib/level";
import { type Trace, leadName, saysConfidence } from "../../lib/model";
import { shortLabel } from "../../lib/names";
import { leadPayment } from "../../lib/routeTable";
import { Amount, Basis, KindIcon, Meter } from "../bits";
import { outcomeCategory, outcomeColour } from "../LeadsPanel";
import type { EndsBoard, Several } from "./several";
import { SeveralActions } from "./severalBar";

/** Rows drawn at first, and with each "Show more". */
const ROWS = 150;

export function EndsPanel({
  trace,
  bt,
  ends,
  board,
  several,
  sideId,
  first,
  selectedLead,
  onChoose,
  onPoint,
  onDetails,
  onOpenGroup,
}: {
  trace: Trace;
  /** The trace on the board, with those followed on from it: what is on the way is looked for in it. */
  bt: Trace;
  ends: Ends;
  board: EndsBoard;
  several: Several;
  sideId: string;
  /** What the results say that has to be read before anything else. */
  first: string | null;
  selectedLead: number | null;
  /** A place's name was pressed: its route on the graph, the list stays. */
  onChoose: (lead: number) => void;
  /** A point on the way was pressed. */
  onPoint: (id: string) => void;
  onDetails: () => void;
  /** Opens the group listed on the graph; null once it is open. */
  onOpenGroup: (() => void) | null;
}) {
  const t = trace;
  const advanced = useAdvanced();
  const { text, kinds, order, within, ticked } = board;
  const typed = useDeferredValue(text);
  const nameOf = useMemo(() => (e: End) => leadName(t.leads[e.leads[0]!]!, advanced), [t, advanced]);
  const inside = within?.ids ?? null;
  const shown = useMemo(() => filterEnds(t, ends, { text: typed, kinds, order, within: inside }, nameOf), [t, ends, typed, kinds, order, inside, nameOf]);
  // A kind's count is of what the search leaves, whatever kinds are chosen.
  const perKind = useMemo(() => {
    const m = new Map<string, number>();
    for (const e of filterEnds(t, ends, { text: typed, kinds: new Set(), order: "largest", within: inside }, nameOf)) m.set(e.kind, (m.get(e.kind) ?? 0) + 1);
    return m;
  }, [t, ends, typed, inside, nameOf]);
  const between = useMemo(() => (within ? [] : onTheWay(bt, ends, typed)), [bt, ends, typed, within]);
  const all = within ? ends.list.filter((e) => within.ids.has(e.node)).length : ends.list.length;
  const [rows, setRows] = useState(ROWS);
  useEffect(() => setRows(ROWS), [typed, kinds, order, within]);
  const list = useRef<HTMLUListElement>(null);
  /** The row the Tab key stops at; the arrow keys go through the rest. */
  const [at, setAt] = useState<string | null>(null);
  const drawn = shown.slice(0, rows);
  const stop = drawn.some((e) => e.key === at) ? at : (drawn[0]?.key ?? null);
  const tickedEnds = ends.list.filter((e) => ticked.has(e.node));
  const total = tickedEnds.reduce((s, e) => s + e.equiv, 0n);
  const place = t.direction === "forward" ? "places it ended" : "places it came from";
  const allTicked = shown.length > 0 && shown.every((e) => ticked.has(e.node));
  const keys = (e: KeyboardEvent<HTMLUListElement>) => {
    const step = { ArrowDown: 1, ArrowUp: -1, Home: -Infinity, End: Infinity }[e.key];
    if (step === undefined) return;
    const boxes = [...(list.current?.querySelectorAll<HTMLInputElement>("input[type=checkbox]") ?? [])];
    const now = boxes.indexOf((e.target as HTMLElement).closest("li")?.querySelector("input") as HTMLInputElement);
    if (now < 0) return;
    e.preventDefault();
    boxes[Math.max(0, Math.min(boxes.length - 1, now + step))]?.focus();
  };
  return (
    <div className="side-scroll ends" role="tabpanel" id={`${sideId}-find`} aria-labelledby={`${sideId}-tab-find`} tabIndex={-1}>
      {first && (
        <p className="small details-first" role="status">
          {first}
        </p>
      )}
      {within && (
        <div className="ends-group">
          <p>
            <strong>In the group you opened</strong>: {within.name}, {formatShare(within.equiv, t.shareBase)} of the traced amount. They are drawn as one to keep the graph readable.
          </p>
          <div className="actions">
            {onOpenGroup && (
              <button type="button" className="btn small" onClick={onOpenGroup}>
                {within.opens}
              </button>
            )}
            <button type="button" className="btn small subtle" onClick={board.everywhere}>
              List every place
            </button>
          </div>
        </div>
      )}
      <input
        type="search"
        className="ends-search"
        aria-label="Find a place by name, address or amount"
        placeholder="Name, address or amount"
        value={text}
        spellCheck={false}
        onChange={(e) => board.setText(e.target.value)}
      />
      <div className="ends-kinds" role="group" aria-label="Kinds of places">
        {ends.kinds
          .filter((k) => (perKind.get(k.key) ?? 0) > 0 || kinds.has(k.key))
          .map((k) => (
            <button key={k.key} type="button" className="ends-kind" aria-pressed={kinds.has(k.key)} onClick={() => board.toggleKind(k.key)}>
              <KindIcon category={outcomeCategory(k)} colour={outcomeColour(t, k)} /> {k.label} <span className="muted">{formatInt(perKind.get(k.key) ?? 0)}</span>
            </button>
          ))}
      </div>
      <div className="ends-head">
        <span role="status">
          {formatInt(shown.length)} of {formatInt(all)} {place}
        </span>
        <label>
          <span className="sr-only">Order</span>
          <select value={order} onChange={(e) => board.setOrder(e.target.value as EndOrder)}>
            <option value="largest">Largest first</option>
            <option value="newest">Newest first</option>
            <option value="name">By name</option>
          </select>
        </label>
      </div>
      {shown.length > 0 && (
        <label className="ends-all small">
          <input type="checkbox" checked={allTicked} onChange={() => board.tick(shown.map((e) => e.node), !allTicked)} /> Tick all {formatInt(shown.length)}: their routes are drawn on the graph
        </label>
      )}
      {shown.length === 0 && <p className="muted small">No place matches{kinds.size > 0 ? " in the kinds chosen" : ""}. Try part of a name, the start or end of an address, or an amount.</p>}
      <ul className="ends-list" ref={list} onKeyDown={keys} aria-label={t.direction === "forward" ? "Places the money ended" : "Places the money came from"}>
        {drawn.map((e) => {
          const lead = t.leads[e.leads[0]!]!;
          const { time } = leadPayment(t, e.leads[0]!);
          const name = nameOf(e);
          const here = selectedLead !== null && e.leads.includes(selectedLead);
          const id = lead.address ?? lead.txid;
          return (
            <li key={e.key} className={here ? "ends-row here" : "ends-row"}>
              <input
                type="checkbox"
                aria-label={`Draw the route to ${name}${id ? `, ${shortId(id)}` : ""}`}
                checked={ticked.has(e.node)}
                tabIndex={e.key === stop ? 0 : -1}
                onFocus={() => setAt(e.key)}
                onChange={(x) => board.tick([e.node], x.target.checked)}
              />
              <button type="button" className="ends-name" aria-current={here || undefined} tabIndex={e.key === stop ? 0 : -1} onFocus={() => setAt(e.key)} onClick={() => onChoose(e.leads[0]!)} title="Show its route on the graph">
                <span>
                  <span className="swatch" style={{ background: outcomeColour(t, ends.kinds.find((k) => k.key === e.kind)!) }} /> {name}
                </span>
              </button>
              <span className="ends-amount">
                {e.amounts.map((a) => (
                  <Amount key={a.asset.contract ?? a.asset.symbol} units={a.amount} asset={a.asset} />
                ))}
                <span className="muted small">{formatShare(e.equiv, t.shareBase)}</span>
                {here && (
                  <button type="button" className="linklike small" onClick={onDetails}>
                    Details
                  </button>
                )}
              </span>
              <span className="ends-where" title={id ?? ""}>
                {id && <span>{shortId(id, 8, 6)}</span>}
                {e.leads.length > 1 && <span>{plural(e.leads.length, t.chain === "bitcoin" ? "coin" : "payment")}</span>}
                {time !== null && <span>{formatUtcDate(time)}</span>}
                {saysConfidence(lead) && <Basis claim={lead.claim} />}
                {saysConfidence(lead) && <Meter confidence={lead.confidence} />}
              </span>
            </li>
          );
        })}
      </ul>
      {shown.length > drawn.length && (
        <button type="button" className="btn small" onClick={() => setRows((n) => n + ROWS)}>
          Show {formatInt(Math.min(ROWS, shown.length - drawn.length))} more
        </button>
      )}
      {between.length > 0 && (
        <details className="fold">
          <summary>{plural(between.length, "match", "matches")} on the way, where no money ended</summary>
          <ul className="ends-list">
            {between.slice(0, rows).map((n) => (
              <li key={n.id} className="ends-row">
                <input type="checkbox" aria-label={`Draw the route to ${n.label}`} checked={ticked.has(n.id)} onChange={(x) => board.tick([n.id], x.target.checked)} />
                <button type="button" className="ends-name" onClick={() => onPoint(n.id)}>
                  <span>{shortLabel(n.label)}</span>
                  <span className="ends-where">{shortId(n.address ?? n.txid ?? n.id, 10, 8)}</span>
                </button>
              </li>
            ))}
          </ul>
          {between.length > rows && (
            <button type="button" className="btn small" onClick={() => setRows((n) => n + ROWS)}>
              Show {formatInt(Math.min(ROWS, between.length - rows))} more
            </button>
          )}
        </details>
      )}
      {ticked.size > 0 && (
        <div className="ends-foot">
          <p role="status">
            {plural(ticked.size, "place")} ticked
            {total > 0n && (
              <>
                , together <Amount units={total} asset={t.seedAsset} /> <span className="muted small">{formatShare(total, t.shareBase)}</span>
              </>
            )}
          </p>
          <div className="actions">
            <SeveralActions ids={[...ticked]} several={several} from="list" />
            <button type="button" className="btn small subtle" onClick={board.clear}>
              Clear
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
