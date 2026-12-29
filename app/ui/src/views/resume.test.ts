import { expect, it } from "vitest";
import type { CaseFinding, CaseTraceEntry } from "../api/types";
import type { ViewState } from "../components/board/viewState";
import { href } from "../lib/route";
import { openingView } from "./CaseTraceView";
import { quiet } from "../lib/quiet";
import { exportText, resumeItems } from "./CaseView";

const view = (lead: number) => ({ lead, hideBp: 0, simplify: true, expanded: [] });

it("opens a saved trace from Back first, then where it was left, then its kept view", () => {
  expect(openingView(view(1), { last_trace: "t2", view_state: view(2) }, "t2", view(3))).toEqual(view(1));
  expect(openingView(null, { last_trace: "t2", view_state: view(2) }, "t2", view(3))).toEqual(view(2));
  // Left open in another trace: this one's kept view.
  expect(openingView(null, { last_trace: "t1", view_state: view(2) }, "t2", view(3))).toEqual(view(3));
  // A damaged workspace state is ignored.
  expect(openingView(null, { last_trace: "t2", view_state: { lead: "x" } }, "t2", view(3))).toEqual(view(3));
  expect(openingView(null, null, "t2", null)).toBeNull();
});

it("opens a saved trace's graph where it was left, and ignores a damaged zoom and pan", () => {
  const camera = { zoom: 1.25, x: 410, y: -32.5 };
  expect(openingView(null, { last_trace: "t2", view_state: { ...view(2), camera } }, "t2", null)).toEqual({ ...view(2), camera });
  // A state kept before the graph's place was: the usual opening view.
  expect(openingView(null, { last_trace: "t2", view_state: view(2) }, "t2", null)).not.toHaveProperty("camera");
  // The rest of a state with a damaged camera is kept.
  expect(openingView(null, { last_trace: "t2", view_state: { ...view(2), camera: { zoom: "big", x: 0, y: 0 } } }, "t2", null)).toEqual(view(2));
});

it("opens a saved trace with everything that was on screen: marks, pins, the picture chosen, what was followed", () => {
  const all: Required<ViewState> = {
    ...view(2),
    mainOnly: true,
    expanded: ["g1"],
    view: "graph",
    camera: { zoom: 1.25, x: 410, y: -32.5 },
    details: true,
    ws: { cut: ["a"], only: "b", these: ["c"], gone: ["d"], gather: [["e", "f"]], lit: "b", marks: { a: "red", b: "green" } },
    pins: { a: { x: 10, y: -20.5 } },
    follows: [{ n: 2, at: "b", from: "Binance", href: href({ page: "trace", params: { txid: "ab".repeat(32), vout: 0, direction: "forward", run: true } }), equiv: "100", amount: "100" }],
  };
  // As a case file holds it: JSON, with the parts other pages read beside it.
  const kept = JSON.parse(JSON.stringify({ ...all, own: true, look: {} })) as unknown;
  expect(openingView(null, null, "t2", kept)).toEqual(all);
  expect(openingView(null, { last_trace: "t2", view_state: kept }, "t2", null)).toEqual(all);
  // A damaged part is left out, the rest kept: a case file holds whatever was written into it.
  const damaged = { ...all, ws: "x", pins: { a: { x: "far", y: 0 } }, follows: [{ n: 2, at: "b", from: "x", href: "https://example.org" }], mainOnly: "yes" };
  const { ws: _w, pins: _p, follows: _f, mainOnly: _m, ...rest } = all;
  expect(openingView(null, null, "t2", damaged)).toEqual(rest);
});

it("resumes the trace left open if the case still has it, and lists incomplete traces", () => {
  const t = (id: string, partial: boolean) => ({ id, partial, title: id }) as CaseTraceEntry;
  const file = { traces: [t("t1", false), t("t2", true), t("t3", true)] };
  const r = resumeItems(file, { last_trace: "t1", updated_at: 5 });
  expect(r.last).toEqual({ entry: file.traces[0], at: 5 });
  expect(r.partial.map((x) => x.id)).toEqual(["t2", "t3"]);
  expect(resumeItems(file, { last_trace: "t9", updated_at: 5 }).last).toBeNull();
  expect(resumeItems({ traces: [] }, null)).toEqual({ last: null, partial: [], questions: [] });
});

it("lists the findings that have open questions", () => {
  const f = (id: string, questions: string) => ({ id, questions }) as CaseFinding;
  const r = resumeItems({ traces: [], findings: [f("f1", ""), f("f2", "Ask the exchange"), f("f3", "  \n")] }, null);
  expect(r.questions.map((x) => x.id)).toEqual(["f2"]);
});

it("exports a case as the program sent it, with nothing taken out", () => {
  const sent = { case: { id: "c" }, traces: [{ claim: { kind: "attribution", source: "list-039", url: "https://example.org/x", confidence: "medium", as_of: null } }] };
  const shown = quiet(structuredClone(sent));
  expect(JSON.stringify(shown)).not.toContain("example.org");
  expect(exportText(shown)).toBe(JSON.stringify(sent));
});
