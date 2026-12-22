import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import backward from "../../fixtures/btc_trace_backward.json";
import { toTrace } from "./model";
import { routeTable } from "./routeTable";
import {
  FLY_BOUND,
  FLY_MOST,
  NO_INPUT,
  PITCH_LIMIT,
  SIMPLER_FROM,
  compassAngle,
  compassWords,
  drawnSimpler,
  eyeBetween,
  eyeLooking,
  flyStep,
  lookVector,
  mapPlace,
  rideCard,
  rideEye,
  rideStops,
  wrap,
} from "./firstPerson";

const at0 = { x: 0, y: 0, z: 0, yaw: 0, pitch: 0 };
const close = (a: number, b: number, eps = 1e-9) => Math.abs(a - b) < eps;

describe("flying (ADR-0076)", () => {
  it("moves the way it looks, sideways level, and up and down", () => {
    const ahead = flyStep(at0, { ...NO_INPUT, forward: 1 }, 1, 100);
    expect(close(ahead.x, 0) && ahead.z < 0 && close(ahead.y, 0)).toBe(true);
    const right = flyStep(at0, { ...NO_INPUT, side: 1 }, 1, 100);
    expect(right.x > 0 && close(right.z, 0) && close(right.y, 0)).toBe(true);
    // Looking up, moving sideways still keeps the height.
    const tilted = flyStep({ ...at0, pitch: 0.8 }, { ...NO_INPUT, side: 1 }, 1, 100);
    expect(close(tilted.y, 0)).toBe(true);
    expect(flyStep(at0, { ...NO_INPUT, up: 1 }, 1, 100).y).toBeGreaterThan(0);
  });

  it("caps the speed, whatever is pressed at once", () => {
    const all = flyStep(at0, { forward: 1, side: 1, up: 1, turn: 0, look: 0, fast: true }, 1, 100);
    expect(Math.hypot(all.x, all.y, all.z)).toBeLessThanOrEqual(FLY_MOST * 100 + 1e-9);
    const slow = flyStep(at0, { ...NO_INPUT, forward: 1 }, 1, 100);
    const fast = flyStep(at0, { ...NO_INPUT, forward: 1, fast: true }, 1, 100);
    expect(Math.abs(fast.z)).toBeGreaterThan(Math.abs(slow.z));
    // A long pause between frames is not a jump.
    expect(Math.abs(flyStep(at0, { ...NO_INPUT, forward: 1, fast: true }, 5, 100).z)).toBeLessThanOrEqual(FLY_MOST * 100 * 0.1 + 1e-9);
  });

  it("never looks over the top, never rolls, and stays near the scene", () => {
    let e = at0;
    for (let i = 0; i < 100; i++) e = flyStep(e, { ...NO_INPUT, look: 1 }, 0.1, 100);
    expect(e.pitch).toBe(PITCH_LIMIT);
    for (let i = 0; i < 100; i++) e = flyStep(e, { ...NO_INPUT, look: -1 }, 0.1, 100);
    expect(e.pitch).toBe(-PITCH_LIMIT);
    expect(Object.keys(e).sort()).toEqual(["pitch", "x", "y", "yaw", "z"]);
    let far = at0;
    for (let i = 0; i < 2000; i++) far = flyStep(far, { ...NO_INPUT, forward: 1, fast: true }, 0.1, 100);
    expect(Math.hypot(far.x, far.y, far.z)).toBeLessThanOrEqual(FLY_BOUND * 100 + 1e-6);
  });

  it("turns with the keys, and keeps angles in one turn", () => {
    const left = flyStep(at0, { ...NO_INPUT, turn: -1 }, 0.1, 100);
    expect(left.yaw).toBeGreaterThan(0);
    expect(close(wrap(3 * Math.PI), Math.PI) || close(wrap(3 * Math.PI), -Math.PI)).toBe(true);
    expect(close(wrap(-0.5), -0.5)).toBe(true);
  });
});

