// "How it got there" as a drawing (ADR-0202): the points of the chosen route in a row, the line into each
// with its amount and date, and up to two other parts of the money leaving it. It says nothing the
// route's own steps do not (`storyRoute`); the steps themselves open under it.

import { formatShare, formatUnitsShort, plural, shortId } from "./format";
import { signAt } from "./graph";
import { SIGNS, drawnGlyph } from "./glyphs";
import { drawnStyle } from "./meaning";
import { type MLead, type Trace, saysConfidence } from "./model";
import { behindPayoutChain, payoutChainNotes } from "./payoutChain";
import type { RouteEnd, RouteRow } from "./routeTable";
import { endShort, type PlaceRow } from "./shortAnswer";
import { type StoryRoute, type StoryStep, stepDates, storyRoute } from "./story";

export interface PictureStop {
  node: string;
  /** "The payment", a label's name, else null: the address alone says it. */
  name: string | null;
  at: string | null;
  /** How it is known: "inferred", "label, share". */
  word: string | null;
  amount: string | null;
  /** Its fill (a custom property's name) and its picture. */
  fill: string;
  glyph: string | undefined;
}

export interface PictureLeg {
  amount: string;
  dates: string;
  /** Inferred: the line is broken, as on the graph. */
  inferred: boolean;
  /** What the line stands for beside one transfer: "3 transfers", "4 steps". */
  note: string | null;
  /** Steps left out here. */
  gap: boolean;
}

export interface PicturePart {
  share: string;
  /** The stop (its place in the row) this part leaves from. */
  from: number;
  legs: PictureLeg[];
  stops: PictureStop[];
}

export interface RoutePicture {
  columns: number;
  legs: PictureLeg[];
  stops: PictureStop[];
  parts: PicturePart[];
}

/** Points drawn in a row at most; a longer route leaves out its middle. */
export const STOPS_SHOWN = 6;
/** Other parts of the money drawn at most, and the least share one is drawn for (1 %). */
const PARTS_SHOWN = 2;
const LEAST_PART = 100n;

const ARROW = "M5 12h14M13 6l6 6-6 6";

const unit = (s: Pick<StoryStep, "amount" | "asset">, t: Trace) => `${formatUnitsShort(s.amount, s.asset.decimals)}${s.asset.symbol === t.seedAsset.symbol ? "" : ` ${s.asset.symbol}`}`;

/** How a step's amount is known, in a word; a fact needs none. */
export function basisWord(s: Pick<StoryStep, "basis">): string | null {
  return s.basis.kind === "allocation" ? "share" : s.basis.kind === "inferred" ? "inferred" : null;
}

/** How an end's name is known, in a word; null where the chain itself says what it is. */
export function endWord(l: MLead): string | null {
  return !saysConfidence(l) ? null : l.claim.kind === "attribution" ? "label" : l.claim.kind === "inference" ? "inferred" : null;
}

function stopOf(t: Trace, e: RouteEnd, word: string | null): PictureStop {
  const n = t.graph.nodes.find((x) => x.id === e.node);
  const sign = n ? signAt(t, n) : null;
  const style = n ? drawnStyle(t, n) : "address";
  const named = e.address === null || (e.name !== shortId(e.address, 8, 6) && e.name !== e.address);
  return {
    node: e.node,
    // The address has its own line under it.
    name: named ? `${e.line.replace(/ [^ ]*…[^ ]*$/, "")}${e.weak ? " (low)" : ""}` : null,
    at: e.address ? shortId(e.address, 6, 4) : null,
    word,
    amount: null,
    fill: `--n-${style}`,
    glyph: style === "seed" ? ARROW : sign ? SIGNS[sign] : drawnGlyph(style),
  };
}

function legOf(t: Trace, s: StoryStep): PictureLeg {
  const through = / through (\d+ addresses)$/.exec(s.line)?.[1];
  const several = /, (\d+ transfers)$/.exec(s.line)?.[1];
  return { amount: unit(s, t), dates: shortRange(stepDates(s)), inferred: s.basis.kind === "inferred", note: several ?? (through ? `through ${through}` : null), gap: false };
}

const first = (s: StoryStep): RouteRow => s.rows[0]!;
const last = (s: StoryStep): RouteRow => s.rows[s.rows.length - 1]!;
const words = (...x: (string | null)[]) => x.filter((w, i) => w && x.indexOf(w) === i).join(", ") || null;

/** "Stopped at a labelled address: FBI's ‘Subject Address’": in the picture the label alone, its address and basis under it. */
export const pictureName = (s: string): string => s.replace(/^(?:Stopped at|Came from) a labelled address( \(low-confidence label\))?: (.+)$/, (_, low: string | undefined, label: string) => `${label}${low ? " (low)" : ""}`);

/** An end as the last stop of a row. */
function endStop(t: Trace, story: StoryRoute, e: RouteEnd, word: string | null): PictureStop {
  const lead = t.leads[story.end.lead]!;
  const { amount, asset } = { amount: story.end.place?.amount ?? story.end.amount, asset: story.end.asset };
  return { ...stopOf(t, e, words(endWord(lead), word)), name: pictureName(endShort(lead, story.end.plain)), amount: `${formatUnitsShort(amount, asset.decimals)} ${asset.symbol}` };
}

