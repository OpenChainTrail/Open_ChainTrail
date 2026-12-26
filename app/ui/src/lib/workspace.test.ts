import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import backward from "../../fixtures/btc_trace_backward.json";
import large from "../../fixtures/btc_trace_large.json";
import fanin from "../../fixtures/btc_trace_fanin.json";
import { toTrace } from "./model";
import {
  EMPTY_WORKSPACE,
  UNDO_STEPS,
  changed,
  everyStep,
  followedChange,
  cutCount,
  isEmptyWorkspace,
  leftOut,
  onwardOf,
  WORKSPACE_MAX_IDS,
  parsePins,
  parseWorkspace,
  redo,
  routesThrough,
  routesTo,
  startSteps,
  stepTo,
  stepWords,
  undo,
} from "./workspace";

const traces = [
  ["forward", toTrace(forward as unknown as TraceView)],
  ["backward", toTrace(backward as unknown as TraceView)],
  ["large fan-out", toTrace(large as unknown as TraceView)],
  ["fan-in", toTrace(fanin as unknown as TraceView)],
] as const;

describe.each(traces)("workspace on %s", (_, t) => {
  const start = t.graph.nodes.find((n) => n.seed)!;
  // A point with points after it, not the start.
  const middle = t.graph.nodes.find((n) => !n.seed && onwardOf(t, n.id).size > 0) ?? null;
  const lead = t.graph.nodes.find((n) => n.lead && !n.seed)!;

  it("the start reaches every linked point, and nothing reaches back to it", () => {
    const after = onwardOf(t, start.id);
    expect(after.has(start.id)).toBe(false);
    expect(after.has(lead.id)).toBe(true);
  });

  it("a route to a point starts at the start and holds the point", () => {
    const r = routesTo(t, lead.id);
    expect(r.nodes.has(lead.id)).toBe(true);
    expect(r.nodes.has(start.id)).toBe(true);
    // Every transfer on it joins two of its points.
    for (const e of t.graph.edges.filter((e) => r.edges.has(e.id))) {
      expect(r.nodes.has(e.source) && r.nodes.has(e.target)).toBe(true);
    }
  });

  it("hiding what follows a point leaves out only points reached through it", () => {
    if (!middle) return;
    const w = changed(EMPTY_WORKSPACE, { kind: "cut", id: middle.id, on: true });
    const out = leftOut(t, w);
    const after = onwardOf(t, middle.id);
    expect(out.has(middle.id)).toBe(false);
    expect(out.has(start.id)).toBe(false);
    for (const id of out) expect(after.has(id)).toBe(true);
    expect(cutCount(t, w)).toBe(out.size);
    // Shown again, nothing is left out.
    expect(leftOut(t, changed(w, { kind: "cut", id: middle.id, on: false })).size).toBe(0);
  });

  it("a kept point (the chosen lead's route) is never left out", () => {
    if (!middle) return;
    const w = changed(EMPTY_WORKSPACE, { kind: "cut", id: middle.id, on: true });
    const out = leftOut(t, w);
    if (out.size === 0) return;
    const one = [...out][0]!;
    expect(leftOut(t, w, new Set([one])).has(one)).toBe(false);
  });

  it("showing only a point's routes keeps its routes and the start, and nothing else", () => {
    const w = changed(EMPTY_WORKSPACE, { kind: "only", id: lead.id });
    const out = leftOut(t, w);
    const through = routesThrough(t, lead.id).nodes;
    for (const n of t.graph.nodes) expect(out.has(n.id)).toBe(!n.seed && !through.has(n.id));
    expect(out.has(lead.id)).toBe(false);
  });
});

