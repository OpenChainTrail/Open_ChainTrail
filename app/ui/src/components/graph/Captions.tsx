// The captions drawn over the graph (names.ts), and the one of what is under the pointer.

import type { Named, Peek } from "./names";

export function Captions({ named, peek }: { named: readonly Named[]; peek: Peek | null }) {
  return (
    <>
      {named.length > 0 && (
        // The same words as each point's own caption, which the walk with the keys says.
        <div className="graph-names" aria-hidden="true">
          <svg className="graph-name-lines">
            {named.map((n) => n.line && n.id !== peek?.id && <line key={n.id} data-id={n.id} x1={n.line.x1} y1={n.line.y1} x2={n.line.x2} y2={n.line.y2} />)}
          </svg>
          {named
            .filter((n) => n.id !== peek?.id)
            .map((n) => (
              <div key={n.id} className="graph-name" data-id={n.id} style={{ left: n.x, top: n.y }}>
                {n.lines.map((l, i) => (
                  <span key={i}>{l}</span>
                ))}
              </div>
            ))}
        </div>
      )}
      {peek && (
        <div
          className={peek.edge ? "graph-peek edge" : "graph-peek"}
          style={{ left: peek.x, top: peek.y }}
          aria-hidden="true"
          data-peek={peek.id}
        >
          {peek.text}
        </div>
      )}
    </>
  );
}