/** The last stop past what may be a service's payout chain: the row's own words, no name of an end. */
const pastChainStop = (r: PlaceRow, node: string): PictureStop => ({ node, name: r.name, at: r.sub, word: null, amount: r.amount, fill: "--n-unexplored", glyph: undefined });

/** "2025-04-29 to 05-07": under a line there is no room for the same year twice. */
const shortRange = (dates: string): string => dates.replace(/^(\d{4}-)(\S+) to \1/, "$1$2 to ");

const gapLeg = (n: number): PictureLeg => ({ amount: "", dates: "", inferred: false, note: `${plural(n, "step")} between`, gap: true });

/** The picture of a route; null where the money did not get past the start, or its steps do not join up. */
export function routePicture(t: Trace, story: StoryRoute, rows: readonly PlaceRow[]): RoutePicture | null {
  const { steps } = story;
  if (steps.length === 0) return null;
  // Drawn only where each step leaves from where the one before it arrived: a line never stands for a jump.
  if (steps.some((s, i) => i > 0 && first(s).from.node !== last(steps[i - 1]!).to.node)) return null;
  const forward = t.direction === "forward";
  const paid = `${formatUnitsShort(t.seedAmount, t.seedAsset.decimals)} ${t.seedAsset.symbol}`;
  const start = first(steps[0]!).from;
  const stops: PictureStop[] = [];
  if (forward) {
    const s = stopOf(t, start, null);
    const one = t.starts.length === 1;
    stops.push({ ...s, name: one ? "The payment" : "One of the payments", at: [start.seed && s.name && start.address ? s.name : null, s.at].filter(Boolean).join(" · ") || null, amount: one ? paid : null });
  } else stops.push(endStop(t, story, start, null));
  steps.forEach((s, i) => {
    const e = last(s).to;
    const word = basisWord(s);
    if (i < steps.length - 1) stops.push(stopOf(t, e, word));
    else if (forward) stops.push(endStop(t, story, e, word));
    else {
      const s = stopOf(t, e, word);
      stops.push({ ...s, name: "The payment", at: [s.name && e.address ? s.name : null, s.at].filter(Boolean).join(" · ") || null, amount: paid });
    }
  });
  let legs = steps.map((s) => legOf(t, s));
  let shown = stops;
  // The same where the route shown goes past such a chain: as far as the address it may begin at, then the row's words.
  const chain = forward ? behindPayoutChain(payoutChainNotes(t), story.end.lead) : null;
  const row = chain && rows.find((r) => r.leads.includes(story.end.lead));
  if (row) {
    const at = steps.findIndex((s) => last(s).to.address === chain.found.address);
    const left = steps.length - 1 - at;
    const end = pastChainStop(row, stops[stops.length - 1]!.node);
    if (at < 0 || left > 0) {
      shown = [...stops.slice(0, at + 2), end];
      legs = [...legs.slice(0, at + 1), { ...legs[at + 1]!, note: plural(left, "step"), gap: true }];
    }
  }
  if (shown.length > STOPS_SHOWN) {
    const head = 2;
    const tail = STOPS_SHOWN - head;
    const all = shown.length;
    shown = [...shown.slice(0, head), ...shown.slice(-tail)];
    legs = [...legs.slice(0, head - 1), gapLeg(all - STOPS_SHOWN + 1), ...legs.slice(-(tail - 1))];
  }

  const parts: PicturePart[] = [];
  let columns = shown.length;
  if (forward)
    for (const r of rows) {
      if (parts.length === PARTS_SHOWN) break;
      if (r.leads.includes(story.end.lead) || r.equiv * 10_000n < t.shareBase * LEAST_PART) continue;
      const other = storyRoute(t, r.leads[0]!);
      if (!other || other.steps.length === 0 || other.steps.some((s, i) => i > 0 && first(s).from.node !== last(other.steps[i - 1]!).to.node)) continue;
      // It leaves the route at the last point the two share; one that is not drawn leaves it out.
      let from = -1;
      let at = -1;
      other.steps.forEach((s, i) => {
        const k = shown.findIndex((x) => x.node === first(s).from.node);
        if (k >= 0) [from, at] = [k, i];
      });
      if (from < 0 || from === shown.length - 1) continue;
      const own = other.steps.slice(at);
      const places = own.map((s, i) => (i === own.length - 1 ? endStop(t, other, last(s).to, basisWord(s)) : stopOf(t, last(s).to, basisWord(s))));
      const lines = own.map((s) => legOf(t, s));
      const room = Math.max(shown.length, Math.min(STOPS_SHOWN, 4)) - from - 1;
      // Past what may be a service's payout chain its ends are perhaps other people's: no name of theirs is drawn
      // as a place this money went, the row's own words stand there.
      const beyond = t.leads[r.leads[0]!]!.pastChain;
      if (beyond) places[places.length - 1] = pastChainStop(r, places[places.length - 1]!.node);
      const cut = own.length > room || (beyond && own.length > 1);
      if (!cut) columns = Math.max(columns, from + 1 + own.length);
      parts.push({
        share: formatShare(r.equiv, t.shareBase),
        from,
        legs: cut ? [{ ...lines[0]!, note: plural(own.length, "step"), gap: true }] : lines,
        stops: cut ? places.slice(-1) : places,
      });
    }
  return { columns, legs, stops: shown, parts };
}
