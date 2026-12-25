// The first-person ways through the 3D view (ADR-0076): Fly, steered like a game, and Ride, which
// follows a lead's route from the start of the trace to its end and stops at each point. Pure
// functions; `components/Scene3D.tsx` draws them on the Deep Orbit scene as it stands.
//
// Display only, as the scene is: where the eye is and where it looks state nothing. A Ride stop's
// card says only what the Route tab says of that point: its name, its hop, the traced amount the
// transfer to it carried and how that amount is known, and a label as a label with its source.
//
// Comfort (the owner's plan, "game-like" but usable by everyone): the speed is capped, the eye
// never bobs or rolls (the horizon stays level, the look up and down is limited), the scene's own
// turning stands still while flying or riding, and with "reduce motion" a ride jumps from stop to
// stop.

import { formatAmount, formatShare, shortId } from "./format";
import { CONFIDENCE_NAMES } from "./meaning";
import type { MLabelSeen, Trace } from "./model";
import { type RouteRow, basisWords, routeTable } from "./routeTable";
import { routeWays } from "./story";

/** How to move through the scene: around it (the 3D view as it was), flying, or riding a route. */
export type SceneMode = "orbit" | "fly" | "ride";

export const SCENE_MODES: { mode: SceneMode; name: string; title: string }[] = [
  { mode: "orbit", name: "Orbit", title: "Turn the scene around its middle: drag, scroll or the arrow keys" },
  { mode: "fly", name: "Fly", title: "Fly through the scene: W A S D or the arrow keys to move, drag to look around, Shift for faster" },
  { mode: "ride", name: "Ride", title: "Ride the chosen lead's route from the start to its end, stopping at each point: Space for the next stop" },
];

/** Where the eye is and where it looks: `yaw` turns about the upright (0 looks along −z), `pitch`
 * looks up (positive) or down. There is no roll: the horizon stays level. */
export interface Eye {
  x: number;
  y: number;
  z: number;
  yaw: number;
  pitch: number;
}

/** What the person asks for this moment, each from −1 to 1. */
export interface FlyInput {
  /** Ahead (W, ↑) or back (S, ↓). */
  forward: number;
  /** Right (D) or left (A). */
  side: number;
  /** Up (E, Page Up) or down (Q, Page Down). */
  up: number;
  /** Turn right (→) or left (←). */
  turn: number;
  /** Look up or down (Home, End). */
  look: number;
  /** Shift: faster, up to the cap. */
  fast: boolean;
}

export const NO_INPUT: FlyInput = { forward: 0, side: 0, up: 0, turn: 0, look: 0, fast: false };

/** Flying speed, in the scene's own size (its outer ring's radius) a second; Shift times this. */
export const FLY_SPEED = 0.3;
export const FLY_FAST = 2.5;
/** No faster than this, whatever is pressed: the scene's size a second. */
export const FLY_MOST = 0.8;
/** Turning with the keys, in radians a second; dragging turns by `LOOK_PER_PX` a pixel. */
export const TURN_SPEED = 1.4;
export const LOOK_PER_PX = 0.004;
/** The eye looks at most this far up or down (radians, about 75°): never over the top. */
export const PITCH_LIMIT = 1.3;
/** The eye stays within this many times the scene's size of its middle. */
export const FLY_BOUND = 4;
/** How long a ride takes from one stop to the next (none with "reduce motion"). */
export const RIDE_MS = 1600;
/** On a trace of more points than this, points far from the eye are drawn simpler while flying
 * or riding (no ring and a smaller glow), so the picture keeps up. */
export const SIMPLER_FROM = 150;
/** "Far", in the scene's size. */
export const SIMPLER_BEYOND = 0.9;

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** The way the eye looks, as a unit vector. */
export function lookVector(e: Pick<Eye, "yaw" | "pitch">): { x: number; y: number; z: number } {
  const c = Math.cos(e.pitch);
  return { x: -Math.sin(e.yaw) * c, y: Math.sin(e.pitch), z: -Math.cos(e.yaw) * c };
}

/** The eye after `dt` seconds of `input`, in a scene of size `scale`: the speed capped, the look
 * up and down limited, the eye kept near the scene. */
