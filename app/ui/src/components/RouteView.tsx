// The Route view (ADR-0036 stage 4c): the selected lead's route as a table, one row per
// transfer in the order the funds moved, saying for each amount whether it is an on-chain fact
// or an allocation, and where on the way that changes.
//
// The rows are the lines the graph highlights for the lead (lib/routeTable.ts): choosing a
// row selects its line, and a line chosen on the graph marks its row.

import { afterLengthText, mainRouteHops, rowsLengthText } from "../lib/story";
import { type RefObject, useEffect, useId, useMemo, useRef, useState } from "react";
import { CHAIN_NAMES } from "../lib/assets";
import { CROSS_NAMES, crossLabel } from "../lib/cross";
import { formatShare, formatUtc, shortId } from "../lib/format";
import { stepOf, type Trace, RULE_NAMES, changeAlsoEnd, addressHref, assetKey, foundBySpend, leadName, txHref } from "../lib/model";
import { useAdvanced } from "../lib/level";
import { hopsBeyond } from "../lib/meaning";
import { shortLabel } from "../lib/names";
import { type RouteEnd, type RouteRow, LONG_GAP, basisWords, days, routeTable, rowWhat, skippedText } from "../lib/routeTable";
import { Amount, Id } from "./bits";
import { CrossMark } from "./CrossDetails";
import { useFindingDrag } from "./FindingsTray";
import { transferDragged } from "../lib/findingDrop";
import { Term } from "./Term";
import { TransitMap } from "./TransitMap";

function End({ trace, end }: { trace: Trace; end: RouteEnd }) {
  // Who receives on another chain: the recipient in one piece (in full on hover; not linked,
  // it is not an address of this chain), then how far that is known.
  const cross = end.kind === "remote" ? trace.graph.nodes.find((n) => n.id === end.node)?.cross : undefined;
  if (cross?.recipient) {
    return (
      <>
        <Id value={cross.recipient} short copy={false} /> <span className="route-name">{crossLabel(cross).split("\n")[1]}</span>
      </>
    );
  }
  // An unlabelled address is named by its own short form: the linked id says it once.
  const plain = end.address !== null && end.name === shortId(end.address, 8, 6);
  // A court caption by its first words (ADR-0068): the row's short id tells points apart, and
  // the whole caption is in the details when the row is chosen.
  const short = shortLabel(end.name);
  return (
    <>
      {!plain && (
        <span className="route-name" title={short !== end.name ? end.name : undefined}>
          {short}
          {end.weak && " (Low)"}
        </span>
      )}
      {end.address && (
        <>
          {!plain && " "}
          <Id value={end.address} short href={addressHref(trace, end.address)} copy={false} />
        </>
      )}
      {end.seed && (
        <>
          {" "}
          <span className="route-start">start of the trace</span>
        </>
      )}
    </>
  );
}

function When({ trace, row }: { trace: Trace; row: RouteRow }) {
  if (row.cross) {
    if (row.time === null) return <span className="muted">{row.cross.status === "arrived" ? "time not recorded" : "no arrival read"}</span>;
    return (
      <>
        {formatUtc(row.time)}
        <span className="route-held">arrived on the other chain{row.held !== null ? `, ${days(row.held)} after it was paid into the bridge` : ""}</span>
      </>
    );
  }
  if (row.time === null) return <span className="muted">{trace.chain === "bitcoin" ? "unconfirmed or not fetched" : "time not recorded"}</span>;
  return (
    <>
      {formatUtc(row.time)}
      {row.held !== null && row.held >= LONG_GAP && <strong className="route-held">after {days(row.held)} at the sender</strong>}
    </>
  );
}

/** Whether a box that scrolls sideways has more to its right now: for the cue beside the Route
 * table, so a cut-off table is never a silent one (the UI layout convention: a panel scrolls
 * inside itself, with a visible sign). */