describe("looking, riding, the compass and the map", () => {
  it("looks at what it is pointed at", () => {
    const e = eyeLooking({ x: 0, y: 0, z: 0 }, { x: 10, y: 0, z: 0 });
    const v = lookVector(e);
    expect(close(v.x, 1) && close(v.z, 0, 1e-9)).toBe(true);
    expect(eyeLooking({ x: 0, y: 0, z: 0 }, { x: 0, y: 100, z: 1 }).pitch).toBe(PITCH_LIMIT);
  });

  it("stops back from a point and above it, looking along the route", () => {
    const e = rideEye({ x: 0, y: 0, z: 0 }, { x: 0, y: 0, z: -50 }, null, 10);
    expect(close(e.z, 10) && e.y > 0).toBe(true);
    const v = lookVector(e);
    expect(v.z).toBeLessThan(0);
    // The last stop looks on along the way it came.
    const last = rideEye({ x: 0, y: 0, z: -50 }, null, { x: 0, y: 0, z: 0 }, 10);
    expect(lookVector(last).z).toBeLessThan(0);
  });

  it("goes between two stops the short way round", () => {
    const a = { ...at0, yaw: 3 };
    const b = { ...at0, x: 10, yaw: -3 };
    const half = eyeBetween(a, b, 0.5);
    expect(half.x).toBe(5);
    expect(Math.abs(half.yaw)).toBeGreaterThan(3);
    expect(eyeBetween(a, b, 2)).toEqual({ ...b, yaw: wrap(b.yaw) });
  });

  it("points the compass at the start: ahead, right or behind", () => {
    expect(close(compassAngle(at0, { x: 0, y: 0, z: -10 }), 0)).toBe(true);
    expect(compassAngle(at0, { x: 10, y: 0, z: 0 })).toBeCloseTo(Math.PI / 2);
    expect(Math.abs(compassAngle(at0, { x: 0, y: 0, z: 10 }))).toBeCloseTo(Math.PI);
    // And says so in words for a screen reader.
    expect(compassWords(0)).toBe("straight ahead");
    expect(compassWords(Math.PI / 4)).toBe("ahead on the right");
    expect(compassWords(-Math.PI / 2)).toBe("to the left");
    expect(compassWords((3 * Math.PI) / 4)).toBe("behind on the right");
    expect(compassWords(Math.PI)).toBe("behind");
  });

  it("puts the scene's middle in the map's middle, and draws far points simpler only on a large trace", () => {
    expect(mapPlace(0, 0, 100, 120)).toEqual({ x: 60, y: 60 });
    expect(mapPlace(100, 0, 100, 120).x).toBeLessThan(120);
    expect(drawnSimpler(500, 100, SIMPLER_FROM + 1)).toBe(true);
    expect(drawnSimpler(500, 100, SIMPLER_FROM)).toBe(false);
    expect(drawnSimpler(10, 100, SIMPLER_FROM + 1)).toBe(false);
  });
});

describe("a ride's stops", () => {
  it("go from the start of the trace along the lead's main way to its end, each with the transfer that reached it", () => {
    const t = toTrace(forward as unknown as TraceView);
    const lead = t.leads.findIndex((_, i) => routeTable(t, i) !== null);
    const stops = rideStops(t, lead)!;
    expect(stops[0]!.seed).toBe(true);
    expect(stops[0]!.row).toBeNull();
    for (let i = 1; i < stops.length; i++) {
      expect(stops[i]!.row?.to.node).toBe(stops[i]!.node);
      expect(stops[i]!.row?.from.node).toBe(stops[i - 1]!.node);
    }
  });

  it("go the way the trace went on a backward trace: from the start back to where the funds came from", () => {
    const t = toTrace(backward as unknown as TraceView | AccountTraceView);
    const lead = t.leads.findIndex((_, i) => (rideStops(t, i)?.length ?? 0) > 1);
    expect(lead).toBeGreaterThanOrEqual(0);
    const stops = rideStops(t, lead)!;
    expect(stops[0]!.seed).toBe(true);
    for (let i = 1; i < stops.length; i++) {
      expect(stops[i]!.row?.from.node).toBe(stops[i]!.node);
      expect(stops[i]!.row?.to.node).toBe(stops[i - 1]!.node);
    }
  });
});

describe("a ride's card", () => {
  const t = toTrace(forward as unknown as TraceView);
  const lead = t.leads.findIndex((_, i) => (rideStops(t, i)?.length ?? 0) > 2);
  const stops = rideStops(t, lead)!;

  it("says where the ride is, and at the start the whole traced amount", () => {
    const first = rideCard(t, stops, 0);
    expect(first.where).toBe("The start");
    expect(first.hop).toBeNull();
    expect(first.amount).toMatch(/BTC$/);
    expect(first.share).toBeNull();
    expect(first.basis).toBeNull();
    const last = stops.length - 1;
    expect(rideCard(t, stops, 1).where).toBe(`Stop 1 of ${last}`);
    expect(rideCard(t, stops, last).where).toBe(`The end: stop ${last} of ${last}`);
    // An address is not written twice where the name is the address cut short.
    for (let i = 0; i < stops.length; i++) {
      const c = rideCard(t, stops, i);
      if (c.shortAddress) expect(c.name).not.toContain(c.shortAddress.slice(0, 6));
    }
  });

  it("gives at each stop what the transfer there carried, its share and how it is known, as the Route tab does", () => {
    for (let i = 1; i < stops.length; i++) {
      const c = rideCard(t, stops, i);
      const r = stops[i]!.row!;
      expect(c.hop).toBe(`step ${r.hop}`);
      expect(c.share).toMatch(/% of the traced amount$/);
      expect(c.basis).toMatch(/^(On-chain fact|Proportional share)/);
      expect(c.allocated).toBe(r.basis === "allocation");
    }
  });

  it("words a label as a label, with its confidence and its source", () => {
    const at = stops.findIndex((s) => s.address !== null);
    const address = stops[at]!.address!;
    const labelled = {
      ...t,
      labelsSeen: [{ address, entity: "Example Exchange", category: "exchange" as const, claim: { kind: "attribution" as const, source: "example-pack", confidence: "medium" as const, as_of: "2026-12-01" } }],
    };
    expect(rideCard(labelled, stops, at).label).toBe("Labelled Example Exchange, medium confidence, from the “example-pack” pack: a lead, not proof.");
    expect(rideCard({ ...t, labelsSeen: [], startLabels: [] }, stops, at).label).toBeNull();
    // The trace's own labels are worded the same way.
    for (let i = 0; i < stops.length; i++) expect(rideCard(t, stops, i).label ?? "Labelled : a lead, not proof.").toMatch(/^Labelled .*: a lead, not proof\.$/);
  });
});