export function flyStep(e: Eye, input: FlyInput, dt: number, scale: number): Eye {
  const step = Math.max(0, Math.min(dt, 0.1));
  const yaw = e.yaw - clamp(input.turn, -1, 1) * TURN_SPEED * step;
  const pitch = clamp(e.pitch + clamp(input.look, -1, 1) * TURN_SPEED * step, -PITCH_LIMIT, PITCH_LIMIT);
  const ahead = lookVector({ yaw, pitch });
  // Right of the way looked, level: moving sideways never climbs or sinks.
  const right = { x: Math.cos(yaw), z: -Math.sin(yaw) };
  let mx = ahead.x * input.forward + right.x * input.side;
  let my = ahead.y * input.forward + input.up;
  let mz = ahead.z * input.forward + right.z * input.side;
  const len = Math.hypot(mx, my, mz);
  if (len > 1) {
    mx /= len;
    my /= len;
    mz /= len;
  }
  const speed = Math.min(FLY_MOST, FLY_SPEED * (input.fast ? FLY_FAST : 1)) * scale;
  let x = e.x + mx * speed * step;
  let y = e.y + my * speed * step;
  let z = e.z + mz * speed * step;
  const far = Math.hypot(x, y, z);
  const bound = FLY_BOUND * scale;
  if (far > bound) {
    x *= bound / far;
    y *= bound / far;
    z *= bound / far;
  }
  return { x, y, z, yaw: wrap(yaw), pitch };
}