describe("workspace changes", () => {
  it("each change is one step, and an unchanged one none", () => {
    let w = changed(EMPTY_WORKSPACE, { kind: "mark", id: "a", colour: "red" });
    expect(w.marks).toEqual({ a: "red" });
    expect(changed(w, { kind: "mark", id: "a", colour: "red" })).toBe(w);
    w = changed(w, { kind: "mark", id: "a", colour: null });
    expect(w.marks).toEqual({});
    w = changed(w, { kind: "cut", id: "b", on: true });
    expect(changed(w, { kind: "cut", id: "b", on: true })).toBe(w);
    w = changed(w, { kind: "lit", id: "c" });
    w = changed(w, { kind: "only", id: "d" });
    w = changed(w, { kind: "mark", id: "e", colour: "blue" });
    // "Show everything" makes the picture whole and keeps the marks (the investigator's notes).
    const all = changed(w, { kind: "clear" });
    expect(all).toEqual({ ...EMPTY_WORKSPACE, marks: { e: "blue" } });
    expect(isEmptyWorkspace(all)).toBe(false);
    expect(isEmptyWorkspace(EMPTY_WORKSPACE)).toBe(true);
  });

  it("several points at once are one step each, and Show everything takes back all but the marks", () => {
    let w = changed({ ...EMPTY_WORKSPACE, only: "z" }, { kind: "these", ids: ["a", "b", "a"] });
    expect(w).toMatchObject({ only: null, these: ["a", "b"] });
    expect(changed(w, { kind: "only", id: "c" })).toMatchObject({ only: "c", these: [] });
    w = changed(changed(w, { kind: "gone", ids: ["c"] }), { kind: "gone", ids: ["c", "d"] });
    expect(w.gone).toEqual(["c", "d"]);
    w = changed(changed(w, { kind: "gather", ids: ["e", "f", "g"] }), { kind: "gather", ids: ["g", "h"] });
    // A point goes into the newest gathering only.
    expect(w.gather).toEqual([["e", "f"], ["g", "h"]]);
    expect(changed(w, { kind: "gather", ids: ["x"] })).toBe(w);
    expect(changed(w, { kind: "ungather", id: "f" }).gather).toEqual([["g", "h"]]);
    w = changed(w, { kind: "marks", ids: ["a", "b"], colour: "green" });
    expect(w.marks).toEqual({ a: "green", b: "green" });
    expect(changed(w, { kind: "clear" })).toEqual({ ...EMPTY_WORKSPACE, marks: w.marks });
    expect(changed(w, { kind: "marks", ids: ["a", "b"], colour: null }).marks).toEqual({});
    // More than can be kept is refused whole, never made in part.
    const many = Array.from({ length: WORKSPACE_MAX_IDS + 1 }, (_, i) => `n${i}`);
    for (const c of [{ kind: "these", ids: many }, { kind: "gone", ids: many }, { kind: "gather", ids: many }] as const) expect(changed(w, c)).toBe(w);
    const at = (ws: typeof w) => ({ ws, expanded: [], followed: [] });
    expect(stepWords(at(EMPTY_WORKSPACE), at({ ...EMPTY_WORKSPACE, gone: ["a"] }))).toBe("hide the points you chose");
    expect(stepWords(at({ ...EMPTY_WORKSPACE, gather: [["a", "b"]] }), at(EMPTY_WORKSPACE))).toBe("draw gathered points apart");
    expect(stepWords(at(EMPTY_WORKSPACE), at({ ...EMPTY_WORKSPACE, these: ["a"] }))).toBe("show only the routes you chose");
  });

  it("undo and redo walk the steps back and forth; a new step drops what was undone", () => {
    const at = (cut: string[]) => ({ ws: { ...EMPTY_WORKSPACE, cut }, expanded: [], followed: [] });
    let s = startSteps(at([]));
    s = stepTo(s, at(["a"]));
    s = stepTo(s, at(["a", "b"]));
    expect(stepTo(s, at(["a", "b"]))).toBe(s);
    s = undo(s);
    expect(s.now.ws.cut).toEqual(["a"]);
    s = undo(s);
    expect(s.now.ws.cut).toEqual([]);
    expect(undo(s)).toBe(s);
    s = redo(s);
    expect(s.now.ws.cut).toEqual(["a"]);
    s = stepTo(s, at(["a", "c"]));
    expect(s.future).toEqual([]);
    expect(redo(s)).toBe(s);
    expect(stepWords(at(["a"]), at(["a", "c"]))).toBe("hide what follows a point");
  });

  it("following a trace is a step; one the app followed by itself is not", () => {
    const at = (followed: number[], cut: string[] = []) => ({ ws: { ...EMPTY_WORKSPACE, cut }, expanded: [], followed });
    let s = stepTo(stepTo(startSteps(at([])), at([], ["a"])), at([2], ["a"]));
    expect(stepWords(at([]), at([2]))).toBe("follow a trace from a point");
    expect(stepWords(at([2]), at([]))).toBe("close a followed trace");
    const back = undo(s);
    expect(followedChange(s.now, back.now)).toEqual({ off: [2], back: [] });
    expect(followedChange(back.now, redo(back).now)).toEqual({ off: [], back: [2] });
    // The app's own look past a sweep stays when an earlier step is undone.
    s = everyStep(back, 3);
    expect(followedChange(s.now, undo(s).now)).toEqual({ off: [], back: [] });
    expect(undo(s).now.followed).toEqual([3]);
    expect(everyStep(s, 3).past.length).toBe(s.past.length);
  });

  it("keeps at most the last steps", () => {
    let s = startSteps({ ws: EMPTY_WORKSPACE, expanded: [], followed: [] });
    for (let i = 0; i < UNDO_STEPS + 20; i++) s = stepTo(s, { ws: { ...EMPTY_WORKSPACE, lit: `p${i}` }, expanded: [], followed: [] });
    expect(s.past.length).toBe(UNDO_STEPS);
  });

  it("reads a saved workspace strictly", () => {
    expect(parseWorkspace(null)).toBeNull();
    expect(parseWorkspace("x")).toBeNull();
    const has = (id: string) => id !== "gone";
    expect(parseWorkspace({ cut: ["a", "a", 3, "gone"], only: "b", lit: 7, marks: { c: "red", d: "pink", gone: "blue" } }, has)).toEqual({
      cut: ["a"],
      only: "b",
      these: [],
      gone: [],
      gather: [],
      lit: null,
      marks: { c: "red" },
    });
    // Several points (ADR-0146): a point is in one gathering at most, and one alone is none.
    expect(parseWorkspace({ these: ["a", "gone"], gone: ["b", "b"], gather: [["c", "d"], ["d", "e"], ["d", "e", "f"], "x"] }, has)).toEqual({
      ...EMPTY_WORKSPACE,
      these: ["a"],
      gone: ["b"],
      gather: [["c", "d"], ["e", "f"]],
    });
  });
});

describe("pins kept with the view", () => {
  it("keeps finite places only, at most the cap", () => {
    expect(parsePins({ a: { x: 1.5, y: -2 }, b: { x: "1", y: 2 }, c: { x: Infinity, y: 0 }, "": { x: 0, y: 0 } })).toEqual({ a: { x: 1.5, y: -2 } });
    expect(parsePins(null)).toBeNull();
    expect(parsePins([{ x: 1, y: 1 }])).toBeNull();
    expect(parsePins({ b: { x: 1 } })).toBeNull();
    const many = Object.fromEntries(Array.from({ length: WORKSPACE_MAX_IDS + 20 }, (_, i) => [`n${i}`, { x: i, y: i }]));
    expect(Object.keys(parsePins(many)!).length).toBe(WORKSPACE_MAX_IDS);
  });
});
