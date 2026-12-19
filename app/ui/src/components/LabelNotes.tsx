// What the label data says of a trace's start and of its sanctions labels' dates (review 5,
// investigator findings 6 and 8; `lib/labelNotes.ts`). The short form first, the rest on click
// (ADR-0055); a label is said as a label, a comparison of dates as one of dates.

import { LISTING_GUIDE, listingNotes, type ListingNote } from "../lib/labelNotes";
import { shortId } from "../lib/format";
import { categoryName } from "../lib/meaning";
import type { Trace } from "../lib/model";
import { Basis } from "./bits";

/** The start's label, where the trace's record has none for it: one line in the Story. */
export function StartLabelLine({ trace }: { trace: Trace }) {
  const l = trace.startLabels[0];
  if (!l) return null;
  const where = trace.direction === "forward" ? "The trace starts at" : "The payment traced back went to";
  return (
    <p className="story-sub start-label">
      {where} an address labelled “{l.entity || categoryName(l.category)}” ({categoryName(l.category)}, <span className="mono">{shortId(l.address)}</span>){" "}
      <Basis claim={l.claim} />
    </p>
  );
}

function ListingLine({ n }: { n: ListingNote }) {
  return (
    <>
      <strong>{n.entity}</strong>: {n.dates} (the “{n.pack}” pack). {n.against}
    </>
  );
}

/** The listing dates of the trace's sanctions labels, beside the traced transfers' dates there.
 * `addresses`: only those addresses' notes (a point's details, the labels passed through). */
export function ListingNotice({ trace, addresses }: { trace: Trace; addresses?: (string | null)[] }) {
  const notes = addresses ? listingNotes(trace).filter((n) => addresses.includes(n.address)) : listingNotes(trace);
  if (notes.length === 0) return null;
  return (
    <div className="listing-notes small" role="note">
      {notes.length === 1 ? (
        <p>
          <ListingLine n={notes[0]!} />
        </p>
      ) : (
        <ul>
          {notes.map((n) => (
            <li key={`${n.address}|${n.pack}|${n.entity}`}>
              <ListingLine n={n} />
            </li>
          ))}
        </ul>
      )}
      <details className="fold">
        <summary>What these dates show</summary>
        <p>{LISTING_GUIDE}</p>
      </details>
    </div>
  );
}
