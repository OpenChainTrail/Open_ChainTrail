// "Good to know" (ADR-0167, ADR-0188): what has to be known before relying on the answer, one short line each.
// A line opens only where it holds more records (two look-alike addresses, a court document's claims).

import type { ReactNode, RefObject } from "react";

export interface KnowItem {
  key: string;
  line: ReactNode;
  /** Records behind the line, never an explanation of it. */
  body?: ReactNode;
}

export function StoryKnow({ items, more, moreRef }: { items: readonly KnowItem[]; more: ReactNode | null; moreRef: RefObject<HTMLDetailsElement | null> }) {
  if (items.length === 0 && !more) return null;
  return (
    <section className="story-know" aria-label="Good to know">
      <h2 className="story-part">Good to know</h2>
      {items.map((k) =>
        k.body ? (
          <details key={k.key} data-know={k.key}>
            <summary>{k.line}</summary>
            <div>{k.body}</div>
          </details>
        ) : (
          <p key={k.key} data-know={k.key}>
            {k.line}
          </p>
        ),
      )}
      {more && (
        <details className="story-more" ref={moreRef}>
          <summary>Details</summary>
          <div>{more}</div>
        </details>
      )}
    </section>
  );
}