/** An angle in −π…π. */
export function wrap(a: number): number {
  const t = (((a + Math.PI) % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI);
  return t - Math.PI;
}

/** The eye at `from`, looking at `to`. */
export function eyeLooking(from: { x: number; y: number; z: number }, to: { x: number; y: number; z: number }): Eye {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const dz = to.z - from.z;
  const flat = Math.hypot(dx, dz);
  return { x: from.x, y: from.y, z: from.z, yaw: flat < 1e-9 ? 0 : Math.atan2(-dx, -dz), pitch: clamp(Math.atan2(dy, flat), -PITCH_LIMIT, PITCH_LIMIT) };
}

/** Where the eye stops on a ride: back from the point along the way it came and above it,
 * looking down along the route a little past the point, so the point and the way on are both in
 * view. `gap`: how far back. */
export function rideEye(at: { x: number; y: number; z: number }, toward: { x: number; y: number; z: number } | null, from: { x: number; y: number; z: number } | null, gap: number): Eye {
  // The way along the route here: to the next stop, else on from the one before.
  let wx = 0;
  let wy = 0;
  let wz = -1;
  if (toward) {
    wx = toward.x - at.x;
    wy = toward.y - at.y;
    wz = toward.z - at.z;
  } else if (from) {
    wx = at.x - from.x;
    wy = at.y - from.y;
    wz = at.z - from.z;
  }
  const len = Math.hypot(wx, wy, wz) || 1;
  const back = { x: at.x - (wx / len) * gap, y: at.y - (wy / len) * gap + gap * 0.7, z: at.z - (wz / len) * gap };
  // Look a little past the point along the way (never past the next stop).
  const on = toward ? Math.min(gap, len * 0.4) : gap * 0.5;
  return eyeLooking(back, { x: at.x + (wx / len) * on, y: at.y + (wy / len) * on, z: at.z + (wz / len) * on });
}

/** Between two eyes, `k` of the way (0…1): the position in a straight line, the look the short
 * way round. */
export function eyeBetween(a: Eye, b: Eye, k: number): Eye {
  const t = clamp(k, 0, 1);
  return {
    x: a.x + (b.x - a.x) * t,
    y: a.y + (b.y - a.y) * t,
    z: a.z + (b.z - a.z) * t,
    yaw: wrap(a.yaw + wrap(b.yaw - a.yaw) * t),
    pitch: a.pitch + (b.pitch - a.pitch) * t,
  };
}

/** Where the compass points: the way to `target` seen from the eye, as an angle on the dial
 * (0: straight ahead, positive: to the right), and whether it is behind. */
export function compassAngle(e: Eye, target: { x: number; y: number; z: number }): number {
  const want = Math.atan2(-(target.x - e.x), -(target.z - e.z));
  return wrap(e.yaw - want);
}

/** The compass's way in words, for a screen reader: "straight ahead", "to the right", "behind". */
export function compassWords(angle: number): string {
  const a = Math.abs(wrap(angle));
  const side = angle > 0 ? "right" : "left";
  if (a < Math.PI / 8) return "straight ahead";
  if (a < (3 * Math.PI) / 8) return `ahead on the ${side}`;
  if (a < (5 * Math.PI) / 8) return `to the ${side}`;
  if (a < (7 * Math.PI) / 8) return `behind on the ${side}`;
  return "behind";
}

/** A point of the scene on the small map, seen from above: the scene's middle in the middle,
 * `size` pixels across for twice the scene's size (`scale`). */
export function mapPlace(x: number, z: number, scale: number, size: number): { x: number; y: number } {
  const k = size / (2.3 * scale);
  return { x: size / 2 + x * k, y: size / 2 + z * k };
}

/** Whether a point at `distance` from the eye is drawn simpler, on a trace of `points` points. */
export function drawnSimpler(distance: number, scale: number, points: number): boolean {
  return points > SIMPLER_FROM && distance > SIMPLER_BEYOND * scale;
}

/** One stop of a ride: a point of the route, with what the Route tab says of it. */
export interface RideStop {
  /** The graph's id of the point. */
  node: string;
  name: string;
  address: string | null;
  /** The Route tab's step of the transfer that reached it (0 for the start). */
  hop: number;
  seed: boolean;
  /** The transfer that brought the traced funds here (forward) or took them on to the start
   * (backward); null at the start. */
  row: RouteRow | null;
}

/** The stops of a ride along a lead's route: the start of the trace, then each point of the
 * route's main way in the order the trace reached them, to the lead's end. Null where the lead
 * has no route to ride. */
export function rideStops(t: Trace, lead: number): RideStop[] | null {
  const table = routeTable(t, lead);
  if (!table) return null;
  const [main = []] = routeWays(table.rows);
  if (main.length === 0) return null;
  const forward = t.direction === "forward";
  // The rows are in the order the money moved; a backward trace reached them the other way.
  const rows = forward ? main : [...main].reverse();
  const first = forward ? rows[0]!.from : rows[0]!.to;
  const stops: RideStop[] = [{ node: first.node, name: first.name, address: first.address, hop: 0, seed: first.seed, row: null }];
  for (const r of rows) {
    const end = forward ? r.to : r.from;
    stops.push({ node: end.node, name: end.name, address: end.address, hop: r.step, seed: end.seed, row: r });
  }
  return stops;
}

/** What a ride's card says at one stop: only what the Route tab says of that point. */
export interface RideCard {
  /** "The start", "Stop 2 of 5", "The end: stop 5 of 5". */
  where: string;
  /** "step 3"; null at the start. */
  hop: string | null;
  name: string;
  address: string | null;
  /** The address, short, where the name is not already it. */
  shortAddress: string | null;
  /** The label the trace saw at this address, worded as a label (a lead, never proof). */
  label: string | null;
  /** The traced amount still followed here: at the start the whole traced amount, after it
   * what the transfer that reached this point carried. */
  amount: string;
  /** That amount's share of the traced amount; null at the start. */
  share: string | null;
  /** How the amount is known ("On-chain fact", "Proportional share"); null at the start. */
  basis: string | null;
  allocated: boolean;
  /** An allocation's part that is traced funds whatever the rule. */
  atLeast: string | null;
}

/** Whether a name is the address cut short ("bc1qxu83…eqwg45"). */
function nameIsAddress(name: string, address: string): boolean {
  const [head, tail] = name.split(/\.\.\.|…/);
  return tail !== undefined && head !== "" && address.startsWith(head!) && address.endsWith(tail);
}

/** An address the same as another: account chains' 0x addresses whatever their letters' case. */
const sameAddress = (a: string, b: string) => a === b || (a.startsWith("0x") && a.toLowerCase() === b.toLowerCase());

function labelLine(l: MLabelSeen): string {
  if (l.claim.kind === "attribution")
    return `Labelled ${l.entity}, ${CONFIDENCE_NAMES[l.claim.confidence].toLowerCase()} confidence, from the “${l.claim.source}” pack: a lead, not proof.`;
  return `Labelled ${l.entity}: a lead, not proof.`;
}

/** The card of stop `i` of a ride. */
export function rideCard(t: Trace, stops: RideStop[], i: number): RideCard {
  const s = stops[Math.max(0, Math.min(i, stops.length - 1))]!;
  const last = stops.length - 1;
  const where = i === 0 ? "The start" : i >= last ? `The end: stop ${last} of ${last}` : `Stop ${i} of ${last}`;
  const seen = s.address === null ? undefined : [...t.labelsSeen, ...t.startLabels].find((l) => sameAddress(l.address, s.address!));
  const r = s.row;
  return {
    where,
    hop: i === 0 || !r ? null : `step ${s.hop}`,
    name: s.name,
    address: s.address,
    shortAddress: s.address && s.address !== s.name && !nameIsAddress(s.name, s.address) ? shortId(s.address) : null,
    label: seen ? labelLine(seen) : null,
    amount: r ? formatAmount(r.amount, r.asset) : formatAmount(t.seedAmount, t.seedAsset),
    share: r ? `${formatShare(r.equiv, t.shareBase)} of the traced amount` : null,
    basis: r ? basisWords(t, r.basis) : null,
    allocated: r?.basis === "allocation",
    atLeast: r && r.certain !== null ? formatAmount(r.certain, r.asset) : null,
  };
}