function useMoreRight(ref: RefObject<HTMLElement | null>, dep: unknown): boolean {
  const [more, setMore] = useState(false);
  useEffect(() => {
    const box = ref.current;
    if (!box) return void setMore(false);
    const read = () => setMore(box.scrollLeft + box.clientWidth < box.scrollWidth - 1);
    read();
    box.addEventListener("scroll", read, { passive: true });
    const watch = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(read);
    watch?.observe(box);
    if (box.firstElementChild) watch?.observe(box.firstElementChild);
    return () => {
      box.removeEventListener("scroll", read);
      watch?.disconnect();
    };
  }, [ref, dep]);
  return more;
}

export function RouteView({
  trace,
  lead: leadIndex,
  selected,
  onSelect,
  onChooseLead,
}: {
  trace: Trace;
  /** The lead whose route is shown (null: none selected). */
  lead: number | null;
  /** The graph lines selected now: their rows are marked. */
  selected: ReadonlySet<string>;
  /** A row was chosen: its graph line. */
  onSelect: (edge: string) => void;
  /** Given on the Route tab: the map of the largest routes is drawn above the table, and the end
   * of a line chooses its lead. */
  onChooseLead?: (i: number) => void;
}) {
  const t = trace;
  const heading = useId();
  const scroll = useRef<HTMLDivElement>(null);
  const moreRight = useMoreRight(scroll, leadIndex);
  const advanced = useAdvanced();
  const unit = advanced ? "hop" : "step";
  const dragProps = useFindingDrag();
  // Built once per trace and lead, not at every render (a selection or a hover).
  const table = useMemo(() => (leadIndex !== null ? routeTable(t, leadIndex) : null), [t, leadIndex]);
  const lead = leadIndex !== null ? t.leads[leadIndex] : undefined;
  const forward = t.direction === "forward";
  const map = onChooseLead ? <TransitMap trace={t} lead={leadIndex} onChooseLead={onChooseLead} /> : null;
  if (!table || !lead) {
    return (
      <section className="route-view" aria-labelledby={heading}>
        {map}
        <h3 id={heading}>{forward ? "Route to a lead" : "Route from a lead"}</h3>
        <p className="muted">
          {t.leads.length === 0
            ? "This trace has no leads."
            : "Choose a lead in the list to see its route here: every transfer by which the traced funds reached it, in order, with how each amount is known."}
        </p>
      </section>
    );
  }
  const account = t.chain !== "bitcoin";
  const transfers = table.rows.filter((r) => !r.cross).length;
  // A service found by the transaction that moved funds on from it: its last hop is not a row.
  const spend = foundBySpend(t, lead);
  // Other leads at the same point: the map names their share together (ADR-0067, ADR-0068).
  const together = (() => {
    const n = t.graph.nodes.find((x) => x.lead && (x.lead.index === leadIndex || x.lead.others.includes(leadIndex!)));
    return n?.lead && n.lead.others.length > 0 ? { count: n.lead.others.length + 1, equiv: n.lead.equiv } : null;
  })();
  const first = table.allocatedFrom !== null ? table.rows[table.allocatedFrom]! : null;
  const start = lead.path[0];
  // One chain unless a cross-chain link is on the route: then each row says its chain.
  const crossing = table.rows.some((r) => r.cross);
  const columns = crossing ? 8 : 7;
  // At Standard the count is said so that it agrees with the numbers of the rows; at Advanced it is the trace's.
  const length = rowsLengthText(t, lead, table);
  return (
    <section className="route-view" aria-labelledby={heading}>
      {map}
      <div className="route-head">
        <h3 id={heading}>{forward ? "Route to" : "Route from"}: {leadName(lead, advanced)}</h3>
        <p className="small">
          <Amount units={lead.amount} asset={lead.asset} /> <span className="muted">{formatShare(lead.equiv, t.shareBase)}</span>
          {/* Beside its own share, so the map's larger one for the point does not read as a contradiction. */}
          {together && (
            <span className="muted">
              {" "}
              (one of {together.count} {account ? "leads" : "coins"} that end here, {formatShare(together.equiv, t.shareBase)} together, as the map above
              says)
            </span>
          )}{" "}
          {forward ? "reached it" : "came from it"}
          {lead.hops > 0 || (!advanced && length.shown > 0) ? (
            <>
              {" "}
              after{" "}
              <Term id="hop">{advanced ? afterLengthText(lead.hops, mainRouteHops(table.rows), unit) : length.text}</Term>
              {hopsBeyond(advanced ? lead.hops : length.shown, t.config.maxHops)}
              {spend && (
                <>
                  {" "}
                  (the last is transaction <Id value={spend.txid} short href={txHref(t, spend.txid)} copy={false} />, which moved the funds on from
                  it and shows it is a service; it is not a row of the table)
                </>
              )}
            </>
          ) : (
            " at the start of the trace"
          )}
          {!advanced && length.apart && ` (${length.apart})`}
          . {transfers === 1 ? "1 transfer" : `${transfers} transfers`} on the way
          {table.span !== null && table.span > 0 ? `, over ${days(table.span)}` : ""}.
          {(advanced || !forward) && table.skipped.length > 0 && (
            <span className="muted">
              {" "}
              {skippedText(table.skipped, advanced ? "Hop" : "Step")}
            </span>
          )}
          {start && (
            <>
              {" "}
              The trace starts at transaction <Id value={start} short href={txHref(t, start)} copy={false} />
              {table.startTime !== null ? ` (${formatUtc(table.startTime)})` : ""}.
            </>
          )}
        </p>
        {table.rows.length > 0 && (
          <details className="fold">
            <summary>How to read this table</summary>
            <p className="small">
              Each row is one transfer on the <Term id="route">route</Term>, in the order the funds moved
              {forward ? "" : " (traced back: the sources first, the payment traced last; the steps count back from it)"}, with the traced amount it carried. Funds
              split and join on the way, so a row can carry more than {forward ? "reached" : "came from"} this lead.
              {table.branches && ` Rows with the same ${unit} number are side by side: the funds took more than one way.`}
              {!crossing && ` Every row is on ${CHAIN_NAMES[t.chain]}.`}
            </p>
          </details>
        )}
      </div>
      {table.rows.length === 0 ? (
        <p className="muted">No transfer lies between the start of the trace and this lead: the funds are where the trace starts.</p>
      ) : (
        <div className={`route-scroll-wrap${moreRight ? " more-right" : ""}`}>
        {moreRight && (
          <p className="route-more-cue small" data-route-more>
            More columns to the right: scroll the table sideways <span aria-hidden="true">→</span>
          </p>
        )}
        <div className="route-scroll" role="region" aria-label="Route table" tabIndex={0} ref={scroll}>
          <table className={`ledger route-table${crossing ? " route-crossing" : ""}`}>
            <thead>
              <tr>
                <th scope="col" title={advanced ? "Transfers from the start of the trace, as the trace counts them" : "The transfers of this route, in order from the start of the trace"}>
                  {advanced ? "Hop" : "Step"}
                </th>
                {/* The amount second, so that a board narrower than the table still shows it
                    (ADR-0089: it was the sixth column, cut off beside the results panel). */}
                <th scope="col" className="num">
                  Traced amount<span className="route-known-under"> and how it is known</span>
                </th>
                <th scope="col">When, and the transaction</th>
                <th scope="col">From</th>
                <th scope="col">To</th>
                <th scope="col">What</th>
                <th scope="col" className="route-known">
                  How the amount is known
                </th>
                {crossing && <th scope="col">Chain</th>}
              </tr>
            </thead>
            <tbody>
              {table.rows.flatMap((r, i) => {
                const on = selected.has(r.edge);
                const what = rowWhat(r) + changeAlsoEnd(t, r.role, r.to.address);
                const known = (
                  <>
                    <span className={r.basis === "allocation" ? "tag-allocated" : "route-fact"}>{basisWords(t, r.basis)}</span>
                    {r.certain !== null && (
                      <div className="small muted">
                        at least <Amount units={r.certain} asset={r.asset} /> whatever the rule
                      </div>
                    )}
                    {r.cross && <div className="small muted">the traced part of the transfer into the bridge</div>}
                  </>
                );
                const out = [];
                if (first && i === table.allocatedFrom) {
                  out.push(
                    <tr key="allocated" className="route-note">
                      <td colSpan={columns}>
                        {/* As wide as the visible table, not the whole of a wide one: read without scrolling sideways. */}
                        <div className="route-note-text">
                          <strong>
                            From here on, amounts can be <Term id="allocation">allocations</Term>.
                          </strong>{" "}
                          {first.mixedIn ? (
                            <>
                              The traced funds were mixed with other funds{account ? " or swapped" : ""} in transaction{" "}
                              <Id value={first.mixedIn} short href={txHref(t, first.mixedIn)} copy={false} />.{" "}
                            </>
                          ) : first.role.role === "seed" ? (
                            "This trace goes on from an earlier one, which counted only a share of the payment it starts from. "
                          ) : (
                            // No mixing is recorded: only say what is (another asset; else the rule alone).
                            assetKey(first.asset) !== assetKey(t.seedAsset) && "The traced funds were swapped for another asset. "
                          )}
                          {account && t.rule === "poison"
                            ? "Under the Poison rule every payment made while traced funds were held counts as fully traced, so an amount from here on is an upper bound"
                            : `An amount from here on is what the ${RULE_NAMES[t.rule]} rule counts as traced in a payment`}
                          : it does not say these are the same coins. Each row says which it is.
                        </div>
                      </td>
                    </tr>,
                  );
                }
                out.push(
                  <tr
                    key={r.edge}
                    className={`clickable${on ? " selected" : ""}${r.cross ? " route-cross" : ""}`}
                    aria-current={on ? "true" : undefined}
                    data-edge={r.edge}
                    {...dragProps(r.cross || !r.txid ? null : transferDragged(t.chain, r.txid))}
                    onClick={(e) => {
                      // Links and buttons in the row do their own thing.
                      if ((e.target as HTMLElement).closest("a, button")) return;
                      onSelect(r.edge);
                    }}
                  >
                    <td>
                      <button
                        type="button"
                        className="linklike route-pick"
                        aria-label={`${advanced ? "Hop" : "Step"} ${advanced ? stepOf(t, r.hop) : r.step}: ${what}. Show its details`}
                        aria-pressed={on}
                        onClick={() => onSelect(r.edge)}
                      >
                        {advanced ? stepOf(t, r.hop) : r.step}
                      </button>
                    </td>
                    <td className="num">
                      <Amount units={r.amount} asset={r.asset} />
                      {r.whole !== null && r.whole > r.amount && (
                        <div className="small muted" data-route-whole>
                          of a <Amount units={r.whole} asset={r.asset} /> {account ? "transfer" : "output"}
                        </div>
                      )}
                      <div className="small muted">
                        {assetKey(r.asset) !== assetKey(t.seedAsset) ? (
                          <>
                            stands for <Amount units={r.equiv} asset={t.seedAsset} />
                          </>
                        ) : (
                          formatShare(r.equiv, t.shareBase)
                        )}
                      </div>
                      {/* In a narrow board how the amount is known goes under it, and its column is left out (ADR-0085). */}
                      <div className="route-known-under">{known}</div>
                    </td>
                    <td>
                      <When trace={t} row={r} />
                      <div>
                        <Id value={r.txid} short href={txHref(t, r.txid)} copy={false} />
                      </div>
                    </td>
                    <td>
                      <End trace={t} end={r.from} />
                    </td>
                    <td>
                      <End trace={t} end={r.to} />
                    </td>
                    <td>
                      {r.cross ? (
                        <>
                          <CrossMark status={r.cross.status} /> <Term id="cross-chain-link">Cross-chain link</Term>
                          <div className="small">{CROSS_NAMES[r.cross.status]}</div>
                        </>
                      ) : (
                        what
                      )}
                    </td>
                    <td className="route-known">{known}</td>
                    {crossing && (
                      <td>
                        {CHAIN_NAMES[t.chain]}
                        {r.cross && ` to ${crossChain(t, r)}`}
                      </td>
                    )}
                  </tr>,
                );
                return out;
              })}
            </tbody>
          </table>
        </div>
        </div>
      )}
    </section>
  );
}

/** The chain a link leads to, where this app read it; else said to be the bridge's label. */
function crossChain(t: Trace, r: RouteRow): string {
  const chain = t.graph.nodes.find((n) => n.id === r.to.node)?.cross?.chain;
  return chain ? CHAIN_NAMES[chain] : "another chain (per the bridge's label)";
}
