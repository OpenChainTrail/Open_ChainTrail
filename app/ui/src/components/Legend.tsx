// Graph legend: shape + colour per meaning, and how edges are drawn. Only the marks on the graph
// now (`legendMarks` in lib/legend.ts), so it is short and always true of the picture; open, it is a
// strip under the graph, never over a point.

import { traceMark } from "../lib/join";
import { CROSS_ORDER, type CrossStatus } from "../lib/cross";
import { GLYPHS, LABELLED_GLYPH, SIGNS, type Sign, signName } from "../lib/glyphs";
import { type Display, NODE_SHAPES } from "../lib/graph";
import { legendMarks } from "../lib/legend";
import { drawnName, NODE_STYLES, type NodeStyleKey } from "../lib/meaning";
import { CrossMark } from "./CrossDetails";
import { Term } from "./Term";

/** What each cross-chain link's marker says. */
const CROSS_LEGEND: Record<CrossStatus, string> = {
  arrived: "arrived: the other chain shows the funds delivered (filled arrow)",
  recorded: "recorded by the bridge, arrival not read (hollow arrow)",
  not_delivered: "recorded, but not delivered on the other chain (bar)",
  not_known: "no record tied to the transfer: recipient not known (circle)",
};

/** Meanings the glossary explains. */
const NODE_TERMS: Partial<Record<NodeStyleKey, string>> = {
  seed: "seed",
  sanctioned: "sanctioned",
  unidentified: "unidentified-service",
  busy: "busy",
  contract: "contract",
  at_rest: "at-rest",
  unexplored: "not-followed",
  swap: "swap",
  origin: "origin",
  mining: "mining",
  remote: "cross-chain-link",
};

function points(n: number, r: number, rot = -Math.PI / 2): string {
  return Array.from({ length: n }, (_, i) => {
    const a = rot + (i * 2 * Math.PI) / n;
    return `${8 + r * Math.cos(a)},${8 + r * Math.sin(a)}`;
  }).join(" ");
}

export function ShapeIcon({ k, sign = null }: { k: NodeStyleKey; sign?: Sign | null }) {
  const glyph = sign ? SIGNS[sign] : GLYPHS[k];
  const fill = `var(--n-${k})`;
  const shape = NODE_SHAPES[k];
  const common = { fill, stroke: "var(--surface)", strokeWidth: 1 };
  const dashed = !sign && (k === "unidentified" || k === "busy") ? { stroke: "var(--ink)", strokeDasharray: "2 1.5" } : {};
  const rest =
    k === "at_rest" ? { fillOpacity: 0.35, stroke: fill, strokeWidth: 2.5 } : k === "unexplored" ? { fillOpacity: 0.35, stroke: "var(--muted)", strokeDasharray: "1 1.5" } : {};
  let el;
  switch (shape) {
    case "diamond":
      el = <polygon points="8,1 15,8 8,15 1,8" {...common} />;
      break;
    case "octagon":
      el = <polygon points={points(8, 7, Math.PI / 8)} {...common} />;
      break;
    case "hexagon":
      el = <polygon points={points(6, 7, 0)} {...common} />;
      break;
    case "round-pentagon":
      el = <polygon points={points(5, 7)} {...common} />;
      break;
    case "barrel":
      el = <rect x="2" y="1.5" width="12" height="13" rx="5" {...common} />;
      break;
    case "round-tag":
      el = <polygon points="1,3 11,3 15,8 11,13 1,13" {...common} />;
      break;
    case "concave-hexagon":
      el = <polygon points="1,2.5 15,2.5 12,8 15,13.5 1,13.5 4,8" {...common} />;
      break;
    case "round-rectangle":
      el = <rect x="1.5" y="3" width="13" height="10" rx="2.5" {...common} {...dashed} />;
      break;
    case "rhomboid":
      el = <polygon points="5,3 15,3 11,13 1,13" {...common} />;
      break;
    default:
      el = <circle cx="8" cy="8" r="6" {...common} {...rest} />;
  }
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      {el}
      {glyph && (
        <path d={glyph} transform="translate(3.5 3.5) scale(0.375)" fill="none" stroke="var(--surface)" strokeWidth={2.6} strokeLinecap="round" strokeLinejoin="round" />
      )}
    </svg>
  );
}

// Closed by default so it does not cover the graph; the choice is remembered.
const LEGEND_KEY = "chaintrail.legend.open";
function legendOpen(): boolean {
  try {
    return window.localStorage.getItem(LEGEND_KEY) === "1";
  } catch {
    return false;
  }
}
function rememberLegend(open: boolean) {
  try {
    window.localStorage.setItem(LEGEND_KEY, open ? "1" : "0");
  } catch {
    // Storage blocked: the legend just opens closed next time.
  }
}

