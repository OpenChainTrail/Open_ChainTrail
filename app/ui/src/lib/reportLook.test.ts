import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { exactAmount } from "./export";
import { formatShare } from "./format";
import { toTrace } from "./model";
import { type Block, factsFigure, traceReport, withContents } from "./report";
import { paperReport } from "./reportPaper";
import { BAR_COLOURS, rgbOf } from "./reportStyle";
import { storyAnswer, wayLabel } from "./story";
import { outcomeTone } from "./reportParts";

const when = new Date(1_764_100_000_000);
const kinds = (blocks: Block[]) => blocks.map((b) => (b.kind === "heading" ? `h:${b.text}` : b.kind));

describe("how a trace report opens (ADR-0058)", () => {
  it.each([
    ["Bitcoin", colonial as unknown as TraceView],
    ["Tron, backward", sdny as unknown as AccountTraceView],
  ])("cover, the payment, key figures, the answer, the route, then the graph: %s", (_, view) => {
    const t = toTrace(view);
    const blocks = traceReport(view, {}, when).blocks;
    const k = kinds(blocks);
    expect(k.slice(0, 2)).toEqual(["cover", t.direction === "forward" ? "h:The payment traced" : "h:The payment traced back to its sources"]);
    expect(blocks[2]!.kind).toBe("fields");
    const order = ["stats", "h:The answer", "callout", "bars", "h:The main route", "route", "graph", "h:Details"].map((x) => k.indexOf(x));
    expect(order.every((x) => x >= 0)).toBe(true);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
    const cover = blocks[0]!;
    if (cover.kind !== "cover") throw new Error("no cover");
    // The payment, right under it, has the addresses and the transaction.
    expect(cover.subtitle).toBe(`${t.direction === "forward" ? "Forward trace on Bitcoin" : "Backward trace on Tron"}`);
    expect(cover.meta.map((m) => m.label)).toEqual(["Chain", "Direction", "Traced", "Report made"]);
    // The figures repeat what the report says below, in its own words and exact amounts.
    const stats = blocks[k.indexOf("stats")]!;
    if (stats.kind !== "stats") throw new Error("no stats");
    const a = storyAnswer(t);
    const top = [...a.outcomes].sort((x, y) => (y.equiv > x.equiv ? 1 : -1))[0]!;
    // The traced amount is the payment's own, said right above: no figure repeats it.
    expect(JSON.stringify(blocks[2])).toContain(exactAmount(t, t.seedAmount));
    expect(stats.items.map((x) => x.label)).toEqual([a.way ? wayLabel(a.way) : top.label, "Followed"]);
    expect(stats.items[0]!.value).toBe(formatShare((a.way ?? top).equiv, a.total));
    if (!a.way) expect(stats.items[0]!.accent).toBe(BAR_COLOURS[outcomeTone(top)]);
    expect(stats.items[1]!.value).toBe(`${t.flows.length} transfers`);
    // That the facts were not checked is a line of "Details".
    expect(JSON.stringify(blocks.at(-1))).toContain('"label":"Second source","value":"Not asked"');
    // A bar's colour is its outcome's; what was not followed has its own.
    const bars = blocks.find((b) => b.kind === "bars");
    if (!bars || bars.kind !== "bars") throw new Error("no bars");
    // A labelled stop the headline leads with is its own bar, in its label's colour (ADR-0068).
    expect(bars.rows.map((r) => r.tone)).toEqual([...a.outcomes.map(outcomeTone), ...(a.rest > 0n ? ["rest"] : [])]);
  });

  it("never calls unchecked facts checked", () => {
    expect(factsFigure({}).value).toBe("Not asked");
    expect(factsFigure({ recorded: null }).value).toBe("Not asked");
    expect(factsFigure({ recorded: "unknown" }).value).toBe("Not known");
    const record = (outcome: "passed" | "answer" | "wrong" | "incomplete" | "unclear") => ({ at: 1_764_000_000, outcome, wrong: outcome === "wrong" ? 1 : 0, unverified: 0, gaps: 0 });
    expect(factsFigure({ recorded: record("passed") })).toMatchObject({ value: "Agrees", detail: expect.stringContaining("on 2025-11-24") });
    expect(factsFigure({ recorded: record("wrong") }).value).toBe("Differs");
    expect(factsFigure({ recorded: record("incomplete") }).value).toBe("Agrees in part");
    expect(factsFigure({ recorded: record("unclear") }).value).toBe("Not clear");
    // The check of the answer only (ADR-0093) is said as the answer's facts, never as "Agrees".
    const quick = factsFigure({ recorded: record("answer") });
    expect(quick.value).toBe("Agrees on the answer");
    expect(quick.detail).toContain("The other facts the trace read were not compared.");
    const live = { chain: "tron" as const, scope: "answer" as const, sources: ["x"], verified_at: 1, trace_tip: null, transactions: { checked: 1, proved: 0, agreed: 1, mismatched: 0, unverified: 0 }, spends: { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 }, addresses: { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 }, findings: [], gaps: [] };
    expect(factsFigure({ verification: live }).value).toBe("Agrees on the answer");
    const section = paperReport(colonial as unknown as TraceView, { verification: live }, when).blocks;
    const said = section.find((b) => b.kind === "text" && b.text.startsWith("Two sources agree on the facts behind the answer"));
    expect(said && said.kind === "text" && said.text).toContain("The other facts the trace read were not compared.");
  });

  it("puts the 3D picture after the graph only when one was made", () => {
    const scene = { png: new Uint8Array([1]), width: 4, height: 2 };
    const withScene = kinds(traceReport(colonial as unknown as TraceView, { scene }, when).blocks);
    expect(withScene[withScene.indexOf("graph") + 1]).toBe("image");
    expect(kinds(traceReport(colonial as unknown as TraceView, {}, when).blocks)).not.toContain("image");
  });

  it("lists a long report's parts by their place among its headings", () => {
    const h = (level: 1 | 2, text: string): Block => ({ kind: "heading", level, text });
    const graph = traceReport(colonial as unknown as TraceView, {}, when).blocks.find((b) => b.kind === "graph")!;
    const blocks = [h(2, "The answer"), h(2, "The case"), { kind: "pagebreak" } as Block, h(1, "Trace t1"), graph, h(2, "Every place it went (2)"), h(2, "Accounting"), h(1, "Method")];
    const out = withContents(blocks);
    const contents = out.find((b) => b.kind === "contents");
    if (!contents || contents.kind !== "contents") throw new Error("no contents");
    expect(out.indexOf(contents)).toBe(1);
    expect(contents.items).toEqual([
      { text: "The answer", level: 1, ordinal: 0 },
      { text: "The case", level: 1, ordinal: 1 },
      { text: "Trace t1", level: 1, ordinal: 2 },
      // The graph's title is heading 3.
      { text: "Every place it went (2)", level: 2, ordinal: 4 },
      { text: "Method", level: 1, ordinal: 6 },
    ]);
    // A short report has no list.
    expect(withContents(blocks.slice(0, 3))).toEqual(blocks.slice(0, 3));
  });

  it("reads a colour as three parts", () => {
    expect(rgbOf("#ff8000").map((x) => Math.round(x * 255))).toEqual([255, 128, 0]);
  });
});
