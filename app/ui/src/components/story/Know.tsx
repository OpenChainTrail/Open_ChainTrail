// "Good to know" (ADR-0167): what has to be known before relying on the answer, a line each, that opens
// its whole words. Last, what the blockchain shows and what a trace cannot know.

import type { ReactNode, RefObject } from "react";
import type { StoryRoute } from "../../lib/story";

export interface KnowItem {
  key: string;
  line: ReactNode;
  body: ReactNode;
}

export function StoryKnow({ items, story, more, moreRef }: { items: readonly KnowItem[]; story: StoryRoute | null; more: ReactNode | null; moreRef: RefObject<HTMLDetailsElement | null> }) {
  return (
    <section className="story-know" aria-label="Good to know">
      <h2 className="story-part">
        Good to know{items.length > 0 && <span className="muted"> {items.length}</span>}
      </h2>
      {items.map((k) => (
        <details key={k.key} data-know={k.key}>
          <summary>{k.line}</summary>
          <div>{k.body}</div>
        </details>
      ))}
      {story && (
        <details className="story-knowledge">
          <summary>What the blockchain shows, and what this trace cannot know</summary>
          <div>
            <div className="story-known">
              <h3>Known from the blockchain</h3>
              <ul>
                {story.known.map((k) => (
                  <li key={k}>{k}</li>
                ))}
              </ul>
            </div>
            {story.notKnown.length > 0 && (
              <div className="story-unknown">
                <h3>Not known from this trace</h3>
                <ul>
                  {story.notKnown.map((k) => (
                    <li key={k}>{k}</li>
                  ))}
                </ul>
              </div>
            )}
          </div>
        </details>
      )}
      {more && (
        <details className="story-more" ref={moreRef}>
          <summary>More about this answer</summary>
          <div>{more}</div>
        </details>
      )}
    </section>
  );
}