export function Legend({ display, chain, lit, chosen }: {
  /** The graph as drawn. */
  display: Display;
  chain: string;
  /** A route is lit on it. */
  lit: boolean;
  /** Something on it is chosen. */
  chosen: boolean;
}) {
  const on = legendMarks(display);
  const account = chain !== "bitcoin";
  return (
    <details
      className="legend"
      open={legendOpen()}
      onToggle={(e) => rememberLegend((e.currentTarget as HTMLDetailsElement).open)}
    >
      <summary>Legend</summary>
      <ul>
        {on.pictures.map(({ key: k, sign }) => (
          <li key={`${k} ${sign}`} title={sign ? undefined : NODE_STYLES[k].description}>
            <ShapeIcon k={k} sign={sign} />
            {sign ? signName(sign) : NODE_TERMS[k] ? <Term id={NODE_TERMS[k]}>{NODE_STYLES[k].name}</Term> : NODE_STYLES[k].name}
          </li>
        ))}
        {on.labelledStop && (
          <li title="The trace stopped at a limit here, at an address a label names: the label is a lead, not proof">
            <svg width="16" height="16" aria-hidden="true">
              <circle cx="8" cy="8" r="6.5" fill="var(--n-labelled)" stroke="var(--ink)" strokeWidth="1" strokeDasharray="1 1.5" />
              <path d={LABELLED_GLYPH} transform="translate(4 4) scale(0.33)" fill="none" stroke="var(--surface)" strokeWidth={2.6} strokeLinecap="round" strokeLinejoin="round" />
            </svg>
            {drawnName("labelled")}
          </li>
        )}
        {on.groups && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <circle cx="8" cy="8" r="5.5" fill="var(--n-address)" stroke="var(--muted)" strokeWidth="2.5" strokeDasharray="0" />
              <circle cx="8" cy="8" r="7.2" fill="none" stroke="var(--muted)" strokeWidth="1" />
            </svg>
            {display.mainOnly ? "Ends that read the same, drawn as one (click to open)" : "Group of smaller branches (click to open)"}
          </li>
        )}
        {on.bundles && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <circle cx="8" cy="8" r="5.5" fill="var(--n-address)" stroke="var(--muted)" strokeWidth="2.5" strokeDasharray="0" />
              <circle cx="8" cy="8" r="7.2" fill="none" stroke="var(--muted)" strokeWidth="1" />
            </svg>
            {account ? "“+57 points”" : "“+57 addresses”"}: what leaves the main route there (click to open its largest route)
          </li>
        )}
        {on.runs && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <rect x="1" y="5" width="14" height="6" rx="3" fill="var(--surface)" stroke="var(--trail)" strokeWidth="1.5" strokeDasharray="2.5 1.5" />
            </svg>
            Addresses in a row (click to open)
          </li>
        )}
        <li>
          <svg width="16" height="16" aria-hidden="true">
            <line x1="1" y1="8" x2="15" y2="8" stroke="var(--trail)" strokeWidth="2.5" />
          </svg>
          {account
            ? 'Funds moved, in the asset of the point they leave (thicker = more; "(3 tx)" = 3 transfers combined)'
            : 'Funds moved (thicker = more; "(3 tx)" = 3 transfers combined)'}
        </li>
        {on.swap && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <line x1="1" y1="8" x2="15" y2="8" stroke="var(--trail)" strokeWidth="2.5" strokeDasharray="1.5 2" />
            </svg>
            <span>
              Into and out of a swap: the value continues in another asset (an <Term id="allocation">allocation</Term>)
            </span>
          </li>
        )}
        {CROSS_ORDER.filter((s) => on.cross.has(s)).map((s) => (
          <li key={s}>
            <CrossMark status={s} />
            <span>
              <Term id="cross-chain-link">Cross-chain link</Term>, {CROSS_LEGEND[s]}
            </span>
          </li>
        ))}
        {on.followed.length > 0 && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <line x1="1" y1="8" x2="15" y2="8" stroke="var(--trail)" strokeWidth="2.5" strokeDasharray="1 3" strokeLinecap="round" />
            </svg>
            <span>
              Dotted, a number where it begins ({on.followed.map(traceMark).join(" ")}): a trace you followed on from a point, its own result
            </span>
          </li>
        )}
        {on.change && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <line x1="1" y1="8" x2="15" y2="8" stroke="var(--trail)" strokeWidth="2.5" strokeDasharray="4 2" />
            </svg>
            <span>
              Likely <Term id="change">change</Term> back to the sender (inferred)
            </span>
          </li>
        )}
        {on.inferred && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <rect x="2" y="3" width="12" height="10" rx="2.5" fill="none" stroke="var(--ink)" strokeWidth="1.5" strokeDasharray="2 1.5" />
            </svg>
            <span>
              Dashed outline: identified by <Term id="inference">inference</Term>
            </span>
          </li>
        )}
        {on.labelled && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <circle cx="8" cy="8" r="4" fill="var(--n-exchange)" />
              <circle cx="8" cy="8" r="6.5" fill="none" stroke="var(--ink)" strokeWidth="1.2" opacity="0.7" />
            </svg>
            <span>
              Outer ring: named by a <Term id="label">label</Term> (how sure it is, in the details)
            </span>
          </li>
        )}
        {on.hidden && (
          <li>
            <span aria-hidden="true" className="mono" style={{ fontSize: "var(--text-xs)", width: 16 }}>
              +
            </span>
            {account ? '"+1.2 ETH hidden"' : '"+1.2 BTC hidden"'}: funds moving on through flows hidden by the slider
          </li>
        )}
        {lit && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <line x1="0" y1="8" x2="16" y2="8" stroke="var(--route)" strokeWidth="9" opacity="0.2" />
                <line x1="0" y1="8" x2="16" y2="8" stroke="var(--route)" strokeWidth="3.5" />
            </svg>
            The route to the chosen end
          </li>
        )}
        {chosen && (
          <li>
            <svg width="16" height="16" aria-hidden="true">
              <circle cx="8" cy="8" r="3.5" fill="var(--n-address)" />
              <circle cx="8" cy="8" r="6.4" fill="none" stroke="var(--select)" strokeWidth="2.4" />
            </svg>
            Heavy ring: what you chose
          </li>
        )}
      </ul>
    </details>
  );
}
